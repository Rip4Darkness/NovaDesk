#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
slint::include_modules!();
#[cfg(windows)]
mod app;
mod demo;
mod focus;
mod gauge;
mod keys;
#[cfg_attr(not(windows), allow(dead_code))]
mod looks;
mod recent;
mod lyrics;
mod settings;
mod steam;
mod tasks;
#[cfg(windows)]
mod update;
#[cfg(windows)]
mod win;

const NOTES: &str = include_str!(concat!("../release-notes/v", env!("CARGO_PKG_VERSION"), ".md"));
/// Beta builds are numbered from the release they build on, such as 1.0.0.012, which the workflow passes in.
const VERSION: &str = match option_env!("NOVA_VERSION") { Some(v) => v, None => env!("CARGO_PKG_VERSION") };

/// Release notes without their title and list marks.
fn plain(notes: &str) -> String {
    notes.lines().filter(|l| !l.starts_with('#')).map(|l| l.trim_start_matches("- ")).collect::<Vec<_>>().join("\n").trim().into()
}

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
            // The copy that Windows asked about. It does one job on Windhawk's settings and ends.
            Some("--looks") => {
                let done = args.next().and_then(|w| looks::Job::from_words(&w)).map_or(Err(win::looks::Trouble::Refused), |job| win::looks::run(&job));
                std::process::exit(done.err().map_or(0, |why| why as i32));
            }
            Some("--install") => report(update::install()),
            _ if !update::at_home() => report(update::set_up()),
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
