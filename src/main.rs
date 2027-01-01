#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
slint::include_modules!();
#[cfg(windows)]
mod app;
mod demo;
mod focus;
mod keys;
mod settings;
mod steam;
mod tasks;
#[cfg(windows)]
mod update;
#[cfg(windows)]
mod win;

const NOTES: &str = include_str!("../release-notes/latest.md");

fn main() -> Result<(), slint::PlatformError> {
    let mut args = std::env::args().skip(1);
    let first = args.next();
    if first.as_deref() == Some("--demo") {
        let folder = args.next().unwrap_or_else(|| "shots".into()).into();
        return demo::run(folder, args.collect());
    }
    #[cfg(windows)]
    {
        unsafe {
            let _ = windows::Win32::System::Ole::OleInitialize(None);
        }
        match first.as_deref() {
            Some("--uninstall") => update::uninstall(),
            Some("--install") => report(update::install()),
            _ if !update::at_home() => report(update::install()),
            other => return app::run(other == Some("--quiet")),
        }
        Ok(())
    }
    #[cfg(not(windows))]
    Err("Nova Desk runs on Windows. Here, only --demo works.".into())
}

#[cfg(windows)]
fn report(done: Result<(), String>) {
    use windows::{Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW}, core::{HSTRING, w}};
    if let Err(why) = done {
        unsafe {
            MessageBoxW(None, &HSTRING::from(format!("Nova Desk couldn't be installed: {why}")), w!("Nova Desk"), MB_ICONERROR);
        }
    }
}
