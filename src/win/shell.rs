//! Apps, files, icons and the folders Windows keeps them in.
use super::{Pixels, take, text, wide};
use crate::recent;
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, sync::Mutex};
use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_MORE_DATA, HWND, LPARAM, SIZE},
        Graphics::{Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute}, Gdi::*},
        Storage::FileSystem::*,
        System::{Com::*, Ole::{DROPEFFECT_COPY, DROPEFFECT_LINK, OleFlushClipboard, OleSetClipboard}, Registry::*, Threading::*},
        UI::{Shell::{Common::COMDLG_FILTERSPEC, *}, WindowsAndMessaging::{EnumWindows, GWL_EXSTYLE, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow, ShowWindow, WS_EX_TOOLWINDOW}},
    },
    core::{BOOL, GUID, HSTRING, Interface, PCWSTR, PWSTR, Result, w},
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

/// The programs that have a window open.
pub fn with_windows() -> HashSet<PathBuf> {
    unsafe extern "system" fn each(hwnd: HWND, found: LPARAM) -> BOOL {
        unsafe {
            if IsWindowVisible(hwnd).as_bool() && GetWindowTextLengthW(hwnd) > 0 {
                let mut process = 0;
                GetWindowThreadProcessId(hwnd, Some(&mut process));
                (*(found.0 as *mut HashSet<u32>)).insert(process);
            }
        }
        true.into()
    }
    let mut found = HashSet::<u32>::new();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut found as *mut _ as isize));
    }
    found.into_iter().filter_map(app_path).collect()
}

/// The programs with a window that isn't minimised, the one in front first. Their number goes where the id would.
pub fn running() -> Vec<Found> {
    unsafe extern "system" fn each(hwnd: HWND, found: LPARAM) -> BOOL {
        unsafe {
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
            if IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() && cloaked == 0 && GetWindowTextLengthW(hwnd) > 0 && GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0 {
                let mut process = 0;
                GetWindowThreadProcessId(hwnd, Some(&mut process));
                let found = &mut *(found.0 as *mut Vec<(u32, String)>);
                if process != std::process::id() && !found.iter().any(|f| f.0 == process) {
                    let mut title = [0u16; 128];
                    GetWindowTextW(hwnd, &mut title);
                    found.push((process, text(&title)));
                }
            }
        }
        true.into()
    }
    let mut found = Vec::<(u32, String)>::new();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut found as *mut _ as isize));
    }
    found.into_iter().filter_map(|(process, title)| {
        let path = app_path(process)?;
        let file = path.file_name()?.to_str()?.to_lowercase();
        // The desktop, and the frame around apps from the Store, which isn't the app itself.
        if file == "explorer.exe" || file == "applicationframehost.exe" || file.starts_with("discord") {
            return None;
        }
        // Every Java game has the name of Java itself.
        let name = if file.starts_with("java") { title } else { app_name(process)? };
        Some(Found { name, id: process.to_string(), icon: file_icon(&path) })
    }).take(5).collect()
}

/// Brings Discord's window to the front, or starts Discord if it has none.
pub fn show_discord() {
    unsafe extern "system" fn each(hwnd: HWND, found: LPARAM) -> BOOL {
        unsafe {
            let mut process = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut process));
            let is = IsWindowVisible(hwnd).as_bool() && GetWindowTextLengthW(hwnd) > 0 && GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0
                && app_path(process).is_some_and(|p| p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with("discord")));
            if is {
                *(found.0 as *mut HWND) = hwnd;
            }
            (!is).into()
        }
    }
    let mut found = HWND::default();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut found as *mut _ as isize));
        if found.is_invalid() {
            open("discord://", "");
        } else {
            if IsIconic(found).as_bool() {
                let _ = ShowWindow(found, SW_RESTORE);
            }
            let _ = SetForegroundWindow(found);
        }
    }
}

