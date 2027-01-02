//! How full the batteries of wireless devices are. Bluetooth ones tell Windows. Those with a 2.4 GHz receiver don't, but
//! they answer when they are asked in their maker's own way. Logitech's is here and the others are in `brands.rs`. A
//! device that doesn't say is left out, never shown as 0%.
use super::{text, wide};
use crate::{bar, brands::{self, Spot, Talk}};
use std::{collections::HashMap, sync::Mutex, time::{Duration, Instant}};
use windows::{
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, HumanInterfaceDevice::*, Properties::*},
        Foundation::*,
        Storage::FileSystem::*,
        System::{IO::*, Threading::*},
        UI::Input::XboxController::*,
    },
    core::{GUID, HSTRING, PCWSTR, w},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Battery {
    pub name: String,
    pub kind: &'static str,
    pub level: u8,
    pub charging: bool,
    /// Switched on and connected. One that isn't shows its last level.
    pub here: bool,
    /// Windows' number for the whole device, or for the receiver it speaks through. 0 when it isn't known.
    pub home: u128,
}

/// How many looks in a row a device may miss, one a minute, before it counts as switched off. A sleeping mouse doesn't
/// answer, and G HUB talking to it at the same time can get in the way.
const MISSES: u32 = 30;
/// A headset doesn't sleep without saying so. One that made itself heard and then doesn't answer was switched off.
const SILENT: u32 = 2;

/// Takes what was heard now together with what is known from before.
fn remember(known: &mut Vec<(Battery, u32)>, heard: Vec<Battery>, stirred: bool) -> Vec<Battery> {
    known.iter_mut().for_each(|k| k.1 += 1);
    for one in heard {
        known.retain(|k| k.0.name != one.name);
        known.push((one, 0));
    }
    for (b, missed) in known.iter_mut().filter(|k| stirred && k.0.kind == "head" && k.1 == SILENT) {
        (b.here, *missed) = (false, MISSES);
    }
    known.iter().map(|(b, missed)| Battery { here: b.here && *missed < MISSES, charging: b.charging && *missed == 0, ..b.clone() }).collect()
}

/// Every device that says how full it is, or did before. Takes up to a second or so. `stirred`: something was just
/// switched on or off, so they are all asked again.
pub fn list(stirred: bool) -> Vec<Battery> {
    // Held until the end, because two looks at once would take each other's answers.
    static KNOWN: Mutex<Vec<(Battery, u32)>> = Mutex::new(Vec::new());
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let mut out = bluetooth();
    let mut heard = Vec::new();
    for (path, spot) in spots() {
        let found = if logitech(&spot) { Line::open(&path, &spot).map(|l| l.logitech()).unwrap_or_default() } else { others(&path, &spot, stirred) };
        if !found.is_empty() {
            let home = home(&path);
            heard.extend(found.into_iter().map(|b| Battery { home, ..b }));
        }
    }
    // A controller that is also connected over Bluetooth has told Windows more exactly.
    if !out.iter().any(|b| b.here && b.name.to_lowercase().contains("xbox")) {
        heard.extend(xbox());
    }
    out.extend(remember(&mut known, heard, stirred));
    // The one that is connected first, when Windows lists a device twice.
    out.sort_by(|a, b| a.name.cmp(&b.name).then(b.here.cmp(&a.here)));
    out.dedup_by(|a, b| a.name == b.name);
    out
}

/// Everything `list` finds, and every spot it looked at. Device names and numbers only, no serial numbers.
pub fn report() -> String {
    let heard = list(true).iter().map(|b| format!("{b:?}\n")).collect::<String>();
    let seen = spots().iter().map(|(_, s)| {
        format!("{:04x}:{:04x} side {:?} page {:04x}:{:04x} hears {} says {} feature {} asked {} \"{}\"\n", s.maker, s.model, s.side, s.page, s.usage, s.hears, s.says, s.feature, brands::rows(s).count(), s.name)
    }).collect::<String>();
    format!("{heard}\n{seen}")
}

