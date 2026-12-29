pub mod format;
mod guide_sheet;
mod header;
mod kpi_cards;
mod traffic_table;
mod trend_chart;

use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::component::{
    ActiveTheme, Icon, IconName, Sizable, VirtualListScrollHandle, WindowExt, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::autostart;
use crate::collector::{CollectorHandle, CollectorStatus};
use crate::db::{
    open_readonly, query_dashboard_with_drill, today_local_date, DashboardSnapshot, TimeRange,
};
use crate::i18n::Lang;
use crate::settings::{AppSettings, save_settings};
use crate::updater::{self, UpdateCheckState, UpdateOutcome};

use traffic_table::{FlatRow, apply_toggle_expand_all, build_flat_rows, build_row_sizes};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableView {
    App,
    Domain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrafficFilter {
    All,
    ProxyOnly,
    DirectOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Proxy,
    Direct,
    Total,
}

pub struct TrafficDashboardView {
    pub db_path: PathBuf,
    pub is_portable: bool,
    pub lang: Lang,
    pub shared_lang: Arc<AtomicU8>,
    pub collector: Arc<Mutex<CollectorHandle>>,
    pub status: CollectorStatus,
    pub snapshot: DashboardSnapshot,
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
    pub table_scroll_handle: VirtualListScrollHandle,
    pub selected_day: Option<String>,
    pub chart_collapsed: bool,
    pub autostart_enabled: bool,
    pub update_state: UpdateCheckState,
    _update_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
    _refresh_task: Task<()>,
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

impl TrafficDashboardView {
    pub fn new(
        db_path: PathBuf,
        is_portable: bool,
        shared_lang: Arc<AtomicU8>,
        collector: Arc<Mutex<CollectorHandle>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Theme::sync_system_appearance(Some(window), cx);
        apply_brand_theme(cx);

        let lang = Lang::from_u8(shared_lang.load(Ordering::Relaxed));
        let placeholder = lang.texts().search_placeholder;
        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));

        let status = collector
            .lock()
            .map(|c| c.snapshot_status())
            .unwrap_or_default();
        let today = today_local_date();
        let (snapshot, db_read_error) = load_snapshot(&db_path, TimeRange::Today, today, None, lang);
        let autostart_enabled = autostart::is_autostart_enabled();

        let sort_key = SortKey::Proxy;
        let sort_desc = true;
        let expanded_apps = HashSet::new();
        let flat_rows = build_flat_rows(
            &snapshot,
            TableView::App,
            TrafficFilter::All,
            "",
            sort_key,
            sort_desc,
            &expanded_apps,
        );
        let row_sizes = Rc::new(build_row_sizes(&flat_rows));
        let table_scroll_handle = VirtualListScrollHandle::new();

        let sub_search = cx.subscribe(&search_input, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.search_query = input.read(cx).value().to_string();
                this.rebuild_flat_rows();
                cx.notify();
            }
        });

        let refresh_task = cx.spawn(async move |this, cx| {
            let mut tick = 0u64;
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(2))
                    .await;
                tick = tick.wrapping_add(1);
                let ok = this.update(cx, |view, cx| {
                    view.status = view
                        .collector
                        .lock()
                        .map(|c| c.snapshot_status())
                        .unwrap_or_default();
                    view.autostart_enabled = autostart::is_autostart_enabled();
                    if tick.is_multiple_of(3) {
                        view.reload_data(false, cx);
                    }
                    cx.notify();
                });
                if ok.is_err() {
                    break;
                }
            }
        });

        Self {
            db_path,
            is_portable,
            lang,
            shared_lang,
            collector,
            status,
            snapshot,
            db_read_error,
            range: TimeRange::Today,
            view: TableView::App,
            filter: TrafficFilter::All,
            search_input,
            search_query: String::new(),
            sort_key,
            sort_desc,
            expanded_apps,
            flat_rows,
            row_sizes,
            table_scroll_handle,
            selected_day: None,
            chart_collapsed: false,
            autostart_enabled,
            update_state: UpdateCheckState::Idle,
            _update_task: None,
            _subscriptions: vec![sub_search],
            _refresh_task: refresh_task,
        }
    }

    pub fn rebuild_flat_rows(&mut self) {
        self.flat_rows = build_flat_rows(
            &self.snapshot,
            self.view,
            self.filter,
            &self.search_query,
            self.sort_key,
            self.sort_desc,
            &self.expanded_apps,
        );
        self.row_sizes = Rc::new(build_row_sizes(&self.flat_rows));
    }

    pub fn toggle_expand(&mut self, app: &str, cx: &mut Context<Self>) {
        if !self.expanded_apps.remove(app) {
            self.expanded_apps.insert(app.to_string());
        }
        self.rebuild_flat_rows();
        cx.notify();
    }

    pub fn toggle_expand_all(&mut self, cx: &mut Context<Self>) {
        if self.view != TableView::App {
            return;
        }
        if apply_toggle_expand_all(&self.flat_rows, &mut self.expanded_apps) {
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
        self.rebuild_flat_rows();
        cx.notify();
    }

    pub fn reload_data(&mut self, request_flush: bool, _cx: &mut Context<Self>) {
        if request_flush
            && let Ok(c) = self.collector.lock()
        {
            c.request_flush();
            self.status = c.snapshot_status();
        }
        let today = today_local_date();
        let (snap, err) = load_snapshot(
            &self.db_path,
            self.range,
            today,
            self.selected_day.as_deref(),
            self.lang,
        );
        self.snapshot = snap;
        self.db_read_error = err;
        self.rebuild_flat_rows();
    }

    pub fn toggle_drill_day(&mut self, day: String, cx: &mut Context<Self>) {
        if self.selected_day.as_deref() == Some(day.as_str()) {
            self.selected_day = None;
        } else {
            self.selected_day = Some(day);
        }
        self.reload_data(false, cx);
        cx.notify();
    }

    pub fn clear_drill_day(&mut self, cx: &mut Context<Self>) {
        if self.selected_day.take().is_some() {
            self.reload_data(false, cx);
            cx.notify();
        }
    }

    pub fn toggle_lang(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.lang = self.lang.toggle();
        self.shared_lang.store(self.lang.as_u8(), Ordering::Relaxed);
        let settings = AppSettings {
            lang: self.lang.code().to_string(),
        };
        if let Err(e) = save_settings(&self.db_path, &settings) {
            eprintln!("settings: {e}");
        }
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

    pub fn check_for_updates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.update_state, UpdateCheckState::Checking) {
            return;
        }
        self.update_state = UpdateCheckState::Checking;
        cx.notify();

        let task = cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { updater::check_latest_release(env!("CARGO_PKG_VERSION")) })
                .await;

            let _ = this.update_in(cx, |view, window, cx| {
                view._update_task = None;
                match result {
                    Ok(UpdateOutcome::UpToDate { latest, .. }) => {
                        view.update_state = UpdateCheckState::UpToDate { latest };
                        let msg = view.lang.format_update_up_to_date(&latest.to_string());
                        window.push_notification(Notification::success(msg), cx);
                    }
                    Ok(UpdateOutcome::UpdateAvailable(info)) => {
                        let lang = view.lang;
                        let download_url = info.html_url.clone();
                        let latest_str = info.version.to_string();
                        view.update_state = UpdateCheckState::UpdateAvailable(info);
                        let msg =
                            lang.format_update_available_msg(env!("CARGO_PKG_VERSION"), &latest_str);
                        let title = lang.texts().update_available_title;
                        let btn_label = lang.texts().update_open_download_btn;
                        window.push_notification(
                            Notification::info(msg).title(title).action(move |_, _window, cx| {
                                let url = download_url.clone();
                                Button::new("notif-open-release")
                                    .primary()
                                    .xsmall()
                                    .label(btn_label)
                                    .on_click(cx.listener(move |notif, _, window, cx| {
                                        TrafficDashboardView::open_github_url(
                                            lang, &url, window, cx,
                                        );
                                        notif.dismiss(window, cx);
                                    }))
                            }),
                            cx,
                        );
                    }
                    Err(err) => {
                        let msg = view.lang.format_update_error(&err);
                        let title = view.lang.texts().update_error_title;
                        view.update_state = UpdateCheckState::Failed(msg.clone());
                        window.push_notification(Notification::error(msg).title(title), cx);
                    }
                }
                cx.notify();
            });
        });
        self._update_task = Some(task);
    }

    pub fn set_range(&mut self, range: TimeRange, cx: &mut Context<Self>) {
        if self.range != range {
            self.range = range;
            self.selected_day = None;
            self.reload_data(false, cx);
            cx.notify();
        }
    }

    pub fn set_view(&mut self, view: TableView, cx: &mut Context<Self>) {
        if self.view != view {
            self.view = view;
            self.rebuild_flat_rows();
            cx.notify();
        }
    }

    pub fn set_filter(&mut self, filter: TrafficFilter, cx: &mut Context<Self>) {
        if self.filter != filter {
            self.filter = filter;
            self.rebuild_flat_rows();
            cx.notify();
        }
    }

    pub fn toggle_chart_collapsed(&mut self, cx: &mut Context<Self>) {
        self.chart_collapsed = !self.chart_collapsed;
        cx.notify();
    }

    pub fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = if cx.theme().is_dark() {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        };
        Theme::change(next, Some(window), cx);
        apply_brand_theme(cx);
        cx.notify();
    }

    pub fn toggle_autostart(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let t = self.lang.texts();
        match autostart::toggle_autostart() {
            Ok(enabled) => {
                self.autostart_enabled = enabled;
                let msg = if enabled {
                    t.autostart_enabled_toast
                } else {
                    t.autostart_disabled_toast
                };
                window.push_notification(Notification::success(msg), cx);
            }
            Err(e) => {
                window.push_notification(
                    Notification::error(format!("{}: {e}", t.autostart_failed_prefix)),
                    cx,
                );
            }
        }
        cx.notify();
    }
}

