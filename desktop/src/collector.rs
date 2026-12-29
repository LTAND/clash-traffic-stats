use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use jiff::ZonedDateTime;
use rusqlite::Connection;
use serde::Deserialize;

use crate::config::{read_clash_api_config, ClashApiConfig};
use crate::db::{
    flush_pending, format_date, init_db, load_known_meta_apps, query_today_totals,
    today_local_date, PendingBatch,
};
use crate::pe_meta::read_pe_description;

const POLL_INTERVAL: Duration = Duration::from_secs(2);
const RETRY_INTERVAL: Duration = Duration::from_secs(5);
const FLUSH_INTERVAL: Duration = Duration::from_secs(15);
const HTTP_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectorPhase {
    Starting,
    Connected,
    WaitingApi,
    SecurityBlocked,
    AuthFailed,
    DbError,
}

#[derive(Debug, Clone)]
pub struct CollectorStatus {
    pub phase: CollectorPhase,
    pub controller: String,
    pub detail: String,
    pub last_updated: String,
    pub today_proxy_bytes: u64,
    pub today_direct_bytes: u64,
    pub active_connections: usize,
}

impl Default for CollectorStatus {
    fn default() -> Self {
        Self {
            phase: CollectorPhase::Starting,
            controller: crate::config::DEFAULT_CONTROLLER.to_string(),
            detail: String::new(),
            last_updated: String::new(),
            today_proxy_bytes: 0,
            today_direct_bytes: 0,
            active_connections: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainKind {
    Proxy,
    Direct,
    Reject,
}

#[derive(Debug, Deserialize)]
pub struct ConnectionsPayload {
    #[serde(default)]
    pub connections: Option<Vec<ConnectionItem>>,
}

#[derive(Debug, Deserialize)]
pub struct ConnectionItem {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub upload: u64,
    #[serde(default)]
    pub download: u64,
    #[serde(default)]
    pub chains: Vec<String>,
    #[serde(default)]
    pub metadata: ConnectionMetadata,
}

#[derive(Debug, Default, Deserialize)]
pub struct ConnectionMetadata {
    #[serde(default)]
    pub process: String,
    #[serde(default, rename = "processPath")]
    pub process_path: String,
    #[serde(default)]
    pub host: String,
    #[serde(default, rename = "destinationIP")]
    pub destination_ip: String,
}

pub fn extract_app_name(meta: &ConnectionMetadata) -> String {
    let proc_name = meta.process.trim();
    if !proc_name.is_empty() {
        return proc_name.to_string();
    }
    let path = meta.process_path.trim();
    if !path.is_empty() {
        let normalized = path.replace('/', "\\");
        if let Some(base) = normalized.rsplit('\\').next()
            && !base.is_empty()
        {
            return base.to_string();
        }
    }
    "System / Unknown".to_string()
}

pub fn extract_host(meta: &ConnectionMetadata) -> String {
    let host = meta.host.trim().to_ascii_lowercase();
    if !host.is_empty() {
        return host;
    }
    let ip = meta.destination_ip.trim();
    if !ip.is_empty() {
        return ip.to_string();
    }
    "(unknown)".to_string()
}

pub fn classify_chain(chains: &[String]) -> ChainKind {
    let Some(first) = chains.first() else {
        return ChainKind::Direct;
    };
    let leaf = first.trim().to_ascii_uppercase();
    if leaf.starts_with("REJECT") {
        ChainKind::Reject
    } else if matches!(leaf.as_str(), "DIRECT" | "COMPATIBLE" | "PASS") {
        ChainKind::Direct
    } else {
        ChainKind::Proxy
    }
}

pub struct TrafficTracker {
    seeded: bool,
    seen_conns: HashMap<String, (u64, u64)>,
    pub pending: PendingBatch,
    checked_apps: HashSet<String>,
}

impl TrafficTracker {
    pub fn new(existing_meta_apps: impl IntoIterator<Item = String>) -> Self {
        Self {
            seeded: false,
            seen_conns: HashMap::new(),
            pending: PendingBatch::default(),
            checked_apps: existing_meta_apps.into_iter().collect(),
        }
    }

    pub fn reset_stream(&mut self) {
        self.seeded = false;
        self.seen_conns.clear();
    }

    fn maybe_record_meta(&mut self, app: &str, meta: &ConnectionMetadata) {
        if app == "System / Unknown" || self.checked_apps.contains(app) {
            return;
        }
        let path = meta.process_path.trim();
        if path.is_empty() {
            return;
        }
        self.checked_apps.insert(app.to_string());
        if let Some(desc) = read_pe_description(path)
            && desc.to_lowercase() != app.to_lowercase()
        {
            self.pending.meta.insert(app.to_string(), desc);
        }
    }

    pub fn process_snapshot(&mut self, payload: &ConnectionsPayload, day: &str) -> usize {
        let conns = payload.connections.as_deref().unwrap_or(&[]);
        let mut next_seen: HashMap<String, (u64, u64)> = HashMap::with_capacity(conns.len());

        if !self.seeded {
            for conn in conns {
                if conn.id.is_empty() {
                    continue;
                }
                next_seen.insert(conn.id.clone(), (conn.upload, conn.download));
                let app = extract_app_name(&conn.metadata);
                self.maybe_record_meta(&app, &conn.metadata);
            }
            self.seen_conns = next_seen;
            self.seeded = true;
            return conns.len();
        }

        for conn in conns {
            if conn.id.is_empty() {
                continue;
            }
            let (du, dd) = match self.seen_conns.get(&conn.id) {
                None => (conn.upload, conn.download),
                Some(&(prev_u, prev_d)) => (
                    conn.upload.saturating_sub(prev_u),
                    conn.download.saturating_sub(prev_d),
                ),
            };
            next_seen.insert(conn.id.clone(), (conn.upload, conn.download));

            let app = extract_app_name(&conn.metadata);
            self.maybe_record_meta(&app, &conn.metadata);

            if du == 0 && dd == 0 {
                continue;
            }

            let kind = classify_chain(&conn.chains);
            if kind == ChainKind::Reject {
                continue;
            }

            let host = extract_host(&conn.metadata);
            let app_entry = self
                .pending
                .apps
                .entry((day.to_string(), app.clone()))
                .or_default();
            let dom_entry = self
                .pending
                .domains
                .entry((day.to_string(), app, host))
                .or_default();

            match kind {
                ChainKind::Direct => {
                    app_entry.direct_up = app_entry.direct_up.saturating_add(du);
                    app_entry.direct_down = app_entry.direct_down.saturating_add(dd);
                    dom_entry.direct_up = dom_entry.direct_up.saturating_add(du);
                    dom_entry.direct_down = dom_entry.direct_down.saturating_add(dd);
                }
                ChainKind::Proxy => {
                    app_entry.proxy_up = app_entry.proxy_up.saturating_add(du);
                    app_entry.proxy_down = app_entry.proxy_down.saturating_add(dd);
                    dom_entry.proxy_up = dom_entry.proxy_up.saturating_add(du);
                    dom_entry.proxy_down = dom_entry.proxy_down.saturating_add(dd);
                }
                ChainKind::Reject => {}
            }
        }

        self.seen_conns = next_seen;
        conns.len()
    }

    pub fn pending_today_totals(&self, today: &str) -> (u64, u64) {
        let mut p = 0u64;
        let mut d = 0u64;
        for ((day, _), tb) in &self.pending.apps {
            if day == today {
                p = p.saturating_add(tb.proxy_total());
                d = d.saturating_add(tb.direct_total());
            }
        }
        (p, d)
    }
}

#[derive(Debug)]
pub enum FetchError {
    SecurityBlocked(String),
    Unauthorized(u16),
    HttpStatus(u16),
    Io(String),
    Parse(String),
}

enum ControllerStream {
    Tcp(TcpStream),
    #[cfg(unix)]
    Unix(std::os::unix::net::UnixStream),
}

impl std::io::Read for ControllerStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Self::Tcp(s) => s.read(buf),
            #[cfg(unix)]
            Self::Unix(s) => s.read(buf),
        }
    }
}

