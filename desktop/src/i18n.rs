use crate::db::TimeRange;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    Zh,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Zh => "zh",
            Lang::En => "en",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "zh" | "zh-cn" | "zh_cn" | "cn" => Some(Lang::Zh),
            "en" | "en-us" | "en_us" => Some(Lang::En),
            _ => None,
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Lang::Zh => Lang::En,
            Lang::En => Lang::Zh,
        }
    }

    pub fn texts(self) -> &'static UiTexts {
        match self {
            Lang::Zh => &ZH_TEXTS,
            Lang::En => &EN_TEXTS,
        }
    }

    pub fn range_label(self, range: TimeRange) -> &'static str {
        match (self, range) {
            (Lang::Zh, TimeRange::Today) => "今日",
            (Lang::Zh, TimeRange::Week) => "本周",
            (Lang::Zh, TimeRange::Last7Days) => "近 7 天",
            (Lang::Zh, TimeRange::Month) => "本月",
            (Lang::Zh, TimeRange::Last30Days) => "近 30 天",
            (Lang::Zh, TimeRange::All) => "全部",
            (Lang::En, TimeRange::Today) => "Today",
            (Lang::En, TimeRange::Week) => "This Week",
            (Lang::En, TimeRange::Last7Days) => "7 Days",
            (Lang::En, TimeRange::Month) => "This Month",
            (Lang::En, TimeRange::Last30Days) => "30 Days",
            (Lang::En, TimeRange::All) => "All",
        }
    }

    pub fn format_connections(self, count: usize) -> String {
        match self {
            Lang::Zh => format!("采集中 · {count} 连接"),
            Lang::En => format!("Live · {count} conns"),
        }
    }

    pub fn format_waiting_api(self, controller: &str) -> String {
        match self {
            Lang::Zh => format!("等待 API ({controller})"),
            Lang::En => format!("Waiting API ({controller})"),
        }
    }

    pub fn format_waiting_api_banner(self, controller: &str, detail: Option<&str>) -> String {
        let d = detail.unwrap_or("").trim();
        match self {
            Lang::Zh => {
                if d.is_empty() {
                    format!("请在 Clash Verge → 设置 → 外部控制 中开启并保存 ({controller})，程序会自动重连。")
                } else {
                    format!("请在 Clash Verge → 设置 → 外部控制 中开启并保存 ({controller})，程序会自动重连。 [{d}]")
                }
            }
            Lang::En => {
                if d.is_empty() {
                    format!("Enable External Controller in Clash Verge → Settings ({controller}). Reconnecting automatically.")
                } else {
                    format!("Enable External Controller in Clash Verge → Settings ({controller}). Reconnecting automatically. [{d}]")
                }
            }
        }
    }

    pub fn format_collector_issue(self, issue: &crate::collector::CollectorIssue) -> String {
        use crate::collector::{CollectorIssue, FetchError};
        match (self, issue) {
            (Lang::Zh, CollectorIssue::DbOpen(e)) => format!("无法打开本地 SQLite 数据库: {e}"),
            (Lang::En, CollectorIssue::DbOpen(e)) => format!("Failed to open local SQLite database: {e}"),
            (Lang::Zh, CollectorIssue::DbWrite(e)) => format!("写入 SQLite 失败: {e}"),
            (Lang::En, CollectorIssue::DbWrite(e)) => format!("Failed to write to SQLite: {e}"),
            (Lang::Zh, CollectorIssue::Fetch(FetchError::SecurityBlocked(addr))) => format!(
                "已拦截非本机回环地址 ({addr})。为保证安全，仅允许连接 127.0.0.1 / localhost / ::1。"
            ),
            (Lang::En, CollectorIssue::Fetch(FetchError::SecurityBlocked(addr))) => format!(
                "Blocked non-loopback address ({addr}). For security, only 127.0.0.1 / localhost / ::1 are allowed."
            ),
            (Lang::Zh, CollectorIssue::Fetch(FetchError::Unauthorized(code))) => format!(
                "Clash 外部控制返回 HTTP {code}，密钥 (secret) 不匹配或无权限。请检查 Clash Verge 设置。"
            ),
            (Lang::En, CollectorIssue::Fetch(FetchError::Unauthorized(code))) => format!(
                "Clash External Controller returned HTTP {code}. Secret mismatch or unauthorized — check Clash Verge settings."
            ),
            (Lang::Zh, CollectorIssue::Fetch(FetchError::HttpStatus(code))) => format!("HTTP {code}"),
            (Lang::En, CollectorIssue::Fetch(FetchError::HttpStatus(code))) => format!("HTTP {code}"),
            (Lang::Zh, CollectorIssue::Fetch(FetchError::AddressResolve(e))) => format!("地址解析失败: {e}"),
            (Lang::En, CollectorIssue::Fetch(FetchError::AddressResolve(e))) => format!("Failed to resolve address: {e}"),
            (Lang::Zh, CollectorIssue::Fetch(FetchError::ConnectFailed(e))) => format!("无法连接外部控制端口: {e}"),
            (Lang::En, CollectorIssue::Fetch(FetchError::ConnectFailed(e))) => format!("Failed to connect to controller: {e}"),
            #[cfg(unix)]
            (Lang::Zh, CollectorIssue::Fetch(FetchError::UnixSocketConnect { path, err })) => {
                format!("无法连接 Unix Socket ({path}): {err}")
            }
            #[cfg(unix)]
            (Lang::En, CollectorIssue::Fetch(FetchError::UnixSocketConnect { path, err })) => {
                format!("Failed to connect to Unix socket ({path}): {err}")
            }
            (Lang::Zh, CollectorIssue::Fetch(FetchError::RequestWrite(e))) => format!("请求发送失败: {e}"),
            (Lang::En, CollectorIssue::Fetch(FetchError::RequestWrite(e))) => format!("Failed to send request: {e}"),
            (Lang::Zh, CollectorIssue::Fetch(FetchError::ResponseRead(e))) => format!("读取响应失败: {e}"),
            (Lang::En, CollectorIssue::Fetch(FetchError::ResponseRead(e))) => format!("Failed to read response: {e}"),
            (Lang::Zh, CollectorIssue::Fetch(FetchError::ConnectionClosed)) => "连接已关闭 (EOF)".to_string(),
            (Lang::En, CollectorIssue::Fetch(FetchError::ConnectionClosed)) => "Connection closed (EOF)".to_string(),
            (Lang::Zh, CollectorIssue::Fetch(FetchError::InvalidHttp(reason))) => format!("无效的 HTTP 响应: {reason}"),
            (Lang::En, CollectorIssue::Fetch(FetchError::InvalidHttp(reason))) => format!("Invalid HTTP response: {reason}"),
            (Lang::Zh, CollectorIssue::Fetch(FetchError::ResponseTooLarge)) => "响应体过大".to_string(),
            (Lang::En, CollectorIssue::Fetch(FetchError::ResponseTooLarge)) => "Response body too large".to_string(),
            (Lang::Zh, CollectorIssue::Fetch(FetchError::JsonParse(e))) => format!("JSON 解析失败: {e}"),
            (Lang::En, CollectorIssue::Fetch(FetchError::JsonParse(e))) => format!("JSON parse error: {e}"),
        }
    }

    pub fn format_autostart_error(self, err: &crate::autostart::AutostartError) -> String {
        use crate::autostart::AutostartError;
        match (self, err) {
            #[cfg(unix)]
            (Lang::Zh, AutostartError::HomeDirUnavailable) => "无法确定用户配置目录".to_string(),
            #[cfg(unix)]
            (Lang::En, AutostartError::HomeDirUnavailable) => "Unable to resolve user config directory".to_string(),
            (Lang::Zh, AutostartError::ExePathUnavailable(e)) => format!("无法获取程序路径: {e}"),
            (Lang::En, AutostartError::ExePathUnavailable(e)) => format!("Unable to determine executable path: {e}"),
            #[cfg(windows)]
            (Lang::Zh, AutostartError::RegistryOpen(code)) => format!("无法打开启动项注册表键 (错误码 {code})"),
            #[cfg(windows)]
            (Lang::En, AutostartError::RegistryOpen(code)) => format!("Failed to open Run registry key (error {code})"),
            #[cfg(windows)]
            (Lang::Zh, AutostartError::RegistryWrite(code)) => format!("写入开机自启失败 (错误码 {code})"),
            #[cfg(windows)]
            (Lang::En, AutostartError::RegistryWrite(code)) => format!("Failed to write autostart entry (error {code})"),
            #[cfg(windows)]
            (Lang::Zh, AutostartError::RegistryDelete(code)) => format!("移除开机自启失败 (错误码 {code})"),
            #[cfg(windows)]
            (Lang::En, AutostartError::RegistryDelete(code)) => format!("Failed to remove autostart entry (error {code})"),
            #[cfg(unix)]
            (Lang::Zh, AutostartError::IoCreateDir(e)) => format!("无法创建自启目录: {e}"),
            #[cfg(unix)]
            (Lang::En, AutostartError::IoCreateDir(e)) => format!("Failed to create autostart directory: {e}"),
            #[cfg(unix)]
            (Lang::Zh, AutostartError::IoWrite(e)) => format!("写入自启配置失败: {e}"),
            #[cfg(unix)]
            (Lang::En, AutostartError::IoWrite(e)) => format!("Failed to write autostart file: {e}"),
            #[cfg(unix)]
            (Lang::Zh, AutostartError::IoRemove(e)) => format!("移除自启配置失败: {e}"),
            #[cfg(unix)]
            (Lang::En, AutostartError::IoRemove(e)) => format!("Failed to remove autostart file: {e}"),
            #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
            (Lang::Zh, AutostartError::UnsupportedPlatform) => "当前平台暂不支持开机自启".to_string(),
            #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
            (Lang::En, AutostartError::UnsupportedPlatform) => "Autostart is not supported on this platform".to_string(),
        }
    }

    pub fn format_security_blocked(self, controller: &str) -> String {
        match self {
            Lang::Zh => format!("安全拦截 ({controller})"),
            Lang::En => format!("Blocked ({controller})"),
        }
    }

    pub fn format_top_proxy_app(self, app: Option<&str>, bytes_text: &str) -> String {
        match (self, app) {
            (Lang::Zh, Some(name)) => format!("Top 1 代理: {name} ({bytes_text})"),
            (Lang::Zh, None) => "Top 1 代理: -".to_string(),
            (Lang::En, Some(name)) => format!("Top proxy: {name} ({bytes_text})"),
            (Lang::En, None) => "Top proxy: -".to_string(),
        }
    }

    pub fn format_trend_subtitle(
        self,
        day: &str,
        proxy: &str,
        direct: &str,
        total: &str,
    ) -> String {
        match self {
            Lang::Zh => format!("{day} · 代理 {proxy} · 直连 {direct} · 总计 {total}"),
            Lang::En => format!("{day} · Proxy {proxy} · Direct {direct} · Total {total}"),
        }
    }

    pub fn format_range_summary(self, range_label: &str, proxy: &str, direct: &str) -> String {
        match self {
            Lang::Zh => format!("{range_label}合计 · 代理 {proxy} · 直连 {direct}"),
            Lang::En => format!("{range_label} total · Proxy {proxy} · Direct {direct}"),
        }
    }

    pub fn format_drill_scope(self, day: &str) -> String {
        match self {
            Lang::Zh => format!("当前仅展示 {day} 单日排名"),
            Lang::En => format!("Showing {day} only"),
        }
    }

    pub fn format_clear_drill(self, range_label: &str) -> String {
        match self {
            Lang::Zh => format!("取消筛选 · 返回{range_label}"),
            Lang::En => format!("Clear · Back to {range_label}"),
        }
    }

    pub fn format_domain_count(self, count: usize) -> String {
        match self {
            Lang::Zh => format!("{count} 域名"),
            Lang::En => {
                if count == 1 {
                    "1 domain".to_string()
                } else {
                    format!("{count} domains")
                }
            }
        }
    }

    pub fn format_ratio_proxy(self, pct: f32) -> String {
        match self {
            Lang::Zh => format!("代理 {pct:.0}%"),
            Lang::En => format!("Proxy {pct:.0}%"),
        }
    }

    pub fn format_copied(self, rule: &str) -> String {
        match self {
            Lang::Zh => format!("已复制: {rule}"),
            Lang::En => format!("Copied: {rule}"),
        }
    }

    pub fn format_footer_counts(self, apps: usize, domains: usize) -> String {
        match self {
            Lang::Zh => format!("当前视图: 共 {apps} 个应用 · {domains} 个域名"),
            Lang::En => format!("View: {apps} apps · {domains} domains"),
        }
    }

    pub fn format_tray_tooltip(self, proxy: &str, direct: &str) -> String {
        match self {
            Lang::Zh => format!("Clash 流量统计 | 今日代理 {proxy} · 直连 {direct}"),
            Lang::En => format!("Clash Traffic Stats | Today Proxy {proxy} · Direct {direct}"),
        }
    }

    pub fn format_update_up_to_date(self, version: &str) -> String {
        match self {
            Lang::Zh => format!("当前已是最新版本 (v{version})"),
            Lang::En => format!("You're up to date (v{version})"),
        }
    }

    pub fn format_update_available_badge(self, latest: &str) -> String {
        match self {
            Lang::Zh => format!("新版本 v{latest}"),
            Lang::En => format!("New: v{latest}"),
        }
    }

    pub fn format_update_available_msg(self, current: &str, latest: &str) -> String {
        match self {
            Lang::Zh => format!("发现新版本 v{latest}（当前 v{current}），点击打开 GitHub 下载页。"),
            Lang::En => format!("Version v{latest} is available (current v{current}). Open GitHub Releases to download."),
        }
    }

    pub fn format_update_error(self, err: &crate::updater::UpdateError) -> String {
        use crate::updater::UpdateError;
        match (self, err) {
            (Lang::Zh, UpdateError::Network(code)) => format!("网络请求失败 (错误码 {code})"),
            (Lang::En, UpdateError::Network(code)) => format!("Network request failed (error {code})"),
            (Lang::Zh, UpdateError::HttpStatus(code)) => format!("GitHub API 返回异常状态码 (HTTP {code})"),
            (Lang::En, UpdateError::HttpStatus(code)) => format!("GitHub API returned HTTP {code}"),
            (Lang::Zh, UpdateError::RateLimited(code)) => format!("请求过于频繁，已触发 GitHub 限流 (HTTP {code})"),
            (Lang::En, UpdateError::RateLimited(code)) => format!("GitHub API rate limit reached (HTTP {code})"),
            (Lang::Zh, UpdateError::NoPublishedRelease) => "仓库暂未发布正式 Release 版本 (HTTP 404)".to_string(),
            (Lang::En, UpdateError::NoPublishedRelease) => "No published release found on GitHub (HTTP 404)".to_string(),
            (Lang::Zh, UpdateError::ResponseTooLarge) => "服务器响应体超出安全大小上限".to_string(),
            (Lang::En, UpdateError::ResponseTooLarge) => "Server response exceeded safety size limit".to_string(),
            (Lang::Zh, UpdateError::InvalidJson(detail)) => format!("响应内容解析失败: {detail}"),
            (Lang::En, UpdateError::InvalidJson(detail)) => format!("Failed to parse response JSON: {detail}"),
            (Lang::Zh, UpdateError::InvalidVersion(tag)) => format!("版本号格式无效或为预发布版本: {tag}"),
            (Lang::En, UpdateError::InvalidVersion(tag)) => format!("Invalid or prerelease version tag: {tag}"),
            (Lang::Zh, UpdateError::InvalidRelease(tag)) => format!("检测到草稿或预发布版本，已忽略: {tag}"),
            (Lang::En, UpdateError::InvalidRelease(tag)) => format!("Ignored draft or prerelease tag: {tag}"),
            (Lang::Zh, UpdateError::DisallowedUrl(url)) => format!("非受信任的仓库链接: {url}"),
            (Lang::En, UpdateError::DisallowedUrl(url)) => format!("Untrusted repository URL: {url}"),
        }
    }
}

