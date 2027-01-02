//! Writes down why Nova Desk had to close, and says so if that happens while it opens. Without this it would be gone
//! without a word, because a program for windows has nowhere to print to.
use super::{desktop, text, wide};
use crate::{VERSION, settings};
use std::{fmt::Write, path::PathBuf, sync::{OnceLock, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant}};
use windows::{
    Win32::{
        Foundation::HMODULE,
        System::{Diagnostics::Debug::{EXCEPTION_POINTERS, SetUnhandledExceptionFilter}, LibraryLoader::*, ProcessStatus::EnumProcessModules, Threading::GetCurrentProcess},
        UI::WindowsAndMessaging::{MB_ICONERROR, MB_SETFOREGROUND, MessageBoxW},
    },
    core::{PCWSTR, w},
};

static BEGAN: OnceLock<Instant> = OnceLock::new();
/// Closing this soon counts as not opening.
const OPENING: Duration = Duration::from_secs(20);

pub fn file() -> PathBuf {
    settings::folder().join("crash.txt")
}

/// Call this before anything else.
pub fn watch() {
    let _ = BEGAN.set(Instant::now());
    std::panic::set_hook(Box::new(|why| tell(&why.to_string())));
    unsafe {
        SetUnhandledExceptionFilter(Some(fault));
    }
}

/// Mistakes inside Windows' own libraries, the graphics driver, or something another app put into this one.
unsafe extern "system" fn fault(about: *const EXCEPTION_POINTERS) -> i32 {
    unsafe {
        if let Some(record) = about.as_ref().and_then(|a| a.ExceptionRecord.as_ref()) {
            let (at, mut library) = (record.ExceptionAddress, HMODULE::default());
            let _ = GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, PCWSTR(at as _), &mut library);
            tell(&format!("code {:08x} in {} +{:x}", record.ExceptionCode.0, path(library).rsplit('\\').next().unwrap_or_default(), (at as usize).wrapping_sub(library.0 as usize)));
        }
    }
    // Windows' own report still gets written.
    0
}

fn path(library: HMODULE) -> String {
    let mut name = [0u16; 512];
    unsafe { GetModuleFileNameW(Some(library), &mut name) };
    text(&name)
}

/// What is loaded here that didn't come with Windows. Only the file names, since a folder can have someone's name in it.
fn guests() -> Vec<String> {
    let (mut all, mut size) = ([HMODULE::default(); 512], 0);
    let found = unsafe { EnumProcessModules(GetCurrentProcess(), all.as_mut_ptr(), size_of_val(&all) as u32, &mut size) };
    let count = if found.is_ok() { (size as usize / size_of::<HMODULE>()).min(all.len()) } else { 0 };
    // The first is Nova Desk itself.
    all[..count].iter().skip(1).map(|m| path(*m)).filter(|p| !p.to_lowercase().contains(r"\windows\")).filter_map(|p| p.rsplit('\\').next().map(Into::into)).collect()
}

/// Writes it down, and shows it if Nova Desk was only just opening.
pub fn tell(why: &str) {
    // The first one is the cause. Any other comes from that.
    static TOLD: AtomicBool = AtomicBool::new(false);
    if TOLD.swap(true, Ordering::Relaxed) {
        return;
    }
    let open = BEGAN.get().map(Instant::elapsed).unwrap_or_default();
    let windows = desktop::build();
    let mut said = String::new();
    let _ = write!(said, "Nova Desk {VERSION}, Windows build {windows}, {}\r\nOpen for {:.1} s\r\n\r\n{why}\r\n\r\nFrom other apps: {}\r\n", chrono::Local::now().format("%Y-%m-%d %H:%M"), open.as_secs_f32(), guests().join(", "));
    let file = file();
    let _ = std::fs::create_dir_all(settings::folder());
    let _ = std::fs::write(&file, said);
    if open < OPENING {
        let words = wide(format!("Nova Desk couldn't open.\n\n{}\n\nThe details are in\n{}", why.chars().take(400).collect::<String>(), file.display()));
        // On a thread of its own, so that the windows that were just being made hear nothing meanwhile.
        let _ = std::thread::Builder::new().spawn(move || unsafe { MessageBoxW(None, &words, w!("Nova Desk"), MB_ICONERROR | MB_SETFOREGROUND) }).map(|t| t.join());
    }
}
