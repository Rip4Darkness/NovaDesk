//! "Nova Desk" on the person's Discord profile, with a button to the website. Discord takes this from any program on
//! this PC without signing in, so it has a line of its own beside the one for calls.
use super::discord::{Heard, Pipe, find, now};
use crate::discord::{APP, CLOSE, FRAME, HELLO, PING, PONG, unframe};
use serde_json::{Value, json};
use std::{sync::mpsc::{Receiver, Sender, TryRecvError, channel}, time::{Duration, Instant}};
use windows::Win32::{Foundation::HANDLE, System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject}};

const PIPE: &str = r"\\.\pipe\discord-ipc-";
const SITE: &str = "https://apps.nordstacklabs.com/novadesk";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Want {
    #[default]
    Off,
    /// A game runs, and that is what belongs on the profile.
    Hidden,
    Shown,
}

pub struct Activity {
    send: Sender<Want>,
    ring: isize,
}

impl Activity {
    pub fn start() -> Self {
        Self::on(PIPE.into(), Duration::from_secs(61))
    }

    /// Discord takes two connections a minute. The calls may need both, so this one waits `gap` before its first and between two.
    fn on(pipe: String, gap: Duration) -> Self {
        let (send, asks) = channel();
        let ring = unsafe { CreateEventW(None, false, false, None) }.unwrap_or_default().0 as isize;
        std::thread::spawn(move || run(&pipe, gap, &asks, HANDLE(ring as _)));
        Self { send, ring }
    }

    pub fn want(&self, want: Want) {
        let _ = self.send.send(want);
        unsafe {
            let _ = SetEvent(HANDLE(self.ring as _));
        }
    }
}

fn run(pipe: &str, gap: Duration, asks: &Receiver<Want>, ring: HANDLE) {
    let (mut want, began, mut last) = (Want::Off, now(), Instant::now());
    loop {
        let left = gap.saturating_sub(last.elapsed());
        let wait = match want {
            Want::Shown if !left.is_zero() => left.as_millis() as u32 + 1,
            Want::Shown => {
                if let Some(path) = find(pipe) {
                    last = Instant::now();
                    if !hold(&path, began, &mut want, asks, ring) {
                        return;
                    }
                    continue;
                }
                15_000
            }
            _ => INFINITE,
        };
        unsafe { WaitForSingleObject(ring, wait) };
        if !newest(asks, &mut want) {
            return;
        }
    }
}

/// False once Nova Desk is closing.
fn newest(asks: &Receiver<Want>, want: &mut Want) -> bool {
    loop {
        match asks.try_recv() {
            Ok(new) => *want = new,
            Err(e) => return e == TryRecvError::Empty,
        }
    }
}

fn words(want: Want, began: u64) -> Value {
    let shown = (want == Want::Shown).then(|| json!({
        "details": "Calls, music and more in one notch",
        "timestamps": { "start": began },
        "buttons": [{ "label": "Get Nova Desk", "url": SITE }],
    }));
    json!({ "cmd": "SET_ACTIVITY", "args": { "pid": std::process::id(), "activity": shown }, "nonce": began.to_string() })
}

/// Keeps the line open, because Discord takes the activity away when it closes. Returns like `newest`.
fn hold(path: &str, began: u64, want: &mut Want, asks: &Receiver<Want>, ring: HANDLE) -> bool {
    let Some(mut pipe) = Pipe::open(path) else { return true };
    if !pipe.send(HELLO, &json!({ "v": 1, "client_id": APP })) {
        return true;
    }
    let (mut came, mut ready) = (Vec::new(), false);
    loop {
        match pipe.wait(ring, &mut came, None) {
            Heard::Gone => return true,
            Heard::Late => {}
            Heard::Ring => {
                let old = *want;
                if !newest(asks, want) {
                    return false;
                }
                if *want == Want::Off {
                    return true;
                }
                if ready && *want != old && !pipe.send(FRAME, &words(*want, began)) {
                    return true;
                }
            }
            Heard::More => while let Some((kind, said)) = match unframe(&mut came) { Ok(one) => one, Err(()) => return true } {
                let fine = match kind {
                    PING => pipe.send(PONG, &said),
                    CLOSE => false,
                    FRAME if said["evt"] == "READY" => { ready = true; pipe.send(FRAME, &words(*want, began)) }
                    _ => true,
                };
                if !fine {
                    return true;
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{discord::frame, win::wide};
    use windows::Win32::{Storage::FileSystem::{PIPE_ACCESS_DUPLEX, ReadFile, WriteFile}, System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, PIPE_TYPE_BYTE}};

    #[test]
    fn a_game_hides_it_and_the_end_of_the_game_brings_it_back() {
        let name = format!(r"\\.\pipe\nova-desk-activity-{}-", std::process::id());
        let line = unsafe { CreateNamedPipeW(&wide(format!("{name}0")), PIPE_ACCESS_DUPLEX, PIPE_TYPE_BYTE, 1, 4096, 4096, 0, None) };
        let shown = Activity::on(name, Duration::ZERO);
        shown.want(Want::Shown);
        let mut came = Vec::new();
        let mut next = || loop {
            if let Some(one) = unframe(&mut came).unwrap() {
                return one;
            }
            let (mut buffer, mut size) = ([0; 4096], 0);
            unsafe { ReadFile(line, Some(&mut buffer), Some(&mut size), None).unwrap() };
            came.extend_from_slice(&buffer[..size as usize]);
        };
        unsafe { let _ = ConnectNamedPipe(line, None); }
        assert_eq!(next().1["client_id"], APP);
        let ready = frame(FRAME, &json!({ "cmd": "DISPATCH", "evt": "READY" }).to_string());
        unsafe { WriteFile(line, Some(&ready), Some(&mut 0), None).unwrap() };
        assert_eq!(next().1["args"]["activity"]["buttons"][0]["url"], SITE);
        shown.want(Want::Hidden);
        assert!(next().1["args"]["activity"].is_null());
        shown.want(Want::Shown);
        assert!(next().1["args"]["activity"].is_object());
    }
}
