use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowsCapabilities {
    pub is_windows: bool,
    pub is_windows_11: bool,
    pub supports_mica: bool,
    pub system_dark_mode: bool,
    pub build_number: u32,
}

#[cfg(target_os = "windows")]
mod imp {
    use super::WindowsCapabilities;
    use std::ffi::c_void;
    use std::mem::size_of;
    use tracing::{debug, warn};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{
        DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWINDOWATTRIBUTE,
        DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWM_SYSTEMBACKDROP_TYPE, DWMSBT_MAINWINDOW, DWMSBT_NONE, DWMWCP_ROUND,
    };
    use windows::Win32::System::Registry::{
        RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
    };
    use windows::Win32::UI::Controls::MARGINS;

    fn read_registry_string(root: windows::Win32::System::Registry::HKEY, subkey: &str, value: &str) -> Option<String> {
        let subkey_w: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
        let value_w: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
        let mut buf = [0u16; 128];
        let mut size = (buf.len() * 2) as u32;
        unsafe {
            let status = RegGetValueW(
                root,
                PCWSTR(subkey_w.as_ptr()),
                PCWSTR(value_w.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr() as *mut c_void),
                Some(&mut size),
            );
            if status.is_ok() {
                let len = (size as usize / 2).saturating_sub(1);
                return Some(String::from_utf16_lossy(&buf[..len]));
            }
        }
        None
    }

    fn read_registry_dword(root: windows::Win32::System::Registry::HKEY, subkey: &str, value: &str) -> Option<u32> {
        let subkey_w: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
        let value_w: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
        let mut data: u32 = 0;
        let mut size = size_of::<u32>() as u32;
        unsafe {
            let status = RegGetValueW(
                root,
                PCWSTR(subkey_w.as_ptr()),
                PCWSTR(value_w.as_ptr()),
                RRF_RT_REG_DWORD,
                None,
                Some(&mut data as *mut u32 as *mut c_void),
                Some(&mut size),
            );
            if status.is_ok() {
                return Some(data);
            }
        }
        None
    }

    pub fn detect_windows_capabilities() -> WindowsCapabilities {
        let build_number = read_registry_string(
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
            "CurrentBuildNumber",
        )
        .and_then(|s| s.trim().parse::<u32>().ok())
        .unwrap_or(0);

        let apps_use_light = read_registry_dword(
            HKEY_CURRENT_USER,
            "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
            "AppsUseLightTheme",
        )
        .unwrap_or(0);

        WindowsCapabilities {
            is_windows: true,
            is_windows_11: build_number >= 22000,
            supports_mica: build_number >= 22621,
            system_dark_mode: apps_use_light == 0,
            build_number,
        }
    }

    pub fn apply_window_appearance(hwnd_raw: isize, dark: bool, mica: bool) {
        if hwnd_raw == 0 {
            return;
        }
        let hwnd = HWND(hwnd_raw as *mut c_void);
        let caps = detect_windows_capabilities();

        unsafe {
            // 1. Immersive dark mode for DWM frame, shadow, and Mica tint
            let dark_val: i32 = if dark { 1 } else { 0 };
            if let Err(err) = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark_val as *const i32 as *const c_void,
                size_of::<i32>() as u32,
            ) {
                warn!(error = %err, "Failed to set DWMWA_USE_IMMERSIVE_DARK_MODE");
            }

            // 2. Native Windows 11 rounded corners
            if caps.is_windows_11 {
                let corner = DWMWCP_ROUND;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    &corner as *const _ as *const c_void,
                    size_of::<i32>() as u32,
                );
            }

            // 3. System Mica backdrop (Windows 11 22H2+ build 22621+)
            if caps.supports_mica {
                let margins = if mica {
                    MARGINS {
                        cxLeftWidth: -1,
                        cxRightWidth: -1,
                        cyTopHeight: -1,
                        cyBottomHeight: -1,
                    }
                } else {
                    MARGINS {
                        cxLeftWidth: 0,
                        cxRightWidth: 0,
                        cyTopHeight: 0,
                        cyBottomHeight: 0,
                    }
                };
                let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

                let backdrop: DWM_SYSTEMBACKDROP_TYPE = if mica {
                    DWMSBT_MAINWINDOW
                } else {
                    DWMSBT_NONE
                };
                if let Err(err) = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    &backdrop as *const _ as *const c_void,
                    size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
                ) {
                    warn!(error = %err, "Failed to set DWMWA_SYSTEMBACKDROP_TYPE");
                } else {
                    debug!(dark, mica, "Applied Windows 11 DWM Mica appearance");
                }
            } else {
                // Keep unused import warning away on older Windows versions
                let _: DWMWINDOWATTRIBUTE = DWMWA_SYSTEMBACKDROP_TYPE;
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::WindowsCapabilities;

    pub fn detect_windows_capabilities() -> WindowsCapabilities {
        WindowsCapabilities {
            is_windows: false,
            is_windows_11: false,
            supports_mica: false,
            system_dark_mode: true,
            build_number: 0,
        }
    }

    pub fn apply_window_appearance(_hwnd_raw: isize, _dark: bool, _mica: bool) {}
}

pub use imp::{apply_window_appearance, detect_windows_capabilities};
