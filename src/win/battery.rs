//! How full the batteries of wireless devices are. Bluetooth ones tell Windows. Logitech's 2.4 GHz receivers don't, but
//! their devices answer when they are asked. Each other maker has a way of its own, so those are left out, never shown as 0%.
use super::{text, wide};
use crate::bar;
use std::{sync::Mutex, time::{Duration, Instant}};
use windows::{
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, HumanInterfaceDevice::*, Properties::*},
        Foundation::*,
        Storage::FileSystem::*,
        System::{IO::*, Threading::*},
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
}

/// How many looks in a row a device may miss, one a minute, before it counts as switched off. A sleeping mouse doesn't
/// answer, and G HUB talking to it at the same time can get in the way.
const MISSES: u32 = 30;

/// Takes what was heard now together with what is known from before.
fn remember(known: &mut Vec<(Battery, u32)>, heard: Vec<Battery>) -> Vec<Battery> {
    known.iter_mut().for_each(|k| k.1 += 1);
    for one in heard {
        known.retain(|k| k.0.name != one.name);
        known.push((one, 0));
    }
    known.iter().map(|(b, missed)| Battery { here: b.here && *missed < MISSES, charging: b.charging && *missed == 0, ..b.clone() }).collect()
}

/// Every device that says how full it is, or did before. Takes up to a second or so.
pub fn list() -> Vec<Battery> {
    // Held until the end, because two looks at once would take each other's answers.
    static KNOWN: Mutex<Vec<(Battery, u32)>> = Mutex::new(Vec::new());
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let mut out = bluetooth();
    out.extend(remember(&mut known, logitech()));
    // The one that is connected first, when Windows lists a device twice.
    out.sort_by(|a, b| a.name.cmp(&b.name).then(b.here.cmp(&a.here)));
    out.dedup_by(|a, b| a.name == b.name);
    out
}

const LEVEL: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5), pid: 2 };
/// Windows keeps the last level of a device that is gone, so this is asked too.
const CONNECTED: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x83DA6326_97A6_4088_9453_A1923F573B29), pid: 15 };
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
            Some(Battery { kind: bar::kind(&name), name, level, charging: false, here })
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

/// A Logitech receiver, or a device plugged straight in, spoken to in the maker's own published way (HID++ 2.0).
struct Logi {
    handle: HANDLE,
    ready: HANDLE,
}

impl Drop for Logi {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.handle);
            let _ = CloseHandle(self.ready);
        }
    }
}

/// Marks our questions, so that answers meant for G HUB aren't mistaken for ours.
const OURS: u8 = 0x0b;

fn logitech() -> Vec<Battery> {
    receivers().iter().flat_map(|one| {
        // A receiver has up to six devices. 0xff is a device that is plugged in itself.
        (1..=6).chain([0xff]).filter_map(|device| one.battery(device)).collect::<Vec<_>>()
    }).collect()
}

fn receivers() -> Vec<Logi> {
    unsafe {
        let (class, mut size) = (HidD_GetHidGuid(), 0);
        if CM_Get_Device_Interface_List_SizeW(&mut size, &class, PCWSTR::null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return Vec::new();
        }
        let mut paths = vec![0u16; size as usize];
        if CM_Get_Device_Interface_ListW(&class, PCWSTR::null(), &mut paths, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return Vec::new();
        }
        paths.split(|c| *c == 0).map(String::from_utf16_lossy).filter(|p| p.to_lowercase().contains("vid_046d")).filter_map(|path| {
            let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
            // Without asking for reading or writing, this can't get in anyone's way.
            let look = CreateFileW(&wide(&path), 0, share, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?;
            let (mut data, mut caps) = (PHIDP_PREPARSED_DATA::default(), HIDP_CAPS::default());
            let known = HidD_GetPreparsedData(look, &mut data) && HidP_GetCaps(data, &mut caps) == HIDP_STATUS_SUCCESS;
            let _ = HidD_FreePreparsedData(data);
            let _ = CloseHandle(look);
            // The long messages of this protocol, which are always 20 bytes.
            if !known || caps.UsagePage < 0xff00 || caps.Usage & 2 == 0 || caps.OutputReportByteLength != 20 || caps.InputReportByteLength != 20 {
                return None;
            }
            let handle = CreateFileW(&wide(&path), (GENERIC_READ | GENERIC_WRITE).0, share, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None).ok()?;
            let Ok(ready) = CreateEventW(None, true, false, None) else {
                let _ = CloseHandle(handle);
                return None;
            };
            Some(Logi { handle, ready })
        }).collect()
    }
}

impl Logi {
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
        Some(Battery { name, kind, level, charging, here: true })
    }

    /// Newer devices say how full they are. Some older ones only in steps.
    fn level(&self, device: u8) -> Option<(u8, bool)> {
        if let Some(at) = self.find(device, 0x1004) {
            let said = self.ask(device, at, 1, [0; 3])?;
            let level = if said[0] > 0 { said[0] } else { match said[1] { b if b & 8 != 0 => 100, b if b & 4 != 0 => 50, b if b & 2 != 0 => 20, _ => 5 } };
            return Some((level.min(100), matches!(said[2], 1 | 2)));
        }
        let said = self.ask(device, self.find(device, 0x1000)?, 0, [0; 3])?;
        (said[0] > 0).then_some((said[0].min(100), matches!(said[2], 1 | 2 | 4)))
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

    /// Sends or receives one message, and gives up when the time is over, such as for a device that is asleep.
    fn pass(&self, data: &mut [u8; 20], send: bool, until: Instant) -> Option<()> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missed_answer_keeps_the_last_level() {
        let mouse = || Battery { name: "Mouse".into(), kind: "mouse", level: 68, charging: true, here: true };
        let mut known = Vec::new();
        assert_eq!(remember(&mut known, vec![mouse()]), [mouse()]);
        assert_eq!(remember(&mut known, Vec::new()), [Battery { charging: false, ..mouse() }]);
        (0..MISSES).for_each(|_| { remember(&mut known, Vec::new()); });
        assert!(!remember(&mut known, Vec::new())[0].here);
        assert_eq!(remember(&mut known, vec![mouse()]), [mouse()]);
    }
}
