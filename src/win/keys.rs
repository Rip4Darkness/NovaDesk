//! Keyboard shortcuts and clipboard changes both arrive as window messages, so they share one quiet thread.
use super::wide;
use std::sync::mpsc::{Receiver, Sender, channel};
use windows::{
    Win32::{
        Foundation::*,
        System::{DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*, Ole::CF_UNICODETEXT, Threading::GetCurrentThreadId},
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::w,
};

pub enum Heard {
    Key(usize),
    Copied(String),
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
}

fn run(keys: Receiver<(u32, Vec<Wanted>)>, ready: Sender<u32>, heard: impl Fn(Heard)) {
    unsafe extern "system" fn window(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe {
            if msg == WM_CLIPBOARDUPDATE {
                // Handled in the loop below, where the callback is.
                let _ = PostThreadMessageW(GetCurrentThreadId(), WM_CLIPBOARDUPDATE, w, l);
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, w, l)
        }
    }
    unsafe {
        let module = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(window), hInstance: module.into(), lpszClassName: w!("NovaDeskListener"), ..Default::default() };
        RegisterClassW(&class);
        if let Ok(hwnd) = CreateWindowExW(Default::default(), w!("NovaDeskListener"), w!(""), Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(module.into()), None) {
            let _ = AddClipboardFormatListener(hwnd);
        }
        let mut msg = MSG::default();
        // Makes sure the message queue exists before anyone posts to it.
        let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
        let _ = ready.send(GetCurrentThreadId());
        let mut count = 0;
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            match msg.message {
                WM_HOTKEY if msg.hwnd.is_invalid() => heard(Heard::Key(msg.wParam.0)),
                WM_CLIPBOARDUPDATE if msg.hwnd.is_invalid() => {
                    if let Some(text) = copied() {
                        heard(Heard::Copied(text));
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