pub struct UiTexts {
    pub app_title: &'static str,
    pub status_starting: &'static str,
    pub status_auth_failed: &'static str,
    pub status_db_error: &'static str,
    pub guide_btn: &'static str,
    pub guide_tooltip: &'static str,
    pub lang_btn: &'static str,
    pub lang_tooltip: &'static str,
    pub autostart_label: &'static str,
    pub autostart_tooltip: &'static str,
    pub autostart_enabled_toast: &'static str,
    pub autostart_disabled_toast: &'static str,
    pub autostart_failed_prefix: &'static str,
    pub refresh_tooltip: &'static str,
    pub refresh_toast: &'static str,
    pub theme_to_light: &'static str,
    pub theme_to_dark: &'static str,
    pub date_range_prefix: &'static str,
    pub drilled_day_prefix: &'static str,
    pub db_read_error_prefix: &'static str,
    pub db_open_error_prefix: &'static str,

    pub kpi_proxy_title: &'static str,
    pub kpi_direct_title: &'static str,
    pub kpi_total_title: &'static str,
    pub kpi_apps_title: &'static str,
    pub proxy_short: &'static str,
    pub direct_short: &'static str,
    pub no_traffic: &'static str,

    pub trend_title: &'static str,
    pub trend_title_90d: &'static str,
    pub trend_no_data: &'static str,
    pub trend_expand: &'static str,
    pub trend_collapse: &'static str,

