use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use jiff::civil::Date;
use jiff::{ToSpan, ZonedDateTime};
use rusqlite::types::ValueRef;
use rusqlite::{params, Connection, OptionalExtension};

use crate::app_catalog::resolve_app_label;
use crate::i18n::Lang;

pub const MAX_CHART_DAYS: usize = 90;
const ROLLUP_SCHEMA_VERSION: i32 = 1;
const L1_SNAPSHOT_CACHE_CAP: usize = 8;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TrafficBytes {
    pub proxy_up: u64,
    pub proxy_down: u64,
    pub direct_up: u64,
    pub direct_down: u64,
}

impl TrafficBytes {
    #[inline]
    pub fn is_zero(&self) -> bool {
        self.proxy_up == 0 && self.proxy_down == 0 && self.direct_up == 0 && self.direct_down == 0
    }

    #[inline]
    pub fn proxy_total(&self) -> u64 {
        self.proxy_up.saturating_add(self.proxy_down)
    }

    #[inline]
    pub fn direct_total(&self) -> u64 {
        self.direct_up.saturating_add(self.direct_down)
    }

    #[inline]
    pub fn total(&self) -> u64 {
        self.proxy_total().saturating_add(self.direct_total())
    }

    #[inline]
    pub fn add_assign(&mut self, other: &TrafficBytes) {
        self.proxy_up = self.proxy_up.saturating_add(other.proxy_up);
        self.proxy_down = self.proxy_down.saturating_add(other.proxy_down);
        self.direct_up = self.direct_up.saturating_add(other.direct_up);
        self.direct_down = self.direct_down.saturating_add(other.direct_down);
    }

    #[inline]
    pub fn sub_assign(&mut self, other: &TrafficBytes) {
        self.proxy_up = self.proxy_up.saturating_sub(other.proxy_up);
        self.proxy_down = self.proxy_down.saturating_sub(other.proxy_down);
        self.direct_up = self.direct_up.saturating_sub(other.direct_up);
        self.direct_down = self.direct_down.saturating_sub(other.direct_down);
    }
}

#[derive(Debug, Default)]
pub struct DayPending {
    pub totals: TrafficBytes,
    pub apps: HashMap<String, TrafficBytes>,
    pub domains: HashMap<String, HashMap<String, TrafficBytes>>,
}

/// Hierarchical day-partitioned accumulator allowing zero-allocation `&str` hot-path lookups
/// and O(1) incremental `day_totals`.
#[derive(Debug, Default)]
pub struct PendingBatch {
    pub days: BTreeMap<String, DayPending>,
    pub meta: HashMap<String, String>,
}

impl PendingBatch {
    pub fn is_empty(&self) -> bool {
        self.days.is_empty() && self.meta.is_empty()
    }

    fn ensure_day_mut(&mut self, day: &str) -> &mut DayPending {
        if !self.days.contains_key(day) {
            self.days.insert(day.to_string(), DayPending::default());
        }
        self.days.get_mut(day).expect("inserted day entry")
    }

    /// Hot-path single-lookup recorder for `(day, app, host)` traffic deltas.
    pub fn record_connection_delta(
        &mut self,
        day: &str,
        app: &str,
        host: &str,
        delta: TrafficBytes,
    ) {
        if delta.is_zero() {
            return;
        }
        let day_slot = self.ensure_day_mut(day);
        day_slot.totals.add_assign(&delta);

        if let Some(app_tb) = day_slot.apps.get_mut(app) {
            app_tb.add_assign(&delta);
        } else {
            day_slot.apps.insert(app.to_string(), delta);
        }

        if let Some(host_map) = day_slot.domains.get_mut(app) {
            if let Some(dom_tb) = host_map.get_mut(host) {
                dom_tb.add_assign(&delta);
            } else {
                host_map.insert(host.to_string(), delta);
            }
        } else {
            let mut host_map = HashMap::with_capacity(4);
            host_map.insert(host.to_string(), delta);
            day_slot.domains.insert(app.to_string(), host_map);
        }
    }

    #[inline]
    pub fn day_totals(&self, day: &str) -> TrafficBytes {
        self.days.get(day).map(|d| d.totals).unwrap_or_default()
    }

    #[cfg(test)]
    pub fn add_app(&mut self, day: &str, app: &str, delta: TrafficBytes) {
        if delta.is_zero() {
            return;
        }
        let day_slot = self.ensure_day_mut(day);
        day_slot.totals.add_assign(&delta);
        if let Some(tb) = day_slot.apps.get_mut(app) {
            tb.add_assign(&delta);
        } else {
            day_slot.apps.insert(app.to_string(), delta);
        }
    }

    #[cfg(test)]
    pub fn add_domain(&mut self, day: &str, app: &str, host: &str, delta: TrafficBytes) {
        if delta.is_zero() {
            return;
        }
        let day_slot = self.ensure_day_mut(day);
        if let Some(host_map) = day_slot.domains.get_mut(app) {
            if let Some(tb) = host_map.get_mut(host) {
                tb.add_assign(&delta);
            } else {
                host_map.insert(host.to_string(), delta);
            }
        } else {
            let mut host_map = HashMap::new();
            host_map.insert(host.to_string(), delta);
            day_slot.domains.insert(app.to_string(), host_map);
        }
    }

