use std::collections::HashMap;
use std::path::Path;

const APP_LABELS: &[(&str, &str)] = &[
    // 浏览器
    ("chrome.exe", "Google Chrome 浏览器"),
    ("msedge.exe", "Microsoft Edge 浏览器"),
    ("msedgewebview2.exe", "Edge 网页组件"),
    ("firefox.exe", "Firefox 火狐浏览器"),
    ("quark.exe", "夸克浏览器"),
    ("brave.exe", "Brave 浏览器"),
    ("360se.exe", "360 安全浏览器"),
    ("360chrome.exe", "360 极速浏览器"),
    ("qqbrowser.exe", "QQ 浏览器"),
    // AI 与开发工具
    ("antigravity.exe", "Antigravity AI 助手"),
    ("language_server.exe", "Antigravity 后台语言服务"),
    ("code.exe", "VS Code 编辑器"),
    ("cursor.exe", "Cursor AI 编辑器"),
    ("git.exe", "Git"),
    ("git-remote-https.exe", "Git HTTPS 传输"),
    ("node.exe", "Node.js"),
    ("python.exe", "Python"),
    ("pythonw.exe", "Python (静默)"),
    ("clash-verge.exe", "Clash Verge 代理客户端"),
    ("verge-mihomo.exe", "Mihomo 代理内核"),
    ("hbuilderx.exe", "HBuilderX 开发工具"),
    ("idea64.exe", "IntelliJ IDEA"),
    ("powershell.exe", "PowerShell"),
    ("wslservice.exe", "WSL Linux 子系统服务"),
    ("cargo.exe", "Rust 包管理器 (Cargo)"),
    ("rustup-init.exe", "Rust 工具链安装器"),
    ("winget.exe", "WinGet 包管理器"),
    // 聊天、会议与办公
    ("weixin.exe", "微信"),
    ("weixinext.exe", "微信扩展组件"),
    ("wechat.exe", "微信 (旧版)"),
    ("wechatappex.exe", "微信小程序 / 内置浏览器"),
    ("crashpad_handler.exe", "微信崩溃日志上报"),
    ("qq.exe", "QQ"),
    ("wxwork.exe", "企业微信"),
    ("wxdrive.exe", "企业微信微盘"),
    ("wemailnode.exe", "企业微信邮件"),
    ("dingtalk.exe", "钉钉"),
    ("feishu.exe", "飞书"),
    ("video_conference_sdk.exe", "飞书音视频会议"),
    ("wemeetapp.exe", "腾讯会议"),
    ("foxmail.exe", "Foxmail 邮箱"),
    ("wps.exe", "WPS 文字"),
    ("et.exe", "WPS 表格"),
    ("wpp.exe", "WPS 演示"),
    ("wpspdf.exe", "WPS PDF"),
    ("wpsoffice.exe", "WPS Office"),
    ("wpscloudsvr.exe", "WPS 云文档服务"),
    ("doubao.exe", "豆包桌面端"),
    ("ima.copilot.exe", "腾讯 ima 知识库"),
    ("telegram.exe", "Telegram 电报"),
    ("discord.exe", "Discord"),
    // 网盘与下载
    ("adrive.exe", "阿里云盘"),
    ("quarkclouddrive.exe", "夸克网盘"),
    ("baidunetdisk.exe", "百度网盘"),
    ("baidunetdiskhost.exe", "百度网盘传输核心"),
    ("yundetectservice.exe", "百度网盘检测服务"),
    ("thunder.exe", "迅雷"),
    ("thunderplatform.exe", "迅雷平台核心"),
    ("downloadsdkserver.exe", "迅雷下载引擎"),
    ("aria2c.exe", "aria2 下载器"),
    ("misterdownloadmanager.exe", "MDM 下载器"),
    // 远程控制与局域网
    ("gameviewer.exe", "网易 UU 远程"),
    ("gameviewerservice.exe", "网易 UU 远程服务"),
    ("gameviewerserver.exe", "网易 UU 远程被控推流"),
    ("gameviewerhealthd.exe", "网易 UU 远程守护"),
    ("sunloginclient.exe", "向日葵远程控制"),
    ("awesun.exe", "向日葵远程控制"),
    ("todesk.exe", "ToDesk 远程控制"),
    ("todesk_service.exe", "ToDesk 后台服务"),
    ("localsend_app.exe", "LocalSend 局域网互传"),
    // 联想 / 小米 电脑管家全家桶
    ("lenovopcmanagerservice.exe", "联想电脑管家服务"),
    ("lenovoappupdate.exe", "联想应用更新"),
    ("lisfservice.exe", "联想互联网软件框架服务"),
    ("lenovointernetsoftwareframework.exe", "联想互联网软件框架"),
    ("lenovo.modern.imcontroller.exe", "联想系统接口基础服务"),
    (
        "lenovo.modern.imcontroller.pluginhost.device.exe",
        "联想设备插件宿主",
    ),
    ("appvant.exe", "联想电脑管家模块 (Appvant)"),
    ("slbagent.exe", "联想电脑管家模块 (SLBAgent)"),
    ("xiaomipcmanager.exe", "小米电脑管家"),
    ("miservice.exe", "小米电脑服务"),
    ("micont_service.exe", "小米互联互通服务"),
    ("mafsvr.exe", "小米管家埋点服务 (MAFSvr)"),
    // 安全软件
    ("hipsdaemon.exe", "火绒安全后台服务"),
    ("hipsmain.exe", "火绒安全主界面"),
    ("hipstray.exe", "火绒安全托盘"),
    ("hrupdate.exe", "火绒安全更新"),
    ("wsctrlsvc.exe", "火绒联网控制服务"),
    // 影音与音乐
    ("cloudmusic.exe", "网易云音乐"),
    ("qqmusic.exe", "QQ 音乐"),
    ("kugou.exe", "酷狗音乐"),
    ("kwmusic.exe", "酷我音乐"),
    ("lx-music-desktop.exe", "洛雪音乐"),
    ("bodian_pc.exe", "波点音乐"),
    ("qqlive.exe", "腾讯视频"),
    ("qqliveplayer.exe", "腾讯视频播放器"),
    ("qqliveservice.exe", "腾讯视频服务"),
    ("qyclient.exe", "爱奇艺"),
    ("youkudesktop.exe", "优酷"),
    ("douyin.exe", "抖音桌面版"),
    ("哔哩哔哩.exe", "B 站客户端"),
    // 游戏平台
    ("steam.exe", "Steam 游戏平台"),
    ("battle.net.exe", "战网客户端"),
    ("epicgameslauncher.exe", "Epic 游戏平台"),
    ("5eclient.exe", "5E 对战平台"),
    ("leigod.exe", "雷神加速器"),
    ("uu.exe", "网易 UU 加速器"),
    ("wegame.exe", "腾讯 WeGame"),
    ("gamingservices.exe", "Xbox 游戏服务"),
    // 系统与后台更新
    ("svchost.exe", "Windows 系统宿主服务"),
    ("smartscreen.exe", "Windows Defender 安全筛选"),
    ("explorer.exe", "Windows 文件资源管理器"),
    ("taskhostw.exe", "Windows 任务宿主进程"),
    ("backgroundtaskhost.exe", "Windows 后台任务宿主"),
    ("windowspackagemanagerserver.exe", "WinGet 包管理服务"),
    ("systemsettings.exe", "Windows 系统设置"),
    ("lsass.exe", "Windows 安全认证服务 (LSASS)"),
    ("updater.exe", "Google 自动更新服务"),
    ("officeclicktorun.exe", "Office 在线更新服务"),
    ("filecoauth.exe", "OneDrive / Office 协同服务"),
    ("bingkeyboardupdater.exe", "必应输入法更新"),
    ("radeonsoftware.exe", "AMD 显卡驱动软件"),
    ("onedrive.exe", "OneDrive 网盘"),
    // macOS / Linux 常见进程名
    ("google chrome", "Google Chrome 浏览器"),
    ("google chrome helper", "Google Chrome 辅助进程"),
    ("safari", "Safari 浏览器"),
    ("com.apple.webkit.networking", "Safari / WebKit 网络服务"),
    ("arc", "Arc 浏览器"),
    ("chromium", "Chromium 浏览器"),
    ("firefox-bin", "Firefox 火狐浏览器"),
    ("code helper", "VS Code 辅助进程"),
    ("cursor helper", "Cursor 辅助进程"),
    ("electron", "Electron 应用"),
    ("python3", "Python 3"),
    ("curl", "curl 命令行工具"),
    ("wget", "wget 下载工具"),
    ("ssh", "SSH 客户端"),
    ("brew", "Homebrew 包管理器"),
    ("apt-http", "APT 包管理器"),
    ("pacman", "Pacman 包管理器"),
    ("systemd-resolved", "systemd DNS 解析服务"),
    ("networkmanager", "NetworkManager 网络服务"),
    ("nsurlsessiond", "macOS 网络传输服务"),
    ("apsd", "Apple 推送通知服务"),
    ("cloudd", "iCloud 云同步服务"),
    ("trustd", "Apple 证书校验服务"),
    ("mdnsresponder", "macOS DNS 响应服务"),
    ("lark", "飞书 (Lark)"),
    ("tencentmeeting", "腾讯会议"),
    ("neteasemusic", "网易云音乐"),
    ("baidunetdisk", "百度网盘"),
    ("qbittorrent", "qBittorrent 下载器"),
    ("transmission-gtk", "Transmission 下载器"),
    ("transmission-qt", "Transmission 下载器"),
    ("system / unknown", "系统 / 未知进程"),
];

