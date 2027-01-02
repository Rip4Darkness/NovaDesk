//! The sender's picture of a notification. Windows keeps what each app asked it to show in a database of its own, which
//! this only reads, one row at a time. Nobody promises that it stays the way it is, so anything odd just means no picture.
use super::{Pixels, shell};
use crate::{chats, update};
use std::{ffi::{CString, c_char, c_int, c_void}, path::PathBuf, ptr::{null, null_mut}, time::Duration};
use windows::{Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW}, core::{PCSTR, s, w}};

/// The picture of who sent this one. A slow download doesn't hold the message up.
pub fn face(id: u32, app: &str) -> Option<Pixels> {
    let ((tell, hear), app) = (std::sync::mpsc::channel(), app.to_string());
    std::thread::spawn(move || tell.send(find(id, &app)));
    hear.recv_timeout(Duration::from_millis(1500)).ok().flatten()
}

/// Windows writes the row a moment after it tells of the notification.
fn find(id: u32, app: &str) -> Option<Pixels> {
    let data = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    let toast = (0..8).find_map(|i| {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(100));
        }
        row(&data.join(r"Microsoft\Windows\Notifications\wpndatabase.db"), id)
    })?;
    let src = chats::face(&toast)?;
    let bytes = if src.starts_with("https://") { update::fetch(&src, |_| {}).ok()? } else { std::fs::read(chats::file(&src, app, &data)?).ok()? };
    shell::picture(&bytes, 128)
}

/// What the app gave Windows for this notification. Through the database engine that comes with Windows.
fn row(path: &std::path::Path, id: u32) -> Option<String> {
    type Db = *mut c_void;
    unsafe {
        // It stays loaded, so this is quick from the second time on.
        let engine = LoadLibraryExW(w!("winsqlite3.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        macro_rules! find { ($name:literal, $kind:ty) => { std::mem::transmute::<unsafe extern "system" fn() -> isize, $kind>(GetProcAddress(engine, s!($name) as PCSTR)?) } }
        let open = find!("sqlite3_open_v2", unsafe extern "system" fn(*const c_char, *mut Db, c_int, *const c_char) -> c_int);
        let close = find!("sqlite3_close", unsafe extern "system" fn(Db) -> c_int);
        let wait = find!("sqlite3_busy_timeout", unsafe extern "system" fn(Db, c_int) -> c_int);
        let prepare = find!("sqlite3_prepare_v2", unsafe extern "system" fn(Db, *const c_char, c_int, *mut Db, *mut *const c_char) -> c_int);
        let bind = find!("sqlite3_bind_int64", unsafe extern "system" fn(Db, c_int, i64) -> c_int);
        let step = find!("sqlite3_step", unsafe extern "system" fn(Db) -> c_int);
        let blob = find!("sqlite3_column_blob", unsafe extern "system" fn(Db, c_int) -> *const u8);
        let size = find!("sqlite3_column_bytes", unsafe extern "system" fn(Db, c_int) -> c_int);
        let finish = find!("sqlite3_finalize", unsafe extern "system" fn(Db) -> c_int);
        let (mut db, mut ask) = (null_mut(), null_mut());
        let mut out = None;
        // 1: only for reading.
        if open(CString::new(path.to_str()?).ok()?.as_ptr(), &mut db, 1, null()) == 0 {
            wait(db, 200);
            if prepare(db, c"SELECT Payload FROM Notification WHERE Id = ? AND Type = 'toast'".as_ptr(), -1, &mut ask, null_mut()) == 0 && bind(ask, 1, id as i64) == 0 && step(ask) == 100 {
                let (at, long) = (blob(ask, 0), size(ask, 0));
                if !at.is_null() && long > 0 {
                    out = Some(String::from_utf8_lossy(std::slice::from_raw_parts(at, long as usize)).into_owned());
                }
            }
            finish(ask);
        }
        close(db);
        out
    }
}
