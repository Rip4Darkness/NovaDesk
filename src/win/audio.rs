//! The volume of the speakers and of each app that is playing something.
use super::{shell, take};
use windows::{
    Win32::{
        Media::Audio::{Endpoints::IAudioEndpointVolume, *},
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

/// (name, volume out of 100). The speakers come first.
pub fn list() -> Result<Vec<(String, f32)>> {
    unsafe {
        let device = speakers()?;
        let main: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
        let mut out = vec![("Master".to_string(), main.GetMasterVolumeLevelScalar()? * 100.0)];
        each(&device, |name, volume| {
            if !out.iter().any(|(n, _)| n == name) && out.len() < 6 {
                out.push((name.into(), volume.GetMasterVolume()? * 100.0));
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
        each(&device, |found, volume| if found == name { volume.SetMasterVolume(level, std::ptr::null()) } else { Ok(()) })
    }
}

fn each(device: &IMMDevice, mut act: impl FnMut(&str, &ISimpleAudioVolume) -> Result<()>) -> Result<()> {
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
                act(&name, &session.cast()?)?;
            }
        }
        Ok(())
    }
}
