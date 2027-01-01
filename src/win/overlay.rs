//! Keeps the notch above everything without ever taking the mouse or keyboard from a game.
use super::text;
use windows::{Win32::{
    Foundation::{HWND, LPARAM, POINT, RECT, WPARAM},
    Graphics::{Dwm::*, Gdi::*},
    System::LibraryLoader::{GetModuleHandleW, GetProcAddress},
    UI::{Controls::MARGINS, WindowsAndMessaging::*},
}, core::{s, w}};

pub fn handle(window: &slint::Window) -> Option<HWND> {
    use slint::winit_030::{WinitWindowAccessor, winit::raw_window_handle::{HasWindowHandle, RawWindowHandle}};
    window.with_winit_window(|w| match w.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(HWND(h.hwnd.get() as _)),
        _ => None,
    })?
}

/// `through`: clicks and hovering go to whatever is underneath. `typing`: the window may hold the keyboard.
/// The window library rewrites these flags now and then, so this is called often and only acts on a difference.
pub fn style(hwnd: HWND, through: bool, typing: bool) {
    unsafe {
        // Without a title bar or buttons, neither Windows nor an app that restyles windows takes it for a normal one.
        let frame = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let bare = WINDOW_STYLE(frame as u32) & !(WS_OVERLAPPEDWINDOW | WS_BORDER) | WS_POPUP;
        if bare.0 != frame as u32 {
            SetWindowLongPtrW(hwnd, GWL_STYLE, bare.0 as isize);
            let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
        let old = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let mut new = WINDOW_EX_STYLE(old as u32) & !(WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_APPWINDOW);
        new |= WS_EX_LAYERED | WS_EX_TOOLWINDOW;
        if through {
            new |= WS_EX_TRANSPARENT;
        }
        if !typing {
            new |= WS_EX_NOACTIVATE;
        }
        if new.0 != old as u32 {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new.0 as isize);
            // Windows keeps part of the old style until it is told to look again.
            let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
            if !through && old as u32 & WS_EX_TRANSPARENT.0 != 0 {
                // The mouse got here while the window was ignoring it, so it has to be told where the mouse is.
                let (x, y) = cursor();
                let mut at = POINT { x, y };
                let _ = ScreenToClient(hwnd, &mut at);
                let _ = PostMessageW(Some(hwnd), WM_MOUSEMOVE, WPARAM(0), LPARAM(((at.y << 16) | (at.x & 0xffff)) as isize));
            }
        }
    }
}

/// Sets what Windows draws behind a see-through window: the kind, flags, colour and animation. Four zeros are nothing.
fn accent(hwnd: HWND, mut policy: [u32; 4]) {
    #[repr(C)]
    struct Attribute(u32, *mut [u32; 4], usize);
    unsafe {
        if let Ok(user) = GetModuleHandleW(w!("user32.dll")) && let Some(set) = GetProcAddress(user, s!("SetWindowCompositionAttribute")) {
            let set: unsafe extern "system" fn(HWND, *mut Attribute) -> i32 = std::mem::transmute(set);
            set(hwnd, &mut Attribute(19, &mut policy, size_of_val(&policy)));
        }
    }
}

/// Blurs whatever is behind the app window, for the glass theme.
pub fn blur(hwnd: HWND, on: bool) {
    // 4 is acrylic blur. Its colour may not be fully clear, or Windows leaves the blur out.
    accent(hwnd, if on { [4, 0, 0x0100_0000, 0] } else { [0; 4] });
}

/// Takes off any blur, frame or rounding that another app put on the notch's window as it was made.
/// Most of that window is empty, so it would show as a big blurred box. Windhawk's Translucent Windows does this.
pub fn clear_effects(hwnd: HWND) {
    accent(hwnd, [0; 4]);
    unsafe {
        let _ = DwmExtendFrameIntoClientArea(hwnd, &MARGINS::default());
        for (what, value) in [(DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_NONE.0), (DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND.0)] {
            let _ = DwmSetWindowAttribute(hwnd, what, &value as *const _ as _, 4);
        }
    }
}

pub fn place(hwnd: HWND, want: RECT) {
    unsafe {
        let mut now = RECT::default();
        if GetWindowRect(hwnd, &mut now).is_ok() && now != want {
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), want.left, want.top, want.right - want.left, want.bottom - want.top, SWP_NOACTIVATE);
        }
    }
}

pub fn raise(hwnd: HWND) {
    unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

pub fn cursor() -> (i32, i32) {
    let mut at = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut at);
    }
    (at.x, at.y)
}

pub fn in_front() -> HWND {
    unsafe { GetForegroundWindow() }
}

pub fn bring_to_front(hwnd: HWND) {
    unsafe {
        let _ = SetForegroundWindow(hwnd);
    }
}

pub struct Fullscreen {
    /// The window in front covers its whole display.
    pub covered: bool,
    /// It has also hidden the mouse pointer, which is what games do while you play and undo in their menus.
    pub playing: bool,
}

pub fn fullscreen(front: HWND) -> Fullscreen {
    unsafe {
        let none = Fullscreen { covered: false, playing: false };
        if front.is_invalid() {
            return none;
        }
        let mut class = [0u16; 64];
        GetClassNameW(front, &mut class);
        // The desktop itself also covers the whole display.
        if matches!(text(&class).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "XamlExplorerHostIslandWindow") {
            return none;
        }
        let (mut window, mut info) = (RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
        if GetWindowRect(front, &mut window).is_err() || !GetMonitorInfoW(MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
            return none;
        }
        let m = info.rcMonitor;
        let covered = window.left <= m.left && window.top <= m.top && window.right >= m.right && window.bottom >= m.bottom;
        let mut pointer = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
        let hidden = GetCursorInfo(&mut pointer).is_ok() && pointer.flags.0 == 0;
        Fullscreen { covered, playing: covered && hidden }
    }
}
