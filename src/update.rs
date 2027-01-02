//! Installing into the PC's own Documents\Nova-Desk, and updating from the project's GitHub releases.
//! There is one exe: run from anywhere else, it installs itself.
use crate::{VERSION, settings, win::{desktop, shell, system, wide}};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{cmp::Ordering, fs, path::{Path, PathBuf}, time::Duration};
use windows::{
    Foundation::Uri,
    Storage::Streams::DataReader,
    Web::Http::{Filters::{HttpBaseProtocolFilter, HttpCacheWriteBehavior}, HttpClient, HttpProgress},
        Win32::UI::Shell::{FOLDERID_Documents, FOLDERID_Profile, FOLDERID_Programs},
};

// Only the installers live there, so that the source can be private.
const RELEASES: &str = "https://api.github.com/repos/Rip4Darkness/NovaDesk-Downloads/releases?per_page=20";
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
    // Windows would keep what it fetched in a folder of its own, people's pictures too.
    let filter = HttpBaseProtocolFilter::new()?;
    filter.CacheControl()?.SetWriteBehavior(HttpCacheWriteBehavior::NoCache)?;
    let client = HttpClient::Create(&filter)?;
    client.DefaultRequestHeaders()?.UserAgent()?.TryParseAdd(&"NovaDesk".into())?;
    Ok(client)
}

/// `Ok(None)` means `current` is the newest version.
pub fn check(current: &str, beta: bool) -> Result<Option<Update>, String> {
    let list = (|| client()?.GetStringAsync(&Uri::CreateUri(&RELEASES.into())?)?.join())().map_err(|_| "Couldn't reach GitHub".to_string())?;
    Ok(newest(&list.to_string(), current, beta))
}

