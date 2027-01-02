//! Picking what to record on the screen itself: everything goes darker except the part, window or display under the mouse.
//! Three plain windows in one colour each: one that takes the mouse, one that is the dark, and one that is the frame.
use super::{record::What, text};
use std::{cell::RefCell, sync::{Arc, atomic::{AtomicIsize, Ordering}}};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{LibraryLoader::GetModuleHandleW},
        UI::{HiDpi::*, Input::KeyboardAndMouse::{ReleaseCapture, SetCapture}, WindowsAndMessaging::*},
    },
    core::{BOOL, PCWSTR, w},
};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Area, Window, Display }

pub enum Aim {
    /// The windows are up, so the notch has to go on top of them again.
    Ready,
    /// How big the part is that is being drawn.
    Size(i32, i32),
    Picked(What),
    Cancelled,
}

/// The smallest part worth recording. Anything less was a click and not a drag.
const LEAST: i32 = 24;
/// Asks the thread to only leave the frame around the picked part, or to end.
const KEEP: u32 = WM_APP + 1;
const END: u32 = WM_APP + 2;

/// Lasts for as long as its windows should.
pub struct Picker(Arc<AtomicIsize>);

impl Picker {
    pub fn start(kind: Kind, tell: impl Fn(Aim) + Send + 'static) -> Picker {
        let window = Arc::new(AtomicIsize::new(0));
        let ours = window.clone();
        std::thread::spawn(move || unsafe { run(kind, Box::new(tell), &ours) });
        Picker(window)
    }

    /// Takes the dark away. What is recorded keeps its frame if it is a part of a display.
    pub fn settle(&self) {
        self.post(KEEP);
    }

    fn post(&self, what: u32) {
        let window = self.0.load(Ordering::Acquire);
        if window > 0 {
            let _ = unsafe { PostMessageW(Some(HWND(window as _)), what, WPARAM(0), LPARAM(0)) };
        }
    }
}

impl Drop for Picker {
    fn drop(&mut self) {
        self.post(END);
        // In case the windows aren't there yet.
        self.0.fetch_min(-1, Ordering::AcqRel);
    }
}

struct Here {
    kind: Kind,
    tell: Box<dyn Fn(Aim)>,
    /// All displays together.
    all: RECT,
    dark: HWND,
    frame: HWND,
    from: Option<POINT>,
    /// What is lit, and the window or display it belongs to.
    lit: RECT,
    of: isize,
    done: bool,
}

thread_local!(static HERE: RefCell<Option<Here>> = const { RefCell::new(None) });

unsafe fn run(kind: Kind, tell: Box<dyn Fn(Aim)>, ours: &AtomicIsize) {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let me: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let (black, blue) = (CreateSolidBrush(COLORREF(0)), CreateSolidBrush(COLORREF(0x00E6_BE8D)));
        for (name, brush) in [(w!("NovaDeskDark"), black), (w!("NovaDeskFrame"), blue)] {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(heard), hInstance: me, hbrBackground: brush, lpszClassName: name, hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(), ..Default::default() });
        }
        let metric = |m| GetSystemMetrics(m);
        let (x, y, w, h) = (metric(SM_XVIRTUALSCREEN), metric(SM_YVIRTUALSCREEN), metric(SM_CXVIRTUALSCREEN), metric(SM_CYVIRTUALSCREEN));
        let make = |class: PCWSTR, through: bool, strength: u8| {
            let style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | if through { WS_EX_TRANSPARENT } else { WINDOW_EX_STYLE(0) };
            let hwnd = CreateWindowExW(style, class, w!("Nova Desk picker"), WS_POPUP, x, y, w, h, None, None, Some(me), None).unwrap_or_default();
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), strength, LWA_ALPHA);
            hwnd
        };
        let (dark, frame) = (make(w!("NovaDeskDark"), true, 115), make(w!("NovaDeskFrame"), true, 255));
        // Too faint to see, but enough for Windows to give it the mouse.
        let hand = make(w!("NovaDeskDark"), false, 1);
        SetWindowRgn(frame, Some(CreateRectRgn(0, 0, 0, 0)), false);
        HERE.with(|h2| *h2.borrow_mut() = Some(Here { kind, tell, all: RECT { left: x, top: y, right: x + w, bottom: y + h }, dark, frame, from: None, lit: RECT::default(), of: 0, done: false }));
        if ours.compare_exchange(0, hand.0 as isize, Ordering::AcqRel, Ordering::Acquire).is_ok() {
            aim();
            for hwnd in [dark, frame, hand] {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
            say(Aim::Ready);
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                DispatchMessageW(&message);
            }
        }
        ours.store(-1, Ordering::Release);
        for hwnd in [hand, dark, frame] {
            let _ = DestroyWindow(hwnd);
        }
        HERE.with(|h| h.borrow_mut().take());
        for name in [w!("NovaDeskDark"), w!("NovaDeskFrame")] {
            let _ = UnregisterClassW(name, Some(me));
        }
        for brush in [black, blue] {
            let _ = DeleteObject(brush.into());
        }
    }
}

