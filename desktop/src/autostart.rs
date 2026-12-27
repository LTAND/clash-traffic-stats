use std::path::Path;

const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "ClashTrafficStats";
const LEGACY_VALUE_NAME: &str = "ClashTrafficStatsDesktop";

/// Returns true only when the registry Run command line points to `current_exe`.
pub fn command_matches_exe(reg_value: &str, current_exe: &Path) -> bool {
    let trimmed = reg_value.trim();
    if trimmed.is_empty() {
        return false;
    }
    let cmd_exe = if let Some(rest) = trimmed.strip_prefix('"') {
        match rest.split_once('"') {
            Some((quoted, _)) => quoted,
            None => return false,
        }
    } else {
        trimmed.split_whitespace().next().unwrap_or("")
    };
    if cmd_exe.is_empty() {
        return false;
    }
    let cur = current_exe.to_string_lossy();
    cmd_exe.eq_ignore_ascii_case(&cur)
}

#[cfg(windows)]
pub fn is_autostart_enabled() -> bool {
    use crate::single_instance::to_wide_null;
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_SZ,
    };

    let Ok(current_exe) = std::env::current_exe() else {
        return false;
    };

    let subkey = to_wide_null(RUN_SUBKEY);
    let val_name = to_wide_null(VALUE_NAME);
    let mut hkey: HKEY = std::ptr::null_mut();
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) }
        != ERROR_SUCCESS
    {
        return false;
    }

    let mut value_type: u32 = 0;
    let mut data_len: u32 = 0;
    let size_rc = unsafe {
        RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            std::ptr::null_mut(),
            &mut value_type,
            std::ptr::null_mut(),
            &mut data_len,
        )
    };
    if size_rc != ERROR_SUCCESS || value_type != REG_SZ || data_len < 4 {
        unsafe { RegCloseKey(hkey) };
        return false;
    }

    let u16_len = (data_len as usize).div_ceil(2);
    let mut buf = vec![0u16; u16_len];
    let mut actual_len = data_len;
    let read_rc = unsafe {
        RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            std::ptr::null_mut(),
            &mut value_type,
            buf.as_mut_ptr() as *mut u8,
            &mut actual_len,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if read_rc != ERROR_SUCCESS || value_type != REG_SZ {
        return false;
    }

    let valid_u16s = (actual_len as usize) / 2;
    buf.truncate(valid_u16s);
    while buf.last() == Some(&0) {
        buf.pop();
    }
    let decoded = String::from_utf16_lossy(&buf);
    command_matches_exe(&decoded, &current_exe)
}

#[cfg(windows)]
pub fn set_autostart(enabled: bool) -> Result<(), String> {
    use crate::single_instance::to_wide_null;
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
    };

    let subkey = to_wide_null(RUN_SUBKEY);
    let val_name = to_wide_null(VALUE_NAME);
    let legacy_name = to_wide_null(LEGACY_VALUE_NAME);
    let mut hkey: HKEY = std::ptr::null_mut();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            std::ptr::null(),
            &mut hkey,
            std::ptr::null_mut(),
        )
    };
    if status != ERROR_SUCCESS {
        return Err(format!("无法打开启动项注册表键 (错误码 {status})"));
    }

    let result = if enabled {
        let exe = std::env::current_exe().map_err(|e| format!("无法获取程序路径: {e}"))?;
        let cmd = format!("\"{}\" --minimized", exe.display());
        let wide_cmd = to_wide_null(&cmd);
        let byte_len = (wide_cmd.len() * std::mem::size_of::<u16>()) as u32;
        let rc = unsafe {
            RegSetValueExW(
                hkey,
                val_name.as_ptr(),
                0,
                REG_SZ,
                wide_cmd.as_ptr() as *const u8,
                byte_len,
            )
        };
        if rc == ERROR_SUCCESS {
            // Best-effort cleanup of legacy key name
            unsafe { RegDeleteValueW(hkey, legacy_name.as_ptr()) };
            Ok(())
        } else {
            Err(format!("写入开机自启失败 (错误码 {rc})"))
        }
    } else {
        let rc = unsafe { RegDeleteValueW(hkey, val_name.as_ptr()) };
        let rc_legacy = unsafe { RegDeleteValueW(hkey, legacy_name.as_ptr()) };
        let primary_ok = rc == ERROR_SUCCESS || rc == ERROR_FILE_NOT_FOUND;
        let legacy_ok = rc_legacy == ERROR_SUCCESS || rc_legacy == ERROR_FILE_NOT_FOUND;
        if primary_ok && legacy_ok {
            Ok(())
        } else {
            Err(format!("移除开机自启失败 (错误码 {rc})"))
        }
    };

    unsafe { RegCloseKey(hkey) };
    result
}

#[cfg(not(windows))]
pub fn is_autostart_enabled() -> bool {
    false
}

#[cfg(not(windows))]
pub fn set_autostart(_enabled: bool) -> Result<(), String> {
    Err("仅支持 Windows 开机自启".to_string())
}

pub fn toggle_autostart() -> Result<bool, String> {
    let next = !is_autostart_enabled();
    set_autostart(next)?;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_matches_exe_accepts_current_and_rejects_stale_paths() {
        let current = Path::new(r"C:\Apps\ClashTrafficStats\ClashTrafficStats.exe");

        assert!(command_matches_exe(
            r#""C:\Apps\ClashTrafficStats\ClashTrafficStats.exe" --minimized"#,
            current
        ));
        assert!(command_matches_exe(
            r#""c:\apps\clashtrafficstats\clashtrafficstats.exe" --minimized"#,
            current
        ));
        assert!(command_matches_exe(
            r#"C:\Apps\ClashTrafficStats\ClashTrafficStats.exe --minimized"#,
            current
        ));

        // Negative / stale / malformed values
        assert!(!command_matches_exe("", current));
        assert!(!command_matches_exe("   ", current));
        assert!(!command_matches_exe(
            r#""C:\OldFolder\ClashTrafficStats.exe" --minimized"#,
            current
        ));
        assert!(!command_matches_exe(
            r#""C:\Apps\ClashTrafficStats\ClashTrafficStats.exe"#,
            current
        ));
    }
}
