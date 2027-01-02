//! Hears when any device connects or disconnects, and finds out how full its battery is. Windows reports what it knows
//! itself. Devices with a receiver of their own are heard through that. Nothing is polled.
use super::battery::{self, Battery};
use crate::{bar, pills::Device};
use std::{collections::HashMap, sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel}, time::{Duration, Instant}};
use windows_collections::IIterable;
use windows::{
    Devices::Enumeration::*,
    Foundation::{IPropertyValue, TypedEventHandler},
    Win32::{Foundation::HANDLE, System::{Threading::{CreateEventW, SetEvent}, WinRT::{RO_INIT_MULTITHREADED, RoInitialize}}},
    core::*,
};

/// Some devices go and come back at once while they start, which isn't worth telling.
const ARRIVES: Duration = Duration::from_millis(300);
const LEAVES: Duration = Duration::from_millis(1800);
/// For this long, more that is learned about a device belongs to the pop-up about it.
const FRESH: Duration = Duration::from_secs(8);
/// The least time between two looks that the devices asked for themselves.
const CALM: Duration = Duration::from_secs(6);
/// The same for devices that never stop talking: this often in five minutes is too often.
const CHATTY: (usize, Duration) = (6, Duration::from_secs(60));

pub enum Heard {
    Device(Device),
    Batteries(Vec<Battery>),
}

enum Told {
    Want(bool),
    /// Windows' number for it, its name and icon, and whether it is connected.
    Here(u128, String, &'static str, bool),
    Gone(u128),
    /// Everything that was there from the beginning has been listed.
    Settled,
    Stirred,
    Looked(Vec<Battery>),
}

pub struct Devices(Sender<Told>);

impl Devices {
    pub fn listen(heard: impl Fn(Heard) + Send + 'static) -> Devices {
        let (send, receive) = channel();
        let own = send.clone();
        std::thread::spawn(move || {
            unsafe {
                let _ = RoInitialize(RO_INIT_MULTITHREADED);
            }
            run(receive, own, heard);
        });
        Devices(send)
    }

    pub fn set(&self, want: bool) {
        let _ = self.0.send(Told::Want(want));
    }
}

const CONNECTED: &str = "System.Devices.Connected";
const KINDS: &str = "System.Devices.CategoryIds";
const OURSELVES: &str = "System.Devices.LocalMachine";

fn wanted() -> IIterable<HSTRING> {
    [CONNECTED, KINDS, OURSELVES].map(HSTRING::from).to_vec().into()
}

fn fact(info: &DeviceInformation, key: &str) -> Result<IPropertyValue> {
    info.Properties()?.Lookup(&HSTRING::from(key))?.cast()
}

/// What Windows calls it, or nothing if it isn't something a person plugs in or switches on.
fn read(info: &DeviceInformation) -> Option<(u128, String, &'static str, bool)> {
    let id = number(&info.Id().ok()?.to_string())?;
    if fact(info, OURSELVES).and_then(|f| f.GetBoolean()).unwrap_or(false) {
        return None;
    }
    let mut kinds = Array::new();
    let _ = fact(info, KINDS).and_then(|f| f.GetStringArray(&mut kinds));
    let kinds: Vec<String> = kinds.iter().map(|k| k.to_string()).collect();
    let name = info.Name().ok()?.to_string().trim().to_string();
    let kind = sort(&name, &kinds)?;
    let here = fact(info, CONNECTED).and_then(|f| f.GetBoolean()).unwrap_or(true);
    Some((id, if name.is_empty() { "USB device".into() } else { name }, kind, here))
}

/// The icon for a device, from its name and then from the groups Windows puts it in. None for what comes and goes without
/// anyone touching it: monitors that go to sleep, and printers and televisions on the network.
fn sort(name: &str, kinds: &[String]) -> Option<&'static str> {
    // Hubs are in docks and monitors, and come and go with what hangs on them.
    if name.to_lowercase().ends_with("hub") {
        return None;
    }
    let has = |what: &str| kinds.iter().any(|k| k.starts_with(what));
    if has("Display") || has("PrintFax") || has("Multimedia") || has("Network") || has("Computer") {
        return None;
    }
    Some(match bar::kind(name) {
        "battery" if has("Audio.Headphone") || has("Communication.Headset") || has("Audio.Headset") => "head",
        "battery" if has("Input.Gaming") => "pad",
        "battery" if has("Input.Mouse") => "mouse",
        "battery" if has("Input.Keyboard") => "keys",
        "battery" if has("Communication.Phone") || has("Communication.Cell") => "phone",
        "battery" if has("Audio") => "speaker",
        "battery" if has("Imaging") => "camera",
        "battery" if has("Storage") || name.to_lowercase().contains("flash drive") => "disk",
        "battery" => "plug",
        kind => kind,
    })
}

/// "{1234...}" as one number.
fn number(id: &str) -> Option<u128> {
    u128::from_str_radix(&id.chars().filter(|c| c.is_ascii_hexdigit()).collect::<String>(), 16).ok()
}

