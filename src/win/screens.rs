//! The displays this PC has, with the names their makers gave them.
use super::text;
use windows::{
    Win32::{
        Devices::Display::*,
        Foundation::{LPARAM, RECT},
        Graphics::Gdi::*,
        UI::{HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI}, WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CXVIRTUALSCREEN, SM_CYSCREEN, SM_CYVIRTUALSCREEN}},
    },
    core::BOOL,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    /// Stays the same when displays are unplugged and plugged back in.
    pub id: String,
    pub name: String,
    pub area: RECT,
    pub scale: f32,
    pub main: bool,
}

/// The size of the main display and of all of them together. Quick to ask, to see if anything changed.
pub fn size() -> [i32; 4] {
    [SM_CXSCREEN, SM_CYSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|what| unsafe { GetSystemMetrics(what) })
}

/// From left to right, as they stand on the desk.
pub fn list() -> Vec<Screen> {
    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        unsafe { (*(out.0 as *mut Vec<HMONITOR>)).push(monitor) };
        true.into()
    }
    let mut found: Vec<HMONITOR> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut found as *mut _ as isize));
    }
    let names = names();
    let mut out: Vec<Screen> = found.into_iter().filter_map(|monitor| unsafe {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if !GetMonitorInfoW(monitor, &mut info as *mut _ as *mut MONITORINFO).as_bool() {
            return None;
        }
        let (mut dpi, mut other) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut other);
        let source = text(&info.szDevice);
        let (id, name) = names.iter().find(|n| n.0 == source).map(|n| (n.1.clone(), n.2.clone())).unwrap_or((source, String::new()));
        Some(Screen { id, name, area: info.monitorInfo.rcMonitor, scale: dpi as f32 / 96.0, main: info.monitorInfo.dwFlags & 1 != 0 })
    }).collect();
    out.sort_by_key(|s| (s.area.left, s.area.top));
    for (i, screen) in out.iter_mut().enumerate() {
        if screen.name.is_empty() {
            screen.name = format!("Display {}", i + 1);
        }
    }
    out
}

/// (Windows' short-lived name, lasting id, name to show)
fn names() -> Vec<(String, String, String)> {
    unsafe {
        let (mut paths, mut modes) = (0, 0);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes).is_err() {
            return Vec::new();
        }
        let mut path = vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize];
        let mut mode = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut paths, path.as_mut_ptr(), &mut modes, mode.as_mut_ptr(), None).is_err() {
            return Vec::new();
        }
        path.truncate(paths as usize);
        path.iter().filter_map(|p| {
            let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            source.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, size: size_of_val(&source) as u32, adapterId: p.sourceInfo.adapterId, id: p.sourceInfo.id };
            let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            target.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, size: size_of_val(&target) as u32, adapterId: p.targetInfo.adapterId, id: p.targetInfo.id };
            if DisplayConfigGetDeviceInfo(&mut source.header) != 0 || DisplayConfigGetDeviceInfo(&mut target.header) != 0 {
                return None;
            }
            let mut name = text(&target.monitorFriendlyDeviceName);
            if name.is_empty() && target.outputTechnology.0 as u32 & 0x8000_0000 != 0 {
                name = "Built-in display".into();
            }
            Some((text(&source.viewGdiDeviceName), text(&target.monitorDevicePath), name))
        }).collect()
    }
}