    #[cfg(test)]
    pub fn get_app(&self, day: &str, app: &str) -> Option<&TrafficBytes> {
        self.days.get(day)?.apps.get(app)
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
    pub app_lower: String,
    pub label: String,
    pub label_lower: String,
    pub traffic: TrafficBytes,
    pub domains: Vec<DomainRow>,
}

impl AppRow {
    pub fn new(app: String, label: String, traffic: TrafficBytes, domains: Vec<DomainRow>) -> Self {
        let app_lower = app.to_lowercase();
        let label_lower = label.to_lowercase();
        Self {
            app,
            app_lower,
            label,
            label_lower,
            traffic,
            domains,
        }
    }
}

#[derive(Debug, Clone)]
pub struct GlobalDomainRow {
    pub host: String,
    pub traffic: TrafficBytes,
    pub raw_apps: Vec<String>,
    pub apps: Vec<String>,
    pub apps_joined: String,
    pub apps_search_lower: String,
}

impl GlobalDomainRow {
    pub fn new(
        host: String,
        traffic: TrafficBytes,
        raw_apps: Vec<String>,
        apps: Vec<String>,
    ) -> Self {
        let apps_joined = apps.join(" / ");
        let mut apps_search_lower = String::with_capacity(apps_joined.len() + 32);
        apps_search_lower.push_str(&apps_joined.to_lowercase());
        for raw in &raw_apps {
            apps_search_lower.push('\n');
            apps_search_lower.push_str(&raw.to_lowercase());
        }
        Self {
            host,
            traffic,
            raw_apps,
            apps,
            apps_joined,
            apps_search_lower,
        }
    }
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
    pub lang: Lang,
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
            lang: Lang::Zh,
        }
    }

    pub fn relocalize_labels(&mut self, lang: Lang) {
        if self.lang == lang && !self.apps.is_empty() {
            return;
        }
        self.lang = lang;
        let mut label_cache: HashMap<String, String> = HashMap::with_capacity(self.apps.len());
        for app_row in &mut self.apps {
            let label = resolve_app_label(&app_row.app, &self.app_meta, lang);
            app_row.label_lower = label.to_lowercase();
            label_cache.insert(app_row.app.clone(), label.clone());
            app_row.label = label;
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
                .map(|raw| {
                    label_cache
                        .get(raw)
                        .cloned()
                        .unwrap_or_else(|| resolve_app_label(raw, &self.app_meta, lang))
                })
                .collect();
            labels.sort();
            labels.dedup();
            let apps_joined = labels.join(" / ");
            let mut apps_search_lower = String::with_capacity(apps_joined.len() + 32);
            apps_search_lower.push_str(&apps_joined.to_lowercase());
            for raw in &dom.raw_apps {
                apps_search_lower.push('\n');
                apps_search_lower.push_str(&raw.to_lowercase());
            }
            dom.apps = labels;
            dom.apps_joined = apps_joined;
            dom.apps_search_lower = apps_search_lower;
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

#[inline]
fn day_ym(day: &str) -> &str {
    if day.len() >= 7 { &day[..7] } else { day }
}

fn apply_perf_pragmas(conn: &Connection) {
    let _ = conn.execute_batch(
        "
        PRAGMA cache_size = -8192;
        PRAGMA mmap_size = 67108864;
        PRAGMA temp_store = MEMORY;
        ",
    );
}

fn read_schema_version(conn: &Connection) -> i32 {
    conn.query_row("PRAGMA user_version;", [], |row| row.get::<_, i32>(0))
        .unwrap_or(0)
}

pub fn init_db(db_path: &Path) -> rusqlite::Result<Connection> {
    if let Some(parent) = db_path.parent()
        && !parent.as_os_str().is_empty()
    {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut conn = Connection::open(db_path)?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    let cur_mode: Option<String> = conn
        .query_row("PRAGMA journal_mode;", [], |row| row.get(0))
        .optional()?;
    if !cur_mode
        .as_deref()
        .is_some_and(|m| m.eq_ignore_ascii_case("wal"))
    {
        conn.pragma_update(None, "journal_mode", "WAL")?;
    }
    conn.execute_batch(
        "
        PRAGMA synchronous = NORMAL;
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
        CREATE TABLE IF NOT EXISTS daily_traffic_totals (
            day TEXT PRIMARY KEY,
            proxy_up INTEGER NOT NULL DEFAULT 0,
            proxy_down INTEGER NOT NULL DEFAULT 0,
            direct_up INTEGER NOT NULL DEFAULT 0,
            direct_down INTEGER NOT NULL DEFAULT 0
        ) WITHOUT ROWID;
        CREATE TABLE IF NOT EXISTS monthly_app_traffic (
            ym TEXT NOT NULL,
            app TEXT NOT NULL,
            proxy_up INTEGER NOT NULL DEFAULT 0,
            proxy_down INTEGER NOT NULL DEFAULT 0,
            direct_up INTEGER NOT NULL DEFAULT 0,
            direct_down INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (ym, app)
        ) WITHOUT ROWID;
        CREATE TABLE IF NOT EXISTS monthly_app_domain_traffic (
            ym TEXT NOT NULL,
            app TEXT NOT NULL,
            host TEXT NOT NULL,
            proxy_up INTEGER NOT NULL DEFAULT 0,
            proxy_down INTEGER NOT NULL DEFAULT 0,
            direct_up INTEGER NOT NULL DEFAULT 0,
            direct_down INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (ym, app, host)
        ) WITHOUT ROWID;
        CREATE TABLE IF NOT EXISTS total_app_traffic (
            app TEXT PRIMARY KEY,
            proxy_up INTEGER NOT NULL DEFAULT 0,
            proxy_down INTEGER NOT NULL DEFAULT 0,
            direct_up INTEGER NOT NULL DEFAULT 0,
            direct_down INTEGER NOT NULL DEFAULT 0
        ) WITHOUT ROWID;
        CREATE TABLE IF NOT EXISTS total_app_domain_traffic (
            app TEXT NOT NULL,
            host TEXT NOT NULL,
            proxy_up INTEGER NOT NULL DEFAULT 0,
            proxy_down INTEGER NOT NULL DEFAULT 0,
            direct_up INTEGER NOT NULL DEFAULT 0,
            direct_down INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (app, host)
        ) WITHOUT ROWID;
        CREATE TABLE IF NOT EXISTS app_meta (
            app TEXT PRIMARY KEY,
            label TEXT NOT NULL
        ) WITHOUT ROWID;
        ",
    )?;
    apply_perf_pragmas(&conn);

    if read_schema_version(&conn) < ROLLUP_SCHEMA_VERSION {
        let tx = conn.transaction()?;
        tx.execute_batch(
            "
            DELETE FROM daily_traffic_totals;
            DELETE FROM monthly_app_traffic;
            DELETE FROM monthly_app_domain_traffic;
            DELETE FROM total_app_traffic;
            DELETE FROM total_app_domain_traffic;

            INSERT INTO daily_traffic_totals (day, proxy_up, proxy_down, direct_up, direct_down)
            SELECT day, SUM(proxy_up), SUM(proxy_down), SUM(direct_up), SUM(direct_down)
            FROM daily_app_traffic
            GROUP BY day;

            INSERT INTO monthly_app_traffic (ym, app, proxy_up, proxy_down, direct_up, direct_down)
            SELECT substr(day, 1, 7), app, SUM(proxy_up), SUM(proxy_down), SUM(direct_up), SUM(direct_down)
            FROM daily_app_traffic
            GROUP BY substr(day, 1, 7), app;

            INSERT INTO monthly_app_domain_traffic (ym, app, host, proxy_up, proxy_down, direct_up, direct_down)
            SELECT substr(day, 1, 7), app, host, SUM(proxy_up), SUM(proxy_down), SUM(direct_up), SUM(direct_down)
            FROM daily_app_domain_traffic
            GROUP BY substr(day, 1, 7), app, host;

            INSERT INTO total_app_traffic (app, proxy_up, proxy_down, direct_up, direct_down)
            SELECT app, SUM(proxy_up), SUM(proxy_down), SUM(direct_up), SUM(direct_down)
            FROM daily_app_traffic
            GROUP BY app;

            INSERT INTO total_app_domain_traffic (app, host, proxy_up, proxy_down, direct_up, direct_down)
            SELECT app, host, SUM(proxy_up), SUM(proxy_down), SUM(direct_up), SUM(direct_down)
            FROM daily_app_domain_traffic
            GROUP BY app, host;
            ",
        )?;
        tx.pragma_update(None, "user_version", ROLLUP_SCHEMA_VERSION)?;
        tx.commit()?;
    }

    Ok(conn)
}

pub fn open_readonly(db_path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    apply_perf_pragmas(&conn);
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
        let mut daily_tot_stmt = tx.prepare_cached(
            "
            INSERT INTO daily_traffic_totals (day, proxy_up, proxy_down, direct_up, direct_down)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(day) DO UPDATE SET
                proxy_up = proxy_up + excluded.proxy_up,
                proxy_down = proxy_down + excluded.proxy_down,
                direct_up = direct_up + excluded.direct_up,
                direct_down = direct_down + excluded.direct_down;
            ",
        )?;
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
        let mut month_app_stmt = tx.prepare_cached(
            "
            INSERT INTO monthly_app_traffic (ym, app, proxy_up, proxy_down, direct_up, direct_down)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(ym, app) DO UPDATE SET
                proxy_up = proxy_up + excluded.proxy_up,
                proxy_down = proxy_down + excluded.proxy_down,
                direct_up = direct_up + excluded.direct_up,
                direct_down = direct_down + excluded.direct_down;
            ",
        )?;
        let mut total_app_stmt = tx.prepare_cached(
            "
            INSERT INTO total_app_traffic (app, proxy_up, proxy_down, direct_up, direct_down)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(app) DO UPDATE SET
                proxy_up = proxy_up + excluded.proxy_up,
                proxy_down = proxy_down + excluded.proxy_down,
                direct_up = direct_up + excluded.direct_up,
                direct_down = direct_down + excluded.direct_down;
            ",
        )?;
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
        let mut month_dom_stmt = tx.prepare_cached(
            "
            INSERT INTO monthly_app_domain_traffic (ym, app, host, proxy_up, proxy_down, direct_up, direct_down)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            ON CONFLICT(ym, app, host) DO UPDATE SET
                proxy_up = proxy_up + excluded.proxy_up,
                proxy_down = proxy_down + excluded.proxy_down,
                direct_up = direct_up + excluded.direct_up,
                direct_down = direct_down + excluded.direct_down;
            ",
        )?;
        let mut total_dom_stmt = tx.prepare_cached(
            "
            INSERT INTO total_app_domain_traffic (app, host, proxy_up, proxy_down, direct_up, direct_down)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(app, host) DO UPDATE SET
                proxy_up = proxy_up + excluded.proxy_up,
                proxy_down = proxy_down + excluded.proxy_down,
                direct_up = direct_up + excluded.direct_up,
                direct_down = direct_down + excluded.direct_down;
            ",
        )?;

        let days = std::mem::take(&mut batch.days);
        for (day, day_pending) in days {
            let ym = day_ym(&day);
            let mut day_sum = TrafficBytes::default();

            for (app, vals) in day_pending.apps {
                if vals.is_zero() {
                    continue;
                }
                day_sum.add_assign(&vals);
                let pu = vals.proxy_up as i64;
                let pd = vals.proxy_down as i64;
                let du = vals.direct_up as i64;
                let dd = vals.direct_down as i64;
                app_stmt.execute(params![&day, &app, pu, pd, du, dd])?;
                month_app_stmt.execute(params![ym, &app, pu, pd, du, dd])?;
                total_app_stmt.execute(params![&app, pu, pd, du, dd])?;
            }

            if !day_sum.is_zero() {
                daily_tot_stmt.execute(params![
                    &day,
                    day_sum.proxy_up as i64,
                    day_sum.proxy_down as i64,
                    day_sum.direct_up as i64,
                    day_sum.direct_down as i64,
                ])?;
            }

            for (app, hosts) in day_pending.domains {
                for (host, vals) in hosts {
                    if vals.is_zero() {
                        continue;
                    }
                    let pu = vals.proxy_up as i64;
                    let pd = vals.proxy_down as i64;
                    let du = vals.direct_up as i64;
                    let dd = vals.direct_down as i64;
                    dom_stmt.execute(params![&day, &app, &host, pu, pd, du, dd])?;
                    month_dom_stmt.execute(params![ym, &app, &host, pu, pd, du, dd])?;
                    total_dom_stmt.execute(params![&app, &host, pu, pd, du, dd])?;
                }
            }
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
    if read_schema_version(conn) >= ROLLUP_SCHEMA_VERSION {
        let mut stmt = conn.prepare_cached(
            "SELECT proxy_up, proxy_down, direct_up, direct_down FROM daily_traffic_totals WHERE day = ?1;",
        )?;
        let row: Option<(i64, i64, i64, i64)> = stmt
            .query_row(params![today_iso], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .optional()?;
        let (pu, pd, du, dd) = row.unwrap_or((0, 0, 0, 0));
        let proxy = (pu.max(0) as u64).saturating_add(pd.max(0) as u64);
        let direct = (du.max(0) as u64).saturating_add(dd.max(0) as u64);
        return Ok((proxy, direct));
    }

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

fn compute_date_bounds(
    conn: &Connection,
    range: TimeRange,
    today: Date,
    has_rollups: bool,
) -> rusqlite::Result<(Date, Date)> {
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
            let sql = if has_rollups {
                "SELECT MIN(day), MAX(day) FROM daily_traffic_totals;"
            } else {
                "SELECT MIN(day), MAX(day) FROM daily_app_traffic;"
            };
            let mut stmt = conn.prepare_cached(sql)?;
            let min_max: (Option<String>, Option<String>) =
                stmt.query_row([], |row| Ok((row.get(0)?, row.get(1)?)))?;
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

#[derive(Debug, Clone)]
enum PlanOp {
    AllTotal,
    AddMonth(String),
    AddDay(String),
    AddRange(String, String),
    SubDay(String),
    SubRange(String, String),
}

impl PlanOp {
    fn add_span(first: &str, last: &str) -> Self {
        if first == last {
            Self::AddDay(first.to_string())
        } else {
            Self::AddRange(first.to_string(), last.to_string())
        }
    }

    fn sub_span(first: &str, last: &str) -> Self {
        if first == last {
            Self::SubDay(first.to_string())
        } else {
            Self::SubRange(first.to_string(), last.to_string())
        }
    }
}

/// Decomposes `[detail_start, detail_end]` into minimum-scan rollup + complement operations
/// over `monthly_*` and `daily_*` tables.
fn build_detail_plan(
    conn: &Connection,
    range: TimeRange,
    is_drilled: bool,
    detail_start: &str,
    detail_end: &str,
    has_rollups: bool,
) -> rusqlite::Result<Vec<PlanOp>> {
    if detail_start == detail_end {
        return Ok(vec![PlanOp::AddDay(detail_start.to_string())]);
    }
    if !has_rollups {
        return Ok(vec![PlanOp::AddRange(
            detail_start.to_string(),
            detail_end.to_string(),
        )]);
    }
    if range == TimeRange::All && !is_drilled {
        return Ok(vec![PlanOp::AllTotal]);
    }

    let start_ym = day_ym(detail_start);
    let end_ym = day_ym(detail_end);
    let month_floor = format!("{start_ym}-01");
    let month_ceil = format!("{end_ym}-31");

    let mut active_days: Vec<String> = Vec::new();
    {
        let mut stmt = conn.prepare_cached(
            "SELECT day FROM daily_traffic_totals WHERE day >= ?1 AND day <= ?2 ORDER BY day ASC;",
        )?;
        let rows = stmt.query_map(params![month_floor, month_ceil], |r| r.get::<_, String>(0))?;
        for r in rows {
            active_days.push(r?);
        }
    }

    if active_days.is_empty() {
        return Ok(Vec::new());
    }

    let mut ops = Vec::new();
    let mut i = 0usize;
    while i < active_days.len() {
        let ym = day_ym(&active_days[i]);
        let group_start = i;
        while i < active_days.len() && day_ym(&active_days[i]) == ym {
            i += 1;
        }
        let month_days = &active_days[group_start..i];

        let mut before: Vec<&str> = Vec::new();
        let mut inside: Vec<&str> = Vec::new();
        let mut after: Vec<&str> = Vec::new();
        for d in month_days {
            let ds = d.as_str();
            if ds < detail_start {
                before.push(ds);
            } else if ds > detail_end {
                after.push(ds);
            } else {
                inside.push(ds);
            }
        }

        if inside.is_empty() {
            continue;
        }

        let out_count = before.len() + after.len();
        if out_count == 0 {
            ops.push(PlanOp::AddMonth(ym.to_string()));
        } else if out_count + 1 < inside.len() {
            ops.push(PlanOp::AddMonth(ym.to_string()));
            if !before.is_empty() {
                ops.push(PlanOp::sub_span(before[0], before[before.len() - 1]));
            }
            if !after.is_empty() {
                ops.push(PlanOp::sub_span(after[0], after[after.len() - 1]));
            }
        } else {
            ops.push(PlanOp::add_span(inside[0], inside[inside.len() - 1]));
        }
    }

    Ok(ops)
}

#[inline]
fn read_row_traffic(row: &rusqlite::Row<'_>, col_offset: usize) -> rusqlite::Result<TrafficBytes> {
    Ok(TrafficBytes {
        proxy_up: row.get::<_, i64>(col_offset)?.max(0) as u64,
        proxy_down: row.get::<_, i64>(col_offset + 1)?.max(0) as u64,
        direct_up: row.get::<_, i64>(col_offset + 2)?.max(0) as u64,
        direct_down: row.get::<_, i64>(col_offset + 3)?.max(0) as u64,
    })
}

fn apply_app_op(
    conn: &Connection,
    op: &PlanOp,
    app_totals: &mut HashMap<String, TrafficBytes>,
) -> rusqlite::Result<()> {
    let (sql, p1, p2, subtract): (&str, Option<&str>, Option<&str>, bool) = match op {
        PlanOp::AllTotal => (
            "SELECT app, proxy_up, proxy_down, direct_up, direct_down FROM total_app_traffic;",
            None,
            None,
            false,
        ),
        PlanOp::AddMonth(ym) => (
            "SELECT app, proxy_up, proxy_down, direct_up, direct_down FROM monthly_app_traffic WHERE ym = ?1;",
            Some(ym.as_str()),
            None,
            false,
        ),
        PlanOp::AddDay(d) => (
            "SELECT app, proxy_up, proxy_down, direct_up, direct_down FROM daily_app_traffic WHERE day = ?1;",
            Some(d.as_str()),
            None,
            false,
        ),
        PlanOp::AddRange(s, e) => (
            "SELECT app, SUM(proxy_up), SUM(proxy_down), SUM(direct_up), SUM(direct_down) FROM daily_app_traffic WHERE day >= ?1 AND day <= ?2 GROUP BY app;",
            Some(s.as_str()),
            Some(e.as_str()),
            false,
        ),
        PlanOp::SubDay(d) => (
            "SELECT app, proxy_up, proxy_down, direct_up, direct_down FROM daily_app_traffic WHERE day = ?1;",
            Some(d.as_str()),
            None,
            true,
        ),
        PlanOp::SubRange(s, e) => (
            "SELECT app, SUM(proxy_up), SUM(proxy_down), SUM(direct_up), SUM(direct_down) FROM daily_app_traffic WHERE day >= ?1 AND day <= ?2 GROUP BY app;",
            Some(s.as_str()),
            Some(e.as_str()),
            true,
        ),
    };

    let mut stmt = conn.prepare_cached(sql)?;
    let mut rows = match (p1, p2) {
        (None, None) => stmt.query([])?,
        (Some(a), None) => stmt.query(params![a])?,
        (Some(a), Some(b)) => stmt.query(params![a, b])?,
        (None, Some(_)) => unreachable!(),
    };

    while let Some(row) = rows.next()? {
        let tb = read_row_traffic(row, 1)?;
        if tb.is_zero() {
            continue;
        }
        let app_ref = match row.get_ref(0)? {
            ValueRef::Text(b) => std::str::from_utf8(b).unwrap_or(""),
            _ => "",
        };
        if let Some(existing) = app_totals.get_mut(app_ref) {
            if subtract {
                existing.sub_assign(&tb);
            } else {
                existing.add_assign(&tb);
            }
        } else if !subtract {
            app_totals.insert(app_ref.to_string(), tb);
        }
    }
    Ok(())
}

type DomainAccMap = HashMap<String, HashMap<String, TrafficBytes>>;

fn execute_single_pass_domains(
    conn: &Connection,
    op: &PlanOp,
    per_app_domains: &mut HashMap<String, Vec<DomainRow>>,
    global_domain_map: &mut HashMap<String, (TrafficBytes, Vec<String>)>,
) -> rusqlite::Result<()> {
    let (sql, p1, p2): (&str, Option<&str>, Option<&str>) = match op {
        PlanOp::AllTotal => (
            "SELECT app, host, proxy_up, proxy_down, direct_up, direct_down FROM total_app_domain_traffic;",
            None,
            None,
        ),
        PlanOp::AddMonth(ym) => (
            "SELECT app, host, proxy_up, proxy_down, direct_up, direct_down FROM monthly_app_domain_traffic WHERE ym = ?1;",
            Some(ym.as_str()),
            None,
        ),
        PlanOp::AddDay(d) => (
            "SELECT app, host, proxy_up, proxy_down, direct_up, direct_down FROM daily_app_domain_traffic WHERE day = ?1;",
            Some(d.as_str()),
            None,
        ),
        PlanOp::AddRange(s, e) => (
            "SELECT app, host, SUM(proxy_up), SUM(proxy_down), SUM(direct_up), SUM(direct_down) FROM daily_app_domain_traffic WHERE day >= ?1 AND day <= ?2 GROUP BY app, host;",
            Some(s.as_str()),
            Some(e.as_str()),
        ),
        PlanOp::SubDay(_) | PlanOp::SubRange(_, _) => unreachable!(),
    };

    let mut stmt = conn.prepare_cached(sql)?;
    let mut rows = match (p1, p2) {
        (None, None) => stmt.query([])?,
        (Some(a), None) => stmt.query(params![a])?,
        (Some(a), Some(b)) => stmt.query(params![a, b])?,
        (None, Some(_)) => unreachable!(),
    };

    // Rows stream natively ordered by `app, host`, so we coalesce consecutive rows of the same app
    // without allocating duplicate `app` Strings or hashing `per_app_domains` per row.
    let mut cur_app = String::new();
    let mut cur_vec: Vec<DomainRow> = Vec::new();

    while let Some(row) = rows.next()? {
        let tb = read_row_traffic(row, 2)?;
        if tb.is_zero() {
            continue;
        }
        let app_ref = match row.get_ref(0)? {
            ValueRef::Text(b) => std::str::from_utf8(b).unwrap_or(""),
            _ => "",
        };
        let host = row.get::<_, String>(1)?;

        if cur_app != app_ref {
            if !cur_app.is_empty() && !cur_vec.is_empty() {
                per_app_domains
                    .entry(std::mem::take(&mut cur_app))
                    .or_default()
                    .append(&mut cur_vec);
            }
            cur_app = app_ref.to_string();
        }
        cur_vec.push(DomainRow {
            host: host.clone(),
            traffic: tb,
        });

        if let Some(entry) = global_domain_map.get_mut(&host) {
            entry.0.add_assign(&tb);
            if !entry.1.iter().any(|a| a == app_ref) {
                entry.1.push(cur_app.clone());
            }
        } else {
            global_domain_map.insert(host, (tb, vec![cur_app.clone()]));
        }
    }

    if !cur_app.is_empty() && !cur_vec.is_empty() {
        per_app_domains
            .entry(cur_app)
            .or_default()
            .append(&mut cur_vec);
    }

    Ok(())
}

fn apply_multi_pass_domain_op(
    conn: &Connection,
    op: &PlanOp,
    acc: &mut DomainAccMap,
) -> rusqlite::Result<()> {
    let (sql, p1, p2, subtract): (&str, Option<&str>, Option<&str>, bool) = match op {
        PlanOp::AllTotal => (
            "SELECT app, host, proxy_up, proxy_down, direct_up, direct_down FROM total_app_domain_traffic;",
            None,
            None,
            false,
        ),
        PlanOp::AddMonth(ym) => (
            "SELECT app, host, proxy_up, proxy_down, direct_up, direct_down FROM monthly_app_domain_traffic WHERE ym = ?1;",
            Some(ym.as_str()),
            None,
            false,
        ),
        PlanOp::AddDay(d) => (
            "SELECT app, host, proxy_up, proxy_down, direct_up, direct_down FROM daily_app_domain_traffic WHERE day = ?1;",
            Some(d.as_str()),
            None,
            false,
        ),
        PlanOp::AddRange(s, e) => (
            "SELECT app, host, SUM(proxy_up), SUM(proxy_down), SUM(direct_up), SUM(direct_down) FROM daily_app_domain_traffic WHERE day >= ?1 AND day <= ?2 GROUP BY app, host;",
            Some(s.as_str()),
            Some(e.as_str()),
            false,
        ),
        PlanOp::SubDay(d) => (
            "SELECT app, host, proxy_up, proxy_down, direct_up, direct_down FROM daily_app_domain_traffic WHERE day = ?1;",
            Some(d.as_str()),
            None,
            true,
        ),
        PlanOp::SubRange(s, e) => (
            "SELECT app, host, SUM(proxy_up), SUM(proxy_down), SUM(direct_up), SUM(direct_down) FROM daily_app_domain_traffic WHERE day >= ?1 AND day <= ?2 GROUP BY app, host;",
            Some(s.as_str()),
            Some(e.as_str()),
            true,
        ),
    };

    let mut stmt = conn.prepare_cached(sql)?;
    let mut rows = match (p1, p2) {
        (None, None) => stmt.query([])?,
        (Some(a), None) => stmt.query(params![a])?,
        (Some(a), Some(b)) => stmt.query(params![a, b])?,
        (None, Some(_)) => unreachable!(),
    };

    while let Some(row) = rows.next()? {
        let tb = read_row_traffic(row, 2)?;
        if tb.is_zero() {
            continue;
        }
        let app_ref = match row.get_ref(0)? {
            ValueRef::Text(b) => std::str::from_utf8(b).unwrap_or(""),
            _ => "",
        };
        let host_ref = match row.get_ref(1)? {
            ValueRef::Text(b) => std::str::from_utf8(b).unwrap_or(""),
            _ => "",
        };

        if let Some(host_map) = acc.get_mut(app_ref) {
            if let Some(existing) = host_map.get_mut(host_ref) {
                if subtract {
                    existing.sub_assign(&tb);
                } else {
                    existing.add_assign(&tb);
                }
            } else if !subtract {
                host_map.insert(host_ref.to_string(), tb);
            }
        } else if !subtract {
            let mut host_map = HashMap::new();
            host_map.insert(host_ref.to_string(), tb);
            acc.insert(app_ref.to_string(), host_map);
        }
    }

    Ok(())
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
    query_dashboard_internal(conn, range, today, drill_day, lang, None)
}

type CachedAxis = (String, String, Vec<DailyPoint>, bool);

fn query_dashboard_internal(
    conn: &Connection,
    range: TimeRange,
    today: Date,
    drill_day: Option<&str>,
    lang: Lang,
    cached_axis: Option<CachedAxis>,
) -> rusqlite::Result<DashboardSnapshot> {
    let has_rollups = read_schema_version(conn) >= ROLLUP_SCHEMA_VERSION;

    let (start_date, end_date, start_day, end_day) = if let Some((ref s, ref e, _, _)) = cached_axis
        && let (Some(sd), Some(ed)) = (parse_date(s), parse_date(e))
    {
        (sd, ed, s.clone(), e.clone())
    } else {
        let (sd, ed) = compute_date_bounds(conn, range, today, has_rollups)?;
        (sd, ed, format_date(sd), format_date(ed))
    };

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
        let mut stmt = conn.prepare_cached("SELECT app, label FROM app_meta;")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for r in rows {
            let (app, label) = r?;
            app_meta.insert(app, label);
        }
    }

    // Build or reuse the bounded <= 90d daily chart series
    let (daily_series, chart_truncated_to_90d) =
        if let Some((_, _, series, truncated)) = cached_axis {
            (series, truncated)
        } else {
            let (axis_days, truncated) = build_day_axis(start_date, end_date);
            let mut daily_map: BTreeMap<String, (u64, u64)> = BTreeMap::new();
            if let (Some(axis_first), Some(axis_last)) = (axis_days.first(), axis_days.last()) {
                let sql = if has_rollups {
                    "
                    SELECT day, proxy_up + proxy_down, direct_up + direct_down
                    FROM daily_traffic_totals
                    WHERE day >= ?1 AND day <= ?2;
                    "
                } else {
                    "
                    SELECT day, SUM(proxy_up + proxy_down), SUM(direct_up + direct_down)
                    FROM daily_app_traffic
                    WHERE day >= ?1 AND day <= ?2
                    GROUP BY day
                    ORDER BY day ASC;
                    "
                };
                let mut stmt = conn.prepare_cached(sql)?;
                let rows = stmt.query_map(params![axis_first, axis_last], |row| {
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
            let series = axis_days
                .into_iter()
                .map(|day| {
                    let (proxy_bytes, direct_bytes) =
                        daily_map.get(&day).copied().unwrap_or((0, 0));
                    DailyPoint {
                        day,
                        proxy_bytes,
                        direct_bytes,
                    }
                })
                .collect();
            (series, truncated)
        };

    // Plan minimum-scan detail aggregation over active detail window
    let plan = build_detail_plan(
        conn,
        range,
        valid_drill.is_some(),
        detail_start,
        detail_end,
        has_rollups,
    )?;

    let mut raw_app_totals: HashMap<String, TrafficBytes> = HashMap::new();
    for op in &plan {
        apply_app_op(conn, op, &mut raw_app_totals)?;
    }

    let mut app_totals: HashMap<String, TrafficBytes> = HashMap::with_capacity(raw_app_totals.len());
    let mut kpi = KpiSummary::default();
    for (app, tb) in raw_app_totals {
        if tb.is_zero() {
            continue;
        }
        kpi.proxy_up = kpi.proxy_up.saturating_add(tb.proxy_up);
        kpi.proxy_down = kpi.proxy_down.saturating_add(tb.proxy_down);
        kpi.direct_up = kpi.direct_up.saturating_add(tb.direct_up);
        kpi.direct_down = kpi.direct_down.saturating_add(tb.direct_down);
        app_totals.insert(app, tb);
    }

    // Aggregate per-app & global domains using single-pass streaming when plan has 1 positive op,
    // or multi-pass map merge when combining month rollups + complements.
    let mut per_app_domains: HashMap<String, Vec<DomainRow>> =
        HashMap::with_capacity(app_totals.len());
    let mut global_domain_map: HashMap<String, (TrafficBytes, Vec<String>)> = HashMap::new();

    if plan.len() == 1
        && !matches!(plan[0], PlanOp::SubDay(_) | PlanOp::SubRange(_, _))
    {
        execute_single_pass_domains(
            conn,
            &plan[0],
            &mut per_app_domains,
            &mut global_domain_map,
        )?;
    } else if !plan.is_empty() {
        let mut acc: DomainAccMap = HashMap::with_capacity(app_totals.len());
        for op in &plan {
            apply_multi_pass_domain_op(conn, op, &mut acc)?;
        }
        for (app, hosts) in acc {
            let mut dom_vec = Vec::with_capacity(hosts.len());
            for (host, tb) in hosts {
                if tb.is_zero() {
                    continue;
                }
                dom_vec.push(DomainRow {
                    host: host.clone(),
                    traffic: tb,
                });
                if let Some(entry) = global_domain_map.get_mut(&host) {
                    entry.0.add_assign(&tb);
                    if !entry.1.contains(&app) {
                        entry.1.push(app.clone());
                    }
                } else {
                    global_domain_map.insert(host, (tb, vec![app.clone()]));
                }
            }
            if !dom_vec.is_empty() {
                per_app_domains.insert(app, dom_vec);
            }
        }
    }

    // Pre-resolve unique app display labels ONCE instead of repeating across thousands of domain rows.
    let mut resolved_labels: HashMap<String, String> = HashMap::with_capacity(app_totals.len());
    for app in app_totals.keys() {
        resolved_labels.insert(app.clone(), resolve_app_label(app, &app_meta, lang));
    }

    let mut apps: Vec<AppRow> = app_totals
        .into_iter()
        .map(|(app, traffic)| {
            let label = resolved_labels
                .get(&app)
                .cloned()
                .unwrap_or_else(|| resolve_app_label(&app, &app_meta, lang));
            let mut doms = per_app_domains.remove(&app).unwrap_or_default();
            doms.sort_by(|a, b| {
                b.traffic
                    .proxy_total()
                    .cmp(&a.traffic.proxy_total())
                    .then_with(|| b.traffic.total().cmp(&a.traffic.total()))
            });
            AppRow::new(app, label, traffic, doms)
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
                .map(|raw| {
                    resolved_labels
                        .get(raw)
                        .cloned()
                        .unwrap_or_else(|| resolve_app_label(raw, &app_meta, lang))
                })
                .collect();
            app_labels.sort();
            app_labels.dedup();
            GlobalDomainRow::new(host, traffic, raw_apps, app_labels)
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
        lang,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SnapshotCacheKey {
    flush_gen: u64,
    today: Date,
    range: TimeRange,
    drill_day: Option<String>,
}

/// Persistent read-only SQLite connection with statement caching, 64 MiB mmap,
/// and an 8-entry generation-invalidated L1 snapshot cache.
pub struct DashboardQueryCache {
    db_path: PathBuf,
    conn: Option<Connection>,
    entries: Vec<(SnapshotCacheKey, DashboardSnapshot)>,
}

impl DashboardQueryCache {
    pub fn new(db_path: PathBuf) -> Self {
        Self {
            db_path,
            conn: None,
            entries: Vec::with_capacity(L1_SNAPSHOT_CACHE_CAP),
        }
    }

    pub fn load(
        &mut self,
        flush_gen: u64,
        range: TimeRange,
        today: Date,
        drill_day: Option<&str>,
        lang: Lang,
    ) -> (DashboardSnapshot, Option<String>) {
        if self
            .entries
            .first()
            .is_some_and(|(k, _)| k.flush_gen != flush_gen || k.today != today)
        {
            self.entries.clear();
        }

        if let Some(pos) = self.entries.iter().position(|(k, _)| {
            k.flush_gen == flush_gen
                && k.today == today
                && k.range == range
                && k.drill_day.as_deref() == drill_day
        }) {
            let (key, mut snap) = self.entries.remove(pos);
            snap.relocalize_labels(lang);
            self.entries.push((key, snap.clone()));
            return (snap, None);
        }

        if !self.db_path.exists() {
            self.conn = None;
            return (DashboardSnapshot::empty(today), None);
        }

        let cached_axis = self
            .entries
            .iter()
            .find(|(k, _)| k.flush_gen == flush_gen && k.today == today && k.range == range)
            .map(|(_, s)| {
                (
                    s.start_day.clone(),
                    s.end_day.clone(),
                    s.daily_series.clone(),
                    s.chart_truncated_to_90d,
                )
            });

        let t = lang.texts();
        if self.conn.is_none() {
            match open_readonly(&self.db_path) {
                Ok(c) => self.conn = Some(c),
                Err(e) => {
                    return (
                        DashboardSnapshot::empty(today),
                        Some(format!("{}: {e}", t.db_open_error_prefix)),
                    );
                }
            }
        }

        let query_res = {
            let conn = self.conn.as_ref().expect("checked Some");
            query_dashboard_internal(conn, range, today, drill_day, lang, cached_axis)
        };

        match query_res {
            Ok(snap) => {
                if self.entries.len() >= L1_SNAPSHOT_CACHE_CAP {
                    self.entries.remove(0);
                }
                self.entries.push((
                    SnapshotCacheKey {
                        flush_gen,
                        today,
                        range,
                        drill_day: drill_day.map(str::to_string),
                    },
                    snap.clone(),
                ));
                (snap, None)
            }
            Err(e) => {
                self.conn = None;
                (
                    DashboardSnapshot::empty(today),
                    Some(format!("{}: {e}", t.db_read_error_prefix)),
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_db_path(tag: &str) -> PathBuf {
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
        b.add_app(
            "2026-05-13",
            "chrome.exe",
            TrafficBytes {
                proxy_up: 100,
                proxy_down: 400,
                direct_up: 0,
                direct_down: 0,
            },
        );
        // Zero-byte row must be ignored
        b.add_app("2026-05-13", "ghost.exe", TrafficBytes::default());
        b.add_domain(
            "2026-05-13",
            "chrome.exe",
            "github.com",
            TrafficBytes {
                proxy_up: 100,
                proxy_down: 400,
                direct_up: 0,
                direct_down: 0,
            },
        );
        b.add_app(
            "2026-05-11",
            "Weixin.exe",
            TrafficBytes {
                proxy_up: 0,
                proxy_down: 0,
                direct_up: 20,
                direct_down: 80,
            },
        );
        b.add_app(
            "2026-01-01",
            "old.exe",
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
        b.add_app(
            "2026-05-13",
            "chrome.exe",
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
        assert_eq!(
            s_today.kpi.top_proxy_app.as_deref(),
            Some("Google Chrome 浏览器")
        );
        assert!(!s_today.apps.iter().any(|a| a.app == "ghost.exe"));

        s_today.relocalize_labels(Lang::En);
        assert_eq!(s_today.kpi.top_proxy_app.as_deref(), Some("Google Chrome"));
        assert_eq!(s_today.apps[0].label, "Google Chrome");
        assert_eq!(s_today.domains[0].apps, vec!["Google Chrome"]);
        assert_eq!(s_today.domains[0].apps_joined, "Google Chrome");

        let s_week = query_dashboard(&conn, TimeRange::Week, today, Lang::Zh).unwrap();
        assert_eq!(s_week.start_day, "2026-05-11");
        assert_eq!(s_week.kpi.direct_total(), 100);
        assert_eq!(s_week.kpi.active_apps, 2);

        let s_7d = query_dashboard(&conn, TimeRange::Last7Days, today, Lang::Zh).unwrap();
        assert_eq!(s_7d.daily_series.len(), 7);

        let s_month = query_dashboard(&conn, TimeRange::Month, today, Lang::Zh).unwrap();
        assert_eq!(s_month.start_day, "2026-05-01");
        assert_eq!(s_month.kpi.proxy_total(), 650);
        assert_eq!(s_month.kpi.direct_total(), 100);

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
    fn migrates_legacy_v0_db_and_validates_month_complement_and_l1_cache() {
        let path = temp_db_path("migration_complement");
        {
            let raw = Connection::open(&path).unwrap();
            raw.execute_batch(
                "
                CREATE TABLE daily_app_traffic (
                    day TEXT NOT NULL, app TEXT NOT NULL,
                    proxy_up INTEGER NOT NULL DEFAULT 0, proxy_down INTEGER NOT NULL DEFAULT 0,
                    direct_up INTEGER NOT NULL DEFAULT 0, direct_down INTEGER NOT NULL DEFAULT 0,
                    PRIMARY KEY (day, app)
                ) WITHOUT ROWID;
                CREATE TABLE daily_app_domain_traffic (
                    day TEXT NOT NULL, app TEXT NOT NULL, host TEXT NOT NULL,
                    proxy_up INTEGER NOT NULL DEFAULT 0, proxy_down INTEGER NOT NULL DEFAULT 0,
                    direct_up INTEGER NOT NULL DEFAULT 0, direct_down INTEGER NOT NULL DEFAULT 0,
                    PRIMARY KEY (day, app, host)
                ) WITHOUT ROWID;
                CREATE TABLE app_meta (app TEXT PRIMARY KEY, label TEXT NOT NULL) WITHOUT ROWID;
                ",
            )
            .unwrap();
            // Populate 31 days in December (exercising monthly complement subtraction on Dec 31 Last30Days)
            for d in 1..=31 {
                let day = format!("2026-12-{d:02}");
                raw.execute(
                    "INSERT INTO daily_app_traffic VALUES (?1, 'chrome.exe', 10, 90, 0, 0);",
                    params![day],
                )
                .unwrap();
                raw.execute(
                    "INSERT INTO daily_app_domain_traffic VALUES (?1, 'chrome.exe', 'github.com', 10, 90, 0, 0);",
                    params![day],
                )
                .unwrap();
            }
        }

        // Migrate via init_db
        let conn = init_db(&path).unwrap();
        let dec31 = Date::new(2026, 12, 31).unwrap();
        let s30 = query_dashboard(&conn, TimeRange::Last30Days, dec31, Lang::Zh).unwrap();
        assert_eq!(s30.start_day, "2026-12-02");
        assert_eq!(s30.end_day, "2026-12-31");
        // 30 days * 100 bytes = 3000 bytes (Dec 01 subtracted via complement!)
        assert_eq!(s30.kpi.proxy_total(), 3000);
        assert_eq!(s30.domains[0].traffic.proxy_total(), 3000);

        // Verify L1 cache hits and flush_gen invalidation
        let mut cache = DashboardQueryCache::new(path.clone());
        let (cached_zh, err1) = cache.load(1, TimeRange::Last30Days, dec31, None, Lang::Zh);
        assert!(err1.is_none());
        assert_eq!(cached_zh.kpi.proxy_total(), 3000);
        let (cached_en, err2) = cache.load(1, TimeRange::Last30Days, dec31, None, Lang::En);
        assert!(err2.is_none());
        assert_eq!(cached_en.apps[0].label, "Google Chrome");

        drop(cache);
        drop(conn);
        cleanup_db(&path);
    }

    #[test]
    fn schema_has_no_30_domain_cap() {
        let path = temp_db_path("manydomains");
        let mut conn = init_db(&path).unwrap();
        let today = Date::new(2026, 5, 13).unwrap();
        let mut b = PendingBatch::default();
        b.add_app(
            "2026-05-13",
            "chrome.exe",
            TrafficBytes {
                proxy_up: 0,
                proxy_down: 45,
                direct_up: 0,
                direct_down: 0,
            },
        );
        for i in 0..45 {
            b.add_domain(
                "2026-05-13",
                "chrome.exe",
                &format!("d{i}.example.com"),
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
            b.record_connection_delta(day, app, host, tb);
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
