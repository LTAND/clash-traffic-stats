pub mod format;
mod guide_sheet;
mod header;
mod kpi_cards;
pub mod table_model;
mod traffic_table;
mod trend_chart;

use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_channel::{Receiver, Sender};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::component::{
    ActiveTheme, Icon, IconName, Sizable, VirtualListScrollHandle, WindowExt, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::app_command::AppCommand;
use crate::autostart;
use crate::collector::{CollectorHandle, CollectorStatus};
use crate::db::{today_local_date, DashboardQueryCache, DashboardSnapshot, TimeRange};
use crate::i18n::Lang;
use crate::platform::ui_font_family;
use crate::settings::{AppSettings, ThemePref, save_settings};
use crate::updater::{
    self, ReleaseInfo, UpdateCheckState, UpdateError, UpdateOutcome, UpgradeAction, UpgradeProgress,
};

pub use table_model::{SortKey, TableView, TrafficFilter};
use table_model::{FlatRow, TableParams, apply_toggle_expand_all, build_prepared_table};
use trend_chart::PreparedTrendModel;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewSignal {
    CollectorUpdated,
    SyncAutostart(bool),
}

pub struct TrafficViewInit {
    pub db_path: PathBuf,
    pub is_portable: bool,
    pub session: Arc<Mutex<UiSessionState>>,
    pub query_cache: Arc<Mutex<DashboardQueryCache>>,
    pub cmd_tx: Sender<AppCommand>,
    pub collector: Arc<Mutex<CollectorHandle>>,
    pub signal_rx: Receiver<ViewSignal>,
}

#[derive(Debug, Clone)]
pub struct UiSessionState {
    pub lang: Lang,
    pub theme: ThemePref,
    pub range: TimeRange,
    pub view: TableView,
    pub filter: TrafficFilter,
    pub search_query: String,
    pub sort_key: SortKey,
    pub sort_desc: bool,
    pub expanded_apps: HashSet<String>,
    pub selected_day: Option<String>,
    pub chart_collapsed: bool,
    pub autostart_enabled: bool,
    pub update_state: UpdateCheckState,
    pub auto_update_checked: bool,
}

impl UiSessionState {
    pub fn from_settings(settings: &AppSettings, autostart_enabled: bool) -> Self {
        Self {
            lang: settings.parsed_lang(),
            theme: settings.parsed_theme(),
            range: settings.parsed_range(),
            view: TableView::App,
            filter: TrafficFilter::All,
            search_query: String::new(),
            sort_key: SortKey::Proxy,
            sort_desc: true,
            expanded_apps: HashSet::new(),
            selected_day: None,
            chart_collapsed: settings.chart_collapsed,
            autostart_enabled,
            update_state: UpdateCheckState::Idle,
            auto_update_checked: false,
        }
    }

    pub fn to_settings(&self) -> AppSettings {
        AppSettings {
            lang: self.lang.code().to_string(),
            theme: self.theme.code().to_string(),
            range: self.range.as_code().to_string(),
            chart_collapsed: self.chart_collapsed,
        }
    }
}

pub struct TrafficDashboardView {
    pub db_path: PathBuf,
    pub is_portable: bool,
    pub lang: Lang,
    pub theme_pref: ThemePref,
    pub session: Arc<Mutex<UiSessionState>>,
    pub query_cache: Arc<Mutex<DashboardQueryCache>>,
    pub cmd_tx: Sender<AppCommand>,
    pub collector: Arc<Mutex<CollectorHandle>>,
    pub status: Arc<CollectorStatus>,
    pub snapshot: DashboardSnapshot,
    pub trend_model: PreparedTrendModel,
    pub db_read_error: Option<String>,
    pub range: TimeRange,
    pub view: TableView,
    pub filter: TrafficFilter,
    pub search_input: Entity<InputState>,
    pub search_query: String,
    pub sort_key: SortKey,
    pub sort_desc: bool,
    pub expanded_apps: HashSet<String>,
    pub flat_rows: Vec<FlatRow>,
    pub row_sizes: Rc<Vec<Size<Pixels>>>,
    pub expandable_count: usize,
    pub all_expanded: bool,
    pub table_scroll_handle: VirtualListScrollHandle,
    pub selected_day: Option<String>,
    pub chart_collapsed: bool,
    pub autostart_enabled: bool,
    pub update_state: UpdateCheckState,
    loaded_flush_gen: u64,
    loaded_today: jiff::civil::Date,
    load_seq: u64,
    _load_task: Option<Task<()>>,
    _update_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
    _signal_task: Task<()>,
}

impl Drop for TrafficDashboardView {
    fn drop(&mut self) {
        if let Ok(c) = self.collector.lock() {
            c.unregister_ui_observer();
        }
        // Reset in-flight update states so reopening from the tray never leaves a stuck spinner.
        if let Ok(mut s) = self.session.lock() {
            match std::mem::take(&mut s.update_state) {
                UpdateCheckState::Checking => s.update_state = UpdateCheckState::Idle,
                UpdateCheckState::Downloading { info, .. }
                | UpdateCheckState::Verifying(info)
                | UpdateCheckState::Installing(info) => {
                    s.update_state = UpdateCheckState::UpdateAvailable(info);
                }
                other => s.update_state = other,
            }
        }
    }
}

pub fn apply_brand_theme(cx: &mut App) {
    Theme::update(cx, |theme| {
        if theme.mode.is_dark() {
            theme.colors.background = rgb(0x0b1120).into();
            theme.colors.table = rgb(0x111827).into();
            theme.colors.border = rgb(0x1f2937).into();
            theme.colors.secondary = rgb(0x1e293b).into();
            theme.colors.primary = rgb(0x3b82f6).into();
            theme.colors.primary_hover = rgb(0x60a5fa).into();
            theme.colors.primary_active = rgb(0x2563eb).into();
            theme.colors.primary_foreground = rgb(0xffffff).into();
            theme.colors.ring = rgb(0x60a5fa).into();
            theme.colors.accent = rgb(0x1e293b).into();
            theme.colors.accent_foreground = rgb(0x60a5fa).into();
            theme.colors.tab_bar_segmented = rgb(0x1e293b).into();
            theme.colors.tab_active = rgb(0x0f172a).into();
            theme.colors.tab_active_foreground = rgb(0x60a5fa).into();
            theme.colors.table_head = rgb(0x0f172a).into();
            theme.colors.table_hover = rgb(0x1e293b).into();
            theme.colors.blue = rgb(0x60a5fa).into();
            theme.colors.green = rgb(0x34d399).into();
        } else {
            theme.colors.background = rgb(0xf4f7fb).into();
            theme.colors.table = rgb(0xffffff).into();
            theme.colors.border = rgb(0xe2e8f0).into();
            theme.colors.secondary = rgb(0xf1f5f9).into();
            theme.colors.primary = rgb(0x2563eb).into();
            theme.colors.primary_hover = rgb(0x1d4ed8).into();
            theme.colors.primary_active = rgb(0x1e40af).into();
            theme.colors.primary_foreground = rgb(0xffffff).into();
            theme.colors.ring = rgb(0x3b82f6).into();
            theme.colors.accent = rgb(0xeff6ff).into();
            theme.colors.accent_foreground = rgb(0x1d4ed8).into();
            theme.colors.tab_bar_segmented = rgb(0xe8eef7).into();
            theme.colors.tab_active = rgb(0xffffff).into();
            theme.colors.tab_active_foreground = rgb(0x2563eb).into();
            theme.colors.table_head = rgb(0xf8fafc).into();
            theme.colors.table_hover = rgb(0xeff6ff).into();
            theme.colors.blue = rgb(0x2563eb).into();
            theme.colors.green = rgb(0x059669).into();
        }
    });
}

fn apply_theme_pref(pref: ThemePref, window: &mut Window, cx: &mut App) {
    match pref {
        ThemePref::System => Theme::sync_system_appearance(Some(window), cx),
        ThemePref::Light => Theme::change(ThemeMode::Light, Some(window), cx),
        ThemePref::Dark => Theme::change(ThemeMode::Dark, Some(window), cx),
    }
    apply_brand_theme(cx);
}

impl TrafficDashboardView {
    pub fn new(init: TrafficViewInit, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let TrafficViewInit {
            db_path,
            is_portable,
            session,
            query_cache,
            cmd_tx,
            collector,
            signal_rx,
        } = init;

        let initial = session
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|_| UiSessionState::from_settings(&AppSettings::default(), false));

        apply_theme_pref(initial.theme, window, cx);

        let placeholder = initial.lang.texts().search_placeholder;
        let initial_search = initial.search_query.clone();
        let search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(placeholder)
                .default_value(initial_search)
        });

        let (status, cur_gen) = collector
            .lock()
            .map(|c| {
                c.register_ui_observer();
                (c.snapshot_status(), c.flush_generation())
            })
            .unwrap_or_else(|_| (Arc::new(CollectorStatus::default()), 0));

        let today = today_local_date();
        let snapshot = DashboardSnapshot::empty(today);
        let trend_model = PreparedTrendModel::from_series(&snapshot.daily_series);
        let prepared = build_prepared_table(
            &snapshot,
            TableParams {
                view: initial.view,
                filter: initial.filter,
                search_query: &initial.search_query,
                sort_key: initial.sort_key,
                sort_desc: initial.sort_desc,
                expanded_apps: &initial.expanded_apps,
                lang: initial.lang,
            },
        );
        let table_scroll_handle = VirtualListScrollHandle::new();

        let sub_search = cx.subscribe(&search_input, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let next_val = input.read(cx).value().to_string();
                if next_val.trim() == this.search_query.trim() {
                    this.search_query = next_val;
                    this.sync_session(|s| s.search_query = this.search_query.clone());
                    return;
                }
                this.search_query = next_val;
                this.sync_session(|s| s.search_query = this.search_query.clone());
                this.rebuild_flat_rows();
                cx.notify();
            }
        });

        let signal_task = cx.spawn(async move |this, cx| {
            while let Ok(sig) = signal_rx.recv().await {
                let ok = this.update(cx, |view, cx| match sig {
                    ViewSignal::CollectorUpdated => view.on_collector_updated(cx),
                    ViewSignal::SyncAutostart(enabled) => {
                        if view.autostart_enabled != enabled {
                            view.autostart_enabled = enabled;
                            cx.notify();
                        }
                    }
                });
                if ok.is_err() {
                    break;
                }
            }
        });

        let mut this = Self {
            db_path,
            is_portable,
            lang: initial.lang,
            theme_pref: initial.theme,
            session,
            query_cache,
            cmd_tx,
            collector,
            status,
            snapshot,
            trend_model,
            db_read_error: None,
            range: initial.range,
            view: initial.view,
            filter: initial.filter,
            search_input,
            search_query: initial.search_query,
            sort_key: initial.sort_key,
            sort_desc: initial.sort_desc,
            expanded_apps: initial.expanded_apps,
            flat_rows: prepared.rows,
            row_sizes: Rc::new(prepared.row_sizes),
            expandable_count: prepared.expandable_count,
            all_expanded: prepared.all_expanded,
            table_scroll_handle,
            selected_day: initial.selected_day,
            chart_collapsed: initial.chart_collapsed,
            autostart_enabled: initial.autostart_enabled,
            update_state: initial.update_state,
            loaded_flush_gen: cur_gen,
            loaded_today: today,
            load_seq: 0,
            _load_task: None,
            _update_task: None,
            _subscriptions: vec![sub_search],
            _signal_task: signal_task,
        };
        this.trigger_async_reload(cx);
        if !initial.auto_update_checked {
            this.sync_session(|s| s.auto_update_checked = true);
            this.schedule_auto_update_check(window, cx);
        }
        this
    }

    pub fn on_collector_updated(&mut self, cx: &mut Context<Self>) {
        let Ok((next_status, cur_gen)) = self
            .collector
            .lock()
            .map(|c| (c.snapshot_status(), c.flush_generation()))
        else {
            return;
        };

        let today = today_local_date();
        let need_reload = cur_gen != self.loaded_flush_gen || today != self.loaded_today;
        let status_changed = !Arc::ptr_eq(&self.status, &next_status) && self.status != next_status;
        self.status = next_status;

        if need_reload {
            self.trigger_async_reload(cx);
        }
        if status_changed {
            cx.notify();
        }
    }

    pub fn request_manual_refresh(&mut self, cx: &mut Context<Self>) {
        if let Ok(c) = self.collector.lock() {
            c.request_flush();
            self.status = c.snapshot_status();
        }
        self.trigger_async_reload(cx);
    }

    fn sync_session(&self, f: impl FnOnce(&mut UiSessionState)) {
        if let Ok(mut s) = self.session.lock() {
            f(&mut s);
        }
    }

    fn persist_settings(&self) {
        let settings = self
            .session
            .lock()
            .map(|s| s.to_settings())
            .unwrap_or_else(|_| AppSettings {
                lang: self.lang.code().to_string(),
                theme: self.theme_pref.code().to_string(),
                range: self.range.as_code().to_string(),
                chart_collapsed: self.chart_collapsed,
            });
        if let Err(e) = save_settings(&self.db_path, &settings) {
            eprintln!("settings: {e}");
        }
    }

    pub fn rebuild_flat_rows(&mut self) {
        let prepared = build_prepared_table(
            &self.snapshot,
            TableParams {
                view: self.view,
                filter: self.filter,
                search_query: &self.search_query,
                sort_key: self.sort_key,
                sort_desc: self.sort_desc,
                expanded_apps: &self.expanded_apps,
                lang: self.lang,
            },
        );
        self.flat_rows = prepared.rows;
        self.row_sizes = Rc::new(prepared.row_sizes);
        self.expandable_count = prepared.expandable_count;
        self.all_expanded = prepared.all_expanded;
    }

    pub fn toggle_expand(&mut self, app: &str, cx: &mut Context<Self>) {
        if !self.expanded_apps.remove(app) {
            self.expanded_apps.insert(app.to_string());
        }
        self.sync_session(|s| s.expanded_apps = self.expanded_apps.clone());
        self.rebuild_flat_rows();
        cx.notify();
    }

    pub fn toggle_expand_all(&mut self, cx: &mut Context<Self>) {
        if self.view != TableView::App {
            return;
        }
        if apply_toggle_expand_all(&self.flat_rows, &mut self.expanded_apps) {
            self.sync_session(|s| s.expanded_apps = self.expanded_apps.clone());
            self.rebuild_flat_rows();
            cx.notify();
        }
    }

    pub fn toggle_sort(&mut self, key: SortKey, cx: &mut Context<Self>) {
        if self.sort_key == key {
            self.sort_desc = !self.sort_desc;
        } else {
            self.sort_key = key;
            self.sort_desc = !matches!(key, SortKey::Name);
        }
        self.sync_session(|s| {
            s.sort_key = self.sort_key;
            s.sort_desc = self.sort_desc;
        });
        self.rebuild_flat_rows();
        cx.notify();
    }

    pub fn trigger_async_reload(&mut self, cx: &mut Context<Self>) {
        let target_gen = self
            .collector
            .lock()
            .map(|c| c.flush_generation())
            .unwrap_or(self.loaded_flush_gen);
        let cache_handle = Arc::clone(&self.query_cache);
        let range = self.range;
        let today = today_local_date();
        let drill_day = self.selected_day.clone();
        let lang = self.lang;
        self.load_seq = self.load_seq.wrapping_add(1);
        let seq = self.load_seq;

        let task = cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    match cache_handle.lock() {
                        Ok(mut cache) => {
                            cache.load(target_gen, range, today, drill_day.as_deref(), lang)
                        }
                        Err(_) => (DashboardSnapshot::empty(today), None),
                    }
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                if seq != view.load_seq {
                    return;
                }
                let (mut snap, err) = result;
                // Re-apply current language in case the user toggled it while the query ran.
                snap.relocalize_labels(view.lang);
                view.trend_model = PreparedTrendModel::from_series(&snap.daily_series);
                view.snapshot = snap;
                view.db_read_error = err;
                view.loaded_flush_gen = target_gen;
                view.loaded_today = today;
                view.rebuild_flat_rows();
                cx.notify();
            });
        });
        self._load_task = Some(task);
    }

    pub fn toggle_drill_day(&mut self, day: String, cx: &mut Context<Self>) {
        if self.selected_day.as_deref() == Some(day.as_str()) {
            self.selected_day = None;
        } else {
            self.selected_day = Some(day);
        }
        self.sync_session(|s| s.selected_day = self.selected_day.clone());
        self.trigger_async_reload(cx);
        cx.notify();
    }

    pub fn clear_drill_day(&mut self, cx: &mut Context<Self>) {
        if self.selected_day.take().is_some() {
            self.sync_session(|s| s.selected_day = None);
            self.trigger_async_reload(cx);
            cx.notify();
        }
    }

    pub fn toggle_lang(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.lang = self.lang.toggle();
        self.sync_session(|s| s.lang = self.lang);
        self.persist_settings();
        let _ = self.cmd_tx.try_send(AppCommand::SyncLang(self.lang));

        self.snapshot.relocalize_labels(self.lang);
        self.rebuild_flat_rows();

        let t = self.lang.texts();
        window.set_window_title(t.app_title);
        let placeholder = t.search_placeholder;
        self.search_input.update(cx, |state, cx| {
            state.set_placeholder(placeholder, window, cx);
        });
        cx.notify();
    }

    pub fn open_guide(&self, window: &mut Window, cx: &mut Context<Self>) {
        guide_sheet::open_usage_guide(cx.entity(), window, cx);
    }

    pub fn open_github_url(lang: Lang, url: &str, window: &mut Window, cx: &mut App) {
        match updater::validate_github_url(url) {
            Ok(()) => cx.open_url(url),
            Err(e) => {
                let msg = format!(
                    "{}: {}",
                    lang.texts().url_blocked_prefix,
                    lang.format_update_error(&e)
                );
                window.push_notification(Notification::error(msg), cx);
            }
        }
    }

    fn schedule_auto_update_check(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let task = cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(3)).await;
            let _ = this.update_in(cx, |view, window, cx| {
                view.check_for_updates_internal(true, window, cx);
            });
        });
        self._update_task = Some(task);
    }

    pub fn push_update_available_notification(
        &self,
        info: &ReleaseInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let lang = self.lang;
        let t = lang.texts();
        let cur_ver = updater::current_app_version();
        let msg = lang.format_update_available_msg(&cur_ver, &info.version.to_string());
        let title = t.update_available_title;
        let btn_label = t.update_upgrade_now_btn;
        let view = cx.entity();
        let info_for_btn = info.clone();
        window.push_notification(
            Notification::info(msg)
                .title(title)
                .autohide(false)
                .action(move |_, _window, cx| {
                    let view = view.clone();
                    let info = info_for_btn.clone();
                    Button::new("notif-upgrade-now")
                        .primary()
                        .xsmall()
                        .label(btn_label)
                        .on_click(cx.listener(move |notif, _, window, cx| {
                            let info = info.clone();
                            view.update(cx, |v, cx| {
                                v.start_upgrade(info, window, cx);
                            });
                            notif.dismiss(window, cx);
                        }))
                }),
            cx,
        );
    }

    pub fn check_for_updates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.check_for_updates_internal(false, window, cx);
    }

    fn check_for_updates_internal(
        &mut self,
        silent: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(
            self.update_state,
            UpdateCheckState::Checking
                | UpdateCheckState::Downloading { .. }
                | UpdateCheckState::Verifying(_)
                | UpdateCheckState::Installing(_)
        ) {
            return;
        }
        if !silent {
            self.update_state = UpdateCheckState::Checking;
            self.sync_session(|s| s.update_state = self.update_state.clone());
            cx.notify();
        }

        let cur_ver = updater::current_app_version();
        let task = cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { updater::check_latest_release(&cur_ver) })
                .await;

            let _ = this.update_in(cx, |view, window, cx| {
                view._update_task = None;
                match result {
                    Ok(UpdateOutcome::UpToDate { latest, .. }) => {
                        view.update_state = UpdateCheckState::UpToDate { latest };
                        if !silent {
                            let msg = view.lang.format_update_up_to_date(&latest.to_string());
                            window.push_notification(Notification::success(msg), cx);
                        }
                    }
                    Ok(UpdateOutcome::UpdateAvailable(info)) => {
                        view.update_state = UpdateCheckState::UpdateAvailable(info.clone());
                        view.push_update_available_notification(&info, window, cx);
                    }
                    Err(err) => {
                        if silent {
                            // Keep startup checks completely quiet on transient offline errors.
                            return;
                        }
                        let msg = view.lang.format_update_error(&err);
                        let title = view.lang.texts().update_error_title;
                        view.update_state = UpdateCheckState::Failed {
                            message: msg.clone(),
                            retry_info: None,
                        };
                        window.push_notification(Notification::error(msg).title(title), cx);
                    }
                }
                view.sync_session(|s| s.update_state = view.update_state.clone());
                cx.notify();
            });
        });
        self._update_task = Some(task);
    }

    pub fn start_upgrade(
        &mut self,
        info: ReleaseInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(
            self.update_state,
            UpdateCheckState::Downloading { .. }
                | UpdateCheckState::Verifying(_)
                | UpdateCheckState::Installing(_)
        ) {
            return;
        }
        self.update_state = UpdateCheckState::Downloading {
            info: info.clone(),
            downloaded: 0,
            total: 0,
        };
        self.sync_session(|s| s.update_state = self.update_state.clone());
        cx.notify();

        enum UpgradeEvent {
            Progress(UpgradeProgress),
            Done(Result<UpgradeAction, UpdateError>),
        }

        let (tx, rx) = async_channel::unbounded::<UpgradeEvent>();
        let info_bg = info.clone();
        let is_portable = self.is_portable;
        let cur_ver = updater::current_app_version();
        cx.background_executor()
            .spawn(async move {
                let res = updater::download_and_apply_upgrade(
                    &info_bg,
                    &cur_ver,
                    is_portable,
                    |prog| {
                        let _ = tx.try_send(UpgradeEvent::Progress(prog));
                    },
                );
                let _ = tx.try_send(UpgradeEvent::Done(res));
            })
            .detach();

        let task = cx.spawn_in(window, async move |this, cx| {
            while let Ok(evt) = rx.recv().await {
                let keep_going = this.update_in(cx, |view, window, cx| match evt {
                    UpgradeEvent::Progress(UpgradeProgress::Downloading { downloaded, total }) => {
                        view.update_state = UpdateCheckState::Downloading {
                            info: info.clone(),
                            downloaded,
                            total,
                        };
                        view.sync_session(|s| s.update_state = view.update_state.clone());
                        cx.notify();
                        window.refresh();
                        true
                    }
                    UpgradeEvent::Progress(UpgradeProgress::Verifying) => {
                        view.update_state = UpdateCheckState::Verifying(info.clone());
                        view.sync_session(|s| s.update_state = view.update_state.clone());
                        cx.notify();
                        window.refresh();
                        true
                    }
                    UpgradeEvent::Progress(UpgradeProgress::Installing) => {
                        view.update_state = UpdateCheckState::Installing(info.clone());
                        view.sync_session(|s| s.update_state = view.update_state.clone());
                        cx.notify();
                        window.refresh();
                        true
                    }
                    UpgradeEvent::Done(Ok(UpgradeAction::QuitApp)) => {
                        view._update_task = None;
                        let _ = view.cmd_tx.try_send(AppCommand::Quit);
                        false
                    }
                    UpgradeEvent::Done(Ok(UpgradeAction::OpenedPackage(path))) => {
                        view._update_task = None;
                        let display = path.display().to_string();
                        let ver = info.version.to_string();
                        view.update_state = UpdateCheckState::OpenedPackage {
                            info: info.clone(),
                            path: display.clone(),
                        };
                        view.sync_session(|s| s.update_state = view.update_state.clone());
                        let msg = view.lang.format_upgrade_opened_pkg(&ver, &display);
                        window.push_notification(
                            Notification::success(msg).title(view.lang.texts().update_upgrading_title),
                            cx,
                        );
                        cx.notify();
                        false
                    }
                    UpgradeEvent::Done(Err(err)) => {
                        view._update_task = None;
                        let lang = view.lang;
                        let t = lang.texts();
                        let msg = lang.format_update_error(&err);
                        let fallback_url = info.html_url.clone();
                        let manual_label = t.update_manual_download_btn;
                        view.update_state = UpdateCheckState::Failed {
                            message: msg.clone(),
                            retry_info: Some(info.clone()),
                        };
                        view.sync_session(|s| s.update_state = view.update_state.clone());
                        window.push_notification(
                            Notification::error(msg)
                                .title(t.update_upgrade_failed_title)
                                .autohide(false)
                                .action(move |_, _window, cx| {
                                    let url = fallback_url.clone();
                                    Button::new("notif-manual-download")
                                        .outline()
                                        .xsmall()
                                        .label(manual_label)
                                        .on_click(cx.listener(move |notif, _, window, cx| {
                                            TrafficDashboardView::open_github_url(
                                                lang, &url, window, cx,
                                            );
                                            notif.dismiss(window, cx);
                                        }))
                                }),
                            cx,
                        );
                        cx.notify();
                        false
                    }
                });
                match keep_going {
                    Ok(true) => continue,
                    _ => break,
                }
            }
        });
        self._update_task = Some(task);
    }

    pub fn set_range(&mut self, range: TimeRange, cx: &mut Context<Self>) {
        if self.range != range {
            self.range = range;
            self.selected_day = None;
            self.sync_session(|s| {
                s.range = range;
                s.selected_day = None;
            });
            self.persist_settings();
            self.trigger_async_reload(cx);
            cx.notify();
        }
    }

    pub fn set_view(&mut self, view: TableView, cx: &mut Context<Self>) {
        if self.view != view {
            self.view = view;
            self.sync_session(|s| s.view = view);
            self.rebuild_flat_rows();
            cx.notify();
        }
    }

    pub fn set_filter(&mut self, filter: TrafficFilter, cx: &mut Context<Self>) {
        if self.filter != filter {
            self.filter = filter;
            self.sync_session(|s| s.filter = filter);
            self.rebuild_flat_rows();
            cx.notify();
        }
    }

    pub fn toggle_chart_collapsed(&mut self, cx: &mut Context<Self>) {
        self.chart_collapsed = !self.chart_collapsed;
        self.sync_session(|s| s.chart_collapsed = self.chart_collapsed);
        self.persist_settings();
        cx.notify();
    }

    pub fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = if cx.theme().is_dark() {
            ThemePref::Light
        } else {
            ThemePref::Dark
        };
        self.theme_pref = next;
        self.sync_session(|s| s.theme = next);
        self.persist_settings();
        apply_theme_pref(next, window, cx);
        cx.notify();
    }

    pub fn toggle_autostart(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let t = self.lang.texts();
        match autostart::toggle_autostart() {
            Ok(enabled) => {
                self.autostart_enabled = enabled;
                self.sync_session(|s| s.autostart_enabled = enabled);
                let _ = self.cmd_tx.try_send(AppCommand::SyncAutostart(enabled));
                let msg = if enabled {
                    t.autostart_enabled_toast
                } else {
                    t.autostart_disabled_toast
                };
                window.push_notification(Notification::success(msg), cx);
            }
            Err(e) => {
                window.push_notification(
                    Notification::error(format!(
                        "{}: {}",
                        t.autostart_failed_prefix,
                        self.lang.format_autostart_error(&e)
                    )),
                    cx,
                );
            }
        }
        cx.notify();
    }
}