const LEVEL: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5), pid: 2 };
/// Windows keeps the last level of a device that is gone, so this is asked too.
const CONNECTED: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x83DA6326_97A6_4088_9453_A1923F573B29), pid: 15 };
const HOME: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x8C7ED206_3F8A_4827_B3AB_AE9E1FAEFC6C), pid: 2 };
const INSTANCE: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x78C34FC8_104A_4ACA_9EA4_524D52996E57), pid: 256 };
const NAME: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0xA45C254E_DF1C_4EFD_8020_67D146A850E0), pid: 14 };

fn bluetooth() -> Vec<Battery> {
    [w!("BTHENUM"), w!("BTHLE"), w!("BTHLEDEVICE"), w!("BTHHFENUM")].into_iter().flat_map(|bus| unsafe {
        let (flags, mut size) = (CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT, 0);
        if CM_Get_Device_ID_List_SizeW(&mut size, bus, flags) != CR_SUCCESS {
            return Vec::new();
        }
        let mut ids = vec![0u16; size as usize];
        if CM_Get_Device_ID_ListW(bus, &mut ids, flags) != CR_SUCCESS {
            return Vec::new();
        }
        ids.split(|c| *c == 0).filter(|id| !id.is_empty()).filter_map(|id| {
            let mut device = 0;
            if CM_Locate_DevNodeW(&mut device, &HSTRING::from_wide(id), CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS {
                return None;
            }
            let level = *about(device, &LEVEL)?.first()?;
            if level > 100 {
                return None;
            }
            let here = about(device, &CONNECTED)?.first() != Some(&0);
            let name = about(device, &NAME)?;
            let name = text(&name.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect::<Vec<_>>());
            let name = [" Hands-Free HF", " Hands-Free AG", " Hands-Free", " Avrcp Transport"].iter().fold(name.as_str(), |n, end| n.strip_suffix(end).unwrap_or(n)).to_string();
            let home = about(device, &HOME).map_or(0, |b| number(&b));
            Some(Battery { kind: bar::kind(&name), name, level, charging: false, here, home })
        }).collect()
    }).collect()
}

unsafe fn about(device: u32, key: &DEVPROPKEY) -> Option<Vec<u8>> {
    unsafe {
        let (mut kind, mut data, mut size) = (DEVPROPTYPE::default(), [0u8; 512], 512);
        let done = CM_Get_DevNode_PropertyW(device, key, &mut kind, Some(data.as_mut_ptr()), &mut size, 0);
        (done == CR_SUCCESS).then(|| data[..size as usize].to_vec())
    }
}

/// Every spot on every HID device that is connected now. What one is like never changes, so each is only looked at once.
fn spots() -> Vec<(String, Spot)> {
    static SEEN: Mutex<Option<HashMap<String, Spot>>> = Mutex::new(None);
    unsafe {
        let (class, mut size) = (HidD_GetHidGuid(), 0);
        if CM_Get_Device_Interface_List_SizeW(&mut size, &class, PCWSTR::null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return Vec::new();
        }
        let mut paths = vec![0u16; size as usize];
        if CM_Get_Device_Interface_ListW(&class, PCWSTR::null(), &mut paths, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return Vec::new();
        }
        let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        let mut before = seen.take().unwrap_or_default();
        let now: Vec<_> = paths.split(|c| *c == 0).filter(|p| !p.is_empty()).map(String::from_utf16_lossy).filter_map(|path| {
            let spot = before.remove(&path).or_else(|| look(&path))?;
            Some((path, spot))
        }).collect();
        *seen = Some(now.iter().cloned().collect());
        now
    }
}

/// The long messages of Logitech's protocol, which are always 20 bytes.
fn logitech(spot: &Spot) -> bool {
    spot.maker == 0x046d && spot.page >= 0xff00 && spot.usage & 2 != 0 && spot.says == 20 && spot.hears == 20
}

/// A GUID as Windows stores it, as one number.
fn number(bytes: &[u8]) -> u128 {
    bytes.first_chunk::<16>().map_or(0, |b| {
        let [a, b2, c] = [u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as u128, u16::from_le_bytes([b[4], b[5]]) as u128, u16::from_le_bytes([b[6], b[7]]) as u128];
        a << 96 | b2 << 80 | c << 64 | u64::from_be_bytes([b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]]) as u128
    })
}

