//! Processor, memory and graphics card use, a click sound, and making sure only one Nova Desk runs.
use super::text;
use crate::gauge;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Dxgi::*,
        Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT},
        Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives},
        System::{Performance::*, Registry::*, SystemInformation::*, Threading::*},
    },
    core::{HSTRING, PCWSTR, w},
};

pub struct Load {
    pub name: String,
    last: (u64, u64),
}

impl Default for Load {
    fn default() -> Self {
        let (mut name, mut size) = ([0u16; 128], 256);
        unsafe {
            let _ = RegGetValueW(HKEY_LOCAL_MACHINE, w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0"), w!("ProcessorNameString"), RRF_RT_REG_SZ, None, Some(name.as_mut_ptr() as _), Some(&mut size));
        }
        Self { name: gauge::short_name(&text(&name)), last: (0, 0) }
    }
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
    (m.dwMemoryLoad as i32, gigabytes(m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys))
}

/// Name, free and total bytes of every drive built into the PC. The one Windows is on comes first.
/// Lets go of memory that was only needed for what was open. Windows hands a page back in an instant if it is needed again.
pub fn give_back() {
    use windows::Win32::System::{Memory::{HeapOptimizeResources, HeapSetInformation}, ProcessStatus::K32EmptyWorkingSet, Threading::GetCurrentProcess};
    unsafe {
        // The version of this request, and its flags.
        let how = [1u32, 0];
        let _ = HeapSetInformation(None, HeapOptimizeResources, Some(&how as *const _ as _), size_of_val(&how));
        let _ = K32EmptyWorkingSet(GetCurrentProcess());
    }
}

pub fn drives() -> Vec<(String, u64, u64)> {
    let own = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let mut out: Vec<_> = ('A'..='Z').enumerate().filter(|(i, _)| unsafe { GetLogicalDrives() } & 1 << i != 0).filter_map(|(_, letter)| unsafe {
        let root = HSTRING::from(format!("{letter}:\\"));
        let (mut free, mut all) = (0, 0);
        // 3 is a fixed drive, so a network share that is gone can't hold this up.
        (GetDriveTypeW(&root) == 3 && GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut all), None).is_ok() && all > 0).then(|| (format!("{letter}:"), free, all))
    }).collect();
    out.sort_by_key(|d| d.0 != own);
    out
}

fn gigabytes(used: u64, all: u64) -> String {
    let gb = |b: u64| b as f64 / (1u64 << 30) as f64;
    format!("{:.1} of {:.0} GB", gb(used), gb(all))
}

/// The graphics card with the most memory of its own, read through the same Windows counters Task Manager uses.
pub struct Card {
    pub name: String,
    luid: String,
    memory: u64,
    query: PDH_HQUERY,
    busy: PDH_HCOUNTER,
    filled: PDH_HCOUNTER,
}

impl Card {
    pub fn find() -> Option<Self> {
        unsafe {
            let dxgi: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
            let mut cards: Vec<_> = (0..).map_while(|i| dxgi.EnumAdapters1(i).ok()).filter_map(|a| a.GetDesc1().ok())
                .filter(|d| d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0).collect();
            cards.sort_by_key(|d| std::cmp::Reverse(d.DedicatedVideoMemory));
            let luid = |d: &DXGI_ADAPTER_DESC1| format!("luid_0x{:08X}_0x{:08X}_", d.AdapterLuid.HighPart, d.AdapterLuid.LowPart);
            let mut query = PDH_HQUERY::default();
            if PdhOpenQueryW(None, 0, &mut query) != 0 {
                return None;
            }
            // Closes the query again wherever this gives up.
            let mut found = Self { name: String::new(), luid: String::new(), memory: 0, query, busy: PDH_HCOUNTER::default(), filled: PDH_HCOUNTER::default() };
            let (mut own_use, mut shared_use) = Default::default();
            if PdhAddEnglishCounterW(query, w!("\\GPU Engine(*)\\Utilization Percentage"), 0, &mut found.busy) != 0
                || PdhAddEnglishCounterW(query, w!("\\GPU Adapter Memory(*)\\Dedicated Usage"), 0, &mut own_use) != 0
                || PdhAddEnglishCounterW(query, w!("\\GPU Adapter Memory(*)\\Shared Usage"), 0, &mut shared_use) != 0 {
                return None;
            }
            PdhCollectQueryData(query);
            let counted: Vec<String> = list(own_use).into_iter().map(|(n, _)| n).collect();
            let card = cards.get(gauge::counted(&cards.iter().map(luid).collect::<Vec<_>>(), &counted))?;
            // Graphics built into the processor have next to no memory of their own and borrow the PC's.
            let own = card.DedicatedVideoMemory >= 512 << 20;
            found.name = text(&card.Description).replace("(R)", "").replace("(TM)", "");
            found.luid = luid(card);
            found.memory = if own { card.DedicatedVideoMemory } else { card.SharedSystemMemory } as u64;
            found.filled = if own { own_use } else { shared_use };
            // How busy it is only makes sense between two looks, and the one above was the first.
            Some(found)
        }
    }

    /// (busy out of 100, memory out of 100, "5.1 of 8 GB")
    pub fn read(&mut self) -> (f32, f32, String) {
        unsafe {
            PdhCollectQueryData(self.query);
        }
        let busy = gauge::busiest(list(self.busy).iter().map(|(n, v)| (n.as_str(), *v)), &self.luid);
        let used: f64 = list(self.filled).iter().filter(|(n, _)| gauge::is_card(n, &self.luid)).map(|(_, v)| v).sum();
        (busy as f32, (used * 100.0 / self.memory.max(1) as f64) as f32, gigabytes(used as u64, self.memory))
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}

/// Every name and value a counter has right now.
fn list(counter: PDH_HCOUNTER) -> Vec<(String, f64)> {
    unsafe {
        let (mut size, mut count) = (0, 0);
        PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None);
        // The names are stored after the items in the same memory, so this is larger than the count suggests.
        let mut items = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); (size as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>())];
        if items.is_empty() || PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(items.as_mut_ptr())) != 0 {
            return Vec::new();
        }
        items[..count as usize].iter().filter(|i| i.FmtValue.CStatus <= PDH_CSTATUS_NEW_DATA)
            .map(|i| (i.szName.to_string().unwrap_or_default(), i.FmtValue.Anonymous.doubleValue)).collect()
    }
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
/// False if it is still there after that.
pub fn close_running() -> bool {
    unsafe {
        let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, w!("NovaDesk-Quit")) else { return true };
        let _ = SetEvent(event);
        let _ = CloseHandle(event);
        for _ in 0..500 {
            std::thread::sleep(std::time::Duration::from_millis(10));
            match OpenEventW(EVENT_MODIFY_STATE, false, w!("NovaDesk-Quit")) {
                Ok(event) => { let _ = CloseHandle(event); }
                Err(_) => return true,
            }
        }
        false
    }
}
