use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use jiff::civil::Date;
use jiff::{ToSpan, ZonedDateTime};
use rusqlite::{params, Connection, OptionalExtension};

use crate::app_catalog::resolve_app_label;
use crate::i18n::Lang;

pub const MAX_CHART_DAYS: usize = 90;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TrafficBytes {
    pub proxy_up: u64,
    pub proxy_down: u64,
    pub direct_up: u64,
    pub direct_down: u64,
}

impl TrafficBytes {
    pub fn is_zero(&self) -> bool {
        self.proxy_up == 0 && self.proxy_down == 0 && self.direct_up == 0 && self.direct_down == 0
    }

    pub fn proxy_total(&self) -> u64 {
        self.proxy_up.saturating_add(self.proxy_down)
    }

    pub fn direct_total(&self) -> u64 {
        self.direct_up.saturating_add(self.direct_down)
    }

    pub fn total(&self) -> u64 {
        self.proxy_total().saturating_add(self.direct_total())
    }

    pub fn add_assign(&mut self, other: &TrafficBytes) {
        self.proxy_up = self.proxy_up.saturating_add(other.proxy_up);
        self.proxy_down = self.proxy_down.saturating_add(other.proxy_down);
        self.direct_up = self.direct_up.saturating_add(other.direct_up);
        self.direct_down = self.direct_down.saturating_add(other.direct_down);
    }
}

#[derive(Debug, Default)]
pub struct PendingBatch {
    pub apps: HashMap<(String, String), TrafficBytes>,
    pub domains: HashMap<(String, String, String), TrafficBytes>,
    pub meta: HashMap<String, String>,
}