fn say(what: Aim) {
    HERE.with(|h| if let Some(h) = &*h.borrow() { (h.tell)(what) });
}

fn cursor() -> POINT {
    let (x, y) = super::overlay::cursor();
    POINT { x, y }
}

unsafe extern "system" fn heard(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_LBUTTONDOWN => {
                SetCapture(hwnd);
                HERE.with(|h| if let Some(h) = &mut *h.borrow_mut() { h.from = Some(cursor()) });
                aim();
            }
            WM_MOUSEMOVE => aim(),
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                let picked = HERE.with(|h| {
                    let mut h = h.borrow_mut();
                    let h = h.as_mut()?;
                    h.from.take()?;
                    let what = h.picked()?;
                    h.done = true;
                    Some(what)
                });
                match picked {
                    Some(what) => say(Aim::Picked(what)),
                    None => aim(),
                }
            }
            WM_RBUTTONUP => say(Aim::Cancelled),
            KEEP => HERE.with(|here| if let Some(h) = &*here.borrow() {
                let _ = ShowWindow(h.dark, SW_HIDE);
                let _ = ShowWindow(hwnd, SW_HIDE);
                if h.kind == Kind::Area {
                    let _ = SetWindowDisplayAffinity(h.frame, WDA_EXCLUDEFROMCAPTURE);
                } else {
                    let _ = ShowWindow(h.frame, SW_HIDE);
                }
            }),
            END => PostQuitMessage(0),
            _ => return DefWindowProcW(hwnd, message, w, l),
        }
        LRESULT(0)
    }
}

/// Lights what is under the mouse, or the part that is being drawn.
fn aim() {
    let size = HERE.with(|h| {
        let mut h = h.borrow_mut();
        let h = h.as_mut()?;
        if h.done {
            return None;
        }
        let at = cursor();
        let (lit, of) = match (h.kind, h.from) {
            (Kind::Area, None) => (RECT::default(), 0),
            (Kind::Area, Some(from)) => {
                let (display, room) = display_at(from);
                (part(from, at, room), display)
            }
            (Kind::Window, _) => window_at(at).unwrap_or_default(),
            (Kind::Display, _) => { let (display, room) = display_at(at); (room, display) }
        };
        if (lit, of) != (h.lit, h.of) {
            (h.lit, h.of) = (lit, of);
            h.light();
        }
        (h.kind == Kind::Area && h.from.is_some()).then_some((lit.right - lit.left, lit.bottom - lit.top))
    });
    if let Some((w, h)) = size {
        say(Aim::Size(w, h));
    }
}

/// The corners in the right order, and never past the display where the drag began.
fn part(a: POINT, b: POINT, room: RECT) -> RECT {
    let (x, y) = (b.x.clamp(room.left, room.right), b.y.clamp(room.top, room.bottom));
    RECT { left: a.x.min(x), top: a.y.min(y), right: a.x.max(x), bottom: a.y.max(y) }
}

impl Here {
    fn picked(&self) -> Option<What> {
        let (w, h) = (self.lit.right - self.lit.left, self.lit.bottom - self.lit.top);
        if self.of == 0 || w < LEAST || h < LEAST {
            return None;
        }
        Some(match self.kind {
            Kind::Area => {
                let room = area_of(HMONITOR(self.of as _));
                What::Display(self.of, Some([self.lit.left - room.left, self.lit.top - room.top, w, h]))
            }
            Kind::Window => What::Window(self.of),
            Kind::Display => What::Display(self.of, None),
        })
    }

