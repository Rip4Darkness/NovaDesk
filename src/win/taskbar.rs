//! Finds the taskbar and what is already on it, by looking from the outside. Nothing is put inside it, so it works
//! the same with a taskbar that hides itself or that another app restyles.
use std::{cell::Cell, sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel}, time::Duration};
use windows::{
    Win32::{
        Foundation::{HWND, POINT, RECT},
        Graphics::Gdi::*,
        System::{Com::*, WinRT::{RO_INIT_MULTITHREADED, RoInitialize}},
        UI::{Accessibility::*, Shell::{ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage}, WindowsAndMessaging::*},
    },
    core::{Result, w},
};

/// What is on the taskbar, in the screen's pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub bar: RECT,
    pub taken: Vec<(i32, i32)>,
}

pub fn window() -> Option<HWND> {
    unsafe { FindWindowW(w!("Shell_TrayWnd"), None).ok() }
}

/// Where the main taskbar belongs on its display, and how far it has slid away from there right now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub home: RECT,
    pub slid: i32,
}

/// A taskbar that hides itself leaves this much on the display.
const EDGE: i32 = 2;

/// The main taskbar, while any more than that edge of it can be seen.
pub fn seen(hwnd: HWND) -> Option<Seen> {
    unsafe {
        let (mut bar, mut info) = (RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
        // The main one is always on the main display. Asking which display it is on goes wrong while it is hidden, because
        // then most of it lies on the one below.
        let main = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        if !IsWindowVisible(hwnd).as_bool() || GetWindowRect(hwnd, &mut bar).is_err() || !GetMonitorInfoW(main, &mut info).as_bool() {
            return None;
        }
        place(bar, info.rcMonitor)
    }
}

fn place(bar: RECT, all: RECT) -> Option<Seen> {
    let tall = bar.bottom - bar.top;
    // One along the side of the display has no room for these.
    if bar.right - bar.left <= tall {
        return None;
    }
    let top = if bar.top + tall / 2 < (all.top + all.bottom) / 2 { all.top } else { all.bottom - tall };
    let slid = bar.top - top;
    (slid.abs() < tall - EDGE).then_some(Seen { home: RECT { top, bottom: top + tall, ..bar }, slid })
}

/// The main taskbar, while all of it can be seen.
fn shown(hwnd: HWND) -> Option<RECT> {
    seen(hwnd).filter(|s| s.slid == 0).map(|s| s.home)
}

/// True if the taskbar hides itself.
pub fn hides() -> bool {
    let mut about = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
    unsafe { SHAppBarMessage(ABM_GETSTATE, &mut about) as u32 & ABS_AUTOHIDE != 0 }
}

/// Windows tells when the taskbar moves, so nothing has to keep looking. Dropped, it stops telling.
pub struct Moves(HWINEVENTHOOK);

impl Drop for Moves {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWinEvent(self.0);
        }
    }
}

/// Only for a thread with windows, which is where `tell` runs.
pub fn moves(bar: HWND, tell: fn()) -> Option<Moves> {
    thread_local!(static TELL: Cell<Option<(HWND, fn())>> = const { Cell::new(None) });
    unsafe extern "system" fn moved(_: HWINEVENTHOOK, _: u32, hwnd: HWND, object: i32, _: i32, _: u32, _: u32) {
        if let Some((bar, tell)) = TELL.get() && hwnd == bar && object == OBJID_WINDOW.0 {
            tell();
        }
    }
    unsafe {
        let mut process = 0;
        let thread = GetWindowThreadProcessId(bar, Some(&mut process));
        TELL.set(Some((bar, tell)));
        let hook = SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(moved), process, thread, WINEVENT_OUTOFCONTEXT);
        (!hook.is_invalid()).then_some(Moves(hook))
    }
}

/// True if this window in front fills the taskbar's display. A maximised one doesn't count, because a taskbar that hides
/// itself lets those fill the display too.
pub fn covered_by(front: HWND, bar: HWND) -> bool {
    unsafe { !IsZoomed(front).as_bool() && MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST) == MonitorFromWindow(bar, MONITOR_DEFAULTTONEAREST) }
}

/// True if the first window is in front of the second. Both are among the few that are always on top.
pub fn in_front_of(first: HWND, second: HWND) -> bool {
    unsafe {
        let mut at = second;
        while let Ok(above) = GetWindow(at, GW_HWNDPREV) {
            if above == first {
                return true;
            }
            at = above;
        }
        false
    }
}

/// Looks every now and then, and at once when asked to. Sending false makes it wait until it is asked again.
/// This asks Explorer, which can be slow to answer, so it has a thread of its own.
pub fn watch(tell: impl Fn(Found) + Send + 'static) -> Sender<bool> {
    let (send, asked) = channel();
    std::thread::spawn(move || {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        if let Ok(eyes) = unsafe { CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) } {
            look(&eyes, asked, tell);
        }
    });
    send
}