/// The whole device that this spot belongs to.
fn home(path: &str) -> u128 {
    unsafe {
        let (mut kind, mut id, mut size) = (DEVPROPTYPE::default(), [0u8; 1024], 1024);
        if CM_Get_Device_Interface_PropertyW(&wide(path), &INSTANCE, &mut kind, Some(id.as_mut_ptr()), &mut size, 0) != CR_SUCCESS {
            return 0;
        }
        let id: Vec<u16> = id[..size as usize].chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        let mut device = 0;
        if CM_Locate_DevNodeW(&mut device, &HSTRING::from(text(&id)), CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS {
            return 0;
        }
        about(device, &HOME).map_or(0, |b| number(&b))
    }
}

/// Waits until a device whose battery can be asked says something by itself, such as a headset that is switched on or
/// off. Costs nothing while it waits. `stop` ends it early, such as when other devices are connected. True if one spoke.
pub fn stir(stop: HANDLE) -> bool {
    let lines: Vec<Line> = spots().iter().filter(|(_, s)| s.hears > 0 && (logitech(s) || brands::rows(s).next().is_some())).filter_map(|(path, spot)| Line::open(path, spot)).take(60).collect();
    // Windows writes into these for as long as it waits, so they may not move.
    let mut heard: Vec<(Vec<u8>, Box<OVERLAPPED>)> = lines.iter().map(|l| (vec![0; l.spot.hears as usize], Box::new(OVERLAPPED { hEvent: l.ready, ..Default::default() }))).collect();
    unsafe {
        let going: Vec<bool> = lines.iter().zip(&mut heard).map(|(line, (data, wait))| ReadFile(line.handle, Some(data), None, Some(&mut **wait)).is_ok() || GetLastError() == ERROR_IO_PENDING).collect();
        let mut events = vec![stop];
        events.extend(lines.iter().zip(&going).filter(|(_, on)| **on).map(|(l, _)| l.ready));
        let first = WaitForMultipleObjects(&events, false, INFINITE);
        for ((line, (_, wait)), _) in lines.iter().zip(&heard).zip(&going).filter(|(_, on)| **on) {
            let _ = CancelIoEx(line.handle, Some(&**wait));
            let mut size = 0;
            let _ = GetOverlappedResult(line.handle, &**wait, &mut size, true);
        }
        first != WAIT_OBJECT_0
    }
}

fn look(path: &str) -> Option<Spot> {
    unsafe {
        // Without asking for reading or writing, this can't get in anyone's way.
        let look = CreateFileW(&wide(path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?;
        let (mut data, mut caps, mut ids, mut name) = (PHIDP_PREPARSED_DATA::default(), HIDP_CAPS::default(), HIDD_ATTRIBUTES::default(), [0u16; 128]);
        let known = HidD_GetPreparsedData(look, &mut data) && HidP_GetCaps(data, &mut caps) == HIDP_STATUS_SUCCESS && HidD_GetAttributes(look, &mut ids);
        let named = HidD_GetProductString(look, name.as_mut_ptr().cast(), 254);
        let _ = HidD_FreePreparsedData(data);
        let _ = CloseHandle(look);
        let side = path.to_lowercase().split_once("&mi_").and_then(|(_, rest)| u8::from_str_radix(rest.get(..2)?, 16).ok());
        known.then(|| Spot {
            maker: ids.VendorID, model: ids.ProductID, side, page: caps.UsagePage, usage: caps.Usage,
            hears: caps.InputReportByteLength, says: caps.OutputReportByteLength, feature: caps.FeatureReportByteLength,
            name: if named { text(&name).trim().to_string() } else { String::new() },
        })
    }
}

/// Everyone but Logitech.
fn others(path: &str, spot: &Spot, stirred: bool) -> Vec<Battery> {
    /// What each spot said last and when, because some makers' devices shouldn't be asked every minute.
    static SAID: Mutex<Option<HashMap<String, (Instant, Vec<Battery>)>>> = Mutex::new(None);
    brands::rows(spot).flat_map(|row| {
        let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
        let said = said.get_or_insert_default();
        if let Some((at, before)) = said.get(path) && at.elapsed() < Duration::from_secs(row.rest()) && (!stirred || row.rest() > 60) {
            return before.clone();
        }
        let Some(line) = Line::open(path, spot) else { return Vec::new() };
        let heard: Vec<_> = row.ask(&line).into_iter().map(|(name, kind, level, charging)| Battery { name, kind, level, charging, here: true, home: 0 }).collect();
        // One that didn't answer is asked again next time.
        if heard.is_empty() { said.remove(path) } else { said.insert(path.into(), (Instant::now(), heard.clone())) };
        heard
    }).collect()
}

/// Xbox controllers and others that act like one. They only know four steps.
fn xbox() -> Vec<Battery> {
    (0..4).filter_map(|n| unsafe {
        let mut about = XINPUT_BATTERY_INFORMATION::default();
        let found = XInputGetBatteryInformation(n, BATTERY_DEVTYPE_GAMEPAD, &mut about) == 0;
        let level = match about.BatteryLevel { BATTERY_LEVEL_FULL => 100, BATTERY_LEVEL_MEDIUM => 60, BATTERY_LEVEL_LOW => 25, _ => 5 };
        let name = if n == 0 { "Xbox controller".into() } else { format!("Xbox controller {}", n + 1) };
        (found && matches!(about.BatteryType, BATTERY_TYPE_ALKALINE | BATTERY_TYPE_NIMH)).then_some(Battery { name, kind: "pad", level, charging: false, here: true, home: 0 })
    }).collect()
}

/// An open way to one spot.
struct Line {
    handle: HANDLE,
    ready: HANDLE,
    spot: Spot,
}

impl Drop for Line {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.handle);
            let _ = CloseHandle(self.ready);
        }
    }
}