impl Write for ControllerStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Self::Tcp(s) => s.write(buf),
            #[cfg(unix)]
            Self::Unix(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Self::Tcp(s) => s.flush(),
            #[cfg(unix)]
            Self::Unix(s) => s.flush(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ControllerTarget {
    Tcp(String, u16),
    #[cfg(unix)]
    Unix(PathBuf),
}

pub struct HttpKeepAliveClient {
    conn: Option<(ControllerTarget, BufReader<ControllerStream>)>,
}

impl HttpKeepAliveClient {
    pub fn new() -> Self {
        Self { conn: None }
    }

    pub fn close(&mut self) {
        self.conn = None;
    }

    fn connect_tcp(host: &str, port: u16) -> Result<BufReader<ControllerStream>, FetchError> {
        let addrs: Vec<SocketAddr> = (host, port)
            .to_socket_addrs()
            .map_err(|e| FetchError::Io(format!("地址解析失败: {e}")))?
            .collect();
        let mut last_err = None;
        for addr in addrs {
            match TcpStream::connect_timeout(&addr, HTTP_TIMEOUT) {
                Ok(stream) => {
                    let _ = stream.set_read_timeout(Some(HTTP_TIMEOUT));
                    let _ = stream.set_write_timeout(Some(HTTP_TIMEOUT));
                    let _ = stream.set_nodelay(true);
                    return Ok(BufReader::new(ControllerStream::Tcp(stream)));
                }
                Err(e) => last_err = Some(e),
            }
        }
        Err(FetchError::Io(
            last_err
                .map(|e| e.to_string())
                .unwrap_or_else(|| "无法连接外部控制端口".to_string()),
        ))
    }

    #[cfg(unix)]
    fn connect_unix(path: &std::path::Path) -> Result<BufReader<ControllerStream>, FetchError> {
        let stream = std::os::unix::net::UnixStream::connect(path)
            .map_err(|e| FetchError::Io(format!("无法连接 Unix Socket ({}): {e}", path.display())))?;
        let _ = stream.set_read_timeout(Some(HTTP_TIMEOUT));
        let _ = stream.set_write_timeout(Some(HTTP_TIMEOUT));
        Ok(BufReader::new(ControllerStream::Unix(stream)))
    }

    pub fn fetch_connections(
        &mut self,
        cfg: &ClashApiConfig,
    ) -> Result<ConnectionsPayload, FetchError> {
        if !cfg.allowed_loopback {
            self.close();
            return Err(FetchError::SecurityBlocked(cfg.display_addr()));
        }

        #[cfg(unix)]
        let target = if let Some(sock) = &cfg.unix_socket {
            ControllerTarget::Unix(sock.clone())
        } else {
            ControllerTarget::Tcp(cfg.host.clone(), cfg.port)
        };
        #[cfg(not(unix))]
        let target = ControllerTarget::Tcp(cfg.host.clone(), cfg.port);

        let need_new = !matches!(self.conn.as_ref(), Some((cur, _)) if cur == &target);
        if need_new {
            let reader = match &target {
                ControllerTarget::Tcp(host, port) => Self::connect_tcp(host, *port)?,
                #[cfg(unix)]
                ControllerTarget::Unix(path) => Self::connect_unix(path)?,
            };
            self.conn = Some((target, reader));
        }

        let mut req = format!(
            "GET /connections HTTP/1.1\r\nHost: {}\r\nConnection: keep-alive\r\n",
            cfg.host_header()
        );
        if !cfg.secret.is_empty() {
            req.push_str(&format!("Authorization: Bearer {}\r\n", cfg.secret));
        }
        req.push_str("\r\n");

        let reader = &mut self.conn.as_mut().unwrap().1;
        if let Err(e) = reader.get_mut().write_all(req.as_bytes()).and_then(|_| reader.get_mut().flush()) {
            self.close();
            return Err(FetchError::Io(format!("请求发送失败: {e}")));
        }

        let result = read_http_response(reader);
        match result {
            Ok((status, body, keep_alive)) => {
                if !keep_alive {
                    self.close();
                }
                if status == 401 || status == 403 {
                    return Err(FetchError::Unauthorized(status));
                }
                if status != 200 {
                    return Err(FetchError::HttpStatus(status));
                }
                serde_json::from_slice::<ConnectionsPayload>(&body)
                    .map_err(|e| FetchError::Parse(format!("JSON 解析失败: {e}")))
            }
            Err(e) => {
                self.close();
                Err(e)
            }
        }
    }
}

fn read_http_response<R: BufRead>(reader: &mut R) -> Result<(u16, Vec<u8>, bool), FetchError> {
    let mut status_line = String::new();
    let n = reader
        .read_line(&mut status_line)
        .map_err(|e| FetchError::Io(format!("读取响应失败: {e}")))?;
    if n == 0 {
        return Err(FetchError::Io("连接已关闭 (EOF)".to_string()));
    }
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .ok_or_else(|| FetchError::Parse("无效的 HTTP 状态行".to_string()))?
        .parse()
        .map_err(|_| FetchError::Parse("无效的 HTTP 状态码".to_string()))?;

    let mut content_length: Option<usize> = None;
    let mut chunked = false;
    let mut keep_alive = !status_line.starts_with("HTTP/1.0");

    loop {
        let mut line = String::new();
        let bytes = reader
            .read_line(&mut line)
            .map_err(|e| FetchError::Io(format!("读取响应头失败: {e}")))?;
        if bytes == 0 {
            return Err(FetchError::Io("响应头中断".to_string()));
        }
        let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
        if trimmed.is_empty() {
            break;
        }
        if let Some((name, val)) = trimmed.split_once(':') {
            let name_low = name.trim().to_ascii_lowercase();
            let val_trim = val.trim();
            match name_low.as_str() {
                "content-length" => {
                    content_length = val_trim.parse::<usize>().ok();
                }
                "transfer-encoding" => {
                    if val_trim.to_ascii_lowercase().contains("chunked") {
                        chunked = true;
                    }
                }
                "connection" => {
                    let v = val_trim.to_ascii_lowercase();
                    if v.contains("close") {
                        keep_alive = false;
                    } else if v.contains("keep-alive") {
                        keep_alive = true;
                    }
                }
                _ => {}
            }
        }
    }

    let body = if chunked {
        read_chunked_body(reader)?
    } else if let Some(len) = content_length {
        if len > 64 * 1024 * 1024 {
            return Err(FetchError::Parse("响应体过大".to_string()));
        }
        let mut buf = vec![0u8; len];
        reader
            .read_exact(&mut buf)
            .map_err(|e| FetchError::Io(format!("读取响应体失败: {e}")))?;
        buf
    } else {
        keep_alive = false;
        let mut buf = Vec::new();
        reader
            .read_to_end(&mut buf)
            .map_err(|e| FetchError::Io(format!("读取响应体失败: {e}")))?;
        buf
    };

    Ok((status, body, keep_alive))
}

fn read_chunked_body<R: BufRead>(reader: &mut R) -> Result<Vec<u8>, FetchError> {
    let mut out = Vec::new();
    loop {
        let mut size_line = String::new();
        let n = reader
            .read_line(&mut size_line)
            .map_err(|e| FetchError::Io(format!("读取 chunk 长度失败: {e}")))?;
        if n == 0 {
            return Err(FetchError::Io("chunk 响应中断".to_string()));
        }
        let size_hex = size_line
            .trim()
            .split(';')
            .next()
            .unwrap_or("")
            .trim();
        let chunk_len = usize::from_str_radix(size_hex, 16)
            .map_err(|_| FetchError::Parse(format!("无效的 chunk 长度: {size_hex}")))?;
        if chunk_len == 0 {
            // Drain trailing headers until blank line
            loop {
                let mut tail = String::new();
                let r = reader
                    .read_line(&mut tail)
                    .map_err(|e| FetchError::Io(format!("读取 chunk 尾部失败: {e}")))?;
                if r == 0 || tail.trim_end_matches(&['\r', '\n'][..]).is_empty() {
                    break;
                }
            }
            break;
        }
        if out.len().saturating_add(chunk_len) > 64 * 1024 * 1024 {
            return Err(FetchError::Parse("chunk 响应体过大".to_string()));
        }
        let start = out.len();
        out.resize(start + chunk_len, 0);
        reader
            .read_exact(&mut out[start..])
            .map_err(|e| FetchError::Io(format!("读取 chunk 数据失败: {e}")))?;
        let mut crlf = [0u8; 2];
        let _ = reader.read_exact(&mut crlf);
    }
    Ok(out)
}

pub struct CollectorHandle {
    status: Arc<Mutex<CollectorStatus>>,
    stop: Arc<AtomicBool>,
    flush_req: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl CollectorHandle {
    pub fn snapshot_status(&self) -> CollectorStatus {
        self.status
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn request_flush(&self) {
        self.flush_req.store(true, Ordering::Relaxed);
    }

    pub fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for CollectorHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn now_hms() -> String {
    let z = ZonedDateTime::now();
    format!("{:02}:{:02}:{:02}", z.hour(), z.minute(), z.second())
}

fn update_status(shared: &Arc<Mutex<CollectorStatus>>, f: impl FnOnce(&mut CollectorStatus)) {
    if let Ok(mut g) = shared.lock() {
        f(&mut g);
    }
}

fn sleep_interruptible(duration: Duration, stop: &AtomicBool, flush_req: &AtomicBool) {
    let start = Instant::now();
    while start.elapsed() < duration {
        if stop.load(Ordering::Relaxed) || flush_req.load(Ordering::Relaxed) {
            return;
        }
        thread::sleep(Duration::from_millis(120));
    }
}

pub fn spawn_collector(db_path: PathBuf, verge_dir: PathBuf) -> CollectorHandle {
    let status = Arc::new(Mutex::new(CollectorStatus::default()));
    let stop = Arc::new(AtomicBool::new(false));
    let flush_req = Arc::new(AtomicBool::new(false));

    let status_bg = Arc::clone(&status);
    let stop_bg = Arc::clone(&stop);
    let flush_bg = Arc::clone(&flush_req);

    let thread = thread::spawn(move || {
        run_collector_loop(db_path, verge_dir, status_bg, stop_bg, flush_bg);
    });

    CollectorHandle {
        status,
        stop,
        flush_req,
        thread: Some(thread),
    }
}

fn run_collector_loop(
    db_path: PathBuf,
    verge_dir: PathBuf,
    status: Arc<Mutex<CollectorStatus>>,
    stop: Arc<AtomicBool>,
    flush_req: Arc<AtomicBool>,
) {
    let mut conn: Option<Connection> = None;
    let mut tracker = TrafficTracker::new(Vec::<String>::new());
    let mut http = HttpKeepAliveClient::new();
    let mut last_flush = Instant::now();
    let mut last_cfg_reload = Instant::now() - RETRY_INTERVAL;
    let mut active_verge_dir = verge_dir;
    let mut cfg = read_clash_api_config(&active_verge_dir);
    let mut db_today_cache: (u64, u64) = (0, 0);

    while !stop.load(Ordering::Relaxed) {
        // Open SQLite connection if needed
        if conn.is_none() {
            match init_db(&db_path) {
                Ok(c) => {
                    let known = load_known_meta_apps(&c).unwrap_or_default();
                    tracker = TrafficTracker::new(known);
                    if let Ok(totals) = query_today_totals(&c, today_local_date()) {
                        db_today_cache = totals;
                    }
                    conn = Some(c);
                }
                Err(e) => {
                    update_status(&status, |s| {
                        s.phase = CollectorPhase::DbError;
                        s.detail = format!("无法打开本地 SQLite 数据库: {e}");
                        s.last_updated = now_hms();
                    });
                    sleep_interruptible(RETRY_INTERVAL, &stop, &flush_req);
                    continue;
                }
            }
        }

        if last_cfg_reload.elapsed() >= RETRY_INTERVAL {
            if !active_verge_dir.join("clash-verge.yaml").exists()
                && !active_verge_dir.join("config.yaml").exists()
            {
                active_verge_dir = crate::config::default_clash_verge_dir();
            }
            cfg = read_clash_api_config(&active_verge_dir);
            last_cfg_reload = Instant::now();
        }

        let ctrl_display = cfg.display_addr();
        let today = today_local_date();
        let today_iso = format_date(today);

        match http.fetch_connections(&cfg) {
            Ok(payload) => {
                let active_count = tracker.process_snapshot(&payload, &today_iso);
                let force_flush = flush_req.swap(false, Ordering::Relaxed);
                let should_flush = force_flush || last_flush.elapsed() >= FLUSH_INTERVAL;

                let mut flush_err: Option<String> = None;
                if should_flush {
                    if let Some(c) = conn.as_mut() {
                        if let Err(e) = flush_pending(c, &mut tracker.pending) {
                            flush_err = Some(e.to_string());
                        } else if let Ok(totals) = query_today_totals(c, today) {
                            db_today_cache = totals;
                        }
                    }
                    last_flush = Instant::now();
                }

                let (pend_p, pend_d) = tracker.pending_today_totals(&today_iso);
                update_status(&status, |s| {
                    if let Some(err) = flush_err {
                        s.phase = CollectorPhase::DbError;
                        s.detail = format!("写入 SQLite 失败: {err}");
                    } else {
                        s.phase = CollectorPhase::Connected;
                        s.detail = String::new();
                    }
                    s.controller = ctrl_display;
                    s.active_connections = active_count;
                    s.today_proxy_bytes = db_today_cache.0.saturating_add(pend_p);
                    s.today_direct_bytes = db_today_cache.1.saturating_add(pend_d);
                    s.last_updated = now_hms();
                });

                sleep_interruptible(POLL_INTERVAL, &stop, &flush_req);
            }
            Err(FetchError::SecurityBlocked(addr)) => {
                tracker.reset_stream();
                last_cfg_reload = Instant::now() - RETRY_INTERVAL;
                update_status(&status, |s| {
                    s.phase = CollectorPhase::SecurityBlocked;
                    s.controller = addr.clone();
                    s.detail = format!(
                        "已拦截非本机回环地址 ({addr})。为保证安全，仅允许连接 127.0.0.1 / localhost / ::1。"
                    );
                    s.active_connections = 0;
                    s.last_updated = now_hms();
                });
                sleep_interruptible(RETRY_INTERVAL, &stop, &flush_req);
            }
            Err(FetchError::Unauthorized(code)) => {
                tracker.reset_stream();
                last_cfg_reload = Instant::now() - RETRY_INTERVAL;
                update_status(&status, |s| {
                    s.phase = CollectorPhase::AuthFailed;
                    s.controller = ctrl_display;
                    s.detail = format!(
                        "Clash 外部控制返回 HTTP {code}，密钥 (secret) 不匹配或无权限。请检查 Clash Verge 设置。"
                    );
                    s.active_connections = 0;
                    s.last_updated = now_hms();
                });
                sleep_interruptible(RETRY_INTERVAL, &stop, &flush_req);
            }
            Err(FetchError::HttpStatus(code)) => {
                tracker.reset_stream();
                last_cfg_reload = Instant::now() - RETRY_INTERVAL;
                update_status(&status, |s| {
                    s.phase = CollectorPhase::WaitingApi;
                    s.controller = ctrl_display;
                    s.detail = format!("HTTP {code}");
                    s.active_connections = 0;
                    s.last_updated = now_hms();
                });
                sleep_interruptible(RETRY_INTERVAL, &stop, &flush_req);
            }
            Err(FetchError::Io(msg)) | Err(FetchError::Parse(msg)) => {
                tracker.reset_stream();
                last_cfg_reload = Instant::now() - RETRY_INTERVAL;
                update_status(&status, |s| {
                    s.phase = CollectorPhase::WaitingApi;
                    s.controller = ctrl_display;
                    s.detail = msg;
                    s.active_connections = 0;
                    s.last_updated = now_hms();
                });
                sleep_interruptible(RETRY_INTERVAL, &stop, &flush_req);
            }
        }
    }

    // Final flush before exiting
    if let Some(c) = conn.as_mut() {
        let _ = flush_pending(c, &mut tracker.pending);
    }
}

/// Headless end-to-end verification against a local ephemeral mock server and temp SQLite DB.
pub fn run_self_test() -> Result<(), String> {
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();

    let snap1 = r#"{"connections":[
        {"id":"c1","upload":1000,"download":5000,"chains":["JP-HY2","Proxy"],"metadata":{"process":"chrome.exe","host":"API.Example.com"}},
        {"id":"c2","upload":200,"download":300,"chains":["DIRECT"],"metadata":{"process":"Weixin.exe","host":"mmbiz.qpic.cn"}}
    ]}"#;
    let snap2 = r#"{"connections":[
        {"id":"c1","upload":1500,"download":7000,"chains":["JP-HY2","Proxy"],"metadata":{"process":"chrome.exe","host":"API.Example.com"}},
        {"id":"c2","upload":450,"download":900,"chains":["DIRECT"],"metadata":{"process":"Weixin.exe","host":"mmbiz.qpic.cn"}},
        {"id":"c3","upload":100,"download":400,"chains":["SG-A","Auto"],"metadata":{"process":"chrome.exe","host":"api.example.com"}},
        {"id":"c4","upload":999,"download":8888,"chains":["REJECT"],"metadata":{"process":"ad.exe","host":"ad.example.com"}},
        {"id":"c5","upload":50,"download":150,"chains":["JP-HY2","Proxy"],"metadata":{"process":"","processPath":"C:\\Apps\\tool.exe","destinationIP":"1.2.3.4"}}
    ]}"#;

    let server_thread = thread::spawn(move || -> Vec<String> {
        let mut auths = Vec::new();
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        for body in [snap1, snap2] {
            let mut line = String::new();
            let mut auth = String::new();
            loop {
                line.clear();
                if reader.read_line(&mut line).unwrap() == 0 {
                    return auths;
                }
                if line.to_ascii_lowercase().starts_with("authorization:") {
                    auth = line.split_once(':').unwrap().1.trim().to_string();
                }
                if line == "\r\n" || line == "\n" {
                    break;
                }
            }
            auths.push(auth);
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{}",
                body.len(),
                body
            );
            stream.write_all(resp.as_bytes()).unwrap();
            stream.flush().unwrap();
        }
        auths
    });

    let cfg = ClashApiConfig {
        host: "127.0.0.1".to_string(),
        port,
        secret: "self-test-secret".to_string(),
        allowed_loopback: true,
        raw_controller: format!("127.0.0.1:{port}"),
        unix_socket: None,
    };

    let tmp_db = std::env::temp_dir().join(format!(
        "clash-gpui-selftest-{}-{}.db",
        std::process::id(),
        ZonedDateTime::now().timestamp().as_nanosecond()
    ));

    let result = (|| -> Result<(), String> {
        let mut db = init_db(&tmp_db).map_err(|e| format!("init_db failed: {e}"))?;
        let mut http = HttpKeepAliveClient::new();
        let mut tracker = TrafficTracker::new(Vec::<String>::new());
        let today = today_local_date();
        let today_iso = format_date(today);

        let p1 = http
            .fetch_connections(&cfg)
            .map_err(|e| format!("fetch 1 failed: {e:?}"))?;
        tracker.process_snapshot(&p1, &today_iso);

        let p2 = http
            .fetch_connections(&cfg)
            .map_err(|e| format!("fetch 2 failed: {e:?}"))?;
        tracker.process_snapshot(&p2, &today_iso);

        flush_pending(&mut db, &mut tracker.pending)
            .map_err(|e| format!("flush failed: {e}"))?;

        let snap = crate::db::query_dashboard(&db, crate::db::TimeRange::Today, today)
            .map_err(|e| format!("query failed: {e}"))?;

        if snap.kpi.proxy_up != 650 || snap.kpi.proxy_down != 2550 {
            return Err(format!(
                "unexpected proxy bytes: up={} down={}",
                snap.kpi.proxy_up, snap.kpi.proxy_down
            ));
        }
        if snap.kpi.direct_up != 250 || snap.kpi.direct_down != 600 {
            return Err(format!(
                "unexpected direct bytes: up={} down={}",
                snap.kpi.direct_up, snap.kpi.direct_down
            ));
        }
        if snap.domains.iter().any(|d| d.host == "ad.example.com") {
            return Err("REJECT host leaked into SQLite!".to_string());
        }
        if snap.kpi.active_apps != 3 {
            return Err(format!("expected 3 active apps, got {}", snap.kpi.active_apps));
        }
        Ok(())
    })();

    let _ = std::fs::remove_file(&tmp_db);
    let _ = std::fs::remove_file(tmp_db.with_extension("db-wal"));
    let _ = std::fs::remove_file(tmp_db.with_extension("db-shm"));

    let auths = server_thread.join().map_err(|_| "mock server panicked".to_string())?;
    if auths != vec!["Bearer self-test-secret", "Bearer self-test-secret"] {
        return Err(format!("unexpected auth headers: {auths:?}"));
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::net::TcpListener;

    #[test]
    fn parses_content_length_and_chunked_responses() {
        let fixed =
            "HTTP/1.1 200 OK\r\nContent-Length: 18\r\nConnection: keep-alive\r\n\r\n{\"connections\":[]}";
        let (st, body, ka) = read_http_response(&mut Cursor::new(fixed.as_bytes())).unwrap();
        assert_eq!(st, 200);
        assert!(ka);
        assert_eq!(body, br#"{"connections":[]}"#);

        let chunked = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n7\r\n{\"conne\r\nb\r\nctions\":[]}\r\n0\r\n\r\n";
        let (st2, body2, ka2) = read_http_response(&mut Cursor::new(&chunked[..])).unwrap();
        assert_eq!(st2, 200);
        assert!(ka2);
        assert_eq!(body2, br#"{"connections":[]}"#);
    }

    #[test]
    fn tracks_deltas_without_double_counting_and_skips_reject() {
        let mut tracker = TrafficTracker::new(Vec::<String>::new());
        let p1: ConnectionsPayload = serde_json::from_str(
            r#"{"connections":[
                {"id":"a","upload":100,"download":500,"chains":["JP"],"metadata":{"process":"chrome.exe","host":"Example.COM"}},
                {"id":"b","upload":50,"download":50,"chains":["DIRECT"],"metadata":{"process":"Weixin.exe","host":"wx.qq.com"}}
            ]}"#,
        )
        .unwrap();
        tracker.process_snapshot(&p1, "2026-05-13");
        assert!(tracker.pending.is_empty(), "initial seed must not count prior bytes");

        // Second snapshot includes delta, counter decrease (must clamp to 0), and REJECT chain (must skip)
        let p2: ConnectionsPayload = serde_json::from_str(
            r#"{"connections":[
                {"id":"a","upload":180,"download":400,"chains":["JP"],"metadata":{"process":"chrome.exe","host":"Example.COM"}},
                {"id":"b","upload":80,"download":90,"chains":["COMPATIBLE"],"metadata":{"process":"Weixin.exe","host":"wx.qq.com"}},
                {"id":"r","upload":999,"download":999,"chains":["REJECT-DROP"],"metadata":{"process":"ad.exe","host":"tracker.test"}}
            ]}"#,
        )
        .unwrap();
        tracker.process_snapshot(&p2, "2026-05-13");

        let chrome = tracker
            .pending
            .apps
            .get(&("2026-05-13".into(), "chrome.exe".into()))
            .unwrap();
        assert_eq!(chrome.proxy_up, 80);
        assert_eq!(chrome.proxy_down, 0); // decrease clamped safely

        let wx = tracker
            .pending
            .apps
            .get(&("2026-05-13".into(), "Weixin.exe".into()))
            .unwrap();
        assert_eq!(wx.direct_up, 30);
        assert_eq!(wx.direct_down, 40);

        assert!(
            !tracker
                .pending
                .apps
                .contains_key(&("2026-05-13".into(), "ad.exe".into()))
        );
    }

    #[test]
    fn blocks_non_loopback_before_connecting() {
        let mut client = HttpKeepAliveClient::new();
        let cfg = ClashApiConfig {
            host: "192.168.1.99".to_string(),
            port: 9097,
            secret: String::new(),
            allowed_loopback: false,
            raw_controller: "192.168.1.99:9097".to_string(),
            unix_socket: None,
        };
        assert!(matches!(
            client.fetch_connections(&cfg),
            Err(FetchError::SecurityBlocked(_))
        ));
    }

    #[test]
    fn reports_http_401_and_malformed_json_explicitly() {
        use std::io::Read;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let t = thread::spawn(move || {
            for resp in [
                "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                "HTTP/1.1 200 OK\r\nContent-Length: 9\r\nConnection: close\r\n\r\nnot-json!",
            ] {
                let (mut s, _) = listener.accept().unwrap();
                let mut buf = [0u8; 512];
                let _ = s.read(&mut buf);
                s.write_all(resp.as_bytes()).unwrap();
            }
        });

        let cfg = ClashApiConfig {
            host: "127.0.0.1".to_string(),
            port,
            secret: "wrong".to_string(),
            allowed_loopback: true,
            raw_controller: format!("127.0.0.1:{port}"),
            unix_socket: None,
        };
        let mut client = HttpKeepAliveClient::new();
        assert!(matches!(
            client.fetch_connections(&cfg),
            Err(FetchError::Unauthorized(401))
        ));
        assert!(matches!(
            client.fetch_connections(&cfg),
            Err(FetchError::Parse(_))
        ));
        t.join().unwrap();
    }

    #[test]
    fn self_test_end_to_end_passes() {
        run_self_test().unwrap();
    }
}
