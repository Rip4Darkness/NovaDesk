//! Apps, files, icons and the folders Windows keeps them in.
use super::{Pixels, take, text, wide};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::Mutex};
use windows::{
    Win32::{
        Foundation::{CloseHandle, SIZE},
        Graphics::Gdi::*,
        Storage::FileSystem::*,
        System::{Com::*, Threading::*},
        UI::{Shell::{Common::COMDLG_FILTERSPEC, *}, WindowsAndMessaging::SW_SHOWNORMAL},
    },
    core::{GUID, HSTRING, Interface, PCWSTR, PWSTR, Result, w},
};

#[derive(Clone)]
pub struct Found {
    pub name: String,
    pub id: String,
    pub icon: Option<Pixels>,
}

/// Everything in the Start menu, by name.
pub fn apps() -> Result<Vec<Found>> {
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let all: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let mut out = Vec::new();
        loop {
            let (mut item, mut got) = ([None], 0);
            if all.Next(&mut item, Some(&mut got)).is_err() || got == 0 {
                break;
            }
            let Some(item) = &item[0] else { break };
            let (Ok(name), Ok(id)) = (item.GetDisplayName(SIGDN_NORMALDISPLAY).map(take), item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING).map(take)) else { continue };
            let small = name.to_lowercase();
            // The Start menu also holds links to websites, manuals and uninstallers.
            if id.contains("://") || ["uninstall", "readme", "release notes"].iter().any(|w| small.contains(w)) || small.ends_with(" help") {
                continue;
            }
            out.push(Found { name, id, icon: None });
        }
        out.sort_by_cached_key(|a| a.name.to_lowercase());
        out.dedup_by(|a, b| a.name == b.name);
        Ok(out)
    }
}

/// Best matches first: names that start with the words, then a word inside the name, then anywhere.
pub fn search<'a>(apps: &'a [Found], typed: &str) -> Vec<&'a Found> {
    let typed = typed.trim().to_lowercase();
    let mut hits: Vec<(u8, &Found)> = apps.iter().filter_map(|app| {
        let name = app.name.to_lowercase();
        let rank = if name.starts_with(&typed) { 0 } else if name.contains(&format!(" {typed}")) { 1 } else if name.contains(&typed) { 2 } else { return None };
        Some((rank, app))
    }).collect();
    hits.sort_by_key(|h| h.0);
    hits.into_iter().map(|h| h.1).collect()
}

pub fn app_icon(id: &str) -> Option<Pixels> {
    icon(format!("shell:AppsFolder\\{id}"), 64, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)
}

/// A preview of the file, or its type's icon.
pub fn file_icon(path: &Path) -> Option<Pixels> {
    icon(path, 128, SIIGBF_RESIZETOFIT)
}

fn icon(path: impl AsRef<std::ffi::OsStr>, size: i32, how: SIIGBF) -> Option<Pixels> {
    unsafe {
        let maker: IShellItemImageFactory = SHCreateItemFromParsingName(&wide(path), None).ok()?;
        let bitmap = maker.GetImage(SIZE { cx: size, cy: size }, how).ok()?;
        let out = pixels(bitmap);
        let _ = DeleteObject(bitmap.into());
        out
    }
}

unsafe fn pixels(bitmap: HBITMAP) -> Option<Pixels> {
    unsafe {
        let mut info = BITMAP::default();
        if GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some(&mut info as *mut _ as _)) == 0 {
            return None;
        }
        let (w, h) = (info.bmWidth, info.bmHeight.abs());
        let mut head = BITMAPINFO::default();
        head.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
        let mut out = Pixels::new(w as u32, h as u32);
        let screen = GetDC(None);
        let lines = GetDIBits(screen, bitmap, 0, h as u32, Some(out.make_mut_bytes().as_mut_ptr() as _), &mut head, DIB_RGB_COLORS);
        ReleaseDC(None, screen);
        if lines == 0 {
            return None;
        }
        let dots = out.make_mut_bytes();
        let solid = dots.as_chunks::<4>().0.iter().all(|p| p[3] == 0); // Some old icons have no transparency at all.
        for p in dots.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            if solid {
                p[3] = 255;
            }
        }
        Some(out)
    }
}