fn watch(tell: &Sender<Told>) -> Result<DeviceWatcher> {
    let watcher = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(h!(""), &wanted(), DeviceInformationKind::DeviceContainer)?;
    let send = tell.clone();
    watcher.Added(&TypedEventHandler::new(move |_, info: Ref<DeviceInformation>| {
        if let Some((id, name, kind, here)) = info.as_ref().and_then(read) { let _ = send.send(Told::Here(id, name, kind, here)); }
        Ok(())
    }))?;
    let send = tell.clone();
    watcher.Updated(&TypedEventHandler::new(move |_, news: Ref<DeviceInformationUpdate>| {
        // The news only holds what changed, and the name can arrive later than the device.
        let whole = news.ok().and_then(|n| DeviceInformation::CreateFromIdAsyncWithKindAndAdditionalProperties(&n.Id()?, &wanted(), DeviceInformationKind::DeviceContainer)?.join());
        if let Some((id, name, kind, here)) = whole.ok().as_ref().and_then(read) { let _ = send.send(Told::Here(id, name, kind, here)); }
        Ok(())
    }))?;
    let send = tell.clone();
    watcher.Removed(&TypedEventHandler::new(move |_, news: Ref<DeviceInformationUpdate>| {
        if let Some(id) = news.as_ref().and_then(|n| number(&n.Id().ok()?.to_string())) { let _ = send.send(Told::Gone(id)); }
        Ok(())
    }))?;
    let send = tell.clone();
    watcher.EnumerationCompleted(&TypedEventHandler::new(move |_, _| { let _ = send.send(Told::Settled); Ok(()) }))?;
    watcher.Start()?;
    Ok(watcher)
}

/// The thread that waits for a word from the devices themselves, and how to end it.
struct Ears(isize);

impl Ears {
    fn open(tell: &Sender<Told>) -> Ears {
        let stop = unsafe { CreateEventW(None, true, false, None) }.unwrap_or_default().0 as isize;
        let send = tell.clone();
        std::thread::spawn(move || if stop != 0 && battery::stir(HANDLE(stop as _)) { let _ = send.send(Told::Stirred); });
        Ears(stop)
    }
}

impl Drop for Ears {
    fn drop(&mut self) {
        // Never closed, because the thread can still be waiting for it. That is one small handle for each time.
        let _ = unsafe { SetEvent(HANDLE(self.0 as _)) };
    }
}

fn ask(tell: &Sender<Told>) {
    let send = tell.clone();
    std::thread::spawn(move || { let _ = send.send(Told::Looked(battery::list(true))); });
}

struct Known {
    name: String,
    kind: &'static str,
    here: bool,
}