impl Render for TrafficDashboardView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let avail_w = (f32::from(window.viewport_size().width) - 50.0).max(820.0);

        let is_dark = cx.theme().is_dark();
        let bg = cx.theme().background;
        let fg = cx.theme().foreground;
        let border = cx.theme().border;
        let muted_fg = cx.theme().muted_foreground;
        let app_count = self.snapshot.apps.len();
        let domain_count = self.snapshot.domains.len();
        let (status_tag, collector_banner) = self.collector_badge_and_banner();

        v_flex()
            .size_full()
            .overflow_hidden()
            .bg(bg)
            .text_color(fg)
            .font_family(ui_font_family())
            .child(self.render_title_bar(is_dark, status_tag, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .px_4()
                    .py_2p5()
                    .gap_2p5()
                    .child(self.render_range_bar(collector_banner, cx))
                    .child(self.render_kpis(cx))
                    .when(self.range != TimeRange::Today, |this| {
                        this.child(self.render_trend_chart(cx))
                    })
                    .child(self.render_traffic_table(avail_w, cx))
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .w_full()
                            .pt_1p5()
                            .border_t_1()
                            .border_color(border)
                            .justify_between()
                            .items_center()
                            .text_xs()
                            .text_color(muted_fg)
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child(Icon::new(IconName::HardDrive).xsmall())
                                            .child(self.lang.texts().footer_privacy),
                                    )
                                    .when(!self.status.last_updated.is_empty(), |this| {
                                        this.child(
                                            h_flex()
                                                .items_center()
                                                .gap_1()
                                                .child(
                                                    Icon::new(gpui_kit::assets::IconName::Clock)
                                                        .xsmall(),
                                                )
                                                .child(format!(
                                                    "{} {}",
                                                    self.lang.texts().last_synced,
                                                    self.status.last_updated
                                                )),
                                        )
                                    }),
                            )
                            .child(self.lang.format_footer_counts(app_count, domain_count)),
                    ),
            )
    }
}