impl Line {
    fn open(path: &str, spot: &Spot) -> Option<Line> {
        unsafe {
            let open = |rights| CreateFileW(&wide(path), rights, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None);
            // Windows keeps mice and keyboards to itself, but their feature reports can still be used.
            let handle = open((GENERIC_READ | GENERIC_WRITE).0).or_else(|_| open(0)).ok()?;
            let Ok(ready) = CreateEventW(None, true, false, None) else {
                let _ = CloseHandle(handle);
                return None;
            };
            Some(Line { handle, ready, spot: spot.clone() })
        }
    }

    /// Sends or receives one message, and gives up when the time is over, such as for a device that is asleep.
    fn pass(&self, data: &mut [u8], send: bool, until: Instant) -> Option<()> {
        unsafe {
            let _ = ResetEvent(self.ready);
            let mut wait = OVERLAPPED { hEvent: self.ready, ..Default::default() };
            let started = if send { WriteFile(self.handle, Some(data), None, Some(&mut wait)) } else { ReadFile(self.handle, Some(data), None, Some(&mut wait)) };
            if started.is_err() && GetLastError() != ERROR_IO_PENDING {
                return None;
            }
            let left = until.saturating_duration_since(Instant::now()).as_millis() as u32;
            let done = WaitForSingleObject(self.ready, left) == WAIT_OBJECT_0;
            if !done {
                let _ = CancelIoEx(self.handle, Some(&wait));
            }
            // Also after giving up, because Windows may still be writing into this memory until it says it is done.
            let mut size = 0;
            (GetOverlappedResult(self.handle, &wait, &mut size, true).is_ok() && done).then_some(())
        }
    }
}