/// Downloads a file. `tell` hears how much has arrived, from 0 to 1.
pub fn fetch(url: &str, tell: impl Fn(f32) + Send + 'static) -> windows::core::Result<Vec<u8>> {
    let asked = client()?.GetBufferAsync(&Uri::CreateUri(&wide(url))?)?;
    asked.SetProgress(&windows_future::AsyncOperationProgressHandler::new(move |_, now: windows::core::Ref<HttpProgress>| {
        if let Some(now) = now.as_ref() && let Some(Ok(all)) = now.TotalBytesToReceive.as_ref().map(|t| t.Value()) {
            tell(now.BytesReceived as f32 / all.max(1) as f32);
        }
        Ok(())
    }))?;
    let buffer = asked.join()?;
    let mut bytes = vec![0; buffer.Length()? as usize];
    DataReader::FromBuffer(&buffer)?.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

/// Downloads the new version, checks it arrived whole, and hands over to it. The caller then quits.
/// `tell` hears how much has arrived, from 0 to 1.
pub fn install_update(update: &Update, tell: impl Fn(f32) + Send + 'static) -> Result<(), String> {
    let bytes = fetch(&update.url, tell).map_err(|_| "The download didn't finish")?;
    if Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect::<String>() != update.sha256 {
        return Err("The download was damaged, so it wasn't installed".into());
    }
    let setup = std::env::temp_dir().join(DOWNLOAD);
    fs::write(&setup, bytes).map_err(|_| "There's no room for the update")?;
    std::process::Command::new(setup).arg("--install").spawn().map_err(|_| "Windows blocked the update")?;
    Ok(())
}

/// Always the Documents folder on this PC, beside Jarvis. Windows' own "Documents" moves into OneDrive when that backs
/// it up, and a program doesn't belong in anyone's cloud, so never ask Windows for that one here.
pub fn home() -> Option<PathBuf> {
    Some(shell::known(&FOLDERID_Profile)?.join(r"Documents\Nova-Desk"))
}

/// Windows doesn't tell capitals apart in paths, and the folder was called nova-desk before.
fn is_home(folder: &Path) -> bool {
    home().is_some_and(|h| h.as_os_str().eq_ignore_ascii_case(folder))
}

/// Gives a folder from before its capitals. It only works while nothing in it is running.
fn capitals(home: &Path) {
    let (Some(parent), Some(name)) = (home.parent(), home.file_name()) else { return };
    for there in fs::read_dir(parent).into_iter().flatten().flatten() {
        if there.file_name() != name && there.file_name().eq_ignore_ascii_case(name) {
            // By way of another name, since a change of capitals alone may be ignored. The old version can take a moment to let go.
            let aside = home.with_extension("moving");
            if (0..10).any(|_| fs::rename(there.path(), &aside).is_ok() || { std::thread::sleep(Duration::from_millis(200)); false }) && fs::rename(&aside, home).is_err() {
                let _ = fs::rename(&aside, there.path());
            }
        }
    }
}

/// Where versions up to 0.9.0.023 went when Documents was in OneDrive, if one is still there.
pub fn cloud_copy() -> Option<PathBuf> {
    let old = shell::known(&FOLDERID_Documents)?.join("nova-desk");
    (!is_home(&old) && old.join("Nova Desk.exe").exists()).then_some(old)
}

/// Takes the copy out of OneDrive once the one on this PC is there. Only our own files go, and the folder only if nothing else is in it.
fn leave_cloud() {
    let Some(old) = cloud_copy().filter(|_| exe().is_some_and(|e| e.exists())) else { return };
    for end in ["old", "new", "exe"] {
        let _ = fs::remove_file(old.join("Nova Desk").with_extension(end));
    }
    // OneDrive marks folders as read-only, and Windows won't remove those.
    if let Ok(mut how) = fs::metadata(&old).map(|m| m.permissions()) {
        how.set_readonly(false);
        let _ = fs::set_permissions(&old, how);
    }
    let _ = fs::remove_dir(&old);
}

fn link() -> Option<PathBuf> {
    Some(shell::known(&FOLDERID_Programs)?.join("Nova Desk.lnk"))
}

/// What the installer offers for the version it can put on this PC.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Offer { Install, Update, Same, Older }

pub fn offer(there: Option<&str>, ours: &str) -> Offer {
    let Some(there) = there else { return Offer::Install };
    match order(there).cmp(&order(ours)) {
        Ordering::Less => Offer::Update,
        Ordering::Equal => Offer::Same,
        Ordering::Greater => Offer::Older,
    }
}

/// The version on this PC, if the program is really there.
pub fn installed() -> Option<String> {
    exe().filter(|e| e.exists()).or_else(cloud_copy)?;
    desktop::read(ENTRY, "DisplayVersion")
}

pub fn exe() -> Option<PathBuf> {
    Some(home()?.join("Nova Desk.exe"))
}

/// What `install` does, in order. It reports the number of each step as it starts.
pub const STEPS: [&str; 4] = ["Close the old version", "Copy the app", "Add it to the Start menu", "Open Nova Desk"];

/// Copies this exe into place and starts it from there.
pub fn install(tell: impl Fn(usize)) -> Result<(), String> {
    tell(0);
    let (home, me) = (home().ok_or("No Documents folder")?, std::env::current_exe().map_err(|e| e.to_string())?);
    let exe = home.join("Nova Desk.exe");
    if !system::close_running() {
        return Err("Nova Desk is still open. Quit it from the tray, then try again.".into());
    }
    tell(1);
    capitals(&home);
    fs::create_dir_all(&home).map_err(|e| e.to_string())?;
    swap(&me, &exe)?;
    tell(2);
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
    desktop::start_from(&exe);
    leave_cloud();
    tell(3);
    // Quietly, so that its settings don't open over the installer. The very first start still says welcome.
    std::process::Command::new(&exe).arg("--quiet").spawn().map_err(|e| e.to_string())?;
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

/// Takes away the program, shortcut, startup entry and the key to Discord. Settings stay unless they are deleted by hand.
pub fn uninstall() {
    system::close_running();
    desktop::start_with_windows(false);
    desktop::remove(ENTRY, None);
    for name in ["discord.key", "discord.log"] {
        let _ = fs::remove_file(settings::folder().join(name));
    }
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
    cfg!(debug_assertions) || me.parent().is_some_and(is_home)
}

pub fn clean_up() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(5));
        if let Some(home) = home() {
            // There are two if a build was put in place twice without a restart in between.
            let _ = fs::remove_file(home.join("Nova Desk.old"));
            let _ = fs::remove_file(home.join("Nova Desk.old2"));
        }
        leave_cloud();
        // A build can also be put in place by hand, without the installer.
        if std::env::current_exe().is_ok_and(|me| me.parent().is_some_and(is_home)) && installed().is_some_and(|v| v != VERSION) {
            desktop::write(ENTRY, "DisplayVersion", VERSION);
        }
        let _ = fs::remove_file(std::env::temp_dir().join(DOWNLOAD));
        let _ = fs::remove_file(settings::folder().join("settings.new"));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_installer_knows_what_to_offer() {
        assert_eq!(offer(None, "1.0.0"), Offer::Install);
        assert_eq!(offer(Some("1.0.0"), "1.0.0"), Offer::Same);
        assert_eq!(offer(Some("1.0.0"), "1.0.0.003"), Offer::Update);
        assert_eq!(offer(Some("1.1.0"), "1.0.0"), Offer::Older);
        assert_eq!(offer(Some("0.9.0.031"), "1.0.0"), Offer::Update);
    }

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
