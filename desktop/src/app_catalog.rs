use std::collections::HashMap;
use std::sync::OnceLock;

use crate::i18n::Lang;

/// Curated bilingual process display names: `(lowercase_key, zh_label, en_label)`.
const APP_LABELS: &[(&str, &str, &str)] = &[
    // Browsers
    ("chrome.exe", "Google Chrome 浏览器", "Google Chrome"),
    ("msedge.exe", "Microsoft Edge 浏览器", "Microsoft Edge"),
    ("msedgewebview2.exe", "Edge 网页组件", "Edge WebView2"),
    ("firefox.exe", "Firefox 火狐浏览器", "Mozilla Firefox"),
    ("quark.exe", "夸克浏览器", "Quark Browser"),
    ("brave.exe", "Brave 浏览器", "Brave Browser"),
    ("360se.exe", "360 安全浏览器", "360 Safe Browser"),
    ("360chrome.exe", "360 极速浏览器", "360 Extreme Browser"),
    ("qqbrowser.exe", "QQ 浏览器", "QQ Browser"),
    // AI & Dev Tools
    ("antigravity.exe", "Antigravity AI 助手", "Antigravity AI"),
    ("language_server.exe", "Antigravity 后台语言服务", "Antigravity Language Server"),
    ("code.exe", "VS Code 编辑器", "Visual Studio Code"),
    ("cursor.exe", "Cursor AI 编辑器", "Cursor"),
    ("git.exe", "Git", "Git"),
    ("git-remote-https.exe", "Git HTTPS 传输", "Git HTTPS Remote"),
    ("node.exe", "Node.js", "Node.js"),
    ("python.exe", "Python", "Python"),
    ("pythonw.exe", "Python (静默)", "Python (Windowless)"),
    ("clash-verge.exe", "Clash Verge 代理客户端", "Clash Verge"),
    ("verge-mihomo.exe", "Mihomo 代理内核", "Mihomo Core"),
    ("hbuilderx.exe", "HBuilderX 开发工具", "HBuilderX"),
    ("idea64.exe", "IntelliJ IDEA", "IntelliJ IDEA"),
    ("powershell.exe", "PowerShell", "PowerShell"),
    ("wslservice.exe", "WSL Linux 子系统服务", "WSL Service"),
    ("cargo.exe", "Rust 包管理器 (Cargo)", "Cargo"),
    ("rustup-init.exe", "Rust 工具链安装器", "Rustup Installer"),
    ("winget.exe", "WinGet 包管理器", "WinGet"),
    // Chat, Meetings & Office
    ("weixin.exe", "微信", "WeChat"),
    ("weixinext.exe", "微信扩展组件", "WeChat Extension"),
    ("wechat.exe", "微信 (旧版)", "WeChat (Legacy)"),
    ("wechatappex.exe", "微信小程序 / 内置浏览器", "WeChat Mini Program / Browser"),
    ("crashpad_handler.exe", "微信崩溃日志上报", "WeChat Crashpad Handler"),
    ("qq.exe", "QQ", "QQ"),
    ("wxwork.exe", "企业微信", "WeCom"),
    ("wxdrive.exe", "企业微信微盘", "WeCom Drive"),
    ("wemailnode.exe", "企业微信邮件", "WeCom Mail"),
    ("dingtalk.exe", "钉钉", "DingTalk"),
    ("feishu.exe", "飞书", "Feishu / Lark"),
    ("video_conference_sdk.exe", "飞书音视频会议", "Feishu Meeting SDK"),
    ("wemeetapp.exe", "腾讯会议", "Tencent Meeting"),
    ("foxmail.exe", "Foxmail 邮箱", "Foxmail"),
    ("wps.exe", "WPS 文字", "WPS Writer"),
    ("et.exe", "WPS 表格", "WPS Spreadsheets"),
    ("wpp.exe", "WPS 演示", "WPS Presentation"),
    ("wpspdf.exe", "WPS PDF", "WPS PDF"),
    ("wpsoffice.exe", "WPS Office", "WPS Office"),
    ("wpscloudsvr.exe", "WPS 云文档服务", "WPS Cloud Service"),
    ("doubao.exe", "豆包桌面端", "Doubao"),
    ("ima.copilot.exe", "腾讯 ima 知识库", "Tencent ima"),
    ("telegram.exe", "Telegram 电报", "Telegram"),
    ("discord.exe", "Discord", "Discord"),
    // Cloud Drives & Downloads
    ("adrive.exe", "阿里云盘", "Alibaba Cloud Drive"),
    ("quarkclouddrive.exe", "夸克网盘", "Quark Cloud Drive"),
    ("baidunetdisk.exe", "百度网盘", "Baidu Netdisk"),
    ("baidunetdiskhost.exe", "百度网盘传输核心", "Baidu Netdisk Host"),
    ("yundetectservice.exe", "百度网盘检测服务", "Baidu Netdisk Service"),
    ("thunder.exe", "迅雷", "Thunder"),
    ("thunderplatform.exe", "迅雷平台核心", "Thunder Platform"),
    ("downloadsdkserver.exe", "迅雷下载引擎", "Thunder Download Engine"),
    ("aria2c.exe", "aria2 下载器", "aria2"),
    ("misterdownloadmanager.exe", "MDM 下载器", "Mister Download Manager"),
    // Remote Control & LAN Transfer
    ("gameviewer.exe", "网易 UU 远程", "NetEase UU Remote"),
    ("gameviewerservice.exe", "网易 UU 远程服务", "NetEase UU Remote Service"),
    ("gameviewerserver.exe", "网易 UU 远程被控推流", "NetEase UU Remote Server"),
    ("gameviewerhealthd.exe", "网易 UU 远程守护", "NetEase UU Remote Daemon"),
    ("sunloginclient.exe", "向日葵远程控制", "Sunlogin Remote"),
    ("awesun.exe", "向日葵远程控制", "AweSun Remote"),
    ("todesk.exe", "ToDesk 远程控制", "ToDesk"),
    ("todesk_service.exe", "ToDesk 后台服务", "ToDesk Service"),
    ("localsend_app.exe", "LocalSend 局域网互传", "LocalSend"),
    // Vendor PC Managers
    ("lenovopcmanagerservice.exe", "联想电脑管家服务", "Lenovo PC Manager Service"),
    ("lenovoappupdate.exe", "联想应用更新", "Lenovo App Update"),
    ("lisfservice.exe", "联想互联网软件框架服务", "Lenovo LISF Service"),
    ("lenovointernetsoftwareframework.exe", "联想互联网软件框架", "Lenovo LISF"),
    ("lenovo.modern.imcontroller.exe", "联想系统接口基础服务", "Lenovo IMController"),
    (
        "lenovo.modern.imcontroller.pluginhost.device.exe",
        "联想设备插件宿主",
        "Lenovo Device Plugin Host",
    ),
    ("appvant.exe", "联想电脑管家模块 (Appvant)", "Lenovo Appvant"),
    ("slbagent.exe", "联想电脑管家模块 (SLBAgent)", "Lenovo SLBAgent"),
    ("xiaomipcmanager.exe", "小米电脑管家", "Xiaomi PC Manager"),
    ("miservice.exe", "小米电脑服务", "Xiaomi Service"),
    ("micont_service.exe", "小米互联互通服务", "Xiaomi Interconnect Service"),
    ("mafsvr.exe", "小米管家埋点服务 (MAFSvr)", "Xiaomi MAFSvr"),
    // Security
    ("hipsdaemon.exe", "火绒安全后台服务", "Huorong Security Daemon"),
    ("hipsmain.exe", "火绒安全主界面", "Huorong Security"),
    ("hipstray.exe", "火绒安全托盘", "Huorong Tray"),
    ("hrupdate.exe", "火绒安全更新", "Huorong Updater"),
    ("wsctrlsvc.exe", "火绒联网控制服务", "Huorong Network Control"),
    // Media & Music
    ("cloudmusic.exe", "网易云音乐", "NetEase Cloud Music"),
    ("qqmusic.exe", "QQ 音乐", "QQ Music"),
    ("kugou.exe", "酷狗音乐", "KuGou Music"),
    ("kwmusic.exe", "酷我音乐", "KuWo Music"),
    ("lx-music-desktop.exe", "洛雪音乐", "LX Music"),
    ("bodian_pc.exe", "波点音乐", "Bodian Music"),
    ("qqlive.exe", "腾讯视频", "Tencent Video"),
    ("qqliveplayer.exe", "腾讯视频播放器", "Tencent Video Player"),
    ("qqliveservice.exe", "腾讯视频服务", "Tencent Video Service"),
    ("qyclient.exe", "爱奇艺", "iQIYI"),
    ("youkudesktop.exe", "优酷", "Youku"),
    ("douyin.exe", "抖音桌面版", "Douyin"),
    ("哔哩哔哩.exe", "B 站客户端", "Bilibili"),
    // Game Platforms
    ("steam.exe", "Steam 游戏平台", "Steam"),
    ("battle.net.exe", "战网客户端", "Battle.net"),
    ("epicgameslauncher.exe", "Epic 游戏平台", "Epic Games Launcher"),
    ("5eclient.exe", "5E 对战平台", "5E Arena"),
    ("leigod.exe", "雷神加速器", "Leigod Accelerator"),
    ("uu.exe", "网易 UU 加速器", "NetEase UU Accelerator"),
    ("wegame.exe", "腾讯 WeGame", "Tencent WeGame"),
    ("gamingservices.exe", "Xbox 游戏服务", "Xbox Gaming Services"),
    // OS & Background Updaters
    ("svchost.exe", "Windows 系统宿主服务", "Windows Service Host"),
    ("smartscreen.exe", "Windows Defender 安全筛选", "Windows SmartScreen"),
    ("explorer.exe", "Windows 文件资源管理器", "Windows Explorer"),
    ("taskhostw.exe", "Windows 任务宿主进程", "Windows Task Host"),
    ("backgroundtaskhost.exe", "Windows 后台任务宿主", "Windows Background Task Host"),
    ("windowspackagemanagerserver.exe", "WinGet 包管理服务", "WinGet Server"),
    ("systemsettings.exe", "Windows 系统设置", "Windows Settings"),
    ("lsass.exe", "Windows 安全认证服务 (LSASS)", "Windows LSASS"),
    ("updater.exe", "Google 自动更新服务", "Google Updater"),
    ("officeclicktorun.exe", "Office 在线更新服务", "Office Click-to-Run"),
    ("filecoauth.exe", "OneDrive / Office 协同服务", "OneDrive Co-Authoring"),
    ("bingkeyboardupdater.exe", "必应输入法更新", "Bing IME Updater"),
    ("radeonsoftware.exe", "AMD 显卡驱动软件", "AMD Radeon Software"),
    ("onedrive.exe", "OneDrive 网盘", "OneDrive"),
    // macOS / Linux Common Process Names
    ("google chrome", "Google Chrome 浏览器", "Google Chrome"),
    ("google chrome helper", "Google Chrome 辅助进程", "Google Chrome Helper"),
    ("safari", "Safari 浏览器", "Safari"),
    ("com.apple.webkit.networking", "Safari / WebKit 网络服务", "WebKit Networking"),
    ("arc", "Arc 浏览器", "Arc Browser"),
    ("chromium", "Chromium 浏览器", "Chromium"),
    ("firefox-bin", "Firefox 火狐浏览器", "Mozilla Firefox"),
    ("code helper", "VS Code 辅助进程", "VS Code Helper"),
    ("cursor helper", "Cursor 辅助进程", "Cursor Helper"),
    ("electron", "Electron 应用", "Electron"),
    ("python3", "Python 3", "Python 3"),
    ("curl", "curl 命令行工具", "curl"),
    ("wget", "wget 下载工具", "wget"),
    ("ssh", "SSH 客户端", "SSH Client"),
    ("brew", "Homebrew 包管理器", "Homebrew"),
    ("apt-http", "APT 包管理器", "APT"),
    ("pacman", "Pacman 包管理器", "Pacman"),
    ("systemd-resolved", "systemd DNS 解析服务", "systemd-resolved"),
    ("networkmanager", "NetworkManager 网络服务", "NetworkManager"),
    ("nsurlsessiond", "macOS 网络传输服务", "macOS URL Session Daemon"),
    ("apsd", "Apple 推送通知服务", "Apple Push Service"),
    ("cloudd", "iCloud 云同步服务", "iCloud Daemon"),
    ("trustd", "Apple 证书校验服务", "Apple Trust Daemon"),
    ("mdnsresponder", "macOS DNS 响应服务", "mDNSResponder"),
    ("lark", "飞书 (Lark)", "Lark"),
    ("tencentmeeting", "腾讯会议", "Tencent Meeting"),
    ("neteasemusic", "网易云音乐", "NetEase Cloud Music"),
    ("baidunetdisk", "百度网盘", "Baidu Netdisk"),
    ("qbittorrent", "qBittorrent 下载器", "qBittorrent"),
    ("transmission-gtk", "Transmission 下载器", "Transmission"),
    ("transmission-qt", "Transmission 下载器", "Transmission"),
    ("system / unknown", "系统 / 未知进程", "System / Unknown"),
];