    pub tab_apps: &'static str,
    pub tab_domains: &'static str,
    pub expand_all: &'static str,
    pub collapse_all: &'static str,
    pub expand_all_tooltip: &'static str,
    pub collapse_all_tooltip: &'static str,
    pub hint_app: &'static str,
    pub hint_domain: &'static str,
    pub search_placeholder: &'static str,
    pub filter_all: &'static str,
    pub filter_proxy: &'static str,
    pub filter_direct: &'static str,
    pub col_app: &'static str,
    pub col_domain: &'static str,
    pub col_proxy: &'static str,
    pub col_direct: &'static str,
    pub col_total: &'static str,
    pub col_ratio: &'static str,
    pub col_actions: &'static str,
    pub btn_direct_rule: &'static str,
    pub btn_direct: &'static str,
    pub btn_reject: &'static str,
    pub tooltip_copy_app_direct: &'static str,
    pub tooltip_copy_host_direct: &'static str,
    pub tooltip_copy_host_reject: &'static str,
    pub empty_apps: &'static str,
    pub empty_domains: &'static str,

    pub footer_privacy: &'static str,
    pub last_synced: &'static str,

    pub tray_show: &'static str,
    pub tray_autostart: &'static str,
    pub tray_quit: &'static str,

    pub guide_title: &'static str,
    pub guide_mode_portable: &'static str,
    pub guide_mode_installed: &'static str,
    pub guide_s1_title: &'static str,
    pub guide_s1_body: &'static str,
    pub guide_s1_controller_label: &'static str,
    pub guide_s2_title: &'static str,
    pub guide_s2_body: &'static str,
    pub guide_s3_title: &'static str,
    pub guide_s3_body: &'static str,
    pub guide_s4_title: &'static str,
    pub guide_s4_body: &'static str,
    pub guide_copy_db_path: &'static str,
    pub guide_s5_title: &'static str,
    pub guide_s5_body: &'static str,
    pub guide_s6_title: &'static str,
    pub guide_s6_body: &'static str,
    pub update_check_btn: &'static str,
    pub update_checking: &'static str,
    pub update_open_download_btn: &'static str,
    pub update_open_releases_btn: &'static str,
    pub update_available_title: &'static str,
    pub update_error_title: &'static str,
    pub feedback_issue_btn: &'static str,
    pub feedback_copy_diag_btn: &'static str,
    pub feedback_diag_copied: &'static str,
    pub url_blocked_prefix: &'static str,
}

