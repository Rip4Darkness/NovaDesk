//! The volume of the speakers and of each app that is playing something.
use super::{shell, take};
use std::path::PathBuf;
use windows::{
    Win32::{
        Media::Audio::{Endpoints::{IAudioEndpointVolume, IAudioMeterInformation}, *},
        System::Com::*,
    },
    core::{Interface, Result},
};

fn speakers() -> Result<IMMDevice> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        all.GetDefaultAudioEndpoint(eRender, eMultimedia)
    }
}

fn mic() -> Result<IAudioEndpointVolume> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        all.GetDefaultAudioEndpoint(eCapture, eCommunications)?.Activate(CLSCTX_ALL, None)
    }
}

pub fn mic_muted() -> Result<bool> {
    Ok(unsafe { mic()?.GetMute()? }.as_bool())
}

pub fn mute_mic() -> Result<()> {
    unsafe { mic()?.SetMute(!mic_muted()?, std::ptr::null()) }
}

pub struct Channel {
    pub name: String,
    /// Out of 100.
    pub volume: f32,
    /// The program, for its icon. The speakers have none.
    pub path: Option<PathBuf>,
    /// Making sound right now.
    pub active: bool,
    /// What tells how loud it is. An app can have several streams.
    pub meters: Vec<IAudioMeterInformation>,
}

/// How loud the loudest of them is right now, from 0 to 1.
pub fn level(meters: &[IAudioMeterInformation]) -> f32 {
    meters.iter().filter_map(|m| unsafe { m.GetPeakValue() }.ok()).fold(0.0, f32::max)
}

/// The speakers come first.
pub fn list() -> Result<Vec<Channel>> {
    unsafe {
        let device = speakers()?;
        let main: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
        let mut out = vec![Channel { name: "Master".into(), volume: main.GetMasterVolumeLevelScalar()? * 100.0, path: None, active: true, meters: device.Activate(CLSCTX_ALL, None).into_iter().collect() }];
        each(&device, |name, session, volume| {
            let active = session.GetState()? == AudioSessionStateActive;
            let meter = session.cast::<IAudioMeterInformation>().ok();
            match out.iter_mut().find(|c| c.name == name) {
                Some(known) => {
                    known.active |= active;
                    known.meters.extend(meter);
                }
                None => out.push(Channel { name: name.into(), volume: volume.GetMasterVolume()? * 100.0, path: shell::app_path(session.GetProcessId()?), active, meters: meter.into_iter().collect() }),
            }
            Ok(())
        })?;
        Ok(out)
    }
}

pub fn set(name: &str, value: f32) -> Result<()> {
    let level = (value / 100.0).clamp(0.0, 1.0);
    unsafe {
        let device = speakers()?;
        if name == "Master" {
            return device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)?.SetMasterVolumeLevelScalar(level, std::ptr::null());
        }
        // An app can have several streams. They move together.
        each(&device, |found, _, volume| if found == name { volume.SetMasterVolume(level, std::ptr::null()) } else { Ok(()) })
    }
}

fn each(device: &IMMDevice, mut act: impl FnMut(&str, &IAudioSessionControl2, &ISimpleAudioVolume) -> Result<()>) -> Result<()> {
    unsafe {
        let sessions = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?.GetSessionEnumerator()?;
        for i in 0..sessions.GetCount()? {
            let session: IAudioSessionControl2 = sessions.GetSession(i)?.cast()?;
            if session.GetState()? == AudioSessionStateExpired || session.IsSystemSoundsSession().0 == 0 {
                continue;
            }
            let given = session.GetDisplayName().map(take).unwrap_or_default();
            let name = if given.is_empty() || given.starts_with('@') { shell::app_name(session.GetProcessId()?) } else { Some(given) };
            if let Some(name) = name {
                act(&name, &session, &session.cast()?)?;
            }
        }
        Ok(())
    }
}