type LabelPair = (&'static str, &'static str);

fn catalog_index() -> &'static HashMap<&'static str, LabelPair> {
    static CATALOG_INDEX: OnceLock<HashMap<&'static str, LabelPair>> = OnceLock::new();
    CATALOG_INDEX.get_or_init(|| {
        let mut map = HashMap::with_capacity(APP_LABELS.len() * 2);
        for &(key, zh, en) in APP_LABELS {
            map.insert(key, (zh, en));
        }
        for &(key, zh, en) in APP_LABELS {
            if let Some(stem) = key.strip_suffix(".exe") {
                map.entry(stem).or_insert((zh, en));
            }
        }
        map
    })
}

#[inline]
fn pick_label(zh: &'static str, en: &'static str, lang: Lang) -> &'static str {
    match lang {
        Lang::Zh => zh,
        Lang::En => en,
    }
}

#[inline]
fn lookup_pair(app: &str) -> Option<LabelPair> {
    let trimmed = app.trim();
    if trimmed.is_empty() {
        return None;
    }
    let index = catalog_index();
    if trimmed.is_ascii() && trimmed.len() <= 128 {
        let mut buf = [0u8; 128];
        for (dst, src) in buf[..trimmed.len()].iter_mut().zip(trimmed.bytes()) {
            *dst = src.to_ascii_lowercase();
        }
        if let Ok(low) = std::str::from_utf8(&buf[..trimmed.len()]) {
            return index.get(low).copied();
        }
    }
    let low = trimmed.to_lowercase();
    index.get(low.as_str()).copied()
}

