mod http_client;
mod selftest;
mod tracker;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use async_channel::Sender;
use jiff::ZonedDateTime;
use rusqlite::Connection;

use crate::app_command::AppCommand;
use crate::config::ClashConfigWatcher;
use crate::db::{
    flush_pending, format_date, init_db, load_known_meta_apps, query_today_totals,
    today_local_date, TrafficBytes,
};
use crate::ui::format::format_bytes;

pub use http_client::FetchError;
pub use selftest::run_self_test;

use http_client::HttpKeepAliveClient;
use tracker::TrafficTracker;

const POLL_INTERVAL: Duration = Duration::from_secs(2);
const RETRY_INTERVAL: Duration = Duration::from_secs(5);
const CONNECTED_CFG_STAT_INTERVAL: Duration = Duration::from_secs(15);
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

#[derive(Debug, Clone, PartialEq, Eq)]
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

#[derive(Default)]
struct WakeState {
    stop: bool,
    flush_requested: bool,
}

/// Zero-polling condition variable gate replacing the legacy 120ms sleep busy-loop.
#[derive(Default)]
struct WakeSignal {
    state: Mutex<WakeState>,
    cvar: Condvar,
}

impl WakeSignal {
    fn request_flush(&self) {
        if let Ok(mut g) = self.state.lock() {
            g.flush_requested = true;
            self.cvar.notify_all();
        }
    }

    fn request_stop(&self) {
        if let Ok(mut g) = self.state.lock() {
            g.stop = true;
            self.cvar.notify_all();
        }
    }

    fn is_stopped(&self) -> bool {
        self.state.lock().map(|g| g.stop).unwrap_or(true)
    }

    fn take_flush_request(&self) -> bool {
        if let Ok(mut g) = self.state.lock() {
            let was = g.flush_requested;
            g.flush_requested = false;
            was
        } else {
            false
        }
    }

    fn sleep_interruptible(&self, duration: Duration) {
        let Ok(guard) = self.state.lock() else {
            return;
        };
        let _ = self
            .cvar
            .wait_timeout_while(guard, duration, |s| !s.stop && !s.flush_requested);
    }
}

