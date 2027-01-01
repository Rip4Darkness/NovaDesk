//! Shortcuts, clipboard changes, the lock keys and the charger all arrive as window messages, so they share one quiet thread.
use super::wide;
use crate::pills::Seen;
use std::sync::mpsc::{Receiver, Sender, channel};
use windows::{
    Win32::{
        Foundation::*,
        System::{DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*, Ole::CF_UNICODETEXT, Power::*, SystemServices::GUID_ACDC_POWER_SOURCE, Threading::GetCurrentThreadId},
        UI::{Input::{KeyboardAndMouse::*, *}, WindowsAndMessaging::*},
    },
    core::w,
};

pub enum Heard {
    Key(usize),
    Copied(String),
    Saw(Seen),
    /// Shortcuts that another app already owns, and which call to `set` this answers.
    Taken(u32, Vec<usize>),
}

pub struct Wanted {
    pub codes: Option<(u32, u32)>,
    pub live: bool,
}

pub struct Keys {
    thread: u32,
    send: Sender<(u32, Vec<Wanted>)>,
}

const NEW_KEYS: u32 = WM_APP + 1;
const WATCH: u32 = WM_APP + 2;

impl Keys {
    pub fn listen(heard: impl Fn(Heard) + Send + 'static) -> Keys {
        let (send, receive) = channel();
        let (ready, thread) = channel();
        std::thread::spawn(move || run(receive, ready, heard));
        Keys { thread: thread.recv().unwrap_or(0), send }
    }

    /// One entry per action, in order. Keys that have nothing to do right now are only tried out and then let go,
    /// so other apps can keep using them. Also called after sleep, when Windows may have dropped them.
    pub fn set(&self, round: u32, keys: Vec<Wanted>) {
        let _ = self.send.send((round, keys));
        unsafe {
            let _ = PostThreadMessageW(self.thread, NEW_KEYS, WPARAM(0), LPARAM(0));
        }
    }

    /// What to tell about: the lock keys, and the charger.
    pub fn watch(&self, locks: bool, power: bool) {
        unsafe {
            let _ = PostThreadMessageW(self.thread, WATCH, WPARAM(locks as usize), LPARAM(power as isize));
        }
    }
}

/// Plugged in, and how full the battery is. Nothing on a PC without a battery.
pub fn battery() -> Option<(bool, u8)> {
    let mut now = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut now).ok()? };
    // 128 in the flag is "no battery", and 255 is "unknown".
    (now.BatteryFlag & 128 == 0 && now.BatteryLifePercent <= 100).then_some((now.ACLineStatus == 1, now.BatteryLifePercent))
}

/// Caps Lock and Num Lock, as a new thread sees them and as this one does. This thread's own view can go stale while another app
/// has the keyboard. A new thread starts with the true one on Windows, but with nothing under Wine.
fn locks() -> [[bool; 2]; 2] {
    let look = || [VK_CAPITAL, VK_NUMLOCK].map(|key| unsafe { GetKeyState(key.0 as i32) } & 1 != 0);
    [std::thread::spawn(look).join().unwrap_or_default(), look()]
}

/// Has Windows report key presses to this window, or stops it. Only the two lock keys are ever looked at.
unsafe fn hear_keys(hwnd: HWND, on: bool) {
    let (dwFlags, hwndTarget) = if on { (RIDEV_INPUTSINK, hwnd) } else { (RIDEV_REMOVE, HWND::default()) };
    unsafe {
        let _ = RegisterRawInputDevices(&[RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags, hwndTarget }], size_of::<RAWINPUTDEVICE>() as u32);
    }
}

unsafe fn lock_pressed(input: LPARAM) -> bool {
    let (mut raw, mut size) = (RAWINPUT::default(), size_of::<RAWINPUT>() as u32);
    unsafe {
        let got = GetRawInputData(HRAWINPUT(input.0 as _), RID_INPUT, Some(&mut raw as *mut _ as _), &mut size, size_of::<RAWINPUTHEADER>() as u32);
        if got == u32::MAX || got == 0 || raw.header.dwType != RIM_TYPEKEYBOARD.0 {
            return false;
        }
        let key = raw.data.keyboard;
        key.Flags & RI_KEY_BREAK as u16 == 0 && [VK_CAPITAL.0, VK_NUMLOCK.0].contains(&key.VKey)
    }
}