fn run(told: Receiver<Told>, tell: Sender<Told>, heard: impl Fn(Heard)) {
    let mut watcher: Option<DeviceWatcher> = None;
    let mut settled = false;
    let mut known: HashMap<u128, Known> = HashMap::new();
    // Changes that wait to see if they last.
    let mut waiting: HashMap<u128, Instant> = HashMap::new();
    // What the notch was told last about each device.
    let mut shown: HashMap<u128, (Device, Instant)> = HashMap::new();
    let mut full: Option<Vec<Battery>> = None;
    let mut looks: Vec<Instant> = Vec::new();
    let mut stirs: Vec<Instant> = Vec::new();
    let (mut asking, mut ears, mut last, mut turn) = (false, None::<Ears>, Instant::now(), 0);
    loop {
        let next = waiting.values().chain(&looks).min().copied();
        let news = match next {
            Some(at) => told.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => told.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let now = Instant::now();
        match news {
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(Told::Want(true)) if watcher.is_none() => {
                (settled, full) = (false, None);
                watcher = watch(&tell).ok();
                looks.extend(watcher.iter().map(|_| now));
            }
            Ok(Told::Want(false)) => {
                if let Some(old) = watcher.take() {
                    let _ = old.Stop();
                }
                (ears, asking) = (None, false);
                known.clear();
                waiting.clear();
                looks.clear();
            }
            Ok(Told::Want(true)) => {}
            Ok(Told::Here(id, name, kind, here)) if watcher.is_some() => {
                let was = known.get(&id).is_some_and(|k| k.here);
                known.insert(id, Known { name, kind, here });
                if settled && was != here {
                    // Back before its leaving was told: nothing happened.
                    if waiting.remove(&id).is_none() {
                        waiting.insert(id, now + if here { ARRIVES } else { LEAVES });
                    }
                }
            }
            Ok(Told::Gone(id)) => if let Some(k) = known.get_mut(&id).filter(|k| k.here) {
                k.here = false;
                if settled && waiting.remove(&id).is_none() {
                    waiting.insert(id, now + LEAVES);
                }
            },
            Ok(Told::Settled) => settled = true,
            Ok(Told::Here(..)) => {}
            Ok(Told::Stirred) => {
                ears = None;
                // Twice, because the first silence of a headset can be chance. Later if they never stop talking.
                stirs.retain(|at| at.elapsed() < Duration::from_secs(300));
                stirs.push(now);
                let at = (last + if stirs.len() > CHATTY.0 { CHATTY.1 } else { CALM }).max(now + Duration::from_millis(700));
                looks.extend([at, at + Duration::from_millis(1700)]);
            }
            Ok(Told::Looked(found)) => {
                (asking, last) = (false, now);
                if watcher.is_none() {
                    continue;
                }
                if let Some(before) = full.replace(found.clone()) {
                    for b in &found {
                        let was = before.iter().any(|o| o.name == b.name && o.here);
                        // One that Windows told about just now gets its battery, and its real name instead of its receiver's.
                        let recent = shown.get_mut(&b.home).filter(|s| b.home != 0 && s.1.elapsed() < FRESH && s.0.on && b.here);
                        if let Some((device, _)) = recent {
                            if device.level != Some(b.level) {
                                (device.name, device.kind, device.level) = (b.name.clone(), b.kind, Some(b.level));
                                heard(Heard::Device(device.clone()));
                            }
                        } else if was != b.here && (b.here || known.get(&b.home).is_none_or(|k| k.here)) {
                            turn += 1;
                            let device = Device { turn, name: b.name.clone(), kind: icon(b.kind), on: b.here, level: Some(b.level) };
                            heard(Heard::Device(device.clone()));
                            if b.home != 0 {
                                shown.insert(b.home, (device, now));
                            }
                        }
                    }
                }
                heard(Heard::Batteries(found));
            }
        }
        let due: Vec<u128> = waiting.iter().filter(|(_, at)| **at <= now).map(|(id, _)| *id).collect();
        for id in due {
            waiting.remove(&id);
            let Some(k) = known.get(&id) else { continue };
            // Its headset was switched on or off a moment ago, and that was told already.
            if shown.get(&id).is_some_and(|(d, at)| d.on == k.here && at.elapsed() < FRESH) {
                continue;
            }
            let battery = full.iter().flatten().find(|b| b.home == id);
            turn += 1;
            let device = Device { turn, name: battery.map_or(&k.name, |b| &b.name).clone(), kind: battery.map_or(k.kind, |b| icon(b.kind)), on: k.here, level: battery.filter(|b| !k.here || b.here).map(|b| b.level) };
            heard(Heard::Device(device.clone()));
            shown.insert(id, (device, now));
            // A device needs a moment before it says how full it is.
            if k.here {
                looks.extend([now + Duration::from_millis(600), now + Duration::from_millis(3000)]);
            }
            ears = None;
        }
        if looks.iter().any(|at| *at <= now) && !asking && watcher.is_some() {
            looks.retain(|at| *at > now);
            asking = true;
            // Our own questions would be heard as the devices speaking.
            ears = None;
            ask(&tell);
        } else if asking {
            // The next look waits until this one is over.
            looks.iter_mut().filter(|at| **at <= now).for_each(|at| *at = now + Duration::from_millis(500));
        }
        if ears.is_none() && !asking && looks.is_empty() && watcher.is_some() && full.is_some() {
            ears = Some(Ears::open(&tell));
        }
    }
}

fn icon(kind: &'static str) -> &'static str {
    if kind == "battery" { "plug" } else { kind }
}

/// What Windows lists now, to see how devices are named and sorted.
pub fn report() -> String {
    let all = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(h!(""), &wanted(), DeviceInformationKind::DeviceContainer).and_then(|a| a.join());
    let Ok(all) = all else { return "nothing".into() };
    all.into_iter().map(|info| {
        let mut kinds = Array::new();
        let _ = fact(&info, KINDS).and_then(|f| f.GetStringArray(&mut kinds));
        format!("{} {:?} -> {:?}\n", info.Name().unwrap_or_default(), kinds.iter().map(|k| k.to_string()).collect::<Vec<_>>(), read(&info).map(|r| (r.2, r.3)))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_get_an_icon_and_monitors_are_left_out() {
        let kinds = |k: &[&str]| k.iter().map(|k| k.to_string()).collect::<Vec<_>>();
        for (name, groups, icon) in [
            ("USB Receiver", &["Input.Keyboard", "Input.Mouse"][..], Some("mouse")), ("HyperX Cloud III S", &["Audio.Speaker"], Some("head")), ("LU32J590", &["Display.Monitor"], None),
            ("[TV] Living room", &["Multimedia.ApplicationLauncher.DIAL"], None), ("USB2.0 Hub", &[], None), ("Ultra Fit", &["Storage"], Some("disk")), ("Thing", &[], Some("plug")),
        ] {
            assert_eq!(sort(name, &kinds(groups)), icon, "{name}");
        }
        assert_eq!(number("{00000000-0000-0000-FFFF-FFFFFFFFFFFF}"), Some(0xffff_ffff_ffff_ffff));
    }
}