#[cfg(target_os = "windows")]
const GUIDE_MODE_INSTALLED_ZH: &str = "安装模式 (%LOCALAPPDATA%)";
#[cfg(target_os = "macos")]
const GUIDE_MODE_INSTALLED_ZH: &str = "安装模式 (~/Library/Application Support)";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const GUIDE_MODE_INSTALLED_ZH: &str = "安装模式 (~/.local/share)";

#[cfg(target_os = "windows")]
const GUIDE_MODE_INSTALLED_EN: &str = "Installed (%LOCALAPPDATA%)";
#[cfg(target_os = "macos")]
const GUIDE_MODE_INSTALLED_EN: &str = "Installed (~/Library/Application Support)";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const GUIDE_MODE_INSTALLED_EN: &str = "Installed (~/.local/share)";

static ZH_TEXTS: UiTexts = UiTexts {
    app_title: "Clash 应用与域名流量统计",
    status_starting: "连接中...",
    status_auth_failed: "鉴权失败 (401/403)",
    status_db_error: "数据库异常",
    guide_btn: "指南",
    guide_tooltip: "打开使用指南、检查更新与问题反馈",
    lang_btn: "EN",
    lang_tooltip: "Switch to English",
    autostart_label: "自启",
    autostart_tooltip: "开机静默启动到系统托盘",
    autostart_enabled_toast: "已开启开机自启（静默启动到系统托盘）",
    autostart_disabled_toast: "已关闭开机自启",
    autostart_failed_prefix: "设置自启失败",
    refresh_tooltip: "立即刷盘并刷新数据",
    refresh_toast: "已刷新最新流量数据",
    theme_to_light: "切换浅色模式",
    theme_to_dark: "切换深色模式",
    date_range_prefix: "统计区间",
    drilled_day_prefix: "已下钻",
    db_read_error_prefix: "读取流量数据失败",
    db_open_error_prefix: "无法以只读方式打开数据库",

    kpi_proxy_title: "代理流量（消耗机场套餐）",
    kpi_direct_title: "直连流量（国内免流直连）",
    kpi_total_title: "总计流量 & 代理占比",
    kpi_apps_title: "活跃应用数",
    proxy_short: "代理",
    direct_short: "直连",
    no_traffic: "暂无流量",

    trend_title: "每日流量趋势",
    trend_title_90d: "每日流量趋势（近 90 天）",
    trend_no_data: "暂无数据",
    trend_expand: "展开",
    trend_collapse: "收起",

    tab_apps: "按应用",
    tab_domains: "按域名",
    expand_all: "全部展开",
    collapse_all: "全部收起",
    expand_all_tooltip: "展开当前列表全部应用的域名明细",
    collapse_all_tooltip: "收起所有已展开的应用域名明细",
    hint_app: "点击应用行展开域名明细 · 点击表头排序",
    hint_domain: "虚拟滚动全量域名聚合 · 点击表头排序",
    search_placeholder: "搜索中文名 / 进程名 / 域名",
    filter_all: "全部",
    filter_proxy: "走过代理",
    filter_direct: "纯直连",
    col_app: "应用名",
    col_domain: "域名 / IP",
    col_proxy: "代理流量",
    col_direct: "直连流量",
    col_total: "总流量",
    col_ratio: "占比",
    col_actions: "规则快捷复制",
    btn_direct_rule: "直连规则",
    btn_direct: "直连",
    btn_reject: "拦截",
    tooltip_copy_app_direct: "复制 Clash 进程直连规则",
    tooltip_copy_host_direct: "复制域名直连规则",
    tooltip_copy_host_reject: "复制域名拦截规则",
    empty_apps: "当前筛选条件下暂无应用流量记录",
    empty_domains: "当前筛选条件下暂无域名流量记录",

    footer_privacy: "本地 SQLite WAL · 仅本机回环采集 · 不上传云端",
    last_synced: "最近采集",

    tray_show: "打开流量看板",
    tray_autostart: "开机自启",
    tray_quit: "退出",

    guide_title: "使用指南",
    guide_mode_portable: "便携模式 (.portable)",
    guide_mode_installed: GUIDE_MODE_INSTALLED_ZH,
    guide_s1_title: "1. 快速开始与 Clash Verge 连接",
    guide_s1_body: "本客户端会自动读取 Clash Verge 的外部控制地址与密钥（默认 127.0.0.1:9097），无需额外安装 Python。若右上角状态提示“等待 API”，请在 Clash Verge → 设置 → 外部控制 中开启并保存。",
    guide_s1_controller_label: "当前探测地址",
    guide_s2_title: "2. 图例颜色与常用操作",
    guide_s2_body: "蓝色代表消耗机场套餐的代理流量，绿色代表免流直连流量。点击应用行可展开/收起域名明细；使用「全部展开 / 全部收起」可一键切换；点击表头列可按名称、代理、直连或总流量升降序排列。",
    guide_s3_title: "3. 一键生成 Clash 分流规则",
    guide_s3_body: "发现国内软件误走代理或异常偷连域名时，点击行右侧「直连规则 / 直连 / 拦截」即可复制标准 Clash 规则（PROCESS-NAME / DOMAIN / IP-CIDR），粘贴到 Clash Verge 全局扩展脚本或覆写规则中即可生效。",
    guide_s4_title: "4. 托盘常驻、自启与数据存储",
    guide_s4_body: "点击窗口关闭按钮会隐藏至系统托盘继续后台低功耗采集；如需彻底退出，请在托盘图标右键菜单点击「退出」。数据库与语言设置默认存放在下方目录，升级安装不会覆盖历史数据。",
    guide_copy_db_path: "复制数据库路径",
    guide_s5_title: "5. 本地隐私与安全边界",
    guide_s5_body: "所有流量统计均存储在本地 SQLite WAL 数据库中，零后台遥测；采集器强制仅允许访问本机回环地址（127.0.0.1 / localhost / ::1），并主动跳过 REJECT 拦截连接。仅当你手动点击「检查更新」时才会请求 GitHub Releases API。",
    guide_s6_title: "6. 检查更新与问题反馈",
    guide_s6_body: "仅在你手动点击时查询 GitHub Releases 最新版本，不会后台联网，也不会自动下载或静默覆盖程序；遇到问题可前往 GitHub 提交反馈并附带脱敏诊断信息。",
    update_check_btn: "检查更新",
    update_checking: "正在检查更新...",
    update_open_download_btn: "打开下载页",
    update_open_releases_btn: "全部版本",
    update_available_title: "发现新版本",
    update_error_title: "检查更新失败",
    feedback_issue_btn: "反馈问题",
    feedback_copy_diag_btn: "复制诊断信息",
    feedback_diag_copied: "已复制脱敏诊断信息（不含路径与流量隐私）",
    url_blocked_prefix: "已拦截不安全链接",
};

