//! Processor and memory use, a click sound, and making sure only one Nova Desk runs.
use windows::{
    Win32::{
        Foundation::*,
        Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT},
        System::{SystemInformation::*, Threading::*},
    },
    core::{PCWSTR, w},
};

#[derive(Default)]
pub struct Load {
    last: (u64, u64),
}

impl Load {
    /// Processor use since the last call, out of 100.
    pub fn processor(&mut self) -> i32 {
        let (mut idle, mut kernel, mut user) = Default::default();
        unsafe {
            let _ = GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user));
        }
        let count = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
        // Kernel time already includes idle time.
        let now = (count(idle), count(kernel) + count(user));
        let (rest, all) = (now.0.saturating_sub(self.last.0), now.1.saturating_sub(self.last.1));
        self.last = now;
        if all == 0 { 0 } else { (100 - (rest * 100 / all).min(100)) as i32 }
    }
}

/// (out of 100, "9.8 of 16 GB")
pub fn memory() -> (i32, String) {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe {
        let _ = GlobalMemoryStatusEx(&mut m);
    }
    let gb = |b: u64| b as f64 / (1u64 << 30) as f64;
    (m.dwMemoryLoad as i32, format!("{:.1} of {:.0} GB", gb(m.ullTotalPhys - m.ullAvailPhys), gb(m.ullTotalPhys)))
}

/// A soft 12 ms tick, made here so there is no sound file to ship.
pub fn tick() {
    static SOUND: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let wav = SOUND.get_or_init(|| {
        const RATE: u32 = 44_100;
        let samples: Vec<i16> = (0..RATE * 12 / 1000).map(|i| {
            let t = i as f32 / RATE as f32;
            ((t * 1300.0 * std::f32::consts::TAU).sin() * (-t * 420.0).exp() * 2600.0) as i16
        }).collect();
        let size = samples.len() as u32 * 2;
        let mut out = Vec::new();
        out.extend(b"RIFF");
        out.extend((36 + size).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend([1, 0, 1, 0]);
        out.extend(RATE.to_le_bytes());
        out.extend((RATE * 2).to_le_bytes());
        out.extend([2, 0, 16, 0]);
        out.extend(b"data");
        out.extend(size.to_le_bytes());
        out.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
        out
    });
    unsafe {
        let _ = PlaySoundW(PCWSTR(wav.as_ptr() as _), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
    }
}

/// False if Nova Desk was already running, in which case that one was asked to open its window.
pub fn only_one(opened: impl Fn() + Send + 'static, quit: impl Fn() + Send + 'static) -> bool {
    unsafe {
        let (Ok(open), already) = (CreateEventW(None, false, false, w!("NovaDesk-Open")), GetLastError() == ERROR_ALREADY_EXISTS) else { return true };
        if already {
            let _ = SetEvent(open);
            return false;
        }
        let Ok(close) = CreateEventW(None, false, false, w!("NovaDesk-Quit")) else { return true };
        let (open, close) = (open.0 as isize, close.0 as isize);
        std::thread::spawn(move || loop {
            match WaitForMultipleObjects(&[HANDLE(open as _), HANDLE(close as _)], false, INFINITE).0 {
                0 => opened(),
                1 => quit(),
                _ => return,
            }
        });
        true
    }
}

/// Asks a running Nova Desk to close and waits a few seconds for it, before its files are replaced or removed.
pub fn close_running() {
    unsafe {
        let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, w!("NovaDesk-Quit")) else { return };
        let _ = SetEvent(event);
        let _ = CloseHandle(event);
        for _ in 0..50 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            match OpenEventW(EVENT_MODIFY_STATE, false, w!("NovaDesk-Quit")) {
                Ok(event) => { let _ = CloseHandle(event); }
                Err(_) => return,
            }
        }
    }
}
