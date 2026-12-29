#[cfg(any(test, target_os = "macos", target_os = "linux", windows))]
use std::path::Path;

#[cfg(any(test, target_os = "macos"))]
use crate::platform::{xml_escape, xml_unescape};

#[cfg(windows)]
const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
#[cfg(windows)]
const VALUE_NAME: &str = "ClashTrafficStats";
#[cfg(windows)]
const LEGACY_VALUE_NAME: &str = "ClashTrafficStatsDesktop";
#[cfg(any(test, target_os = "macos"))]
const MACOS_AGENT_LABEL: &str = "io.github.ltand.clash-traffic-stats";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutostartError {
    #[cfg(unix)]
    HomeDirUnavailable,
    ExePathUnavailable(String),
    #[cfg(windows)]
    RegistryOpen(u32),
    #[cfg(windows)]
    RegistryWrite(u32),
    #[cfg(windows)]
    RegistryDelete(u32),
    #[cfg(unix)]
    IoCreateDir(String),
    #[cfg(unix)]
    IoWrite(String),
    #[cfg(unix)]
    IoRemove(String),
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    UnsupportedPlatform,
}

#[cfg(any(test, target_os = "macos"))]
pub fn build_macos_launch_agent_plist(exe: &Path) -> String {
    let exe_esc = xml_escape(&exe.to_string_lossy());
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{MACOS_AGENT_LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{exe_esc}</string>
        <string>--minimized</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
</dict>
</plist>
"#
    )
}

#[cfg(any(test, target_os = "macos"))]
pub fn plist_matches_exe(plist_xml: &str, current_exe: &Path) -> bool {
    let Some(run_idx) = plist_xml.find("<key>RunAtLoad</key>") else {
        return false;
    };
    let after_run = plist_xml[run_idx + "<key>RunAtLoad</key>".len()..].trim_start();
    if !after_run.starts_with("<true/>") {
        return false;
    }
    let Some(args_idx) = plist_xml.find("<key>ProgramArguments</key>") else {
        return false;
    };
    let after_args = &plist_xml[args_idx + "<key>ProgramArguments</key>".len()..];
    let Some(arr_start) = after_args.find("<array>") else {
        return false;
    };
    let Some(arr_end) = after_args[arr_start..].find("</array>") else {
        return false;
    };
    let arr_body = &after_args[arr_start + "<array>".len()..arr_start + arr_end];
    let mut values = Vec::new();
    let mut cursor = arr_body;
    while let Some(s_start) = cursor.find("<string>") {
        let rest = &cursor[s_start + "<string>".len()..];
        let Some(s_end) = rest.find("</string>") else {
            return false;
        };
        values.push(xml_unescape(rest[..s_end].trim()));
        cursor = &rest[s_end + "</string>".len()..];
    }
    let cur = current_exe.to_string_lossy();
    values.first().map(String::as_str) == Some(cur.as_ref())
        && values.iter().any(|v| v == "--minimized")
}

#[cfg(any(test, target_os = "linux"))]
fn escape_desktop_exec_arg(raw: &str) -> String {
    if !raw.contains([' ', '\t', '"', '\\', '$', '`']) {
        return raw.to_string();
    }
    let mut out = String::with_capacity(raw.len() + 2);
    out.push('"');
    for ch in raw.chars() {
        if matches!(ch, '"' | '\\' | '$' | '`') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('"');
    out
}

#[cfg(any(test, target_os = "linux"))]
pub fn build_linux_desktop_entry(exe: &Path) -> String {
    let exec_path = escape_desktop_exec_arg(&exe.to_string_lossy());
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Clash Traffic Stats\n\
         Name[zh_CN]=Clash 流量统计\n\
         Exec={exec_path} --minimized\n\
         Icon=clash-traffic-stats\n\
         Terminal=false\n\
         X-GNOME-Autostart-enabled=true\n"
    )
}

#[cfg(any(test, target_os = "linux"))]
pub fn desktop_entry_matches_exe(content: &str, current_exe: &Path) -> bool {
    let mut exec_line: Option<&str> = None;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("Hidden=true")
            || trimmed.eq_ignore_ascii_case("X-GNOME-Autostart-enabled=false")
        {
            return false;
        }
        if let Some(rest) = trimmed.strip_prefix("Exec=") {
            exec_line = Some(rest.trim());
        }
    }
    let Some(exec) = exec_line else {
        return false;
    };
    let (exe_part, args_part) = if let Some(rest) = exec.strip_prefix('"') {
        let mut unescaped = String::new();
        let mut chars = rest.char_indices();
        let mut end_idx = None;
        while let Some((idx, ch)) = chars.next() {
            if ch == '\\' {
                if let Some((_, next_ch)) = chars.next() {
                    unescaped.push(next_ch);
                }
            } else if ch == '"' {
                end_idx = Some(idx + 1);
                break;
            } else {
                unescaped.push(ch);
            }
        }
        let Some(end) = end_idx else {
            return false;
        };
        (unescaped, &rest[end..])
    } else {
        match exec.split_once(char::is_whitespace) {
            Some((head, tail)) => (head.to_string(), tail),
            None => (exec.to_string(), ""),
        }
    };
    exe_part == current_exe.to_string_lossy().as_ref()
        && args_part.split_whitespace().any(|tok| tok == "--minimized")
}

