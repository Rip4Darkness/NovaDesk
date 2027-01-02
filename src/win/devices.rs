//! Hears when any device connects or disconnects, and finds out how full its battery is. Windows reports what it knows
//! itself. Devices with a receiver of their own are heard through that. Nothing is polled.
use super::battery::{self, Battery};
use crate::{bar, pills::Device};
use std::{collections::{HashMap, HashSet}, sync::{OnceLock, mpsc::{Receiver, RecvTimeoutError, Sender, channel}}, time::{Duration, Instant}};
use windows_collections::IIterable;
use windows::{
    Devices::Enumeration::*,
    Foundation::{IPropertyValue, TypedEventHandler},
    Win32::{Devices::DeviceAndDriverInstallation::*, Foundation::HANDLE, System::{Threading::{CreateEventW, SetEvent}, WinRT::{RO_INIT_MULTITHREADED, RoInitialize}}},
    core::*,
};

/// Some devices go and come back at once while they start, which isn't worth telling.
const ARRIVES: Duration = Duration::from_millis(120);
const LEAVES: Duration = Duration::from_millis(450);
/// For this long, more that is learned about a device belongs to the pop-up about it.
const FRESH: Duration = Duration::from_secs(8);
/// Windows' list can lag behind the plug itself for this long.
const LAGS: Duration = Duration::from_secs(5);
/// When a device that spoke up is looked at. More than once, because it says so before it is done switching.
const LOOKS: [u64; 3] = [60, 600, 1600];
/// A device that never stops talking: after this many times in five minutes without any news, it is looked at less often.
const CHATTY: (usize, Duration) = (6, Duration::from_secs(20));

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
    /// A plug went in or out, as Windows' path for it. Comes long before Windows' list knows.
    Plug(String, bool),
    /// This one said something by itself.
    Stirred(u128),
    /// What one device said, or all of them.
    Looked(Option<u128>, Vec<Battery>),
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
    let has = |what: &str| kinds.iter().any(|k| k.starts_with(what));
    // Hubs are in docks and monitors, and come and go with what hangs on them. The unknown are plugs that failed to start.
    if name.to_lowercase().ends_with("hub") || has("Component.Hub") || name.starts_with("Unknown USB Device") {
        return None;
    }
    if has("Display") || has("PrintFax") || has("Multimedia") || has("Network") || has("Computer") {
        return None;
    }
    Some(match bar::kind(name) {
        "battery" if has("Audio.Headphone") || has("Communication.Headset") || has("Audio.Headset") => "head",
        "battery" if has("Input.Gaming") => "pad",
        "battery" if has("Input.Mouse") => "mouse",
        "battery" if has("Input.Keyboard") => "keys",
        "battery" if has("Communication.Phone") || has("Communication.Cell") => "phone",
        "battery" if has("Imaging") => "camera",
        "battery" if has("Audio") => "speaker",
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

/// Hears every USB plug the moment it goes in or out.
struct Ports(HCMNOTIFICATION, *mut Sender<Told>);

impl Ports {
    fn open(tell: &Sender<Told>) -> Ports {
        let own = Box::into_raw(Box::new(tell.clone()));
        let mut filter = CM_NOTIFY_FILTER { cbSize: size_of::<CM_NOTIFY_FILTER>() as u32, FilterType: CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE, ..Default::default() };
        filter.u.DeviceInterface.ClassGuid = battery::USB;
        let mut ports = HCMNOTIFICATION::default();
        let _ = unsafe { CM_Register_Notification(&filter, Some(own.cast_const().cast()), Some(plug), &mut ports) };
        Ports(ports, own)
    }
}

impl Drop for Ports {
    fn drop(&mut self) {
        unsafe {
            // Waits until nothing is being told any more.
            if !self.0.is_invalid() {
                let _ = CM_Unregister_Notification(self.0);
            }
            drop(Box::from_raw(self.1));
        }
    }
}

unsafe extern "system" fn plug(_: HCMNOTIFICATION, own: *const core::ffi::c_void, what: CM_NOTIFY_ACTION, event: *const CM_NOTIFY_EVENT_DATA, _: u32) -> u32 {
    let on = what == CM_NOTIFY_ACTION_DEVICEINTERFACEARRIVAL;
    if on || what == CM_NOTIFY_ACTION_DEVICEINTERFACEREMOVAL {
        unsafe {
            let path = PCWSTR((&raw const (*event).u.DeviceInterface.SymbolicLink).cast());
            let _ = (*own.cast::<Sender<Told>>()).send(Told::Plug(path.to_string().unwrap_or_default(), on));
        }
    }
    0
}

/// The thread that waits for a word from the devices themselves, how to end it, and who it doesn't listen to.
struct Ears(isize, HashSet<u128>);

impl Ears {
    fn open(tell: &Sender<Told>, not: HashSet<u128>) -> Ears {
        let stop = unsafe { CreateEventW(None, true, false, None) }.unwrap_or_default().0 as isize;
        let (send, skip) = (tell.clone(), not.iter().copied().collect::<Vec<_>>());
        std::thread::spawn(move || if stop != 0 && let Some(home) = battery::stir(HANDLE(stop as _), &skip) { let _ = send.send(Told::Stirred(home)); });
        Ears(stop, not)
    }
}

impl Drop for Ears {
    fn drop(&mut self) {
        // Never closed, because the thread can still be waiting for it. That is one small handle for each time.
        let _ = unsafe { SetEvent(HANDLE(self.0 as _)) };
    }
}

fn ask(tell: &Sender<Told>, who: Option<u128>) {
    let send = tell.clone();
    std::thread::spawn(move || { let _ = send.send(Told::Looked(who, who.map_or_else(battery::list, battery::list_one))); });
}

struct Known {
    name: String,
    kind: &'static str,
    here: bool,
}

fn run(told: Receiver<Told>, tell: Sender<Told>, heard: impl Fn(Heard)) {
    let mut watcher: Option<(DeviceWatcher, Ports)> = None;
    let mut settled = false;
    let mut known: HashMap<u128, Known> = HashMap::new();
    let mut plugs: HashMap<String, u128> = HashMap::new();
    // What the plugs said last.
    let mut sure: HashMap<u128, (bool, Instant)> = HashMap::new();
    // Changes that wait to see if they last.
    let mut waiting: HashMap<u128, Instant> = HashMap::new();
    // What the notch was told last about each device.
    let mut shown: HashMap<u128, (Device, Instant)> = HashMap::new();
    let mut full: Option<Vec<Battery>> = None;
    // When to ask which device, or all of them, and who is being asked.
    let mut looks: Vec<(Instant, Option<u128>)> = Vec::new();
    let mut asking: HashSet<Option<u128>> = HashSet::new();
    let mut stirs: HashMap<u128, Vec<Instant>> = HashMap::new();
    let (mut ears, mut turn) = (None::<Ears>, 0);
    loop {
        // One that is being asked is asked again after that, which its answer wakes us for.
        let next = waiting.values().copied().chain(looks.iter().filter(|l| !asking.contains(&l.1)).map(|l| l.0)).min();
        let news = match next {
            Some(at) => told.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => told.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let now = Instant::now();
        // A device that came or went, and whether it is there now.
        let mut moved = None;
        match news {
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(Told::Want(true)) if watcher.is_none() => {
                (settled, full) = (false, None);
                let ports = Ports::open(&tell);
                plugs = battery::plugged();
                watcher = watch(&tell).ok().map(|w| (w, ports));
                looks.extend(watcher.iter().map(|_| (now, None)));
            }
            Ok(Told::Want(false)) => {
                if let Some((old, _ports)) = watcher.take() {
                    let _ = old.Stop();
                }
                ears = None;
                known.clear();
                sure.clear();
                waiting.clear();
                looks.clear();
            }
            Ok(Told::Want(true)) => {}
            Ok(_) if watcher.is_none() => asking.clear(),
            Ok(Told::Plug(path, on)) => {
                let path = path.to_lowercase();
                let id = if on { battery::home(&path) } else { plugs.remove(&path).unwrap_or_else(|| battery::home(&path)) };
                note(|| format!("plug {on} {id:x}"));
                if on {
                    plugs.insert(path, id);
                }
                // A device can have more than one plug in Windows' eyes, such as a keyboard with a hub.
                if id != 0 && (on || !plugs.values().any(|p| *p == id)) {
                    sure.insert(id, (on, now));
                    // One that is new here is told by Windows' list, which has its name.
                    if let Some(k) = known.get_mut(&id).filter(|k| k.here != on) {
                        k.here = on;
                        moved = Some((id, on));
                    }
                }
            }
            Ok(Told::Here(id, name, kind, here)) => {
                let here = sure.get(&id).filter(|(_, at)| at.elapsed() < LAGS).map_or(here, |(on, _)| *on);
                let was = known.get(&id).is_some_and(|k| k.here);
                if was != here {
                    note(|| format!("list {here} {id:x} {name}"));
                    moved = Some((id, here));
                }
                known.insert(id, Known { name, kind, here });
            }
            Ok(Told::Gone(id)) => if let Some(k) = known.get_mut(&id).filter(|k| k.here) {
                note(|| format!("gone {id:x}"));
                k.here = false;
                moved = Some((id, false));
            },
            Ok(Told::Settled) => settled = true,
            Ok(Told::Stirred(home)) => {
                note(|| format!("stirred {home:x}"));
                ears = None;
                let before = stirs.entry(home).or_default();
                before.retain(|at| at.elapsed() < Duration::from_secs(300));
                before.push(now);
                if before.len() > CHATTY.0 {
                    looks.push((now + CHATTY.1, Some(home)));
                } else {
                    looks.extend(LOOKS.map(|ms| (now + Duration::from_millis(ms), Some(home))));
                }
            }
            Ok(Told::Looked(who, found)) => {
                asking.remove(&who);
                note(|| format!("looked {who:x?} {:?}", found.iter().map(|b| (&b.name, b.level, b.here)).collect::<Vec<_>>()));
                // The first look at all of them only learns what is there.
                if full.is_none() && who.is_some() {
                    continue;
                }
                let all = match who {
                    None => found.clone(),
                    Some(home) => full.iter().flatten().filter(|b| b.home != home).chain(&found).cloned().collect(),
                };
                if let Some(before) = full.replace(all.clone()) {
                    for b in &found {
                        let was = before.iter().any(|o| o.name == b.name && o.here);
                        if was != b.here {
                            stirs.remove(&b.home);
                        }
                        // One that Windows told about just now gets its battery, and its real name instead of its receiver's.
                        let recent = shown.get_mut(&b.home).filter(|s| b.home != 0 && s.1.elapsed() < FRESH && s.0.on && b.here);
                        if let Some((device, _)) = recent {
                            if device.level != Some(b.level) {
                                (device.name, device.kind, device.level) = (b.name.clone(), icon(b.kind), Some(b.level));
                                heard(Heard::Device(device.clone()));
                            }
                        } else if was != b.here && b.here && matches!(b.kind, "mouse" | "keys") && known.get(&b.home).is_some_and(|k| k.here) {
                            // Its receiver was there all along, so it only woke up.
                            note(|| format!("awake {}", b.name));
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
                heard(Heard::Batteries(all));
                // A new one can have more places to listen to than it had at first.
                if who.is_none() {
                    ears = None;
                }
            }
        }
        // Back before its leaving was told: nothing happened.
        if let Some((id, here)) = moved && settled && waiting.remove(&id).is_none() {
            waiting.insert(id, now + if here { ARRIVES } else { LEAVES });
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
            // A device needs a moment before it says how full it is. Bluetooth ones tell Windows, which only the look at all sees.
            if k.here {
                looks.extend([(now + Duration::from_millis(300), Some(id)), (now + Duration::from_millis(900), None), (now + Duration::from_millis(3000), None)]);
            }
            ears = None;
        }
        if watcher.is_some() {
            let due: HashSet<_> = looks.iter().filter(|(at, who)| *at <= now && !asking.contains(who)).map(|l| l.1).collect();
            looks.retain(|(at, who)| *at > now || !due.contains(who));
            for who in due {
                asking.insert(who);
                ask(&tell, who);
            }
        }
        // Those that will be looked at anyway aren't listened to until then.
        let skip: HashSet<u128> = looks.iter().map(|l| l.1).chain(asking.iter().copied()).flatten().collect();
        if watcher.is_some() && full.is_some() && ears.as_ref().is_none_or(|e| e.1 != skip) {
            ears = Some(Ears::open(&tell, skip));
        }
    }
}

static NOTES: OnceLock<Sender<String>> = OnceLock::new();

fn note(what: impl FnOnce() -> String) {
    if let Some(notes) = NOTES.get() {
        let _ = notes.send(what());
    }
}

/// Writes down for a minute and a half what is heard about devices, and when. Names and levels only.
pub fn trial(file: &std::path::Path) -> std::io::Result<()> {
    use std::io::Write;
    let (send, notes) = channel();
    let _ = NOTES.set(send);
    let (begun, mut file) = (Instant::now(), std::fs::File::create(file)?);
    let devices = Devices::listen(|heard| if let Heard::Device(d) = heard { note(|| format!("POP-UP {} {} {:?} {}", d.name, d.kind, d.level, if d.on { "connected" } else { "disconnected" })) });
    devices.set(true);
    while let Some(left) = Duration::from_secs(90).checked_sub(begun.elapsed()) {
        if let Ok(line) = notes.recv_timeout(left) {
            writeln!(file, "{:>7} {line}", begun.elapsed().as_millis())?;
        }
    }
    Ok(())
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
            ("[TV] Living room", &["Multimedia.ApplicationLauncher.DIAL"], None), ("USB2.0 Hub", &[], None), ("MB16AC", &["Component.Hub.USB"], None), ("USB Webcam", &["Audio", "Imaging.Webcam"], Some("camera")), ("Ultra Fit", &["Storage"], Some("disk")), ("Thing", &[], Some("plug")),
        ] {
            assert_eq!(sort(name, &kinds(groups)), icon, "{name}");
        }
        assert_eq!(number("{00000000-0000-0000-FFFF-FFFFFFFFFFFF}"), Some(0xffff_ffff_ffff_ffff));
    }
}
