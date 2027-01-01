//! Installing into Documents\nova-desk, and updating from the project's GitHub releases.
//! There is one exe: run from anywhere else, it installs itself.
use crate::{VERSION, settings, win::{desktop, shell, system, wide}};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{fs, path::{Path, PathBuf}, time::Duration};
use windows::{
    Foundation::Uri,
    Storage::Streams::DataReader,
    Web::Http::HttpClient,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize},
    Win32::UI::Shell::{FOLDERID_Documents, FOLDERID_Programs},
};

const RELEASES: &str = "https://api.github.com/repos/Rip4Darkness/NovaDesk/releases?per_page=20";
const DOWNLOAD: &str = "NovaDesk-Update.exe";
const ENTRY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\NovaDeskApp";

#[derive(Deserialize)]
struct Release { #[serde(default)] draft: bool, #[serde(default)] prerelease: bool, body: Option<String>, assets: Vec<Asset> }
#[derive(Deserialize)]
struct Asset { name: String, browser_download_url: String, digest: Option<String> }

#[derive(Clone, Debug, PartialEq)]
pub struct Update { pub version: String, pub notes: String, url: String, sha256: String }

/// Versions as numbers, so that they compare in the right order. A beta such as 1.0.0.012 comes after 1.0.0.
fn order(version: &str) -> Option<Vec<u32>> {
    let mut parts: Vec<u32> = version.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    matches!(parts.len(), 3 | 4).then(|| parts.resize(4, 0))?;
    Some(parts)
}

/// The version in an installer's name. The one without a version is the same program under a fixed link.
fn version_in(name: &str) -> Option<&str> {
    name.strip_prefix("NovaDesk-Setup-v")?.strip_suffix(".exe")
}

fn newest(list: &str, current: &str, beta: bool) -> Option<Update> {
    let current = order(current)?;
    let releases: Vec<Release> = serde_json::from_str(list).ok()?;
    releases.into_iter().filter(|r| !r.draft && (beta || !r.prerelease)).filter_map(|r| {
        let asset = r.assets.into_iter().find(|a| version_in(&a.name).is_some())?;
        let version = version_in(&asset.name)?.to_string();
        let rank = order(&version).filter(|o| *o > current)?;
        // Without a checksum there is no way to tell a good download from a bad one.
        let sha256 = asset.digest?.strip_prefix("sha256:")?.to_lowercase();
        Some((rank, Update { version, notes: r.body.unwrap_or_default(), url: asset.browser_download_url, sha256 }))
    }).max_by(|a, b| a.0.cmp(&b.0)).map(|(_, u)| u)
}

pub fn client() -> windows::core::Result<HttpClient> {
    let client = HttpClient::new()?;
    client.DefaultRequestHeaders()?.UserAgent()?.TryParseAdd(&"NovaDesk".into())?;
    Ok(client)
}

/// `Ok(None)` means `current` is the newest version.
pub fn check(current: &str, beta: bool) -> Result<Option<Update>, String> {
    let list = (|| client()?.GetStringAsync(&Uri::CreateUri(&RELEASES.into())?)?.join())().map_err(|_| "Couldn't reach GitHub".to_string())?;
    Ok(newest(&list.to_string(), current, beta))
}

/// Downloads the new version, checks it arrived whole, and hands over to it. The caller then quits.
pub fn install_update(update: &Update) -> Result<(), String> {
    let get = || -> windows::core::Result<Vec<u8>> {
        let buffer = client()?.GetBufferAsync(&Uri::CreateUri(&wide(&update.url))?)?.join()?;
        let mut bytes = vec![0; buffer.Length()? as usize];
        DataReader::FromBuffer(&buffer)?.ReadBytes(&mut bytes)?;
        Ok(bytes)
    };
    let bytes = get().map_err(|_| "The download didn't finish")?;
    if Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect::<String>() != update.sha256 {
        return Err("The download was damaged, so it wasn't installed".into());
    }
    let setup = std::env::temp_dir().join(DOWNLOAD);
    fs::write(&setup, bytes).map_err(|_| "There's no room for the update")?;
    std::process::Command::new(setup).arg("--install").spawn().map_err(|_| "Windows blocked the update")?;
    Ok(())
}

pub fn home() -> Option<PathBuf> {
    Some(shell::known(&FOLDERID_Documents)?.join("nova-desk"))
}

fn link() -> Option<PathBuf> {
    Some(shell::known(&FOLDERID_Programs)?.join("Nova Desk.lnk"))
}

/// What running an installer does. There is only ever one copy of Nova Desk, in Documents, whichever installer is run
/// and however often. An installer with a version in its name installs that version. The plain one gets the newest.
pub fn set_up() -> Result<(), String> {
    let exe = home().ok_or("No Documents folder")?.join("Nova Desk.exe");
    let there = exe.exists().then(|| desktop::read(ENTRY, "DisplayVersion")).flatten();
    let name = std::env::current_exe().ok().and_then(|e| Some(e.file_name()?.to_string_lossy().into_owned())).unwrap_or_default();
    // A browser may have added " (1)" to the name.
    let plain = !name.contains("-Setup-v");
    let ahead = there.as_deref().is_some_and(|v| if plain { order(v) >= order(VERSION) } else { order(v) == order(VERSION) });
    if plain {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        let have = there.as_deref().filter(|_| ahead).unwrap_or(VERSION);
        // Without internet, the version inside this installer is still a good one.
        if let Ok(Some(update)) = check(have, settings::load::<settings::Data>(&settings::folder().join("settings.json")).beta) && install_update(&update).is_ok() {
            return Ok(());
        }
    }
    if ahead {
        // Already there, so just open it.
        return std::process::Command::new(&exe).spawn().map(|_| ()).map_err(|e| e.to_string());
    }
    install()
}

/// Copies this exe into place and starts it from there.
pub fn install() -> Result<(), String> {
    let (home, me) = (home().ok_or("No Documents folder")?, std::env::current_exe().map_err(|e| e.to_string())?);
    let exe = home.join("Nova Desk.exe");
    system::close_running();
    fs::create_dir_all(&home).map_err(|e| e.to_string())?;
    swap(&me, &exe)?;
    if let Some(link) = link() {
        shell::shortcut(&link, &exe).map_err(|e| e.message())?;
    }
    let path = exe.display().to_string();
    for (name, value) in [
        ("DisplayName", "Nova Desk"), ("DisplayVersion", VERSION), ("DisplayIcon", &path),
        ("InstallLocation", &home.display().to_string()), ("UninstallString", &format!("\"{path}\" --uninstall")),
    ] {
        desktop::write(ENTRY, name, value);
    }
    std::process::Command::new(&exe).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// The old version may take a moment to close, and a running exe can be renamed but not replaced.
fn swap(from: &Path, to: &Path) -> Result<(), String> {
    let (fresh, old) = (to.with_extension("new"), to.with_extension("old"));
    fs::copy(from, &fresh).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(&old);
    if to.exists() {
        fs::rename(to, &old).map_err(|e| e.to_string())?;
    }
    if let Err(e) = fs::rename(&fresh, to) {
        let _ = fs::rename(&old, to);
        return Err(e.to_string());
    }
    Ok(())
}

/// Takes away the program, shortcut and startup entry. Settings stay unless they are deleted by hand.
pub fn uninstall() {
    system::close_running();
    desktop::start_with_windows(false);
    desktop::remove(ENTRY, None);
    if let Some(link) = link() {
        let _ = fs::remove_file(link);
    }
    // A running exe can't delete itself, so Windows' own shell does it a moment later. Only our own files go.
    if let Some(home) = home() {
        use std::os::windows::process::CommandExt;
        let files: String = ["exe", "old", "new"].iter().map(|e| format!(" & del /q \"{}\"", home.join("Nova Desk").with_extension(e).display())).collect();
        let _ = std::process::Command::new("cmd").raw_arg(format!("/d /c \"ping -n 3 127.0.0.1 >nul{files} & rmdir \"{}\"\"", home.display())).creation_flags(0x0800_0000).spawn();
    }
}

/// True when this exe is the installed one, or a build being tried out.
pub fn at_home() -> bool {
    let Ok(me) = std::env::current_exe() else { return true };
    cfg!(debug_assertions) || home().is_some_and(|h| me.parent() == Some(h.as_path()))
}

pub fn clean_up() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(5));
        if let Some(home) = home() {
            let _ = fs::remove_file(home.join("Nova Desk.old"));
        }
        let _ = fs::remove_file(std::env::temp_dir().join(DOWNLOAD));
        let _ = fs::remove_file(settings::folder().join("settings.new"));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, version: &str, beta: bool, digest: &str) -> String {
        let asset = |name: &str| format!(r#"{{"name":"{name}","browser_download_url":"https://x/{name}","digest":{digest}}}"#);
        format!(r#"{{"tag_name":"{tag}","prerelease":{beta},"body":"n","assets":[{},{}]}}"#, asset("NovaDesk-Setup.exe"), asset(&format!("NovaDesk-Setup-v{version}.exe")))
    }

    #[test]
    fn picks_the_right_release() {
        let good = "\"sha256:AB\"";
        let list = format!("[{},{},{},{}]", release("v1.2.0-beta", "1.1.0.003", true, good), release("v1.1.0", "1.1.0", false, good), release("v1.0.9", "1.0.9", false, good), release("v1.1.5", "1.1.5", false, "null"));
        let pick = |now, beta| newest(&list, now, beta).map(|u| u.version);
        assert_eq!(pick("1.0.0", false).as_deref(), Some("1.1.0"));
        assert_eq!(pick("1.0.0", true).as_deref(), Some("1.1.0.003"));
        assert_eq!(pick("1.1.0.003", true), None);
        assert_eq!(pick("1.1.0.002", true).as_deref(), Some("1.1.0.003"));
        assert_eq!(pick("1.1.0", false), None);
        assert_eq!(pick("1.2.0", true), None);
        assert_eq!(newest("oops", "1.0.0", false), None);
        assert_eq!(order("1.0"), None);
    }
}
