use std::ffi::{c_void, OsStr};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows_sys::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};

pub fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn read_pe_description(exe_path: &str) -> Option<String> {
    if exe_path.is_empty() || !Path::new(exe_path).is_file() {
        return None;
    }

    let wide_path = to_wide_null(exe_path);

    let mut dummy: u32 = 0;
    let size = unsafe { GetFileVersionInfoSizeW(wide_path.as_ptr(), &mut dummy) };
    if size == 0 {
        return None;
    }

    let mut buf = vec![0u8; size as usize];
    let ok = unsafe {
        GetFileVersionInfoW(
            wide_path.as_ptr(),
            0,
            size,
            buf.as_mut_ptr() as *mut c_void,
        )
    };
    if ok == 0 {
        return None;
    }

    let mut lang_pairs: Vec<String> = Vec::new();
    let trans_sub = to_wide_null("\\VarFileInfo\\Translation");
    let mut ptr: *mut c_void = std::ptr::null_mut();
    let mut len: u32 = 0;
    if unsafe {
        VerQueryValueW(
            buf.as_ptr() as *const c_void,
            trans_sub.as_ptr(),
            &mut ptr,
            &mut len,
        )
    } != 0
        && !ptr.is_null()
        && len >= 4
    {
        let count = (len as usize) / 4;
        let words = unsafe { std::slice::from_raw_parts(ptr as *const u16, count * 2) };
        for i in 0..count {
            lang_pairs.push(format!("{:04x}{:04x}", words[i * 2], words[i * 2 + 1]));
        }
    }

    for fallback in ["080404b0", "040904b0"] {
        if !lang_pairs.iter().any(|p| p == fallback) {
            lang_pairs.push(fallback.to_string());
        }
    }

    for field in ["FileDescription", "ProductName"] {
        for lp in &lang_pairs {
            let sub = to_wide_null(&format!("\\StringFileInfo\\{lp}\\{field}"));
            let mut val_ptr: *mut c_void = std::ptr::null_mut();
            let mut val_len: u32 = 0;
            if unsafe {
                VerQueryValueW(
                    buf.as_ptr() as *const c_void,
                    sub.as_ptr(),
                    &mut val_ptr,
                    &mut val_len,
                )
            } != 0
                && !val_ptr.is_null()
                && val_len > 0
            {
                let raw = unsafe {
                    std::slice::from_raw_parts(val_ptr as *const u16, val_len as usize)
                };
                let end = raw.iter().position(|&c| c == 0).unwrap_or(raw.len());
                let text = String::from_utf16_lossy(&raw[..end]).trim().to_string();
                if !text.is_empty() {
                    return Some(text.chars().take(80).collect());
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_description_from_windows_system_exe() {
        let sys_dir = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
        let cmd_path = format!("{sys_dir}\\System32\\cmd.exe");
        let desc = read_pe_description(&cmd_path);
        assert!(desc.is_some(), "expected PE description for {cmd_path}");
        assert!(!desc.unwrap().is_empty());
    }
}
