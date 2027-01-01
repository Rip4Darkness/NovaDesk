//! Finds the taskbar and what is already on it, by looking from the outside. Nothing is put inside it, so it works
//! the same with a taskbar that hides itself or that another app restyles.
use std::{sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel}, time::Duration};
use windows::{
    Win32::{
        Foundation::{HWND, RECT},
        Graphics::Gdi::*,
        System::{Com::*, WinRT::{RO_INIT_MULTITHREADED, RoInitialize}},
        UI::{Accessibility::*, WindowsAndMessaging::*},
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

/// The main taskbar, while all of it can be seen. One that hides itself waits just outside the display.
pub fn shown(hwnd: HWND) -> Option<RECT> {
    unsafe {
        let (mut bar, mut info) = (RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
        if !IsWindowVisible(hwnd).as_bool() || GetWindowRect(hwnd, &mut bar).is_err() || !GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
            return None;
        }
        let (all, tall) = (info.rcMonitor, bar.bottom - bar.top);
        // One along the side of the display has no room for these.
        (bar.right - bar.left > tall && bar.top >= all.top - 2 && bar.bottom <= all.bottom + 2).then_some(bar)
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
    let (mut live, mut last) = (true, Found::default());
    loop {
        if live && let Some(now) = window().and_then(|hwnd| read(eyes, hwnd)) && now != last {
            last = now.clone();
            tell(now);
        }
        let next = if live { asked.recv_timeout(Duration::from_secs(2)) } else { asked.recv().map_err(|_| RecvTimeoutError::Disconnected) };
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