fn look(eyes: &IUIAutomation, asked: Receiver<bool>, tell: impl Fn(Found)) {
    let (mut live, mut last, mut before) = (true, Found::default(), None::<Found>);
    loop {
        let now = if live { window().and_then(|hwnd| read(eyes, hwnd)) } else { None };
        // The buttons slide for most of a second after the taskbar opens or an app starts, and swell under the mouse
        // with some mods. Only places that stayed the same from one look to the next count.
        let changed = now.as_ref().is_some_and(|n| !n.like(&last));
        if changed && let Some(now) = &now && before.as_ref().is_some_and(|b| b.like(now)) {
            last = now.clone();
            tell(now.clone());
        }
        let waiting = changed && !now.as_ref().is_some_and(|n| n.like(&last));
        before = now;
        let next = if live { asked.recv_timeout(Duration::from_millis(if waiting { 200 } else { 2000 })) } else { asked.recv().map_err(|_| RecvTimeoutError::Disconnected) };
        match next {
            Ok(on) => live = on,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        while let Ok(on) = asked.try_recv() {
            live = on;
        }
    }
}

impl Found {
    /// The same, give or take a button that grew a little.
    fn like(&self, other: &Found) -> bool {
        self.bar == other.bar && self.taken.len() == other.taken.len()
            && self.taken.iter().zip(&other.taken).all(|(a, b)| (a.0 - b.0).abs() <= 10 && (a.1 - b.1).abs() <= 10)
    }
}

/// None while the taskbar is hidden or can't be read. Its buttons report other places while it is hidden.
fn read(eyes: &IUIAutomation, hwnd: HWND) -> Option<Found> {
    let bar = shown(hwnd)?;
    let taken = unsafe { buttons(eyes, hwnd) };
    // Wine can't list what is in a window this way, so tests there look at the windows inside it.
    #[cfg(debug_assertions)]
    let taken = taken.ok().filter(|t| !t.is_empty()).or_else(|| Some(windows_in(hwnd)));
    #[cfg(not(debug_assertions))]
    let taken = taken.ok();
    let mut taken = taken?;
    taken.retain(|r| r.right > r.left && r.bottom > bar.top && r.top < bar.bottom && r.right > bar.left && r.left < bar.right);
    if taken.is_empty() {
        return None;
    }
    unsafe {
        let mut tray = RECT::default();
        if let Ok(corner) = FindWindowExW(Some(hwnd), None, w!("TrayNotifyWnd"), None) && GetWindowRect(corner, &mut tray).is_ok() && tray.right > tray.left {
            taken.push(tray);
        }
    }
    // Still the same once it is read, or it was on its way in or out.
    if shown(hwnd) != Some(bar) {
        return None;
    }
    let mut taken: Vec<_> = taken.iter().map(|r| (r.left.max(bar.left), r.right.min(bar.right))).collect();
    taken.sort();
    Some(Found { bar, taken })
}

/// Everything on it that can be pressed or typed in. Only kinds and places are read, never what they say.
unsafe fn buttons(eyes: &IUIAutomation, hwnd: HWND) -> Result<Vec<RECT>> {
    unsafe {
        let want = eyes.CreateCacheRequest()?;
        want.AddProperty(UIA_BoundingRectanglePropertyId)?;
        want.AddProperty(UIA_ControlTypePropertyId)?;
        // Windows 11 draws the buttons in a window inside the taskbar. Older ones, and apps that bring those back, don't.
        let inside = FindWindowExW(Some(hwnd), None, w!("Windows.UI.Composition.DesktopWindowContentBridge"), None);
        let mut out = Vec::new();
        for from in [inside.ok(), Some(hwnd)].into_iter().flatten() {
            let all = eyes.ElementFromHandle(from)?.FindAllBuildCache(TreeScope_Descendants, &eyes.CreateTrueCondition()?, &want)?;
            for i in 0..all.Length()? {
                let one = all.GetElement(i)?;
                let kind = one.CachedControlType()?;
                if [UIA_ButtonControlTypeId, UIA_SplitButtonControlTypeId, UIA_MenuItemControlTypeId, UIA_EditControlTypeId, UIA_ListItemControlTypeId].contains(&kind) {
                    out.push(one.CachedBoundingRectangle()?);
                }
            }
            if !out.is_empty() {
                break;
            }
        }
        Ok(out)
    }
}

#[cfg(debug_assertions)]
fn windows_in(hwnd: HWND) -> Vec<RECT> {
    let (mut out, mut at) = (Vec::new(), None);
    while let Ok(child) = unsafe { FindWindowExW(Some(hwnd), at, None, None) } {
        let mut r = RECT::default();
        if unsafe { GetWindowRect(child, &mut r) }.is_ok() {
            out.push(r);
        }
        at = Some(child);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_taskbar_on_the_edge_of_the_next_display_is_not_shown() {
        let all = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let at = |top| place(RECT { left: 0, top, right: 1920, bottom: top + 52 }, all);
        assert_eq!(at(1078), None);
        assert_eq!(at(1028).unwrap().slid, 0);
        assert_eq!(at(1051).unwrap(), Seen { home: RECT { left: 0, top: 1028, right: 1920, bottom: 1080 }, slid: 23 });
        // One along the top.
        assert_eq!(at(-50), None);
        assert_eq!(at(-20).unwrap(), Seen { home: RECT { left: 0, top: 0, right: 1920, bottom: 52 }, slid: -20 });
        assert_eq!(place(RECT { left: 0, top: 0, right: 60, bottom: 1080 }, all), None);
    }
}