#[inline]
pub fn has_builtin_label(app: &str) -> bool {
    lookup_pair(app).is_some()
}

pub fn lookup_builtin_label(app: &str, lang: Lang) -> Option<&'static str> {
    lookup_pair(app).map(|(zh, en)| pick_label(zh, en, lang))
}

pub fn resolve_app_label(app: &str, app_meta: &HashMap<String, String>, lang: Lang) -> String {
    if let Some(builtin) = lookup_builtin_label(app, lang) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_bilingual_labels_case_insensitively_and_meta_fallback() {
        let mut meta = HashMap::new();
        meta.insert("custom.exe".to_string(), "Custom Tool".to_string());

        assert!(has_builtin_label("Chrome.EXE"));
        assert!(has_builtin_label("chrome"));
        assert!(has_builtin_label("哔哩哔哩.exe"));
        assert!(!has_builtin_label("custom.exe"));

        assert_eq!(
            resolve_app_label("Chrome.EXE", &meta, Lang::Zh),
            "Google Chrome 浏览器"
        );
        assert_eq!(
            resolve_app_label("Chrome.EXE", &meta, Lang::En),
            "Google Chrome"
        );
        assert_eq!(resolve_app_label("Weixin.exe", &meta, Lang::Zh), "微信");
        assert_eq!(resolve_app_label("Weixin.exe", &meta, Lang::En), "WeChat");
        assert_eq!(resolve_app_label("custom.exe", &meta, Lang::En), "Custom Tool");
        assert_eq!(
            resolve_app_label("unknown_app.exe", &meta, Lang::Zh),
            "unknown_app.exe"
        );
    }

    #[test]
    fn resolves_extensionless_unix_process_names_in_both_languages() {
        let meta = HashMap::new();
        assert_eq!(
            resolve_app_label("chrome", &meta, Lang::Zh),
            "Google Chrome 浏览器"
        );
        assert_eq!(resolve_app_label("chrome", &meta, Lang::En), "Google Chrome");
        assert_eq!(resolve_app_label("safari", &meta, Lang::Zh), "Safari 浏览器");
        assert_eq!(resolve_app_label("safari", &meta, Lang::En), "Safari");
        assert_eq!(
            resolve_app_label("firefox", &meta, Lang::Zh),
            "Firefox 火狐浏览器"
        );
        assert_eq!(
            resolve_app_label("firefox", &meta, Lang::En),
            "Mozilla Firefox"
        );
        assert_eq!(
            resolve_app_label("System / Unknown", &meta, Lang::Zh),
            "系统 / 未知进程"
        );
        assert_eq!(
            resolve_app_label("System / Unknown", &meta, Lang::En),
            "System / Unknown"
        );
    }
}
