//! Gets Windhawk and its mods, so nobody has to visit a website. Only the administrator copy of Nova Desk runs this.
//! Mods are added the way Windhawk 1.7 does it itself: its own ready-made files, the same folders, the same registry
//! values. Windhawk 2 has a tool for it. Nothing of Windhawk comes with Nova Desk, it all comes from Windhawk's own places.

use super::looks::{MODS, Trouble, home, read, tool, write, write_number};
use crate::{looks::Setting, recipe::{self, Recipe}, update::fetch};
use sha2::{Digest, Sha256};
use std::{fs, os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command};

const SETUP: &str = "https://github.com/ramensoftware/windhawk/releases/download/v1.7.3/windhawk_setup.exe";
/// Raise it together with the version above.
const SETUP_SHA256: &str = "5116cc1703384aac88b8d7a3b57f172aea5da32b6df7355fb2f8247d23813c8f";
const CATALOGUE: &str = "https://mods.windhawk.net/mods";
const NO_WINDOW: u32 = 0x0800_0000;

/// Installs Windhawk without its windows, if it isn't there yet.
pub fn install() -> Result<(), Trouble> {
    if home().is_some() {
        return Ok(());
    }
    let setup = fetch(SETUP, |_| {}).map_err(|_| Trouble::NoWindhawk)?;
    if Sha256::digest(&setup).iter().map(|b| format!("{b:02x}")).collect::<String>() != SETUP_SHA256 {
        return Err(Trouble::NoWindhawk);
    }
    // Only an administrator can write here, so nothing can take the file's place before it runs.
    let folder = PathBuf::from(std::env::var_os("ProgramFiles").ok_or(Trouble::NoWindhawk)?).join("Nova Desk setup");
    let path = folder.join("windhawk_setup.exe");
    let ran = fs::create_dir_all(&folder).and_then(|_| fs::write(&path, setup)).and_then(|_| Command::new(&path).args(["/S", "/STANDARD"]).status());
    let _ = fs::remove_dir_all(&folder);
    if !ran.is_ok_and(|s| s.success()) || home().is_none() {
        return Err(Trouble::NoWindhawk);
    }
    // It does nothing if the setup already did this.
    let _ = Command::new("sc.exe").args(["start", "Windhawk"]).creation_flags(NO_WINDOW).status();
    Ok(())
}

/// Adds a mod, switched off. False if that didn't work.
pub fn add(id: &str) -> bool {
    if let Some(tool) = tool() {
        return Command::new(tool).args(["--json", "--quiet", "mod", "install", id]).creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success());
    }
    get(id).is_some()
}

fn get(id: &str) -> Option<()> {
    // The looks are made for these, and other PCs need other files.
    if read(r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment", "PROCESSOR_ARCHITECTURE")? != "AMD64" {
        return None;
    }
    let source = String::from_utf8(fetch(&format!("{CATALOGUE}/{id}.wh.cpp"), |_| {}).ok()?).ok()?;
    let recipe = recipe::read(&source).filter(|r| r.id == id)?;
    let libraries = kinds(&recipe).into_iter().map(|kind| Some((kind, fetch(&format!("{CATALOGUE}/{id}/{}_{kind}.dll", recipe.version), |_| {}).ok().filter(|l| l.starts_with(b"MZ"))?))).collect::<Option<Vec<_>>>()?;
    let data = PathBuf::from(std::env::var_os("ProgramData")?).join("Windhawk");
    place(&home()?, &data, &recipe, &source, &libraries)
}

/// Programs come in 32 and 64 bits, and a mod needs a file for each kind it is for.
fn kinds(recipe: &Recipe) -> Vec<&'static str> {
    let for_any = |names: &[&str]| recipe.architecture.is_empty() || recipe.architecture.iter().any(|a| names.contains(&a.as_str()));
    [("32", for_any(&["x86"])), ("64", for_any(&["x86-64", "amd64"]))].into_iter().filter_map(|(kind, wanted)| wanted.then_some(kind)).collect()
}