pub fn lookup_builtin_label(app: &str) -> Option<&'static str> {
    let low = app.trim().to_lowercase();
    if let Some((_, label)) = APP_LABELS.iter().find(|(k, _)| *k == low) {
        return Some(*label);
    }
    if !low.ends_with(".exe") {
        let with_exe = format!("{low}.exe");
        if let Some((_, label)) = APP_LABELS.iter().find(|(k, _)| *k == with_exe) {
            return Some(*label);
        }
    }
    None
}

#[allow(dead_code)]
pub fn extract_plist_bundle_name(plist_xml: &str) -> Option<String> {
    for key in ["CFBundleDisplayName", "CFBundleName"] {
        let marker = format!("<key>{key}</key>");
        let Some(idx) = plist_xml.find(&marker) else {
            continue;
        };
        let after = plist_xml[idx + marker.len()..].trim_start();
        let Some(rest) = after.strip_prefix("<string>") else {
            continue;
        };
        let Some(end) = rest.find("</string>") else {
            continue;
        };
        let val = rest[..end].trim();
        if !val.is_empty() {
            return Some(val.chars().take(80).collect());
        }
    }
    None
}

#[allow(dead_code)]
pub fn extract_desktop_entry_name(desktop_ini: &str) -> Option<(String, String)> {
    let mut in_main = false;
    let mut exec_bin: Option<String> = None;
    let mut name_zh: Option<String> = None;
    let mut name_fallback: Option<String> = None;

    for raw in desktop_ini.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            if in_main {
                break;
            }
            in_main = line == "[Desktop Entry]";
            continue;
        }
        if !in_main {
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let val = val.trim();
        if val.is_empty() {
            continue;
        }
        match key {
            "Exec" => {
                let token = if let Some(rest) = val.strip_prefix('"') {
                    rest.split('"').next().unwrap_or("")
                } else {
                    val.split_whitespace().next().unwrap_or("")
                };
                if let Some(base) = token.rsplit('/').next()
                    && !base.is_empty()
                {
                    exec_bin = Some(base.to_ascii_lowercase());
                }
            }
            "Name[zh_CN]" | "Name[zh]" => {
                if name_zh.is_none() {
                    name_zh = Some(val.chars().take(80).collect());
                }
            }
            "Name" => {
                name_fallback = Some(val.chars().take(80).collect());
            }
            _ => {}
        }
    }

    let bin = exec_bin?;
    let name = name_zh.or(name_fallback)?;
    Some((bin, name))
}

