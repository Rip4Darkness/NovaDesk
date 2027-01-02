//! Reads and changes Windhawk's mods where Windhawk 1.7 and 2.0 both keep them: one registry key for each mod.
//! Changing them needs administrator rights, so that part runs in a second copy of Nova Desk that Windows asks about first.
use super::{text, wide};
use crate::looks::{DARK_ONLY, Job, LOOKS, Now, PIECES, Piece, Setting};
use serde::{Deserialize, Serialize};
use std::{os::windows::process::CommandExt, path::PathBuf, process::Command};
use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_CANCELLED, WIN32_ERROR},
        System::{Registry::*, Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject}},
        UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW},
    },
    core::{HSTRING, PCWSTR, w},
};

const MODS: &str = r"SOFTWARE\Windhawk\Engine\Mods";
/// How each mod was before Nova Desk first touched it. Only an administrator can write here.
const BEFORE: &str = r"SOFTWARE\NovaDesk\Before";

fn read(key: &str, name: &str) -> Option<String> {
    let (mut out, mut size) = ([0u16; 2048], 4096);
    unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(key), &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(out.as_mut_ptr() as _), Some(&mut size)).is_ok().then(|| text(&out)) }
}

fn number(key: &str, name: &str) -> Option<u32> {
    let (mut out, mut size) = (0u32, 4);
    unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(key), &HSTRING::from(name), RRF_RT_REG_DWORD, None, Some(&mut out as *mut _ as _), Some(&mut size)).is_ok().then_some(out) }
}

fn done(code: WIN32_ERROR) -> Result<(), Trouble> {
    code.ok().map_err(|_| Trouble::Refused)
}

fn write(key: &str, name: &str, value: &str) -> Result<(), Trouble> {
    let units: Vec<u16> = value.encode_utf16().chain([0]).collect();
    done(unsafe { RegSetKeyValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(key), &HSTRING::from(name), REG_SZ.0, Some(units.as_ptr() as _), units.len() as u32 * 2) })
}

fn write_number(key: &str, name: &str, value: u32) -> Result<(), Trouble> {
    done(unsafe { RegSetKeyValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(key), &HSTRING::from(name), REG_DWORD.0, Some(&value as *const _ as _), 4) })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trouble {
    /// The person said no when Windows asked.
    Declined = 1,
    /// Windhawk can't add mods by itself before version 2, or it couldn't reach its catalogue.
    SomeMissing,
    Refused,
}

/// Windhawk's folder, or None if it isn't installed on this PC.
fn home() -> Option<PathBuf> {
    let service = read(r"SYSTEM\CurrentControlSet\Services\Windhawk", "ImagePath").and_then(|p| Some(PathBuf::from(p.trim_start_matches('"').split('"').next()?).parent()?.to_path_buf()));
    let usual = std::env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join("Windhawk"));
    service.into_iter().chain(usual).find(|p| p.join("windhawk.exe").is_file())
}

/// The command line tool that comes with Windhawk 2, which can add mods.
fn tool() -> Option<PathBuf> {
    home().map(|h| h.join("windhawk-cli.exe")).filter(|t| t.is_file())
}

pub struct Found {
    pub windhawk: bool,
    pub can_add: bool,
    pub mods: Vec<Now>,
    /// The look that was applied last, unless it was the person's own.
    pub look: Option<usize>,
    /// Whether each mod was on before Nova Desk changed it. None if it never did.
    pub before: Vec<Option<bool>>,
}

fn now(id: &str, key: Option<&str>) -> Now {
    let place = format!(r"{MODS}\{id}");
    let installed = read(&place, "LibraryFileName").is_some_and(|f| !f.is_empty());
    Now {
        installed,
        on: installed && number(&place, "Disabled").unwrap_or(0) == 0,
        value: key.and_then(|k| read(&format!(r"{place}\Settings"), k)),
    }
}

pub fn look() -> Found {
    Found {
        windhawk: home().is_some(),
        can_add: tool().is_some(),
        look: read(BEFORE, "Look").and_then(|l| l.parse().ok()).filter(|l| *l < LOOKS.len()),
        before: PIECES.iter().map(|p| before(p.id).map(|b| b.on)).collect(),
        mods: PIECES.iter().map(|p| now(p.id, p.key())).collect(),
    }
}

pub fn open_windhawk() -> bool {
    home().is_some_and(|h| super::shell::open(h.join("windhawk.exe"), ""))
}

#[derive(Serialize, Deserialize)]
struct Before {
    on: bool,
    value: Option<String>,
    /// The piece's other settings, in the order `PIECES` has them.
    #[serde(default)]
    more: Vec<Option<Setting>>,
}

fn before(id: &str) -> Option<Before> {
    serde_json::from_str(&read(BEFORE, id)?).ok()
}

fn forget(id: &str) {
    let _ = unsafe { RegDeleteKeyValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(BEFORE), &HSTRING::from(id)) };
}

fn setting(settings: &str, key: &str) -> Option<Setting> {
    read(settings, key).map(|w| Setting::Word(w.into())).or_else(|| number(settings, key).map(Setting::Number))
}

fn more(piece: &Piece) -> Vec<Option<Setting>> {
    piece.more.iter().map(|(key, _)| setting(&format!(r"{MODS}\{}\Settings", piece.id), key)).collect()
}