pub struct CollectorHandle {
    status: Arc<Mutex<Arc<CollectorStatus>>>,
    wake: Arc<WakeSignal>,
    flush_gen: Arc<AtomicU64>,
    ui_observers: Arc<AtomicUsize>,
    notify_pending: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl CollectorHandle {
    #[inline]
    pub fn snapshot_status(&self) -> Arc<CollectorStatus> {
        self.status
            .lock()
            .map(|g| Arc::clone(&g))
            .unwrap_or_else(|_| Arc::new(CollectorStatus::default()))
    }

    #[inline]
    pub fn flush_generation(&self) -> u64 {
        self.flush_gen.load(Ordering::Acquire)
    }

    pub fn request_flush(&self) {
        self.wake.request_flush();
    }

    pub fn register_ui_observer(&self) {
        self.ui_observers.fetch_add(1, Ordering::AcqRel);
    }

    pub fn unregister_ui_observer(&self) {
        let mut current = self.ui_observers.load(Ordering::Acquire);
        while current > 0 {
            match self.ui_observers.compare_exchange_weak(
                current,
                current - 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => break,
                Err(next) => current = next,
            }
        }
    }

    #[inline]
    pub fn clear_notify_pending(&self) {
        self.notify_pending.store(false, Ordering::Release);
    }

    pub fn shutdown(&mut self) {
        self.wake.request_stop();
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

fn publish_status(shared: &Arc<Mutex<Arc<CollectorStatus>>>, next: CollectorStatus) {
    if let Ok(mut g) = shared.lock() {
        *g = Arc::new(next);
    }
}

fn notify_ui_coalesced(cmd_tx: &Option<Sender<AppCommand>>, notify_pending: &AtomicBool) {
    if let Some(tx) = cmd_tx
        && !notify_pending.swap(true, Ordering::AcqRel)
        && tx.try_send(AppCommand::CollectorUpdated).is_err()
    {
        notify_pending.store(false, Ordering::Release);
    }
}

struct LoopShared {
    status: Arc<Mutex<Arc<CollectorStatus>>>,
    wake: Arc<WakeSignal>,
    flush_gen: Arc<AtomicU64>,
    ui_observers: Arc<AtomicUsize>,
    notify_pending: Arc<AtomicBool>,
    cmd_tx: Option<Sender<AppCommand>>,
}

pub fn spawn_collector(
    db_path: PathBuf,
    verge_dir: PathBuf,
    cmd_tx: Option<Sender<AppCommand>>,
) -> CollectorHandle {
    let status = Arc::new(Mutex::new(Arc::new(CollectorStatus::default())));
    let wake = Arc::new(WakeSignal::default());
    let flush_gen = Arc::new(AtomicU64::new(0));
    let ui_observers = Arc::new(AtomicUsize::new(0));
    let notify_pending = Arc::new(AtomicBool::new(false));

    let shared = LoopShared {
        status: Arc::clone(&status),
        wake: Arc::clone(&wake),
        flush_gen: Arc::clone(&flush_gen),
        ui_observers: Arc::clone(&ui_observers),
        notify_pending: Arc::clone(&notify_pending),
        cmd_tx,
    };

    let thread = thread::spawn(move || {
        run_collector_loop(db_path, verge_dir, shared);
    });

    CollectorHandle {
        status,
        wake,
        flush_gen,
        ui_observers,
        notify_pending,
        thread: Some(thread),
    }
}

fn run_collector_loop(db_path: PathBuf, verge_dir: PathBuf, shared: LoopShared) {
    let mut conn: Option<Connection> = None;
    let mut tracker = TrafficTracker::new(Vec::<String>::new());
    let mut http = HttpKeepAliveClient::new();
    let mut cfg_watcher = ClashConfigWatcher::new(verge_dir);
    let mut last_flush = Instant::now();
    let mut last_cfg_stat = Instant::now();
    let mut db_today_cache: (u64, u64) = (0, 0);
    let mut cached_today = today_local_date();
    let mut cached_today_iso = format_date(cached_today);
    let mut last_tray_tip: Option<(String, String)> = None;

    while !shared.wake.is_stopped() {
        let today = today_local_date();
        if today != cached_today {
            cached_today = today;
            cached_today_iso = format_date(today);
            if let Some(c) = conn.as_ref()
                && let Ok(totals) = query_today_totals(c, today)
            {
                db_today_cache = totals;
            } else {
                db_today_cache = (0, 0);
            }
        }

        if conn.is_none() {
            match init_db(&db_path) {
                Ok(c) => {
                    let known = load_known_meta_apps(&c).unwrap_or_default();
                    tracker = TrafficTracker::new(known);
                    if let Ok(totals) = query_today_totals(&c, today) {
                        db_today_cache = totals;
                    }
                    let cur_gen = shared.flush_gen.fetch_add(1, Ordering::Release) + 1;
                    let mut next = (*shared
                        .status
                        .lock()
                        .map(|g| Arc::clone(&g))
                        .unwrap_or_default())
                    .clone();
                    next.flush_gen = cur_gen;
                    publish_status(&shared.status, next);
                    conn = Some(c);
                }
                Err(e) => {
                    let cur_gen = shared.flush_gen.load(Ordering::Acquire);
                    publish_status(
                        &shared.status,
                        CollectorStatus {
                            phase: CollectorPhase::DbError,
                            controller: cfg_watcher.current().display_addr(),
                            issue: Some(CollectorIssue::DbOpen(e.to_string())),
                            last_updated: now_hms(),
                            today_proxy_bytes: 0,
                            today_direct_bytes: 0,
                            pending_today: TrafficBytes::default(),
                            pending_today_iso: cached_today_iso.clone(),
                            flush_gen: cur_gen,
                            active_connections: 0,
                        },
                    );
                    if shared.ui_observers.load(Ordering::Acquire) > 0 {
                        notify_ui_coalesced(&shared.cmd_tx, &shared.notify_pending);
                    }
                    shared.wake.sleep_interruptible(RETRY_INTERVAL);
                    continue;
                }
            }
        }

        if last_cfg_stat.elapsed() >= CONNECTED_CFG_STAT_INTERVAL {
            cfg_watcher.refresh_if_changed();
            last_cfg_stat = Instant::now();
        }

        let cfg = cfg_watcher.current();
        let ctrl_display = cfg.display_addr();

        match http.fetch_and_track(cfg, &mut tracker, &cached_today_iso) {
            Ok(active_count) => {
                let force_flush = shared.wake.take_flush_request();
                let should_flush = force_flush || last_flush.elapsed() >= FLUSH_INTERVAL;

                let mut flush_err: Option<String> = None;
                let mut cur_gen = shared.flush_gen.load(Ordering::Acquire);
                if should_flush {
                    let was_empty = tracker.pending.is_empty();
                    if let Some(c) = conn.as_mut() {
                        if let Err(e) = flush_pending(c, &mut tracker.pending) {
                            flush_err = Some(e.to_string());
                        } else {
                            if let Ok(totals) = query_today_totals(c, today) {
                                db_today_cache = totals;
                            }
                            if !was_empty || force_flush {
                                cur_gen = shared.flush_gen.fetch_add(1, Ordering::Release) + 1;
                            }
                        }
                    }
                    last_flush = Instant::now();
                }

                let pending_today = tracker.pending_today_totals(&cached_today_iso);
                let total_proxy = db_today_cache.0.saturating_add(pending_today.proxy_total());
                let total_direct = db_today_cache.1.saturating_add(pending_today.direct_total());
                let has_window = shared.ui_observers.load(Ordering::Acquire) > 0;

                let (phase, issue) = if let Some(err) = flush_err {
                    (CollectorPhase::DbError, Some(CollectorIssue::DbWrite(err)))
                } else {
                    (CollectorPhase::Connected, None)
                };

                publish_status(
                    &shared.status,
                    CollectorStatus {
                        phase,
                        controller: ctrl_display,
                        issue,
                        last_updated: if has_window {
                            now_hms()
                        } else {
                            String::new()
                        },
                        today_proxy_bytes: total_proxy,
                        today_direct_bytes: total_direct,
                        pending_today,
                        pending_today_iso: cached_today_iso.clone(),
                        flush_gen: cur_gen,
                        active_connections: active_count,
                    },
                );

                let tip_pair = (format_bytes(total_proxy), format_bytes(total_direct));
                let tip_changed = last_tray_tip.as_ref() != Some(&tip_pair);
                if tip_changed {
                    last_tray_tip = Some(tip_pair);
                }

                if has_window || tip_changed {
                    notify_ui_coalesced(&shared.cmd_tx, &shared.notify_pending);
                }

                shared.wake.sleep_interruptible(POLL_INTERVAL);
            }
            Err(fetch_err) => {
                let _ = shared.wake.take_flush_request();
                tracker.reset_stream();
                cfg_watcher.refresh_if_changed();
                last_cfg_stat = Instant::now();

                let (phase, controller) = match &fetch_err {
                    FetchError::SecurityBlocked(addr) => {
                        (CollectorPhase::SecurityBlocked, addr.clone())
                    }
                    FetchError::Unauthorized(_) => (CollectorPhase::AuthFailed, ctrl_display),
                    _ => (CollectorPhase::WaitingApi, ctrl_display),
                };
                let cur_gen = shared.flush_gen.load(Ordering::Acquire);
                let has_window = shared.ui_observers.load(Ordering::Acquire) > 0;
                publish_status(
                    &shared.status,
                    CollectorStatus {
                        phase,
                        controller,
                        issue: Some(CollectorIssue::Fetch(fetch_err)),
                        last_updated: if has_window {
                            now_hms()
                        } else {
                            String::new()
                        },
                        today_proxy_bytes: db_today_cache.0,
                        today_direct_bytes: db_today_cache.1,
                        pending_today: TrafficBytes::default(),
                        pending_today_iso: cached_today_iso.clone(),
                        flush_gen: cur_gen,
                        active_connections: 0,
                    },
                );
                if has_window {
                    notify_ui_coalesced(&shared.cmd_tx, &shared.notify_pending);
                }
                shared.wake.sleep_interruptible(RETRY_INTERVAL);
            }
        }
    }

    if let Some(c) = conn.as_mut() {
        let _ = flush_pending(c, &mut tracker.pending);
    }
}