static EN_TEXTS: UiTexts = UiTexts {
    app_title: "Clash Traffic Stats",
    status_starting: "Connecting...",
    status_auth_failed: "Auth failed (401/403)",
    status_db_error: "Database error",
    guide_btn: "Guide",
    guide_tooltip: "Usage Guide, Updates & Feedback",
    lang_btn: "中文",
    lang_tooltip: "切换为中文",
    autostart_label: "Autostart",
    autostart_tooltip: "Start silently to system tray at login",
    autostart_enabled_toast: "Autostart enabled (starts silently to tray)",
    autostart_disabled_toast: "Autostart disabled",
    autostart_failed_prefix: "Failed to toggle autostart",
    refresh_tooltip: "Flush DB & refresh now",
    refresh_toast: "Traffic data refreshed",
    theme_to_light: "Switch to light mode",
    theme_to_dark: "Switch to dark mode",
    date_range_prefix: "Range",
    drilled_day_prefix: "Drilled",
    db_read_error_prefix: "Failed to read traffic data",
    db_open_error_prefix: "Cannot open database read-only",

    kpi_proxy_title: "Proxy Traffic (Plan Quota)",
    kpi_direct_title: "Direct Traffic (Bypass)",
    kpi_total_title: "Total Traffic & Split",
    kpi_apps_title: "Active Apps",
    proxy_short: "Proxy",
    direct_short: "Direct",
    no_traffic: "No traffic",

    trend_title: "Daily Traffic Trend",
    trend_title_90d: "Daily Traffic Trend (Last 90d)",
    trend_no_data: "No data",
    trend_expand: "Expand",
    trend_collapse: "Collapse",

    tab_apps: "Apps",
    tab_domains: "Domains",
    expand_all: "Expand All",
    collapse_all: "Collapse All",
    expand_all_tooltip: "Expand domain breakdowns for all visible apps",
    collapse_all_tooltip: "Collapse all expanded domain breakdowns",
    hint_app: "Click an app row to expand domains · Click headers to sort",
    hint_domain: "Virtualized global domain list · Click headers to sort",
    search_placeholder: "Search app / process / domain",
    filter_all: "All",
    filter_proxy: "Proxy",
    filter_direct: "Direct",
    col_app: "Application",
    col_domain: "Domain / IP",
    col_proxy: "Proxy",
    col_direct: "Direct",
    col_total: "Total",
    col_ratio: "Share",
    col_actions: "Quick Rules",
    btn_direct_rule: "Direct Rule",
    btn_direct: "Direct",
    btn_reject: "Reject",
    tooltip_copy_app_direct: "Copy Clash PROCESS-NAME DIRECT rule",
    tooltip_copy_host_direct: "Copy domain/IP DIRECT rule",
    tooltip_copy_host_reject: "Copy domain/IP REJECT rule",
    empty_apps: "No application traffic matches the current filter",
    empty_domains: "No domain traffic matches the current filter",

    footer_privacy: "Local SQLite WAL · Loopback only · No cloud upload",
    last_synced: "Synced",

    tray_show: "Open Dashboard",
    tray_autostart: "Start at Login",
    tray_quit: "Quit",

    guide_title: "Usage Guide",
    guide_mode_portable: "Portable (.portable)",
    guide_mode_installed: GUIDE_MODE_INSTALLED_EN,
    guide_s1_title: "1. Quick Start & Clash Verge Setup",
    guide_s1_body: "This desktop client auto-reads Clash Verge's external controller and secret (default 127.0.0.1:9097) with no Python required. If status shows Waiting API, enable External Controller in Clash Verge → Settings and save.",
    guide_s1_controller_label: "Detected controller",
    guide_s2_title: "2. Color Legend & Interactions",
    guide_s2_body: "Blue represents Proxy traffic (uses your proxy plan); Green represents Direct traffic (bypasses proxy). Click any app row to toggle domain details, use Expand All / Collapse All for bulk toggling, and click column headers to sort.",
    guide_s3_title: "3. One-Click Clash Routing Rules",
    guide_s3_body: "When an app or domain is routed incorrectly, click Direct Rule / Direct / Reject on the right to copy standard Clash rules (PROCESS-NAME / DOMAIN / IP-CIDR) and paste them into Clash Verge overrides or scripts.",
    guide_s4_title: "4. System Tray, Autostart & Storage",
    guide_s4_body: "Closing the window keeps the lightweight collector running in the system tray. Right-click the tray icon and choose Quit to exit fully. Upgrading never overwrites your database or language settings below.",
    guide_copy_db_path: "Copy DB Path",
    guide_s5_title: "5. Local Privacy & Security",
    guide_s5_body: "All data stays inside a local SQLite WAL database with zero background telemetry. The collector strictly enforces loopback-only endpoints (127.0.0.1 / localhost / ::1) and skips REJECT connections. Network access only occurs when you manually click Check Updates.",
    guide_s6_title: "6. Updates & Feedback",
    guide_s6_body: "Checks GitHub Releases only when clicked—no background network requests and no silent downloads. Report bugs on GitHub with sanitized diagnostic info.",
    update_check_btn: "Check Updates",
    update_checking: "Checking for updates...",
    update_open_download_btn: "Open Download Page",
    update_open_releases_btn: "Releases",
    update_available_title: "Update Available",
    update_error_title: "Update Check Failed",
    feedback_issue_btn: "Report Issue",
    feedback_copy_diag_btn: "Copy Diagnostics",
    feedback_diag_copied: "Copied sanitized diagnostics (no paths or traffic data)",
    url_blocked_prefix: "Blocked unsafe URL",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lang_roundtrip_and_invalid_inputs() {
        assert_eq!(Lang::from_code("zh"), Some(Lang::Zh));
        assert_eq!(Lang::from_code("ZH-CN"), Some(Lang::Zh));
        assert_eq!(Lang::from_code("en"), Some(Lang::En));
        assert_eq!(Lang::from_code("en-US"), Some(Lang::En));
        assert_eq!(Lang::from_code("fr"), None);
        assert_eq!(Lang::from_code(""), None);

        assert_eq!(Lang::Zh.toggle(), Lang::En);
        assert_eq!(Lang::En.toggle(), Lang::Zh);
    }

    #[test]
    fn all_range_labels_are_non_empty_and_localized() {
        for range in TimeRange::ALL {
            let zh = Lang::Zh.range_label(range);
            let en = Lang::En.range_label(range);
            assert!(!zh.is_empty());
            assert!(!en.is_empty());
            assert_ne!(zh, en, "expected distinct labels for {range:?}");
        }
    }

    #[test]
    fn update_and_feedback_texts_are_non_empty_and_localized() {
        let zh = Lang::Zh.texts();
        let en = Lang::En.texts();
        for (z, e) in [
            (zh.guide_tooltip, en.guide_tooltip),
            (zh.guide_s6_title, en.guide_s6_title),
            (zh.guide_s6_body, en.guide_s6_body),
            (zh.update_check_btn, en.update_check_btn),
            (zh.update_checking, en.update_checking),
            (zh.update_open_download_btn, en.update_open_download_btn),
            (zh.update_open_releases_btn, en.update_open_releases_btn),
            (zh.update_available_title, en.update_available_title),
            (zh.update_error_title, en.update_error_title),
            (zh.feedback_issue_btn, en.feedback_issue_btn),
            (zh.feedback_copy_diag_btn, en.feedback_copy_diag_btn),
            (zh.feedback_diag_copied, en.feedback_diag_copied),
            (zh.url_blocked_prefix, en.url_blocked_prefix),
        ] {
            assert!(!z.is_empty());
            assert!(!e.is_empty());
            assert_ne!(z, e);
        }

        use crate::updater::UpdateError;
        for err in [
            UpdateError::Network(12007),
            UpdateError::HttpStatus(500),
            UpdateError::RateLimited(429),
            UpdateError::NoPublishedRelease,
            UpdateError::ResponseTooLarge,
            UpdateError::InvalidJson("eof".into()),
            UpdateError::InvalidVersion("bad".into()),
            UpdateError::InvalidRelease("v0.2.0-beta.1".into()),
            UpdateError::DisallowedUrl("https://evil.com".into()),
        ] {
            let z = Lang::Zh.format_update_error(&err);
            let e = Lang::En.format_update_error(&err);
            assert!(!z.is_empty());
            assert!(!e.is_empty());
            assert_ne!(z, e);
        }

        assert_ne!(
            Lang::Zh.format_update_up_to_date("0.1.0"),
            Lang::En.format_update_up_to_date("0.1.0")
        );
        assert_ne!(
            Lang::Zh.format_update_available_badge("0.2.0"),
            Lang::En.format_update_available_badge("0.2.0")
        );
        assert_ne!(
            Lang::Zh.format_update_available_msg("0.1.0", "0.2.0"),
            Lang::En.format_update_available_msg("0.1.0", "0.2.0")
        );
    }

    #[test]
    fn collector_and_autostart_errors_are_localized() {
        use crate::autostart::AutostartError;
        use crate::collector::{CollectorIssue, FetchError};

        for issue in [
            CollectorIssue::DbOpen("disk".into()),
            CollectorIssue::DbWrite("readonly".into()),
            CollectorIssue::Fetch(FetchError::SecurityBlocked("0.0.0.0:9097".into())),
            CollectorIssue::Fetch(FetchError::Unauthorized(401)),
            CollectorIssue::Fetch(FetchError::AddressResolve("nx".into())),
            CollectorIssue::Fetch(FetchError::ConnectFailed("refused".into())),
            CollectorIssue::Fetch(FetchError::RequestWrite("broken pipe".into())),
            CollectorIssue::Fetch(FetchError::ResponseRead("timeout".into())),
            CollectorIssue::Fetch(FetchError::ConnectionClosed),
            CollectorIssue::Fetch(FetchError::InvalidHttp("bad status")),
            CollectorIssue::Fetch(FetchError::ResponseTooLarge),
            CollectorIssue::Fetch(FetchError::JsonParse("eof".into())),
        ] {
            let z = Lang::Zh.format_collector_issue(&issue);
            let e = Lang::En.format_collector_issue(&issue);
            assert!(!z.is_empty());
            assert!(!e.is_empty());
            assert_ne!(z, e, "expected localized text for {issue:?}");
        }

        let err = AutostartError::ExePathUnavailable("missing".into());
        assert_ne!(
            Lang::Zh.format_autostart_error(&err),
            Lang::En.format_autostart_error(&err)
        );
    }
}