impl PendingBatch {
    pub fn is_empty(&self) -> bool {
        self.apps.is_empty() && self.domains.is_empty() && self.meta.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeRange {
    Today,
    Week,
    Last7Days,
    Month,
    Last30Days,
    All,
}

impl TimeRange {
    pub const ALL: [TimeRange; 6] = [
        TimeRange::Today,
        TimeRange::Week,
        TimeRange::Last7Days,
        TimeRange::Month,
        TimeRange::Last30Days,
        TimeRange::All,
    ];

    pub fn as_code(self) -> &'static str {
        match self {
            TimeRange::Today => "today",
            TimeRange::Week => "week",
            TimeRange::Last7Days => "last_7_days",
            TimeRange::Month => "month",
            TimeRange::Last30Days => "last_30_days",
            TimeRange::All => "all",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "today" => Some(TimeRange::Today),
            "week" => Some(TimeRange::Week),
            "last_7_days" | "7d" => Some(TimeRange::Last7Days),
            "month" => Some(TimeRange::Month),
            "last_30_days" | "30d" => Some(TimeRange::Last30Days),
            "all" => Some(TimeRange::All),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct KpiSummary {
    pub proxy_up: u64,
    pub proxy_down: u64,
    pub direct_up: u64,
    pub direct_down: u64,
    pub active_apps: usize,
    pub top_proxy_app: Option<String>,
    pub top_proxy_bytes: u64,
}

#[cfg(test)]
impl KpiSummary {
    pub fn proxy_total(&self) -> u64 {
        self.proxy_up.saturating_add(self.proxy_down)
    }

    pub fn direct_total(&self) -> u64 {
        self.direct_up.saturating_add(self.direct_down)
    }

    pub fn total(&self) -> u64 {
        self.proxy_total().saturating_add(self.direct_total())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyPoint {
    pub day: String,
    pub proxy_bytes: u64,
    pub direct_bytes: u64,
}

impl DailyPoint {
    pub fn total(&self) -> u64 {
        self.proxy_bytes.saturating_add(self.direct_bytes)
    }
}

#[derive(Debug, Clone)]
pub struct DomainRow {
    pub host: String,
    pub traffic: TrafficBytes,
}

#[derive(Debug, Clone)]
pub struct AppRow {
    pub app: String,
    pub label: String,
    pub traffic: TrafficBytes,
    pub domains: Vec<DomainRow>,
}

#[derive(Debug, Clone)]
pub struct GlobalDomainRow {
    pub host: String,
    pub traffic: TrafficBytes,
    pub raw_apps: Vec<String>,
    pub apps: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DashboardSnapshot {
    pub start_day: String,
    pub end_day: String,
    pub kpi: KpiSummary,
    pub daily_series: Vec<DailyPoint>,
    pub chart_truncated_to_90d: bool,
    pub app_meta: HashMap<String, String>,
    pub apps: Vec<AppRow>,
    pub domains: Vec<GlobalDomainRow>,
}

impl DashboardSnapshot {
    pub fn empty(today: Date) -> Self {
        let iso = format_date(today);
        Self {
            start_day: iso.clone(),
            end_day: iso.clone(),
            kpi: KpiSummary::default(),
            daily_series: vec![DailyPoint {
                day: iso,
                proxy_bytes: 0,
                direct_bytes: 0,
            }],
            chart_truncated_to_90d: false,
            app_meta: HashMap::new(),
            apps: Vec::new(),
            domains: Vec::new(),
        }
    }

    pub fn relocalize_labels(&mut self, lang: Lang) {
        for app_row in &mut self.apps {
            app_row.label = resolve_app_label(&app_row.app, &self.app_meta, lang);
        }
        self.kpi.top_proxy_app = self
            .apps
            .iter()
            .filter(|a| a.traffic.proxy_total() > 0)
            .max_by(|a, b| {
                a.traffic
                    .proxy_total()
                    .cmp(&b.traffic.proxy_total())
                    .then_with(|| a.traffic.total().cmp(&b.traffic.total()))
            })
            .map(|top| top.label.clone());

        for dom in &mut self.domains {
            let mut labels: Vec<String> = dom
                .raw_apps
                .iter()
                .map(|raw| resolve_app_label(raw, &self.app_meta, lang))
                .collect();
            labels.sort();
            labels.dedup();
            dom.apps = labels;
        }
    }
}

pub fn today_local_date() -> Date {
    ZonedDateTime::now().date()
}

pub fn format_date(d: Date) -> String {
    format!("{:04}-{:02}-{:02}", d.year(), d.month(), d.day())
}

pub fn parse_date(s: &str) -> Option<Date> {
    let mut parts = s.split('-');
    let y: i16 = parts.next()?.parse().ok()?;
    let m: i8 = parts.next()?.parse().ok()?;
    let d: i8 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Date::new(y, m, d).ok()
}

fn sub_days(d: Date, days: i64) -> Date {
    d.saturating_sub(days.days())
}

fn add_days(d: Date, days: i64) -> Date {
    d.saturating_add(days.days())
}

pub fn init_db(db_path: &Path) -> rusqlite::Result<Connection> {
    if let Some(parent) = db_path.parent()
        && !parent.as_os_str().is_empty()
    {
        let _ = std::fs::create_dir_all(parent);
    }
    let conn = Connection::open(db_path)?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    let cur_mode: Option<String> = conn
        .query_row("PRAGMA journal_mode;", [], |row| row.get(0))
        .optional()?;
    if cur_mode.as_deref().map(|m| m.to_ascii_lowercase()) != Some("wal".to_string()) {
        conn.pragma_update(None, "journal_mode", "WAL")?;
    }
    conn.execute_batch(
        "
        PRAGMA synchronous=NORMAL;
        CREATE TABLE IF NOT EXISTS daily_app_traffic (
            day TEXT NOT NULL,
            app TEXT NOT NULL,
            proxy_up INTEGER NOT NULL DEFAULT 0,
            proxy_down INTEGER NOT NULL DEFAULT 0,
            direct_up INTEGER NOT NULL DEFAULT 0,
            direct_down INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (day, app)
        ) WITHOUT ROWID;
        CREATE TABLE IF NOT EXISTS daily_app_domain_traffic (
            day TEXT NOT NULL,
            app TEXT NOT NULL,
            host TEXT NOT NULL,
            proxy_up INTEGER NOT NULL DEFAULT 0,
            proxy_down INTEGER NOT NULL DEFAULT 0,
            direct_up INTEGER NOT NULL DEFAULT 0,
            direct_down INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (day, app, host)
        ) WITHOUT ROWID;
        CREATE TABLE IF NOT EXISTS app_meta (
            app TEXT PRIMARY KEY,
            label TEXT NOT NULL
        ) WITHOUT ROWID;
        ",
    )?;
    Ok(conn)
}

pub fn open_readonly(db_path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(conn)
}

pub fn load_known_meta_apps(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT app FROM app_meta;")?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut apps = Vec::new();
    for r in rows {
        apps.push(r?);
    }
    Ok(apps)
}

pub fn flush_pending(conn: &mut Connection, batch: &mut PendingBatch) -> rusqlite::Result<()> {
    if batch.is_empty() {
        return Ok(());
    }

    let tx = conn.transaction()?;
    {
        let mut app_stmt = tx.prepare_cached(
            "
            INSERT INTO daily_app_traffic (day, app, proxy_up, proxy_down, direct_up, direct_down)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(day, app) DO UPDATE SET
                proxy_up = proxy_up + excluded.proxy_up,
                proxy_down = proxy_down + excluded.proxy_down,
                direct_up = direct_up + excluded.direct_up,
                direct_down = direct_down + excluded.direct_down;
            ",
        )?;
        for ((day, app), vals) in batch.apps.drain() {
            if vals.is_zero() {
                continue;
            }
            app_stmt.execute(params![
                day,
                app,
                vals.proxy_up as i64,
                vals.proxy_down as i64,
                vals.direct_up as i64,
                vals.direct_down as i64,
            ])?;
        }
    }
    {
        let mut dom_stmt = tx.prepare_cached(
            "
            INSERT INTO daily_app_domain_traffic (day, app, host, proxy_up, proxy_down, direct_up, direct_down)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            ON CONFLICT(day, app, host) DO UPDATE SET
                proxy_up = proxy_up + excluded.proxy_up,
                proxy_down = proxy_down + excluded.proxy_down,
                direct_up = direct_up + excluded.direct_up,
                direct_down = direct_down + excluded.direct_down;
            ",
        )?;
        for ((day, app, host), vals) in batch.domains.drain() {
            if vals.is_zero() {
                continue;
            }
            dom_stmt.execute(params![
                day,
                app,
                host,
                vals.proxy_up as i64,
                vals.proxy_down as i64,
                vals.direct_up as i64,
                vals.direct_down as i64,
            ])?;
        }
    }
    {
        let mut meta_stmt = tx.prepare_cached(
            "
            INSERT INTO app_meta (app, label)
            VALUES (?1, ?2)
            ON CONFLICT(app) DO UPDATE SET label = excluded.label;
            ",
        )?;
        for (app, label) in batch.meta.drain() {
            if !app.trim().is_empty() && !label.trim().is_empty() {
                meta_stmt.execute(params![app, label])?;
            }
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn query_today_totals(conn: &Connection, today: Date) -> rusqlite::Result<(u64, u64)> {
    let today_iso = format_date(today);
    let (pu, pd, du, dd): (i64, i64, i64, i64) = conn.query_row(
        "
        SELECT
            COALESCE(SUM(proxy_up), 0),
            COALESCE(SUM(proxy_down), 0),
            COALESCE(SUM(direct_up), 0),
            COALESCE(SUM(direct_down), 0)
        FROM daily_app_traffic
        WHERE day = ?1;
        ",
        params![today_iso],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    )?;
    let proxy = (pu.max(0) as u64).saturating_add(pd.max(0) as u64);
    let direct = (du.max(0) as u64).saturating_add(dd.max(0) as u64);
    Ok((proxy, direct))
}

fn compute_date_bounds(conn: &Connection, range: TimeRange, today: Date) -> rusqlite::Result<(Date, Date)> {
    let bounds = match range {
        TimeRange::Today => (today, today),
        TimeRange::Week => {
            let offset = today.weekday().to_monday_zero_offset() as i64;
            (sub_days(today, offset), today)
        }
        TimeRange::Last7Days => (sub_days(today, 6), today),
        TimeRange::Month => {
            let first = Date::new(today.year(), today.month(), 1).unwrap_or(today);
            (first, today)
        }
        TimeRange::Last30Days => (sub_days(today, 29), today),
        TimeRange::All => {
            let min_max: (Option<String>, Option<String>) = conn.query_row(
                "SELECT MIN(day), MAX(day) FROM daily_app_traffic;",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?;
            let start = min_max
                .0
                .as_deref()
                .and_then(parse_date)
                .map(|d| d.min(today))
                .unwrap_or(today);
            let end = min_max
                .1
                .as_deref()
                .and_then(parse_date)
                .map(|d| d.max(today))
                .unwrap_or(today);
            (start, end)
        }
    };
    Ok(bounds)
}

fn build_day_axis(start: Date, end: Date) -> (Vec<String>, bool) {
    let mut all_days: Vec<String> = Vec::new();
    let mut cur = start;
    // Hard safety cap of 2000 iterations against corrupted future/ancient DB strings
    let mut guard = 0usize;
    while cur <= end && guard < 2000 {
        all_days.push(format_date(cur));
        cur = add_days(cur, 1);
        guard += 1;
    }
    if all_days.len() > MAX_CHART_DAYS {
        let cut = all_days.len() - MAX_CHART_DAYS;
        (all_days.split_off(cut), true)
    } else {
        (all_days, false)
    }
}

pub fn query_dashboard(
    conn: &Connection,
    range: TimeRange,
    today: Date,
    lang: Lang,
) -> rusqlite::Result<DashboardSnapshot> {
    query_dashboard_with_drill(conn, range, today, None, lang)
}

pub fn query_dashboard_with_drill(
    conn: &Connection,
    range: TimeRange,
    today: Date,
    drill_day: Option<&str>,
    lang: Lang,
) -> rusqlite::Result<DashboardSnapshot> {
    let (start_date, end_date) = compute_date_bounds(conn, range, today)?;
    let start_day = format_date(start_date);
    let end_day = format_date(end_date);

    // Only accept drill_day if valid YYYY-MM-DD and inside the active range
    let valid_drill = drill_day.and_then(|d| {
        let parsed = parse_date(d)?;
        (parsed >= start_date && parsed <= end_date).then_some(d)
    });
    let (detail_start, detail_end) = match valid_drill {
        Some(d) => (d, d),
        None => (start_day.as_str(), end_day.as_str()),
    };

    // Load app_meta labels
    let mut app_meta: HashMap<String, String> = HashMap::new();
    {
        let mut stmt = conn.prepare("SELECT app, label FROM app_meta;")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for r in rows {
            let (app, label) = r?;
            app_meta.insert(app, label);
        }
    }

    // Query daily totals for the chart axis
    let mut daily_map: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    {
        let mut stmt = conn.prepare(
            "
            SELECT day, SUM(proxy_up + proxy_down), SUM(direct_up + direct_down)
            FROM daily_app_traffic
            WHERE day >= ?1 AND day <= ?2
            GROUP BY day
            ORDER BY day ASC;
            ",
        )?;
        let rows = stmt.query_map(params![&start_day, &end_day], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?.max(0) as u64,
                row.get::<_, i64>(2)?.max(0) as u64,
            ))
        })?;
        for r in rows {
            let (day, p, d) = r?;
            daily_map.insert(day, (p, d));
        }
    }

    let (axis_days, chart_truncated_to_90d) = build_day_axis(start_date, end_date);
    let daily_series: Vec<DailyPoint> = axis_days
        .into_iter()
        .map(|day| {
            let (proxy_bytes, direct_bytes) = daily_map.get(&day).copied().unwrap_or((0, 0));
            DailyPoint {
                day,
                proxy_bytes,
                direct_bytes,
            }
        })
        .collect();

    // Query per-app aggregates over the active detail window (full range or drilled day)
    let mut app_totals: HashMap<String, TrafficBytes> = HashMap::new();
    let mut kpi = KpiSummary::default();
    {
        let mut stmt = conn.prepare(
            "
            SELECT app, SUM(proxy_up), SUM(proxy_down), SUM(direct_up), SUM(direct_down)
            FROM daily_app_traffic
            WHERE day >= ?1 AND day <= ?2
            GROUP BY app;
            ",
        )?;
        let rows = stmt.query_map(params![detail_start, detail_end], |row| {
            Ok((
                row.get::<_, String>(0)?,
                TrafficBytes {
                    proxy_up: row.get::<_, i64>(1)?.max(0) as u64,
                    proxy_down: row.get::<_, i64>(2)?.max(0) as u64,
                    direct_up: row.get::<_, i64>(3)?.max(0) as u64,
                    direct_down: row.get::<_, i64>(4)?.max(0) as u64,
                },
            ))
        })?;
        for r in rows {
            let (app, tb) = r?;
            if tb.is_zero() {
                continue;
            }
            kpi.proxy_up = kpi.proxy_up.saturating_add(tb.proxy_up);
            kpi.proxy_down = kpi.proxy_down.saturating_add(tb.proxy_down);
            kpi.direct_up = kpi.direct_up.saturating_add(tb.direct_up);
            kpi.direct_down = kpi.direct_down.saturating_add(tb.direct_down);
            app_totals.insert(app, tb);
        }
    }

    // Query ALL per-app domain traffic (no 30-domain cap, no 90-day cap)
    let mut per_app_domains: HashMap<String, Vec<DomainRow>> = HashMap::new();
    let mut global_domain_map: HashMap<String, (TrafficBytes, Vec<String>)> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "
            SELECT app, host, SUM(proxy_up), SUM(proxy_down), SUM(direct_up), SUM(direct_down)
            FROM daily_app_domain_traffic
            WHERE day >= ?1 AND day <= ?2
            GROUP BY app, host;
            ",
        )?;
        let rows = stmt.query_map(params![detail_start, detail_end], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                TrafficBytes {
                    proxy_up: row.get::<_, i64>(2)?.max(0) as u64,
                    proxy_down: row.get::<_, i64>(3)?.max(0) as u64,
                    direct_up: row.get::<_, i64>(4)?.max(0) as u64,
                    direct_down: row.get::<_, i64>(5)?.max(0) as u64,
                },
            ))
        })?;
        for r in rows {
            let (app, host, tb) = r?;
            if tb.is_zero() {
                continue;
            }
            per_app_domains
                .entry(app.clone())
                .or_default()
                .push(DomainRow {
                    host: host.clone(),
                    traffic: tb,
                });

            let entry = global_domain_map
                .entry(host)
                .or_insert_with(|| (TrafficBytes::default(), Vec::new()));
            entry.0.add_assign(&tb);
            if !entry.1.contains(&app) {
                entry.1.push(app);
            }
        }
    }

    let mut apps: Vec<AppRow> = app_totals
        .into_iter()
        .map(|(app, traffic)| {
            let label = resolve_app_label(&app, &app_meta, lang);
            let mut doms = per_app_domains.remove(&app).unwrap_or_default();
            doms.sort_by(|a, b| {
                b.traffic
                    .proxy_total()
                    .cmp(&a.traffic.proxy_total())
                    .then_with(|| b.traffic.total().cmp(&a.traffic.total()))
            });
            AppRow {
                app,
                label,
                traffic,
                domains: doms,
            }
        })
        .collect();

    apps.sort_by(|a, b| {
        b.traffic
            .proxy_total()
            .cmp(&a.traffic.proxy_total())
            .then_with(|| b.traffic.total().cmp(&a.traffic.total()))
    });

    kpi.active_apps = apps.len();
    if let Some(top) = apps.iter().find(|a| a.traffic.proxy_total() > 0) {
        kpi.top_proxy_app = Some(top.label.clone());
        kpi.top_proxy_bytes = top.traffic.proxy_total();
    }

    let mut domains: Vec<GlobalDomainRow> = global_domain_map
        .into_iter()
        .map(|(host, (traffic, mut raw_apps))| {
            raw_apps.sort();
            let mut app_labels: Vec<String> = raw_apps
                .iter()
                .map(|raw| resolve_app_label(raw, &app_meta, lang))
                .collect();
            app_labels.sort();
            app_labels.dedup();
            GlobalDomainRow {
                host,
                traffic,
                raw_apps,
                apps: app_labels,
            }
        })
        .collect();
    domains.sort_by(|a, b| {
        b.traffic
            .proxy_total()
            .cmp(&a.traffic.proxy_total())
            .then_with(|| b.traffic.total().cmp(&a.traffic.total()))
    });

    Ok(DashboardSnapshot {
        start_day,
        end_day,
        kpi,
        daily_series,
        chart_truncated_to_90d,
        app_meta,
        apps,
        domains,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_db_path(tag: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "clash-stats-db-{tag}-{}-{nanos}.db",
            std::process::id()
        ))
    }

    fn cleanup_db(path: &Path) {
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(path.with_extension("db-wal"));
        let _ = std::fs::remove_file(path.with_extension("db-shm"));
    }

    #[test]
    fn empty_db_returns_zeroed_snapshot() {
        let path = temp_db_path("empty");
        let conn = init_db(&path).unwrap();
        let today = Date::new(2026, 5, 10).unwrap();
        let snap = query_dashboard(&conn, TimeRange::Today, today, Lang::Zh).unwrap();
        drop(conn);
        cleanup_db(&path);

        assert_eq!(snap.start_day, "2026-05-10");
        assert_eq!(snap.end_day, "2026-05-10");
        assert_eq!(snap.kpi.total(), 0);
        assert_eq!(snap.kpi.active_apps, 0);
        assert!(snap.kpi.top_proxy_app.is_none());
        assert!(snap.apps.is_empty());
        assert!(snap.domains.is_empty());
        assert_eq!(snap.daily_series.len(), 1);
    }

    #[test]
    fn upserts_skips_zero_rows_and_queries_all_ranges() {
        let path = temp_db_path("ranges");
        let mut conn = init_db(&path).unwrap();
        let today = Date::new(2026, 5, 13).unwrap(); // Wednesday

        let mut b = PendingBatch::default();
        b.apps.insert(
            ("2026-05-13".into(), "chrome.exe".into()),
            TrafficBytes {
                proxy_up: 100,
                proxy_down: 400,
                direct_up: 0,
                direct_down: 0,
            },
        );
        // Zero-byte row must be ignored
        b.apps.insert(
            ("2026-05-13".into(), "ghost.exe".into()),
            TrafficBytes::default(),
        );
        b.domains.insert(
            (
                "2026-05-13".into(),
                "chrome.exe".into(),
                "github.com".into(),
            ),
            TrafficBytes {
                proxy_up: 100,
                proxy_down: 400,
                direct_up: 0,
                direct_down: 0,
            },
        );
        b.apps.insert(
            ("2026-05-11".into(), "Weixin.exe".into()),
            TrafficBytes {
                proxy_up: 0,
                proxy_down: 0,
                direct_up: 20,
                direct_down: 80,
            },
        );
        b.apps.insert(
            ("2026-01-01".into(), "old.exe".into()),
            TrafficBytes {
                proxy_up: 10,
                proxy_down: 10,
                direct_up: 0,
                direct_down: 0,
            },
        );
        b.meta.insert("old.exe".into(), "历史应用".into());
        flush_pending(&mut conn, &mut b).unwrap();

        // Accumulate another batch on same key
        b.apps.insert(
            ("2026-05-13".into(), "chrome.exe".into()),
            TrafficBytes {
                proxy_up: 50,
                proxy_down: 100,
                direct_up: 0,
                direct_down: 0,
            },
        );
        flush_pending(&mut conn, &mut b).unwrap();

        let mut s_today = query_dashboard(&conn, TimeRange::Today, today, Lang::Zh).unwrap();
        assert_eq!(s_today.kpi.proxy_total(), 650);
        assert_eq!(s_today.kpi.active_apps, 1);
        assert_eq!(s_today.kpi.top_proxy_app.as_deref(), Some("Google Chrome 浏览器"));
        assert!(!s_today.apps.iter().any(|a| a.app == "ghost.exe"));

        s_today.relocalize_labels(Lang::En);
        assert_eq!(s_today.kpi.top_proxy_app.as_deref(), Some("Google Chrome"));
        assert_eq!(s_today.apps[0].label, "Google Chrome");
        assert_eq!(s_today.domains[0].apps, vec!["Google Chrome"]);

        let s_week = query_dashboard(&conn, TimeRange::Week, today, Lang::Zh).unwrap();
        assert_eq!(s_week.start_day, "2026-05-11");
        assert_eq!(s_week.kpi.direct_total(), 100);
        assert_eq!(s_week.kpi.active_apps, 2);

        let s_7d = query_dashboard(&conn, TimeRange::Last7Days, today, Lang::Zh).unwrap();
        assert_eq!(s_7d.daily_series.len(), 7);

        let s_month = query_dashboard(&conn, TimeRange::Month, today, Lang::Zh).unwrap();
        assert_eq!(s_month.start_day, "2026-05-01");

        let s_30d = query_dashboard(&conn, TimeRange::Last30Days, today, Lang::Zh).unwrap();
        assert_eq!(s_30d.daily_series.len(), 30);

        let s_all = query_dashboard(&conn, TimeRange::All, today, Lang::Zh).unwrap();
        assert_eq!(s_all.start_day, "2026-01-01");
        assert_eq!(s_all.kpi.proxy_total(), 670);
        assert!(s_all.chart_truncated_to_90d);
        assert_eq!(s_all.daily_series.len(), MAX_CHART_DAYS);
        assert!(s_all.apps.iter().any(|a| a.label == "历史应用"));

        drop(conn);
        cleanup_db(&path);
    }

    #[test]
    fn schema_has_no_30_domain_cap() {
        let path = temp_db_path("manydomains");
        let mut conn = init_db(&path).unwrap();
        let today = Date::new(2026, 5, 13).unwrap();
        let mut b = PendingBatch::default();
        b.apps.insert(
            ("2026-05-13".into(), "chrome.exe".into()),
            TrafficBytes {
                proxy_up: 0,
                proxy_down: 45,
                direct_up: 0,
                direct_down: 0,
            },
        );
        for i in 0..45 {
            b.domains.insert(
                (
                    "2026-05-13".into(),
                    "chrome.exe".into(),
                    format!("d{i}.example.com"),
                ),
                TrafficBytes {
                    proxy_up: 0,
                    proxy_down: 1,
                    direct_up: 0,
                    direct_down: 0,
                },
            );
        }
        flush_pending(&mut conn, &mut b).unwrap();
        let snap = query_dashboard(&conn, TimeRange::Today, today, Lang::Zh).unwrap();
        drop(conn);
        cleanup_db(&path);
        assert_eq!(snap.apps[0].domains.len(), 45);
    }

    #[test]
    fn query_dashboard_with_drill_filters_detail_but_preserves_daily_series() {
        let path = temp_db_path("drill");
        let mut conn = init_db(&path).unwrap();
        let today = Date::new(2026, 12, 27).unwrap();
        let mut b = PendingBatch::default();

        for (day, app, host, proxy_down, direct_down) in [
            ("2026-12-25", "chrome.exe", "a.example.com", 100u64, 10u64),
            ("2026-12-26", "cursor.exe", "b.example.com", 500u64, 20u64),
            ("2026-12-27", "Weixin.exe", "c.example.com", 0u64, 80u64),
        ] {
            let tb = TrafficBytes {
                proxy_up: 0,
                proxy_down,
                direct_up: 0,
                direct_down,
            };
            b.apps.insert((day.into(), app.into()), tb);
            b.domains
                .insert((day.into(), app.into(), host.into()), tb);
        }
        flush_pending(&mut conn, &mut b).unwrap();

        // Full 7-day baseline
        let full = query_dashboard(&conn, TimeRange::Last7Days, today, Lang::Zh).unwrap();
        assert_eq!(full.daily_series.len(), 7);
        assert_eq!(full.kpi.proxy_total(), 600);
        assert_eq!(full.kpi.direct_total(), 110);
        assert_eq!(full.apps.len(), 3);

        // Positive: drill into 2026-12-26
        let drilled = query_dashboard_with_drill(
            &conn,
            TimeRange::Last7Days,
            today,
            Some("2026-12-26"),
            Lang::Zh,
        )
        .unwrap();
        assert_eq!(drilled.daily_series.len(), 7);
        assert_eq!(drilled.kpi.proxy_total(), 500);
        assert_eq!(drilled.kpi.direct_total(), 20);
        assert_eq!(drilled.apps.len(), 1);
        assert_eq!(drilled.apps[0].app, "cursor.exe");
        assert_eq!(drilled.domains.len(), 1);
        assert_eq!(drilled.domains[0].host, "b.example.com");

        // In-range day with zero traffic returns empty detail while keeping full axis
        let empty_day = query_dashboard_with_drill(
            &conn,
            TimeRange::Last7Days,
            today,
            Some("2026-12-22"),
            Lang::Zh,
        )
        .unwrap();
        assert_eq!(empty_day.daily_series.len(), 7);
        assert_eq!(empty_day.kpi.total(), 0);
        assert!(empty_day.apps.is_empty());
        assert!(empty_day.domains.is_empty());

        // Negative: malformed and out-of-range drill_day fall back to full 7-day totals
        for bad in ["bad-date", "2026-11-01", "2027-01-01"] {
            let fallback = query_dashboard_with_drill(
                &conn,
                TimeRange::Last7Days,
                today,
                Some(bad),
                Lang::Zh,
            )
            .unwrap();
            assert_eq!(fallback.kpi.proxy_total(), 600, "bad drill={bad}");
            assert_eq!(fallback.apps.len(), 3, "bad drill={bad}");
        }

        drop(conn);
        cleanup_db(&path);
    }
}