pub fn resolve_app_label(app: &str, app_meta: &HashMap<String, String>) -> String {
    if let Some(builtin) = lookup_builtin_label(app) {
        return builtin.to_string();
    }
    if let Some(meta_label) = app_meta.get(app) {
        let trimmed = meta_label.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    app.to_string()
}

#[cfg(windows)]
pub fn read_pe_description(exe_path: &str) -> Option<String> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    };

    if exe_path.is_empty() || !Path::new(exe_path).is_file() {
        return None;
    }

    let wide_path: Vec<u16> = std::ffi::OsStr::new(exe_path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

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
    let trans_sub: Vec<u16> = "\\VarFileInfo\\Translation\0".encode_utf16().collect();
    let mut ptr: *mut c_void = std::ptr::null_mut();
    let mut len: u32 = 0;
    if unsafe { VerQueryValueW(buf.as_ptr() as *const c_void, trans_sub.as_ptr(), &mut ptr, &mut len) }
        != 0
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
            let sub: Vec<u16> = format!("\\StringFileInfo\\{lp}\\{field}\0")
                .encode_utf16()
                .collect();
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
                let raw = unsafe { std::slice::from_raw_parts(val_ptr as *const u16, val_len as usize) };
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

#[cfg(target_os = "macos")]
pub fn read_pe_description(exe_path: &str) -> Option<String> {
    if exe_path.is_empty() {
        return None;
    }
    let mut app_bundle: Option<&Path> = None;
    for anc in Path::new(exe_path).ancestors() {
        if anc
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("app"))
        {
            app_bundle = Some(anc);
        }
    }
    let app_dir = app_bundle?;
    let plist_path = app_dir.join("Contents").join("Info.plist");
    if let Ok(content) = std::fs::read_to_string(&plist_path)
        && let Some(name) = extract_plist_bundle_name(&content)
    {
        return Some(name);
    }
    app_dir
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty())
}