    /// Cuts the lit part out of the dark and puts the frame around it.
    fn light(&self) {
        let (x, y) = (self.all.left, self.all.top);
        let lit = RECT { left: self.lit.left - x, top: self.lit.top - y, right: self.lit.right - x, bottom: self.lit.bottom - y };
        // A part has its frame outside, because the frame stays while it is recorded. A display has no outside.
        let (out, within) = if self.kind == Kind::Area { (3, 0) } else { (0, 4) };
        unsafe {
            let cut = |outer: RECT, inner: RECT| {
                let (whole, hole) = (CreateRectRgnIndirect(&outer), CreateRectRgnIndirect(&inner));
                CombineRgn(Some(whole), Some(whole), Some(hole), RGN_DIFF);
                let _ = DeleteObject(hole.into());
                whole
            };
            let grown = |by: i32| RECT { left: lit.left - by, top: lit.top - by, right: lit.right + by, bottom: lit.bottom + by };
            let all = RECT { left: 0, top: 0, right: self.all.right - x, bottom: self.all.bottom - y };
            // Windows owns the shapes from here on.
            SetWindowRgn(self.dark, Some(cut(all, lit)), true);
            let empty = lit.right <= lit.left || lit.bottom <= lit.top;
            SetWindowRgn(self.frame, Some(if empty { CreateRectRgn(0, 0, 0, 0) } else { cut(grown(out), grown(-within)) }), true);
        }
    }
}

fn area_of(display: HMONITOR) -> RECT {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        let _ = GetMonitorInfoW(display, &mut info);
    }
    info.rcMonitor
}

fn display_at(at: POINT) -> (isize, RECT) {
    let display = unsafe { MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST) };
    (display.0 as isize, area_of(display))
}

/// The display that this window is on.
pub fn display_of(window: HWND) -> What {
    What::Display(unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTOPRIMARY) }.0 as isize, None)
}

/// The topmost real window there: no tooltips, widgets, hidden ones or the desktop itself.
fn window_at(at: POINT) -> Option<(RECT, isize)> {
    struct Look(POINT, Option<(RECT, isize)>);
    unsafe extern "system" fn each(hwnd: HWND, look: LPARAM) -> BOOL {
        unsafe {
            let look = &mut *(look.0 as *mut Look);
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || style & WS_EX_TOOLWINDOW.0 != 0 {
                return true.into();
            }
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
            let mut area = RECT::default();
            // Without the see-through border that Windows counts as part of a window.
            if cloaked != 0 || DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, &mut area as *mut _ as _, size_of::<RECT>() as u32).is_err() {
                return true.into();
            }
            let inside = (area.left..area.right).contains(&look.0.x) && (area.top..area.bottom).contains(&look.0.y);
            let mut class = [0u16; 64];
            GetClassNameW(hwnd, &mut class);
            if !inside || matches!(text(&class).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
                return true.into();
            }
            // Other apps' overlays lie over everything and let the mouse through.
            if style & WS_EX_TRANSPARENT.0 != 0 && style & WS_EX_LAYERED.0 != 0 {
                return true.into();
            }
            look.1 = Some((area, hwnd.0 as isize));
            false.into()
        }
    }
    let mut look = Look(at, None);
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut look as *mut _ as isize));
    }
    look.1
}

/// Lights the window under the mouse for a second and looks if the dark and the frame are really there.
pub fn trial() -> String {
    let (tell, heard) = std::sync::mpsc::channel();
    let at = cursor();
    let Some((lit, _)) = window_at(at) else { return "no window under the mouse".into() };
    let look = || unsafe {
        let screen = GetDC(None);
        let sum = |x: i32, y: i32| { let c = GetPixel(screen, x, y).0; format!("{:02x}{:02x}{:02x}", c & 255, c >> 8 & 255, c >> 16 & 255) };
        // On the frame's left side, just inside of it, and outside of the window on both sides.
        let out = [lit.left + 1, lit.left + 40, lit.left - 40, lit.right + 40].map(|x| sum(x, at.y)).join(" ");
        ReleaseDC(None, screen);
        out
    };
    let before = look();
    let picker = Picker::start(Kind::Window, move |aim| { let _ = tell.send(matches!(aim, Aim::Ready)); });
    let ready = heard.recv_timeout(std::time::Duration::from_secs(3));
    std::thread::sleep(std::time::Duration::from_millis(700));
    let during = look();
    drop(picker);
    std::thread::sleep(std::time::Duration::from_millis(500));
    format!("window {lit:?}, ready {ready:?}\nbefore {before}\nduring {during}\nafter  {}", look())
}