fn run(keys: Receiver<(u32, Vec<Wanted>)>, ready: Sender<u32>, heard: impl Fn(Heard)) {
    unsafe extern "system" fn window(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe {
            if msg == WM_CLIPBOARDUPDATE || msg == WM_POWERBROADCAST {
                // Handled in the loop below, where the callback is.
                let _ = PostThreadMessageW(GetCurrentThreadId(), msg, w, LPARAM(0));
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, w, l)
        }
    }
    unsafe {
        let module = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(window), hInstance: module.into(), lpszClassName: w!("NovaDeskListener"), ..Default::default() };
        RegisterClassW(&class);
        let hwnd = CreateWindowExW(Default::default(), w!("NovaDeskListener"), w!(""), Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(module.into()), None).unwrap_or_default();
        let _ = AddClipboardFormatListener(hwnd);
        let mut msg = MSG::default();
        // Makes sure the message queue exists before anyone posts to it.
        let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
        let _ = ready.send(GetCurrentThreadId());
        let mut count = 0;
        let (mut lock, mut plugged) = (None, None);
        let mut power: Option<HPOWERNOTIFY> = None;
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            match msg.message {
                WM_HOTKEY if msg.hwnd.is_invalid() => heard(Heard::Key(msg.wParam.0)),
                WM_CLIPBOARDUPDATE if msg.hwnd.is_invalid() => {
                    if let Some(text) = copied() {
                        heard(Heard::Copied(text));
                    }
                }
                WATCH => {
                    let (locks_wanted, power_wanted) = (msg.wParam.0 != 0, msg.lParam.0 != 0);
                    if locks_wanted != lock.is_some() {
                        hear_keys(hwnd, locks_wanted);
                        lock = locks_wanted.then(locks);
                    }
                    if power_wanted && power.is_none() {
                        plugged = battery().map(|b| b.0);
                        power = RegisterPowerSettingNotification(HANDLE(hwnd.0), &GUID_ACDC_POWER_SOURCE, DEVICE_NOTIFY_WINDOW_HANDLE).ok();
                    } else if !power_wanted && let Some(old) = power.take() {
                        let _ = UnregisterPowerSettingNotification(old);
                    }
                }
                WM_INPUT => {
                    if let Some(known) = &mut lock && lock_pressed(msg.lParam) {
                        // This arrives just before Windows itself acts on the key.
                        std::thread::sleep(std::time::Duration::from_millis(30));
                        let new = locks();
                        let old = std::mem::replace(known, new);
                        for (key, seen) in [Seen::Caps, Seen::Num].into_iter().enumerate() {
                            if let Some(view) = (0..2).find(|v| new[*v][key] != old[*v][key]) {
                                heard(Heard::Saw(seen(new[view][key])));
                            }
                        }
                    }
                    DispatchMessageW(&msg);
                }
                WM_POWERBROADCAST if msg.hwnd.is_invalid() => {
                    // Windows also sends one right after asking, which is not news.
                    if let Some((on, full)) = battery() && plugged.replace(on) != Some(on) {
                        heard(Heard::Saw(Seen::Power(on, full)));
                    }
                }
                NEW_KEYS => {
                    let Some((round, wanted)) = keys.try_iter().last() else { continue };
                    for id in 0..count {
                        let _ = UnregisterHotKey(None, id);
                    }
                    count = wanted.len() as i32;
                    let taken = wanted.iter().enumerate().filter_map(|(id, key)| {
                        let (mods, code) = key.codes?;
                        let taken = RegisterHotKey(None, id as i32, HOT_KEY_MODIFIERS(mods) | MOD_NOREPEAT, code).is_err();
                        if !taken && !key.live {
                            let _ = UnregisterHotKey(None, id as i32);
                        }
                        taken.then_some(id)
                    }).collect();
                    heard(Heard::Taken(round, taken));
                }
                _ => {
                    DispatchMessageW(&msg);
                }
            }
        }
    }
}

/// Copied text, unless the app that copied it asked for it not to be kept, as password managers do.
fn copied() -> Option<String> {
    unsafe {
        let format = |name: &str| RegisterClipboardFormatW(&wide(name));
        if IsClipboardFormatAvailable(format("ExcludeClipboardContentFromMonitorProcessing")).is_ok() {
            return None;
        }
        // Another app may still be holding the clipboard for a moment.
        (0..5).find(|i| {
            if *i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            OpenClipboard(None).is_ok()
        })?;
        let history = format("CanIncludeInClipboardHistory");
        let allowed = match GetClipboardData(history) {
            Ok(data) => read(data, |bytes| bytes.first() != Some(&0)).unwrap_or(true),
            Err(_) => true,
        };
        let out = allowed.then(|| GetClipboardData(CF_UNICODETEXT.0 as u32).ok()).flatten().and_then(|data| {
            read(data, |bytes| super::text(&bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()))
        });
        let _ = CloseClipboard();
        out.filter(|t| !t.trim().is_empty() && t.len() < 200_000)
    }
}

unsafe fn read<T>(data: HANDLE, with: impl Fn(&[u8]) -> T) -> Option<T> {
    unsafe {
        let memory = HGLOBAL(data.0);
        let (at, size) = (GlobalLock(memory), GlobalSize(memory));
        if at.is_null() {
            return None;
        }
        let out = with(std::slice::from_raw_parts(at as *const u8, size));
        let _ = GlobalUnlock(memory);
        Some(out)
    }
}

pub fn copy(text: &str) -> bool {
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2) else { return false };
        let at = GlobalLock(memory) as *mut u16;
        if at.is_null() || OpenClipboard(None).is_err() {
            let _ = GlobalFree(Some(memory));
            return false;
        }
        std::ptr::copy_nonoverlapping(units.as_ptr(), at, units.len());
        let _ = GlobalUnlock(memory);
        let _ = EmptyClipboard();
        let done = SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(memory.0))).is_ok();
        let _ = CloseClipboard();
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn press(key: VIRTUAL_KEY) {
        let key = |flags| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, dwFlags: flags, ..Default::default() } } };
        unsafe { SendInput(&[key(Default::default()), key(KEYEVENTF_KEYUP)], size_of::<INPUT>() as i32) };
    }

    #[test]
    fn hears_caps_lock_only_while_asked_to() {
        let (send, heard) = channel();
        let keys = Keys::listen(move |h| if let Heard::Saw(seen) = h { let _ = send.send(seen); });
        keys.watch(true, false);
        std::thread::sleep(Duration::from_millis(300));
        press(VK_CAPITAL);
        let first = heard.recv_timeout(Duration::from_secs(2));
        press(VK_CAPITAL);
        let second = heard.recv_timeout(Duration::from_secs(2));
        assert!(matches!((&first, &second), (Ok(Seen::Caps(a)), Ok(Seen::Caps(b))) if a != b), "{first:?} {second:?}");
        keys.watch(false, false);
        std::thread::sleep(Duration::from_millis(300));
        press(VK_CAPITAL);
        press(VK_CAPITAL);
        assert!(heard.recv_timeout(Duration::from_millis(500)).is_err());
    }
}