/// Changes what differs, and tells Windhawk to read the mod's settings again if anything did.
fn set(piece: &Piece, value: Option<String>, extra: Vec<Option<Setting>>, on: bool) -> Result<(), Trouble> {
    let place = format!(r"{MODS}\{}", piece.id);
    let settings = format!(r"{place}\Settings");
    let mut changed = false;
    let all = piece.key().map(|k| (k, value.map(|v| Setting::Word(v.into())))).into_iter().chain(piece.more.iter().map(|m| m.0).zip(extra));
    for (key, value) in all.collect::<Vec<_>>() {
        if setting(&settings, key) == value {
            continue;
        }
        match value {
            Some(Setting::Word(word)) => write(&settings, key, &word)?,
            Some(Setting::Number(n)) => write_number(&settings, key, n)?,
            None => done(unsafe { RegDeleteKeyValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(&settings), &HSTRING::from(key)) })?,
        }
        changed = true;
    }
    if changed {
        // Windhawk reloads a mod's settings when this changes. It is the time in seconds, as Windhawk writes it.
        let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |t| t.as_secs());
        write_number(&place, "SettingsChangeTime", time as u32 & 0x7fff_ffff)?;
    }
    if now(piece.id, None).on != on {
        write_number(&place, "Disabled", !on as u32)?;
    }
    Ok(())
}

/// Keeps a mod out of Nova Desk itself, which draws its own windows. Windhawk has a list for that beside each mod's own,
/// and what the person put there stays.
fn keep_out(id: &str) -> Result<(), Trouble> {
    const US: &str = "Nova Desk.exe";
    let place = format!(r"{MODS}\{id}");
    let out = read(&place, "ExcludeCustom").unwrap_or_default();
    if out.split('|').any(|one| one.eq_ignore_ascii_case(US)) {
        return Ok(());
    }
    write(&place, "ExcludeCustom", &if out.is_empty() { US.into() } else { format!("{out}|{US}") })
}

/// Runs as administrator.
pub fn run(job: &Job) -> Result<(), Trouble> {
    let mut missing = false;
    for (piece, on) in PIECES.iter().zip(job.on) {
        let was = now(piece.id, piece.key());
        if !was.installed && !on {
            continue;
        }
        let (kept, extra) = (before(piece.id), more(piece));
        let ours: Vec<_> = piece.more.iter().map(|m| Some(m.1.clone())).collect();
        // Settings that didn't come from one of our looks are the person's own, so they are never thrown away.
        let own = !piece.is_ours(was.value.as_deref()) || (extra != ours && kept.as_ref().is_some_and(|k| k.more.len() == extra.len() && k.more != extra));
        let mine = if own { None } else { kept }.unwrap_or(Before { on: was.on, value: was.value.clone(), more: extra.clone() });
        let (value, extra) = match job.look {
            Some(look) => {
                write(BEFORE, piece.id, &serde_json::to_string(&mine).unwrap_or_default())?;
                if on { (piece.setting(look).map(|s| s.1.to_string()), if look == 0 { ours } else { mine.more }) } else { (was.value, extra) }
            }
            None => (mine.value, mine.more),
        };
        if !was.installed {
            let added = tool().is_some_and(|t| Command::new(t).args(["--json", "--quiet", "mod", "install", piece.id]).creation_flags(0x0800_0000).status().is_ok_and(|s| s.success()));
            if !added || !now(piece.id, None).installed {
                missing = true;
                forget(piece.id);
                continue;
            }
        }
        set(piece, value, if was.installed { extra } else { more(piece).into_iter().zip(extra).map(|(fresh, new)| new.or(fresh)).collect() }, on)?;
        if on && piece.id == PIECES[DARK_ONLY].id {
            keep_out(piece.id)?;
        }
        if job.look.is_none() {
            forget(piece.id);
        }
    }
    match job.look {
        Some(look) => write(BEFORE, "Look", &look.to_string())?,
        None => forget("Look"),
    }
    if missing { Err(Trouble::SomeMissing) } else { Ok(()) }
}

/// Starts the administrator copy and waits for it, so this must not be called on the interface thread.
pub fn ask(job: &Job) -> Result<(), Trouble> {
    let exe = wide(std::env::current_exe().map_err(|_| Trouble::Refused)?);
    let words = HSTRING::from(format!("--looks {}", job.words()));
    unsafe {
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS, lpVerb: w!("runas"),
            lpFile: PCWSTR(exe.as_ptr()), lpParameters: PCWSTR(words.as_ptr()), ..Default::default()
        };
        if let Err(e) = ShellExecuteExW(&mut info) {
            return Err(if e.code() == ERROR_CANCELLED.to_hresult() { Trouble::Declined } else { Trouble::Refused });
        }
        let mut code = Trouble::Refused as u32;
        WaitForSingleObject(info.hProcess, INFINITE);
        let _ = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        match code {
            0 => Ok(()),
            c if c == Trouble::SomeMissing as u32 => Err(Trouble::SomeMissing),
            _ => Err(Trouble::Refused),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nova_desk_is_added_to_the_ones_that_were_left_out() {
        let (id, place) = ("nova-desk-test", format!(r"{MODS}\nova-desk-test"));
        write(&place, "ExcludeCustom", "game.exe").unwrap();
        keep_out(id).unwrap();
        keep_out(id).unwrap();
        let out = read(&place, "ExcludeCustom");
        let _ = unsafe { RegDeleteTreeW(HKEY_LOCAL_MACHINE, &HSTRING::from(&place)) };
        assert_eq!(out.as_deref(), Some("game.exe|Nova Desk.exe"));
    }
}