/// A PNG or JPEG, shrunk so it takes little memory. Solid, so premultiplying makes no difference.
pub fn picture(bytes: &[u8], most: u32) -> Option<Pixels> {
    let shrunk = image::load_from_memory(bytes).ok()?.thumbnail(most, most).to_rgba8();
    Some(Pixels::clone_from_slice(shrunk.as_raw(), shrunk.width(), shrunk.height()))
}

/// Opens an app, file, folder or web address the way a double-click would.
pub fn open(what: impl AsRef<std::ffi::OsStr>, with: &str) -> bool {
    unsafe { ShellExecuteW(None, w!("open"), &wide(what), &HSTRING::from(with), PCWSTR::null(), SW_SHOWNORMAL).0 as isize > 32 }
}

pub fn open_app(id: &str) -> bool {
    open(format!("shell:AppsFolder\\{id}"), "")
}

/// The name people know a running app by: its description, or its file name.
pub fn app_name(process: u32) -> Option<String> {
    static KNOWN: Mutex<Option<HashMap<PathBuf, String>>> = Mutex::new(None);
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let (mut path, mut size) = ([0u16; 1024], 1024);
        let done = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut size);
        let _ = CloseHandle(handle);
        done.ok()?;
        let path = PathBuf::from(text(&path));
        let mut known = KNOWN.lock().ok()?;
        let known = known.get_or_insert_default();
        if let Some(name) = known.get(&path) {
            return Some(name.clone());
        }
        let name = described(&path).or_else(|| Some(path.file_stem()?.to_string_lossy().into_owned()))?;
        known.insert(path, name.clone());
        Some(name)
    }
}

unsafe fn described(path: &Path) -> Option<String> {
    unsafe {
        let file = wide(path);
        let size = GetFileVersionInfoSizeW(&file, None);
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(&file, None, size, data.as_mut_ptr() as _).ok()?;
        let find = |what: &str| {
            let (mut at, mut len) = (std::ptr::null_mut(), 0);
            (VerQueryValueW(data.as_ptr() as _, &HSTRING::from(what), &mut at, &mut len).as_bool() && len > 0).then_some((at, len as usize))
        };
        let (at, _) = find("\\VarFileInfo\\Translation").filter(|f| f.1 >= 4)?;
        let (lang, page) = (*(at as *const u16), *(at as *const u16).add(1));
        let (at, len) = find(&format!("\\StringFileInfo\\{lang:04x}{page:04x}\\FileDescription"))?;
        Some(text(std::slice::from_raw_parts(at as *const u16, len)).trim().to_string()).filter(|n| !n.is_empty())
    }
}

pub fn known(id: &GUID) -> Option<PathBuf> {
    unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok().map(take).map(PathBuf::from) }
}

/// Asks where to save, or which file to open. Waits for the answer, so never call it on the interface thread.
pub fn ask_file(saving: bool) -> Option<PathBuf> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let pick = || -> Result<PathBuf> {
            let dialog: IFileDialog = if saving {
                CoCreateInstance::<_, IFileSaveDialog>(&FileSaveDialog, None, CLSCTX_ALL)?.cast()?
            } else {
                CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_ALL)?.cast()?
            };
            dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Nova Desk settings"), pszSpec: w!("*.json") }])?;
            dialog.SetDefaultExtension(w!("json"))?;
            if saving {
                dialog.SetFileName(w!("Nova Desk settings.json"))?;
            }
            dialog.Show(None)?;
            Ok(take(dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?).into())
        };
        let out = pick().ok();
        CoUninitialize();
        out
    }
}

pub fn shortcut(at: &Path, to: &Path) -> Result<()> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_ALL)?;
        link.SetPath(&wide(to))?;
        if let Some(folder) = to.parent() {
            link.SetWorkingDirectory(&wide(folder))?;
        }
        link.cast::<IPersistFile>()?.Save(&wide(at), true)
    }
}
