//! Hears from Windows when the volume, the microphone or the headphones change. Nothing is polled.
use crate::pills::{Device, Seen};
use std::sync::mpsc::{Receiver, Sender, channel};
use windows::{
    Win32::{
        Foundation::PROPERTYKEY,
        Media::Audio::{Endpoints::*, *},
        System::Com::{StructuredStorage::*, *},
    },
    core::{PCWSTR, Result, implement},
};

const HOME: PROPERTYKEY = PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0x8C7ED206_3F8A_4827_B3AB_AE9E1FAEFC6C), pid: 2 };

enum Told {
    Want(Want),
    /// The microphone (true) or the speakers changed: how loud, and if it is muted.
    Level(bool, f32, bool),
    /// Another microphone (true) or other speakers are the chosen ones now.
    Chosen(bool),
    Device(String, bool),
}

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Want {
    pub speakers: bool,
    pub mic: bool,
    pub headphones: bool,
}

pub struct Sounds(Sender<Told>);

impl Sounds {
    pub fn listen(seen: impl Fn(Seen) + Send + 'static) -> Sounds {
        let (send, receive) = channel();
        let own = send.clone();
        std::thread::spawn(move || run(receive, own, seen));
        Sounds(send)
    }

    pub fn set(&self, want: Want) {
        let _ = self.0.send(Told::Want(want));
    }
}

#[implement(IAudioEndpointVolumeCallback)]
struct LevelEar {
    mic: bool,
    tell: Sender<Told>,
}

impl IAudioEndpointVolumeCallback_Impl for LevelEar_Impl {
    fn OnNotify(&self, news: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        if let Some(news) = unsafe { news.as_ref() } {
            let _ = self.tell.send(Told::Level(self.mic, news.fMasterVolume, news.bMuted.as_bool()));
        }
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct DeviceEar(Sender<Told>);

impl IMMNotificationClient_Impl for DeviceEar_Impl {
    fn OnDeviceStateChanged(&self, id: &PCWSTR, state: DEVICE_STATE) -> Result<()> {
        if let Ok(id) = unsafe { id.to_string() } {
            let _ = self.0.send(Told::Device(id, state == DEVICE_STATE_ACTIVE));
        }
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        if (flow, role) == chosen(false) || (flow, role) == chosen(true) {
            let _ = self.0.send(Told::Chosen(flow == eCapture));
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

/// The same devices that `audio` sets.
fn chosen(mic: bool) -> (EDataFlow, ERole) {
    if mic { (eCapture, eCommunications) } else { (eRender, eMultimedia) }
}

/// One device that is being listened to, until this is dropped.
struct Ear {
    volume: IAudioEndpointVolume,
    ear: IAudioEndpointVolumeCallback,
    /// Out of 100, as people see it.
    level: f32,
    muted: bool,
}

impl Ear {
    fn new(all: &IMMDeviceEnumerator, mic: bool, tell: &Sender<Told>) -> Result<Ear> {
        unsafe {
            let (flow, role) = chosen(mic);
            let volume: IAudioEndpointVolume = all.GetDefaultAudioEndpoint(flow, role)?.Activate(CLSCTX_ALL, None)?;
            let ear: IAudioEndpointVolumeCallback = LevelEar { mic, tell: tell.clone() }.into();
            let (level, muted) = ((volume.GetMasterVolumeLevelScalar()? * 100.0).round(), volume.GetMute()?.as_bool());
            volume.RegisterControlChangeNotify(&ear)?;
            Ok(Ear { volume, ear, level, muted })
        }
    }
}

impl Drop for Ear {
    fn drop(&mut self) {
        unsafe {
            let _ = self.volume.UnregisterControlChangeNotify(&self.ear);
        }
    }
}

/// True if this is a pair that was plugged into the PC's own sound card. Every other kind is a device that `devices` sees.
fn jack(all: &IMMDeviceEnumerator, id: &str) -> Result<bool> {
    unsafe {
        let facts = all.GetDevice(&windows::core::HSTRING::from(id))?.OpenPropertyStore(STGM_READ)?;
        let shape = PropVariantToUInt32WithDefault(&facts.GetValue(&PKEY_AudioEndpoint_FormFactor)?, 0) as i32;
        // Headset microphones come with the same shape, but playing sound is what "{0.0.0" stands for in the id.
        if !(shape == Headphones.0 || shape == Headset.0) || !id.starts_with("{0.0.0") {
            return Ok(false);
        }
        // Windows' number for "this PC", which its own sound card belongs to.
        const OURS: &str = "{00000000-0000-0000-FFFF-FFFFFFFFFFFF}";
        Ok(PropVariantToStringAlloc(&facts.GetValue(&HOME)?).map(super::take).unwrap_or_default().eq_ignore_ascii_case(OURS))
    }
}

fn run(told: Receiver<Told>, tell: Sender<Told>, seen: impl Fn(Seen)) {
    let all: Result<IMMDeviceEnumerator> = unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
    };
    let Ok(all) = all else { return };
    let mut want = Want::default();
    let mut ears: [Option<Ear>; 2] = [None, None];
    let mut devices: Option<IMMNotificationClient> = None;
    while let Ok(news) = told.recv() {
        match news {
            Told::Want(new) => {
                want = new;
                for (mic, wanted) in [(false, want.speakers), (true, want.mic)] {
                    let ear = &mut ears[mic as usize];
                    if !wanted {
                        *ear = None;
                    } else if ear.is_none() {
                        *ear = Ear::new(&all, mic, &tell).ok();
                    }
                }
                let any = want != Want::default();
                if any && devices.is_none() {
                    let ear: IMMNotificationClient = DeviceEar(tell.clone()).into();
                    devices = unsafe { all.RegisterEndpointNotificationCallback(&ear) }.is_ok().then_some(ear);
                } else if !any && let Some(ear) = devices.take() {
                    let _ = unsafe { all.UnregisterEndpointNotificationCallback(&ear) };
                }
            }
            Told::Level(mic, level, muted) => {
                let Some(ear) = &mut ears[mic as usize] else { continue };
                let level = (level * 100.0).round();
                if std::mem::replace(&mut ear.muted, muted) != muted {
                    seen(if mic { Seen::Mic(!muted) } else { Seen::Sound(!muted) });
                } else if level != ear.level && !mic {
                    seen(Seen::Volume(level));
                }
                ear.level = level;
            }
            Told::Chosen(mic) => {
                if if mic { want.mic } else { want.speakers } {
                    ears[mic as usize] = Ear::new(&all, mic, &tell).ok();
                }
            }
            Told::Device(id, here) => {
                if want.headphones && jack(&all, &id).unwrap_or(false) {
                    seen(Seen::Device(Device { name: "Headphones".into(), kind: "head", on: here, ..Default::default() }));
                }
            }
        }
    }
}
