mod http_client;
mod selftest;
mod tracker;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use async_channel::Sender;
use jiff::ZonedDateTime;
use rusqlite::Connection;

use crate::app_command::AppCommand;
use crate::config::read_clash_api_config;
use crate::db::{
    flush_pending, format_date, init_db, load_known_meta_apps, query_today_totals,
    today_local_date, TrafficBytes,
};

pub use http_client::FetchError;
pub use selftest::run_self_test;

use http_client::HttpKeepAliveClient;
use tracker::TrafficTracker;

const POLL_INTERVAL: Duration = Duration::from_secs(2);
const RETRY_INTERVAL: Duration = Duration::from_secs(5);
const FLUSH_INTERVAL: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectorPhase {
    Starting,
    Connected,
    WaitingApi,
    SecurityBlocked,
    AuthFailed,
    DbError,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollectorIssue {
    Fetch(FetchError),
    DbOpen(String),
    DbWrite(String),
}

#[derive(Debug, Clone)]
pub struct CollectorStatus {
    pub phase: CollectorPhase,
    pub controller: String,
    pub issue: Option<CollectorIssue>,
    pub last_updated: String,
    pub today_proxy_bytes: u64,
    pub today_direct_bytes: u64,
    pub pending_today: TrafficBytes,
    pub pending_today_iso: String,
    pub flush_gen: u64,
    pub active_connections: usize,
}

impl Default for CollectorStatus {
    fn default() -> Self {
        Self {
            phase: CollectorPhase::Starting,
            controller: crate::config::DEFAULT_CONTROLLER.to_string(),
            issue: None,
            last_updated: String::new(),
            today_proxy_bytes: 0,
            today_direct_bytes: 0,
            pending_today: TrafficBytes::default(),
            pending_today_iso: String::new(),
            flush_gen: 0,
            active_connections: 0,
        }
    }
}

pub struct CollectorHandle {
    status: Arc<Mutex<CollectorStatus>>,
    stop: Arc<AtomicBool>,
    flush_req: Arc<AtomicBool>,
    flush_gen: Arc<AtomicU64>,
    thread: Option<JoinHandle<()>>,
}

impl CollectorHandle {
    pub fn snapshot_status(&self) -> CollectorStatus {
        self.status
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn flush_generation(&self) -> u64 {
        self.flush_gen.load(Ordering::Acquire)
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

pub fn spawn_collector(
    db_path: PathBuf,
    verge_dir: PathBuf,
    cmd_tx: Option<Sender<AppCommand>>,
) -> CollectorHandle {
    let status = Arc::new(Mutex::new(CollectorStatus::default()));
    let stop = Arc::new(AtomicBool::new(false));
    let flush_req = Arc::new(AtomicBool::new(false));
    let flush_gen = Arc::new(AtomicU64::new(0));

    let status_bg = Arc::clone(&status);
    let stop_bg = Arc::clone(&stop);
    let flush_bg = Arc::clone(&flush_req);
    let gen_bg = Arc::clone(&flush_gen);

    let thread = thread::spawn(move || {
        run_collector_loop(db_path, verge_dir, status_bg, stop_bg, flush_bg, gen_bg, cmd_tx);
    });

    CollectorHandle {
        status,
        stop,
        flush_req,
        flush_gen,
        thread: Some(thread),
    }
}

fn run_collector_loop(
    db_path: PathBuf,
    verge_dir: PathBuf,
    status: Arc<Mutex<CollectorStatus>>,
    stop: Arc<AtomicBool>,
    flush_req: Arc<AtomicBool>,
    flush_gen: Arc<AtomicU64>,
    cmd_tx: Option<Sender<AppCommand>>,
) {
    let mut conn: Option<Connection> = None;
    let mut tracker = TrafficTracker::new(Vec::<String>::new());
    let mut http = HttpKeepAliveClient::new();
    let mut last_flush = Instant::now();
    let mut last_cfg_reload = Instant::now() - RETRY_INTERVAL;
    let mut active_verge_dir = verge_dir;
    let mut cfg = read_clash_api_config(&active_verge_dir);
    let mut db_today_cache: (u64, u64) = (0, 0);
    let mut last_notified_totals: Option<(u64, u64)> = None;

    while !stop.load(Ordering::Relaxed) {
        if conn.is_none() {
            match init_db(&db_path) {
                Ok(c) => {
                    let known = load_known_meta_apps(&c).unwrap_or_default();
                    tracker = TrafficTracker::new(known);
                    if let Ok(totals) = query_today_totals(&c, today_local_date()) {
                        db_today_cache = totals;
                    }
                    let cur_gen = flush_gen.fetch_add(1, Ordering::Release) + 1;
                    update_status(&status, |s| {
                        s.flush_gen = cur_gen;
                    });
                    conn = Some(c);
                }
                Err(e) => {
                    let cur_gen = flush_gen.load(Ordering::Acquire);
                    update_status(&status, |s| {
                        s.phase = CollectorPhase::DbError;
                        s.issue = Some(CollectorIssue::DbOpen(e.to_string()));
                        s.flush_gen = cur_gen;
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
                let mut cur_gen = flush_gen.load(Ordering::Acquire);
                if should_flush {
                    let was_empty = tracker.pending.is_empty();
                    if let Some(c) = conn.as_mut() {
                        if let Err(e) = flush_pending(c, &mut tracker.pending) {
                            flush_err = Some(e.to_string());
                        } else {
                            if let Ok(totals) = query_today_totals(c, today) {
                                db_today_cache = totals;
                            }
                            if !was_empty {
                                cur_gen = flush_gen.fetch_add(1, Ordering::Release) + 1;
                            }
                        }
                    }
                    last_flush = Instant::now();
                }

                let pending_today = tracker.pending_today_totals(&today_iso);
                let total_proxy = db_today_cache.0.saturating_add(pending_today.proxy_total());
                let total_direct = db_today_cache.1.saturating_add(pending_today.direct_total());

                update_status(&status, |s| {
                    if let Some(err) = flush_err {
                        s.phase = CollectorPhase::DbError;
                        s.issue = Some(CollectorIssue::DbWrite(err));
                    } else {
                        s.phase = CollectorPhase::Connected;
                        s.issue = None;
                    }
                    s.controller = ctrl_display;
                    s.active_connections = active_count;
                    s.today_proxy_bytes = total_proxy;
                    s.today_direct_bytes = total_direct;
                    s.pending_today = pending_today;
                    s.pending_today_iso = today_iso;
                    s.flush_gen = cur_gen;
                    s.last_updated = now_hms();
                });

                let cur_totals = (total_proxy, total_direct);
                if last_notified_totals != Some(cur_totals) {
                    last_notified_totals = Some(cur_totals);
                    if let Some(tx) = &cmd_tx {
                        let _ = tx.try_send(AppCommand::RefreshTrayTooltip);
                    }
                }

                sleep_interruptible(POLL_INTERVAL, &stop, &flush_req);
            }
            Err(fetch_err) => {
                tracker.reset_stream();
                last_cfg_reload = Instant::now() - RETRY_INTERVAL;
                let (phase, controller) = match &fetch_err {
                    FetchError::SecurityBlocked(addr) => {
                        (CollectorPhase::SecurityBlocked, addr.clone())
                    }
                    FetchError::Unauthorized(_) => (CollectorPhase::AuthFailed, ctrl_display),
                    _ => (CollectorPhase::WaitingApi, ctrl_display),
                };
                let cur_gen = flush_gen.load(Ordering::Acquire);
                update_status(&status, |s| {
                    s.phase = phase;
                    s.controller = controller;
                    s.issue = Some(CollectorIssue::Fetch(fetch_err));
                    s.active_connections = 0;
                    s.flush_gen = cur_gen;
                    s.last_updated = now_hms();
                });
                sleep_interruptible(RETRY_INTERVAL, &stop, &flush_req);
            }
        }
    }

    if let Some(c) = conn.as_mut() {
        let _ = flush_pending(c, &mut tracker.pending);
    }
}
