//! Small settings Windows keeps in its registry, and whether Jarvis is running.
use super::{text, wide};
use sha2::{Digest, Sha256};
use windows::{
    Win32::{Foundation::*, System::{Pipes::WaitNamedPipeW, Registry::*}, UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSMICON}},
    core::{HSTRING, PCWSTR, w},
};

pub fn read(key: &str, name: &str) -> Option<String> {
    let (mut out, mut size) = ([0u16; 1024], 2048);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(out.as_mut_ptr() as _), Some(&mut size)).is_ok().then(|| text(&out)) }
}

pub fn write(key: &str, name: &str, value: &str) -> bool {
    let units: Vec<u16> = value.encode_utf16().chain([0]).collect();
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), REG_SZ.0, Some(units.as_ptr() as _), units.len() as u32 * 2).is_ok() }
}

pub fn remove(key: &str, name: Option<&str>) {
    unsafe {
        let _ = match name {
            Some(name) => RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name)),
            None => RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(key)),
        };
    }
}

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub fn start_with_windows(on: bool) {
    if !on {
        return remove(RUN, Some("NovaDesk"));
    }
    if let Ok(exe) = std::env::current_exe() {
        write(RUN, "NovaDesk", &format!("\"{}\" --quiet", exe.display()));
    }
}

/// Points starting with Windows, if it is on, at where the program is now.
pub fn start_from(exe: &std::path::Path) {
    if read(RUN, "NovaDesk").is_some() {
        write(RUN, "NovaDesk", &format!("\"{}\" --quiet", exe.display()));
    }
}

/// How many pixels wide the tray draws its icons.
pub fn tray_size() -> i32 {
    unsafe { GetSystemMetrics(SM_CXSMICON) }
}

pub fn steam() -> Option<std::path::PathBuf> {
    read(r"Software\Valve\Steam", "SteamPath").map(Into::into)
}

/// Jarvis keeps a pipe open for as long as it runs, named after this Windows account's Jarvis folder.
/// Asking whether the pipe exists doesn't connect to it, so Jarvis never notices.
pub fn jarvis_running() -> bool {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else { return false };
    let pipe = wide(format!(r"\\.\pipe\{}", jarvis_pipe(&local.to_string_lossy())));
    unsafe { WaitNamedPipeW(PCWSTR(pipe.as_ptr()), 1).as_bool() || GetLastError() != ERROR_FILE_NOT_FOUND }
}

/// Whether Jarvis has ever run here, which leaves its folder.
pub fn jarvis_installed() -> bool {
    std::env::var_os("LOCALAPPDATA").is_some_and(|local| std::path::Path::new(&local).join(r"Jarvis\UserData").is_dir())
}

fn jarvis_pipe(local: &str) -> String {
    let folder = format!(r"{}\Jarvis\UserData", local.trim_end_matches('\\')).replace('/', "\\").to_lowercase();
    let hash = Sha256::digest(folder.as_bytes());
    format!("Jarvis-{}", hash.iter().take(12).map(|b| format!("{b:02x}")).collect::<String>())
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_the_same_pipe_as_jarvis() {
        // From Python, the way Jarvis does it: sha256(str(Path(...)/'Jarvis/UserData').casefold().encode()).hexdigest()[:24]
        assert_eq!(super::jarvis_pipe(r"C:\Users\Someone\AppData\Local"), "Jarvis-0ec2d603a4fc6bebcd8f33c4");
    }
}

pub fn lock() {
    unsafe {
        let _ = windows::Win32::System::Shutdown::LockWorkStation();
    }
}

/// The same as pressing Win + D, so a second time brings everything back.
pub fn show_desktop() {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let key = |key, flags| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, dwFlags: flags, ..Default::default() } } };
    let up = KEYEVENTF_KEYUP;
    unsafe {
        SendInput(&[key(VK_LWIN, Default::default()), key(VK_D, Default::default()), key(VK_D, up), key(VK_LWIN, up)], size_of::<INPUT>() as i32);
    }
}

/// True while Windows shows apps in light mode.
pub fn light() -> bool {
    let (mut on, mut size) = (0u32, 4);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut on as *mut _ as _), Some(&mut size)).is_ok() && on != 0 }
}

/// Windows' build number, such as 26100.
pub fn build() -> String {
    let (mut out, mut size) = ([0u16; 32], 64);
    unsafe {
        let _ = RegGetValueW(HKEY_LOCAL_MACHINE, w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"), w!("CurrentBuild"), RRF_RT_REG_SZ, None, Some(out.as_mut_ptr() as _), Some(&mut size));
    }
    text(&out)
}

/// The first day of the week the person has set in Windows, counted from Sunday.
pub fn week_starts() -> usize {
    // Windows counts from Monday.
    read("Control Panel\\International", "iFirstDayOfWeek").and_then(|d| d.trim().parse::<usize>().ok()).map_or(0, |d| (d + 1) % 7)
}