fn place(windhawk: &Path, data: &Path, recipe: &Recipe, source: &str, libraries: &[(&str, Vec<u8>)]) -> Option<()> {
    let (id, version) = (&recipe.id, &recipe.version);
    let sources = data.join("ModsSource");
    fs::create_dir_all(&sources).ok()?;
    // Windhawk ends the name with six digits, a new number each time.
    let number = 100_000 + std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.subsec_micros() % 900_000);
    let file = format!("{id}_{version}_{number}.dll");
    for (kind, library) in libraries {
        let mods = data.join(r"Engine\Mods").join(kind);
        fs::create_dir_all(&mods).ok()?;
        // What the mods themselves need to run. Windhawk puts these here the first time its window opens, under these names.
        let from = windhawk.join("Compiler").join(if *kind == "32" { "i686-w64-mingw32" } else { "x86_64-w64-mingw32" }).join("bin");
        for (name, to) in [("libc++.dll", "libc++.whl"), ("libunwind.dll", "libunwind.whl"), ("windhawk-mod-shim.dll", "windhawk-mod-shim.dll")] {
            if !mods.join(to).is_file() {
                fs::copy(from.join(name), mods.join(to)).ok()?;
            }
        }
        fs::write(mods.join(&file), library).ok()?;
    }
    fs::write(sources.join(format!("{id}.wh.cpp")), source).ok()?;
    // Windhawk's own list of what is installed. It tells the person about updates from it.
    let list = data.join("userprofile.json");
    let mut known: serde_json::Value = fs::read(&list).ok().and_then(|l| serde_json::from_slice(&l).ok()).filter(|l: &serde_json::Value| l.is_object()).unwrap_or_else(|| serde_json::json!({ "app": {} }));
    known["mods"][id.as_str()] = serde_json::json!({ "version": version });
    let _ = fs::write(list, serde_json::to_vec_pretty(&known).unwrap_or_default());
    let key = format!(r"{MODS}\{id}");
    for (name, value) in &recipe.settings {
        match value {
            Setting::Word(word) => write(&format!(r"{key}\Settings"), name, word),
            Setting::Number(n) => write_number(&format!(r"{key}\Settings"), name, *n),
        }.ok()?;
    }
    write_number(&key, "Disabled", 1).ok()?;
    for (name, list) in [("Include", &recipe.include), ("Exclude", &recipe.exclude), ("Architecture", &recipe.architecture)] {
        write(&key, name, &list.join("|")).ok()?;
    }
    write(&key, "Version", version).ok()?;
    // Last, because Windhawk takes the mod for installed from here on.
    write(&key, "LibraryFileName", &file).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mod_lands_where_windhawk_looks_for_it() {
        let at = std::env::temp_dir().join("nova-desk-mods");
        let _ = fs::remove_dir_all(&at);
        let (windhawk, data) = (at.join("app"), at.join("data"));
        let libraries = windhawk.join(r"Compiler\x86_64-w64-mingw32\bin");
        fs::create_dir_all(&libraries).unwrap();
        for name in ["libc++.dll", "libunwind.dll", "windhawk-mod-shim.dll"] { fs::write(libraries.join(name), name).unwrap(); }
        assert_eq!((kinds(&Recipe::default()), kinds(&Recipe { architecture: vec!["x86-64".into()], ..Default::default() })), (vec!["32", "64"], vec!["64"]));
        let recipe = Recipe { id: "nova-test".into(), version: "1.2".into(), include: vec!["a.exe".into(), "b.exe".into()], settings: vec![("Size".into(), Setting::Number(5))], ..Default::default() };
        // Without administrator rights the registry says no, and the mod then doesn't count as installed.
        let key = format!(r"{MODS}\nova-test");
        if place(&windhawk, &data, &recipe, "source", &[("64", b"MZ".to_vec())]).is_some() {
            let file = read(&key, "LibraryFileName").unwrap();
            assert!(data.join(r"Engine\Mods\64").join(file).is_file());
            assert_eq!(read(&key, "Include").as_deref(), Some("a.exe|b.exe"));
            let _ = unsafe { windows::Win32::System::Registry::RegDeleteTreeW(windows::Win32::System::Registry::HKEY_LOCAL_MACHINE, &windows::core::HSTRING::from(&key)) };
        } else {
            assert_eq!(read(&key, "LibraryFileName"), None);
        }
        assert!(data.join(r"Engine\Mods\64\libc++.whl").is_file() && data.join(r"ModsSource\nova-test.wh.cpp").is_file());
        let _ = fs::remove_dir_all(&at);
    }
}