/// Windows wants every message at its full length. A longer one than that isn't for this spot.
fn filled(message: &[u8], length: u16) -> Option<Vec<u8>> {
    let mut full = message.to_vec();
    (message.len() <= length as usize).then(|| full.resize(length as usize, 0))?;
    Some(full)
}

impl Talk for Line {
    fn spot(&self) -> &Spot {
        &self.spot
    }

    fn tell(&self, message: &[u8]) -> Option<()> {
        self.pass(&mut filled(message, self.spot.says)?, true, Instant::now() + Duration::from_millis(250))
    }

    fn hear(&self, fits: &dyn Fn(&[u8]) -> bool) -> Option<Vec<u8>> {
        let until = Instant::now() + Duration::from_millis(500);
        while Instant::now() < until {
            let mut heard = vec![0u8; self.spot.hears as usize];
            self.pass(&mut heard, false, until)?;
            heard.resize(heard.len().max(128), 0);
            if fits(&heard) {
                return Some(heard);
            }
        }
        None
    }

    fn set(&self, message: &[u8]) -> Option<()> {
        let message = filled(message, self.spot.feature)?;
        unsafe { HidD_SetFeature(self.handle, message.as_ptr().cast(), message.len() as u32) }.then_some(())
    }

    fn get(&self, number: u8) -> Option<Vec<u8>> {
        let mut heard = vec![0u8; self.spot.feature as usize];
        *heard.first_mut()? = number;
        unsafe { HidD_GetFeature(self.handle, heard.as_mut_ptr().cast(), heard.len() as u32) }.then(|| heard.resize(heard.len().max(128), 0))?;
        Some(heard)
    }

