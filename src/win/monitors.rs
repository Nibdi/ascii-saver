//! Monitor names on Windows. Windows calls monitors `\\.\DISPLAY1` and so on;
//! the readable name ("MAG341C OLED") comes from the display config API.

use std::collections::HashMap;

/// The id used in the config: the readable name when Windows has one, else
/// the GDI name like `\\.\DISPLAY1`.
pub fn monitor_id(gdi_name: &str, friendly: &HashMap<String, String>) -> String {
    match friendly.get(gdi_name).map(|n| n.trim()) {
        Some(n) if !n.is_empty() => n.to_string(),
        _ => gdi_name.to_string(),
    }
}

#[cfg(windows)]
fn wide_to_string(w: &[u16]) -> String {
    let end = w.iter().position(|&c| c == 0).unwrap_or(w.len());
    String::from_utf16_lossy(&w[..end])
}

/// Readable monitor names, keyed by GDI name (`\\.\DISPLAY1`).
#[cfg(windows)]
pub fn friendly_names() -> HashMap<String, String> {
    use windows_sys::Win32::Devices::Display::{
        DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig, DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
        DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
        DISPLAYCONFIG_TARGET_DEVICE_NAME, QDC_ONLY_ACTIVE_PATHS,
    };
    let mut out = HashMap::new();
    let (mut n_paths, mut n_modes) = (0u32, 0u32);
    // SAFETY: plain Win32 calls with buffers sized by GetDisplayConfigBufferSizes
    // and info structs whose header size and type are set before each call.
    unsafe {
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut n_paths, &mut n_modes) != 0 {
            return out;
        }
        let mut paths: Vec<DISPLAYCONFIG_PATH_INFO> = vec![std::mem::zeroed(); n_paths as usize];
        let mut modes: Vec<DISPLAYCONFIG_MODE_INFO> = vec![std::mem::zeroed(); n_modes as usize];
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut n_paths, paths.as_mut_ptr(), &mut n_modes, modes.as_mut_ptr(), std::ptr::null_mut())
            != 0
        {
            return out;
        }
        for path in &paths[..n_paths as usize] {
            let mut source: DISPLAYCONFIG_SOURCE_DEVICE_NAME = std::mem::zeroed();
            source.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            source.header.size = std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            source.header.adapterId = path.sourceInfo.adapterId;
            source.header.id = path.sourceInfo.id;
            let mut target: DISPLAYCONFIG_TARGET_DEVICE_NAME = std::mem::zeroed();
            target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            target.header.size = std::mem::size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            target.header.adapterId = path.targetInfo.adapterId;
            target.header.id = path.targetInfo.id;
            if DisplayConfigGetDeviceInfo(&mut source.header) == 0 && DisplayConfigGetDeviceInfo(&mut target.header) == 0 {
                out.insert(wide_to_string(&source.viewGdiDeviceName), wide_to_string(&target.monitorFriendlyDeviceName));
            }
        }
    }
    out
}

/// Connected monitors: id, short GDI name and current resolution.
#[cfg(windows)]
pub fn list() -> Result<Vec<crate::monitor::Monitor>, String> {
    use windows_sys::Win32::Foundation::{LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, EnumDisplaySettingsW, GetMonitorInfoW, DEVMODEW, ENUM_CURRENT_SETTINGS, HDC, HMONITOR, MONITORINFOEXW,
    };
    unsafe extern "system" fn collect(m: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> windows_sys::core::BOOL {
        // SAFETY: data is the &mut Vec passed below; info has cbSize set.
        unsafe {
            let names = &mut *(data as *mut Vec<String>);
            let mut info: MONITORINFOEXW = std::mem::zeroed();
            info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(m, &mut info.monitorInfo) != 0 {
                names.push(wide_to_string(&info.szDevice));
            }
        }
        1
    }
    let mut gdi: Vec<String> = Vec::new();
    // SAFETY: the callback only runs during this call and gets &mut gdi.
    let ok = unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(collect), &mut gdi as *mut _ as LPARAM) };
    if ok == 0 {
        return Err("could not list monitors".into());
    }
    let friendly = friendly_names();
    Ok(gdi
        .iter()
        .map(|g| {
            let wide: Vec<u16> = g.encode_utf16().chain(std::iter::once(0)).collect();
            // SAFETY: wide is NUL-terminated; dm has dmSize set.
            let (width, height) = unsafe {
                let mut dm: DEVMODEW = std::mem::zeroed();
                dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
                if EnumDisplaySettingsW(wide.as_ptr(), ENUM_CURRENT_SETTINGS, &mut dm) != 0 {
                    (dm.dmPelsWidth, dm.dmPelsHeight)
                } else {
                    (0, 0)
                }
            };
            crate::monitor::Monitor {
                id: monitor_id(g, &friendly),
                connector: g.trim_start_matches(r"\\.\").to_string(),
                width,
                height,
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> HashMap<String, String> {
        HashMap::from([
            (r"\\.\DISPLAY1".to_string(), "MAG341C OLED".to_string()),
            (r"\\.\DISPLAY2".to_string(), "  ".to_string()),
        ])
    }

    #[test]
    fn friendly_name_used() {
        assert_eq!(monitor_id(r"\\.\DISPLAY1", &names()), "MAG341C OLED");
    }

    #[test]
    fn empty_friendly_falls_back() {
        assert_eq!(monitor_id(r"\\.\DISPLAY2", &names()), r"\\.\DISPLAY2");
    }

    #[test]
    fn unknown_falls_back() {
        assert_eq!(monitor_id(r"\\.\DISPLAY9", &names()), r"\\.\DISPLAY9");
    }
}