#[cfg(target_os = "linux")]
pub fn read_pe_description(exe_path: &str) -> Option<String> {
    use std::sync::OnceLock;

    static DESKTOP_INDEX: OnceLock<HashMap<String, String>> = OnceLock::new();
    let index = DESKTOP_INDEX.get_or_init(|| {
        let mut map = HashMap::new();
        let mut dirs = vec![std::path::PathBuf::from("/usr/share/applications")];
        if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            dirs.push(
                std::path::PathBuf::from(home)
                    .join(".local")
                    .join("share")
                    .join("applications"),
            );
        }
        for dir in dirs {
            let Ok(entries) = std::fs::read_dir(dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) != Some("desktop") {
                    continue;
                }
                let Ok(raw) = std::fs::read_to_string(&p) else {
                    continue;
                };
                if let Some((bin, name)) = extract_desktop_entry_name(&raw) {
                    map.entry(bin).or_insert(name);
                }
            }
        }
        map
    });

    let base = Path::new(exe_path)
        .file_name()
        .and_then(|n| n.to_str())?
        .to_ascii_lowercase();
    index.get(&base).cloned()
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub fn read_pe_description(_exe_path: &str) -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_builtin_label_case_insensitively_and_meta_fallback() {
        let mut meta = HashMap::new();
        meta.insert("custom.exe".to_string(), "自定义工具".to_string());

        assert_eq!(
            resolve_app_label("Chrome.EXE", &meta),
            "Google Chrome 浏览器"
        );
        assert_eq!(resolve_app_label("custom.exe", &meta), "自定义工具");
        assert_eq!(resolve_app_label("unknown_app.exe", &meta), "unknown_app.exe");
    }

    #[test]
    fn returns_none_for_missing_pe_file() {
        assert_eq!(read_pe_description("Z:\\definitely\\missing\\nope.exe"), None);
        assert_eq!(read_pe_description(""), None);
    }

    #[cfg(windows)]
    #[test]
    fn reads_description_from_windows_system_exe() {
        // Negative / sanity: cmd.exe exists on Windows and has version info
        let sys_dir = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
        let cmd_path = format!("{sys_dir}\\System32\\cmd.exe");
        let desc = read_pe_description(&cmd_path);
        assert!(desc.is_some(), "expected PE description for {cmd_path}");
        assert!(!desc.unwrap().is_empty());
    }

    #[test]
    fn resolves_extensionless_unix_labels_and_parses_plist_desktop_meta() {
        let meta = HashMap::new();
        assert_eq!(resolve_app_label("chrome", &meta), "Google Chrome 浏览器");
        assert_eq!(resolve_app_label("safari", &meta), "Safari 浏览器");
        assert_eq!(resolve_app_label("firefox", &meta), "Firefox 火狐浏览器");

        let plist = r#"<dict><key>CFBundleName</key><string>ShortApp</string><key>CFBundleDisplayName</key><string>My Display App</string></dict>"#;
        assert_eq!(
            extract_plist_bundle_name(plist),
            Some("My Display App".to_string())
        );

        let desktop = "[Desktop Entry]\nName=Demo App\nName[zh_CN]=示例应用\nExec=/usr/bin/demo-app %U\n[Desktop Action New]\nName=New Window\n";
        assert_eq!(
            extract_desktop_entry_name(desktop),
            Some(("demo-app".to_string(), "示例应用".to_string()))
        );
    }
}