    fn wait(&self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

/// Marks our questions, so that answers meant for G HUB aren't mistaken for ours.
const OURS: u8 = 0x0b;

/// A Logitech receiver, or a device plugged straight in, spoken to in the maker's own published way (HID++ 2.0).
impl Line {
    fn logitech(&self) -> Vec<Battery> {
        // A receiver has up to six devices. 0xff is a device that is plugged in itself, or a headset with its own receiver.
        (1..=6).chain([0xff]).filter_map(|device| self.battery(device)).collect()
    }

    fn battery(&self, device: u8) -> Option<Battery> {
        // Nothing there, or it is asleep, and then every other question would have to run out of time too.
        // The first question can also be what wakes it, so it gets a second one.
        let busy = Instant::now();
        if self.ask(device, 0, 1, [0; 3]).is_none() && (busy.elapsed() < Duration::from_millis(200) || self.ask(device, 0, 1, [0; 3]).is_none()) {
            return None;
        }
        let (level, charging) = self.level(device)?;
        let name = self.name(device).unwrap_or_else(|| "Logitech device".into());
        let kind = match self.find(device, 0x0005).and_then(|at| self.ask(device, at, 2, [0; 3])).map(|said| said[0]) {
            Some(0 | 2) => "keys",
            Some(3..=5) => "mouse",
            Some(8) => "head",
            Some(11 | 12) => "pad",
            _ => bar::kind(&name),
        };
        Some(Battery { name, kind, level, charging, here: true, home: 0 })
    }

    /// Newer devices say how full they are. Some older ones only in steps.
    fn level(&self, device: u8) -> Option<(u8, bool)> {
        if let Some(at) = self.find(device, 0x1004) {
            let said = self.ask(device, at, 1, [0; 3])?;
            let level = if said[0] > 0 { said[0] } else { match said[1] { b if b & 8 != 0 => 100, b if b & 4 != 0 => 50, b if b & 2 != 0 => 20, _ => 5 } };
            return Some((level.min(100), matches!(said[2], 1 | 2)));
        }
        if let Some(at) = self.find(device, 0x1000) {
            let said = self.ask(device, at, 0, [0; 3])?;
            return (said[0] > 0).then_some((said[0].min(100), matches!(said[2], 1 | 2 | 4)));
        }
        // Some mice, and after them the headsets, only say how many millivolts their battery has.
        let by_volts = |said: [u8; 16], charging| Some(u16::from_be_bytes([said[0], said[1]])).filter(|mv| *mv > 3000).map(|mv| (brands::volts(mv).max(1) as u8, charging));
        if let Some(at) = self.find(device, 0x1001) {
            let said = self.ask(device, at, 0, [0; 3])?;
            return by_volts(said, said[2] & 0x80 != 0);
        }
        let said = self.ask(device, self.find(device, 0x1f20)?, 0, [0; 3])?;
        by_volts(said, said[2] == 3)
    }

    fn name(&self, device: u8) -> Option<String> {
        let at = self.find(device, 0x0005)?;
        let length = self.ask(device, at, 0, [0; 3])?[0] as usize;
        let mut name = Vec::new();
        while name.len() < length.min(48) {
            name.extend(self.ask(device, at, 1, [name.len() as u8, 0, 0])?);
        }
        name.truncate(length);
        Some(String::from_utf8_lossy(&name).trim_matches(['\0', ' ']).to_string()).filter(|n| !n.is_empty())
    }

    /// Every device numbers its features in its own way, so their place has to be asked first.
    fn find(&self, device: u8, feature: u16) -> Option<u8> {
        let [high, low] = feature.to_be_bytes();
        self.ask(device, 0, 0, [high, low, 0]).map(|said| said[0]).filter(|at| *at > 0)
    }

    /// Only ever used for questions that change nothing on the device.
    fn ask(&self, device: u8, feature: u8, question: u8, with: [u8; 3]) -> Option<[u8; 16]> {
        let head = [0x11, device, feature, question << 4 | OURS];
        let mut message = [0u8; 20];
        message[..4].copy_from_slice(&head);
        message[4..7].copy_from_slice(&with);
        let until = Instant::now() + Duration::from_millis(250);
        self.pass(&mut message, true, until)?;
        loop {
            let mut heard = [0u8; 20];
            self.pass(&mut heard, false, until)?;
            if heard[..4] == head {
                return heard[4..].try_into().ok();
            }
            // 0xff is "can't do that", with our own question repeated after it.
            if heard[1] == device && heard[2] == 0xff && heard[3..5] == head[2..4] {
                return None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missed_answer_keeps_the_last_level() {
        let mouse = || Battery { name: "Mouse".into(), kind: "mouse", level: 68, charging: true, here: true, home: 0 };
        let mut known = Vec::new();
        assert_eq!(remember(&mut known, vec![mouse()], false), [mouse()]);
        assert_eq!(remember(&mut known, Vec::new(), false), [Battery { charging: false, ..mouse() }]);
        (0..MISSES).for_each(|_| { remember(&mut known, Vec::new(), false); });
        assert!(!remember(&mut known, Vec::new(), false)[0].here);
        assert_eq!(remember(&mut known, vec![mouse()], false), [mouse()]);
    }

    #[test]
    fn a_headset_that_goes_silent_is_off_but_a_mouse_only_sleeps() {
        let one = |kind: &'static str| Battery { name: kind.into(), kind, level: 50, charging: false, here: true, home: 0 };
        let mut known = Vec::new();
        remember(&mut known, vec![one("head"), one("mouse")], true);
        assert!(remember(&mut known, Vec::new(), true).iter().all(|b| b.here));
        let now = remember(&mut known, Vec::new(), true);
        assert_eq!(now.iter().map(|b| b.here).collect::<Vec<_>>(), [false, true]);
        assert!(remember(&mut known, vec![one("head")], true).iter().all(|b| b.here));
    }
}
