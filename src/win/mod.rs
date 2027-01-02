//! Everything that talks to Windows.
pub mod activity;
pub mod audio;
pub mod battery;
pub mod convert;
pub mod crash;
pub mod desktop;
pub mod devices;
pub mod discord;
pub mod frost;
pub mod keys;
pub mod looks;
pub mod media;
pub mod notices;
pub mod overlay;
pub mod pick;
pub mod record;
pub mod screens;
pub mod shell;
pub mod sounds;
pub mod system;
pub mod taskbar;
pub mod spotify;
pub mod toasts;
pub mod windhawk;
pub mod worker;

use windows::core::{HSTRING, PWSTR};

/// Text from a fixed buffer, up to its first zero.
pub fn text(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

/// Text that Windows allocated for the caller to free.
pub fn take(p: PWSTR) -> String {
    unsafe {
        let out = p.to_string().unwrap_or_default();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
        out
    }
}

pub fn wide(s: impl AsRef<std::ffi::OsStr>) -> HSTRING {
    HSTRING::from(s.as_ref())
}

/// An icon or picture on its way to the interface thread, which alone may make an Image from it.
pub type Pixels = slint::SharedPixelBuffer<slint::Rgba8Pixel>;