/// Apps and when they were last opened, from the list Windows keeps for its Start menu.
pub fn opened() -> Vec<(String, u64)> {
    let mut out = Vec::new();
    // Programs, and shortcuts to them.
    for list in ["{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}", "{F4E57C4B-2036-45F0-A9AB-443BCFE33D9F}"] {
        unsafe {
            let (mut key, place) = (HKEY::default(), format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist\{list}\Count"));
            if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(place), None, KEY_READ, &mut key).is_err() {
                continue;
            }
            for i in 0.. {
                let (mut name, mut length, mut data, mut size) = ([0u16; 1024], 1024, [0u8; 256], 256);
                let done = RegEnumValueW(key, i, Some(PWSTR(name.as_mut_ptr())), &mut length, None, None, Some(data.as_mut_ptr()), Some(&mut size));
                if done == ERROR_MORE_DATA {
                    continue;
                }
                if done.is_err() {
                    break;
                }
                if let Some(time) = recent::last_opened(&data[..size as usize]) {
                    out.push((recent::unscramble(&text(&name)), time));
                }
            }
            let _ = RegCloseKey(key);
        }
    }
    out
}

/// What other apps get when this file is pasted or dropped there.
fn parcel(path: &Path) -> Result<IDataObject> {
    unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&wide(path), None)?.BindToHandler(None, &BHID_DataObject) }
}

/// The same for several files at once.
fn parcels(paths: &[PathBuf]) -> Result<IDataObject> {
    unsafe {
        let ids: Vec<_> = paths.iter().map(|p| ILCreateFromPathW(&wide(p)).cast_const()).filter(|id| !id.is_null()).collect();
        let all = SHCreateShellItemArrayFromIDLists(&ids).and_then(|all| all.BindToHandler(None, &BHID_DataObject));
        ids.into_iter().for_each(|id| ILFree(Some(id)));
        all
    }
}

/// Puts the files themselves on the clipboard, to paste in a folder or a chat.
pub fn copy_files(paths: &[PathBuf]) -> bool {
    unsafe { parcels(paths).and_then(|p| { OleSetClipboard(&p)?; OleFlushClipboard() }).is_ok() }
}

/// Drags the file out of the notch. Returns once it is dropped or let go. The file itself never moves.
pub fn drag_file(path: &Path) {
    unsafe {
        if let Ok(parcel) = parcel(path) {
            // Without a source of our own, Windows uses its usual one.
            let _ = SHDoDragDrop(None, &parcel, None, DROPEFFECT_COPY | DROPEFFECT_LINK);
        }
    }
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

/// The icon in this picture, icon or program file.
pub fn icon_in(path: &str) -> Option<Pixels> {
    let path = path.strip_prefix("file:///").unwrap_or(path);
    std::fs::read(path).ok().and_then(|bytes| drawing(&bytes)).or_else(|| icon(path, 64, SIIGBF_BIGGERSIZEOK))
}

/// A PNG with see-through parts.
pub fn drawing(bytes: &[u8]) -> Option<Pixels> {
    let mut all = image::load_from_memory(bytes).ok()?.thumbnail(96, 96).to_rgba8();
    for p in all.pixels_mut() {
        let a = p.0[3] as u32;
        p.0[..3].iter_mut().for_each(|c| *c = (*c as u32 * a / 255) as u8);
    }
    Some(Pixels::clone_from_slice(all.as_raw(), all.width(), all.height()))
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

pub fn app_path(process: u32) -> Option<PathBuf> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let (mut path, mut size) = ([0u16; 1024], 1024);
        let done = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut size);
        let _ = CloseHandle(handle);
        done.ok()?;
        Some(text(&path).into())
    }
}

/// The name people know a running app by: its description, or its file name.
pub fn app_name(process: u32) -> Option<String> {
    static KNOWN: Mutex<Option<HashMap<PathBuf, String>>> = Mutex::new(None);
    unsafe {
        let path = app_path(process)?;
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