/// Returns true only when the registry Run command line points to `current_exe`.
#[cfg(any(test, windows))]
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
    use crate::platform::windows::to_wide_null;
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
pub fn set_autostart(enabled: bool) -> Result<(), AutostartError> {
    use crate::platform::windows::to_wide_null;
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
        return Err(AutostartError::RegistryOpen(status));
    }

    let result = if enabled {
        let exe = std::env::current_exe()
            .map_err(|e| AutostartError::ExePathUnavailable(e.to_string()))?;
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
            unsafe { RegDeleteValueW(hkey, legacy_name.as_ptr()) };
            Ok(())
        } else {
            Err(AutostartError::RegistryWrite(rc))
        }
    } else {
        let rc = unsafe { RegDeleteValueW(hkey, val_name.as_ptr()) };
        let rc_legacy = unsafe { RegDeleteValueW(hkey, legacy_name.as_ptr()) };
        let primary_ok = rc == ERROR_SUCCESS || rc == ERROR_FILE_NOT_FOUND;
        let legacy_ok = rc_legacy == ERROR_SUCCESS || rc_legacy == ERROR_FILE_NOT_FOUND;
        if primary_ok && legacy_ok {
            Ok(())
        } else {
            Err(AutostartError::RegistryDelete(rc))
        }
    };

    unsafe { RegCloseKey(hkey) };
    result
}

#[cfg(target_os = "macos")]
fn macos_plist_path() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(|h| {
            std::path::PathBuf::from(h)
                .join("Library")
                .join("LaunchAgents")
                .join(format!("{MACOS_AGENT_LABEL}.plist"))
        })
}

#[cfg(target_os = "macos")]
pub fn is_autostart_enabled() -> bool {
    let Some(plist_path) = macos_plist_path() else {
        return false;
    };
    let Ok(current_exe) = std::env::current_exe() else {
        return false;
    };
    let Ok(content) = std::fs::read_to_string(&plist_path) else {
        return false;
    };
    plist_matches_exe(&content, &current_exe)
}

#[cfg(target_os = "macos")]
pub fn set_autostart(enabled: bool) -> Result<(), AutostartError> {
    let plist_path = macos_plist_path().ok_or(AutostartError::HomeDirUnavailable)?;
    if enabled {
        let exe = std::env::current_exe()
            .map_err(|e| AutostartError::ExePathUnavailable(e.to_string()))?;
        if let Some(parent) = plist_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| AutostartError::IoCreateDir(e.to_string()))?;
        }
        let xml = build_macos_launch_agent_plist(&exe);
        std::fs::write(&plist_path, xml).map_err(|e| AutostartError::IoWrite(e.to_string()))
    } else {
        match std::fs::remove_file(&plist_path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(AutostartError::IoRemove(e.to_string())),
        }
    }
}

#[cfg(target_os = "linux")]
fn linux_autostart_path() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|v| !v.is_empty())
                .map(|h| std::path::PathBuf::from(h).join(".config"))
        })
        .map(|cfg| cfg.join("autostart").join("clash-traffic-stats.desktop"))
}

#[cfg(target_os = "linux")]
fn linux_autostart_exe() -> Result<std::path::PathBuf, AutostartError> {
    if let Some(appimage) = std::env::var_os("APPIMAGE").filter(|v| !v.is_empty()) {
        return Ok(std::path::PathBuf::from(appimage));
    }
    std::env::current_exe().map_err(|e| AutostartError::ExePathUnavailable(e.to_string()))
}

#[cfg(target_os = "linux")]
pub fn is_autostart_enabled() -> bool {
    let Some(path) = linux_autostart_path() else {
        return false;
    };
    let Ok(exe) = linux_autostart_exe() else {
        return false;
    };
    let Ok(content) = std::fs::read_to_string(&path) else {
        return false;
    };
    desktop_entry_matches_exe(&content, &exe)
}

#[cfg(target_os = "linux")]
pub fn set_autostart(enabled: bool) -> Result<(), AutostartError> {
    let path = linux_autostart_path().ok_or(AutostartError::HomeDirUnavailable)?;
    if enabled {
        let exe = linux_autostart_exe()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| AutostartError::IoCreateDir(e.to_string()))?;
        }
        let content = build_linux_desktop_entry(&exe);
        std::fs::write(&path, content).map_err(|e| AutostartError::IoWrite(e.to_string()))
    } else {
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(AutostartError::IoRemove(e.to_string())),
        }
    }
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub fn is_autostart_enabled() -> bool {
    false
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub fn set_autostart(_enabled: bool) -> Result<(), AutostartError> {
    Err(AutostartError::UnsupportedPlatform)
}

pub fn toggle_autostart() -> Result<bool, AutostartError> {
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

    #[test]
    fn macos_launch_agent_plist_roundtrip_and_xml_escaping() {
        let exe = Path::new("/Applications/Clash & Stats.app/Contents/MacOS/clash-traffic-stats-desktop");
        let plist = build_macos_launch_agent_plist(exe);
        assert!(plist.contains("&amp;"));
        assert!(plist_matches_exe(&plist, exe));
        assert!(!plist_matches_exe(&plist, Path::new("/Applications/Other.app/Contents/MacOS/clash-traffic-stats-desktop")));
        assert!(!plist_matches_exe(&plist.replace("<true/>", "<false/>"), exe));
    }

    #[test]
    fn linux_desktop_entry_roundtrip_and_quoting() {
        let exe = Path::new("/opt/Clash Stats/clash-traffic-stats");
        let desktop = build_linux_desktop_entry(exe);
        assert!(desktop_entry_matches_exe(&desktop, exe));
        assert!(!desktop_entry_matches_exe(&desktop, Path::new("/usr/bin/clash-traffic-stats")));
        assert!(!desktop_entry_matches_exe(&format!("{desktop}Hidden=true\n"), exe));
        assert!(!desktop_entry_matches_exe(&desktop.replace("enabled=true", "enabled=false"), exe));
        let simple = Path::new("/usr/bin/clash-traffic-stats");
        assert!(desktop_entry_matches_exe(&build_linux_desktop_entry(simple), simple));
    }
}
