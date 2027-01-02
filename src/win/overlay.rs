//! Keeps the notch above everything without ever taking the mouse or keyboard from a game.
use super::text;
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::{Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{Dwm::*, Gdi::*},
    System::{LibraryLoader::{GetModuleHandleW, GetProcAddress}, Threading::GetCurrentThreadId},
    UI::{Controls::MARGINS, Input::KeyboardAndMouse::{GetAsyncKeyState, ReleaseCapture, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON}, WindowsAndMessaging::*},
}, core::{s, w}};

pub fn handle(window: &slint::Window) -> Option<HWND> {
    use slint::winit_030::{WinitWindowAccessor, winit::raw_window_handle::{HasWindowHandle, RawWindowHandle}};
    window.with_winit_window(|w| match w.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(HWND(h.hwnd.get() as _)),
        _ => None,
    })?
}

/// Everything Nova Desk draws straight onto the screen. The app window is the only one that isn't bare.
const BARE: [&str; 3] = ["Nova Desk notch", "Nova Desk taskbar", "Nova Desk card"];

/// Makes those windows bare from its very first moment. Windows and apps that restyle windows look at a window
/// while it is being made, and would give it a title bar or a blur. Call this on its thread before making it.
pub fn bare_from_the_start() {
    unsafe {
        let _ = SetWindowsHookExW(WH_CBT, Some(made), None, GetCurrentThreadId());
    }
}

static BEFORE: AtomicIsize = AtomicIsize::new(0);

unsafe extern "system" fn made(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HCBT_CREATEWND as i32 {
            let make = &*(*(l.0 as *const CBT_CREATEWNDW)).lpcs;
            let hwnd = HWND(w.0 as _);
            // Names up to 0xffff are numbers and not text. All of these windows share one handler, so remembering one is enough.
            if make.lpszName.0 as usize > 0xffff && make.lpszName.to_string().is_ok_and(|n| BARE.contains(&n.as_str())) {
                BEFORE.store(SetWindowLongPtrW(hwnd, GWLP_WNDPROC, bare as *const () as isize), Ordering::Relaxed);
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}

/// Stands in front of the window library's own handler and keeps it from ever having a frame.
unsafe extern "system" fn bare(hwnd: HWND, message: u32, w: WPARAM, mut l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_STYLECHANGING if w.0 as i32 == GWL_STYLE.0 => {
                let style = &mut *(l.0 as *mut STYLESTRUCT);
                style.styleNew = without_frame(style.styleNew);
            }
            WM_NCPAINT => return LRESULT(0),
            // -1 asks Windows not to draw a title bar when the window starts or stops being the active one.
            WM_NCACTIVATE => l = LPARAM(-1),
            _ => {}
        }
        let next: WNDPROC = std::mem::transmute(BEFORE.load(Ordering::Relaxed));
        let result = CallWindowProcW(next, hwnd, message, w, l);
        if message == WM_NCCREATE {
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            SetWindowLongPtrW(hwnd, GWL_STYLE, without_frame(style as u32) as isize);
        }
        result
    }
}

fn without_frame(style: u32) -> u32 {
    (WINDOW_STYLE(style) & !(WS_OVERLAPPEDWINDOW | WS_BORDER) | WS_POPUP).0
}

/// `through`: clicks and hovering go to whatever is underneath. `typing`: the window may hold the keyboard.
/// The window library rewrites these flags now and then, so this is called often and only acts on a difference.
pub fn style(hwnd: HWND, through: bool, typing: bool) {
    unsafe {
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

/// Keeps Windows from drawing its own minimise, maximise and close buttons behind ours, where glass would show them.
/// The window library puts this flag back now and then, so this is called often and only acts on a difference.
pub fn own_buttons(hwnd: HWND) {
    unsafe {
        let old = GetWindowLongPtrW(hwnd, GWL_STYLE);
        if old as u32 & WS_SYSMENU.0 != 0 {
            SetWindowLongPtrW(hwnd, GWL_STYLE, old & !(WS_SYSMENU.0 as isize));
            let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
    }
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

/// Lets Windows move the window with the mouse, edge snapping included. The window library has its own way, but after
/// one short click on the title bar it believes a drag is still going and ignores every later one.
pub fn drag(hwnd: HWND) {
    unsafe {
        let _ = ReleaseCapture();
    }
    let window = hwnd.0 as isize;
    // Windows only answers once the drag is over, so something else has to do the waiting.
    std::thread::spawn(move || unsafe {
        let hwnd = HWND(window as _);
        SendMessageW(hwnd, WM_SYSCOMMAND, Some(WPARAM((SC_MOVE | HTCAPTION) as usize)), None);
        let_go(hwnd);
    });
}

/// A drag swallows the release of the mouse button, and whatever was pressed is still waiting for it.
pub fn let_go(hwnd: HWND) {
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_LBUTTONUP, WPARAM(0), LPARAM(0));
    }
}

pub fn shown(hwnd: HWND) -> bool {
    unsafe { IsWindowVisible(hwnd).as_bool() }
}

/// Hides or shows a window without the window library, which would make a new one each time. A layered window counts as
/// empty when it comes back and would stay out of sight, so it only becomes one again with the next call to `style`.
pub fn show(hwnd: HWND, on: bool) {
    unsafe {
        if shown(hwnd) != on {
            if on {
                let old = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, old & !(WS_EX_LAYERED.0 as isize));
            }
            let _ = ShowWindow(hwnd, if on { SW_SHOWNA } else { SW_HIDE });
        }
    }
}

pub fn raise(hwnd: HWND) {
    unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// True for the frozen picture that a screenshot tool lays over everything. Going in front of it shows through what is drawn there.
pub fn capturing(front: HWND) -> bool {
    const TOOLS: [&str; 7] = ["snippingtool.exe", "screenclippinghost.exe", "screensketch.exe", "sharex.exe", "greenshot.exe", "lightshot.exe", "flameshot.exe"];
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(front, Some(&mut process)) };
    super::shell::app_path(process).and_then(|p| Some(p.file_name()?.to_string_lossy().to_lowercase())).is_some_and(|n| TOOLS.contains(&n.as_str()))
}

pub fn cursor() -> (i32, i32) {
    let mut at = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut at);
    }
    (at.x, at.y)
}

/// True while a mouse button is down. Both are asked, because people can swap them.
pub fn pressing() -> bool {
    [VK_LBUTTON, VK_RBUTTON].iter().any(|b| unsafe { GetAsyncKeyState(b.0 as i32) } < 0)
}

pub fn middle_pressed() -> bool {
    unsafe { GetAsyncKeyState(VK_MBUTTON.0 as i32) < 0 }
}

pub fn in_front() -> HWND {
    unsafe { GetForegroundWindow() }
}

pub fn minimized(hwnd: HWND) -> bool {
    unsafe { IsIconic(hwnd).as_bool() }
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