fn load_snapshot(
    db_path: &std::path::Path,
    range: TimeRange,
    today: jiff::civil::Date,
    drill_day: Option<&str>,
    lang: Lang,
) -> (DashboardSnapshot, Option<String>) {
    if !db_path.exists() {
        return (DashboardSnapshot::empty(today), None);
    }
    let t = lang.texts();
    match open_readonly(db_path) {
        Ok(conn) => match query_dashboard_with_drill(&conn, range, today, drill_day) {
            Ok(snap) => (snap, None),
            Err(e) => (
                DashboardSnapshot::empty(today),
                Some(format!("{}: {e}", t.db_read_error_prefix)),
            ),
        },
        Err(e) => (
            DashboardSnapshot::empty(today),
            Some(format!("{}: {e}", t.db_open_error_prefix)),
        ),
    }
}

fn platform_ui_font_family() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "Microsoft YaHei"
    }
    #[cfg(target_os = "macos")]
    {
        ".AppleSystemUIFont"
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        "Noto Sans CJK SC"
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

        v_flex()
            .size_full()
            .overflow_hidden()
            .bg(bg)
            .text_color(fg)
            .font_family(platform_ui_font_family())
            .child(self.render_title_bar(is_dark, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .px_4()
                    .py_2p5()
                    .gap_2p5()
                    .child(self.render_range_bar(cx))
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
