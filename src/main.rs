#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
slint::include_modules!();
#[cfg(windows)]
mod app;
#[cfg_attr(not(windows), allow(dead_code))]
mod bar;
mod board;
#[cfg_attr(not(windows), allow(dead_code))]
mod chats;
#[cfg_attr(not(windows), allow(dead_code))]
mod brands;
#[cfg_attr(not(windows), allow(dead_code))]
mod convert;
mod demo;
#[cfg_attr(not(windows), allow(dead_code))]
mod discord;
mod focus;
mod fonts;
mod gauge;
mod keys;
#[cfg_attr(not(windows), allow(dead_code))]
mod looks;
mod recipe;
mod pills;
mod recent;
mod lyrics;
mod settings;
mod shrink;
#[cfg(windows)]
mod setup;
#[cfg_attr(not(windows), allow(dead_code))]
mod spot;
#[cfg_attr(not(windows), allow(dead_code))]
mod spotify;
mod steam;
mod tasks;
#[cfg_attr(not(windows), allow(dead_code))]
mod tones;
#[cfg_attr(not(windows), allow(dead_code))]
mod track;
mod zones;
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
        win::crash::watch();
        unsafe {
            let _ = windows::Win32::System::Ole::OleInitialize(None);
        }
        // To see that a crash is written down.
        #[cfg(debug_assertions)]
        match first.as_deref() {
            Some("--panic") => panic!("on purpose"),
            Some("--fault") => unsafe { std::ptr::null_mut::<u8>().write_volatile(1) },
            _ => {}
        }
        match first.as_deref() {
            Some("--uninstall") => update::uninstall(),
            // The copy that Windows asked about. It does one job on Windhawk's settings and ends.
            Some("--looks") => {
                let done = args.next().and_then(|w| looks::Job::from_words(&w))
                    // Downloads are waited for, which a thread set up for windows can't do.
                    .and_then(|job| std::thread::spawn(move || win::looks::run(&job)).join().ok()).unwrap_or(Err(win::looks::Trouble::Refused));
                std::process::exit(done.err().map_or(0, |why| why as i32));
            }
            // Takes over from a running copy, which stays in view until this one is ready.
            Some("--restart") => return said(app::run(true, Some(app::Place::from_words(&args.next().unwrap_or_default())))),
            // The installer, which an update also uses. Then it starts by itself.
            // Writes down what every device says, to find out why one is missing.
            Some("--batteries") => {
                return std::fs::write(args.next().unwrap_or_else(|| "batteries.txt".into()), format!("{}\n{}", win::battery::report(), win::devices::report())).map_err(|e| e.to_string().into());
            }
            // Writes down what is heard while devices are switched on and off, and how fast.
            Some("--devices") => return win::devices::trial(std::path::Path::new(&args.next().unwrap_or_else(|| "devices.txt".into()))).map_err(|e| e.to_string().into()),
            // Records the main display for eight seconds and writes down how it went beside the video.
            Some("--record") => {
                let file = std::path::PathBuf::from(args.next().unwrap_or_else(|| "trial.mp4".into()));
                let said = win::record::trial(file.clone());
                return std::fs::write(file.with_extension("txt"), said).map_err(|e| e.to_string().into());
            }
            // Shows how a window is picked, and writes down if it was drawn.
            Some("--pick") => {
                return std::fs::write(args.next().unwrap_or_else(|| "pick.txt".into()), win::pick::trial()).map_err(|e| e.to_string().into());
            }
            Some("--install") => return said(setup::run(true)),
            _ if !update::at_home() || first.as_deref() == Some("--setup") => return said(setup::run(false)),
            other => return said(app::run(other == Some("--quiet"), None)),
        }
        Ok(())
    }
    #[cfg(not(windows))]
    Err("Nova Desk runs on Windows. Here, only --demo works.".into())
}


/// Tells the person too when something couldn't start.
#[cfg(windows)]
fn said(done: Result<(), slint::PlatformError>) -> Result<(), slint::PlatformError> {
    done.inspect_err(|e| win::crash::tell(&e.to_string()))
}
