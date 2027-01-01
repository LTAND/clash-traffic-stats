use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{
    ActiveTheme, Icon, IconName, Sizable, TitleBar, WindowExt, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::collector::CollectorPhase;
use crate::db::TimeRange;
use crate::updater::UpdateCheckState;

use super::TrafficDashboardView;

const LOGO_SVG: &[u8] = include_bytes!("../../assets/logo.svg");

impl TrafficDashboardView {
    pub(super) fn collector_badge_and_banner(&self) -> (Tag, Option<(bool, String)>) {
        let t = self.lang.texts();
        match self.status.phase {
            CollectorPhase::Connected => (
                Tag::success().outline().rounded_full().small().child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .child(Icon::new(IconName::CircleCheck).xsmall())
                        .child(self.lang.format_connections(self.status.active_connections)),
                ),
                None,
            ),
            CollectorPhase::Starting => (
                Tag::secondary().outline().rounded_full().small().child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .child(Icon::new(IconName::Loader).xsmall())
                        .child(t.status_starting),
                ),
                None,
            ),
            CollectorPhase::WaitingApi => (
                Tag::warning().outline().rounded_full().small().child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .child(Icon::new(IconName::TriangleAlert).xsmall())
                        .child(self.lang.format_waiting_api(&self.status.controller)),
                ),
                Some((
                    false,
                    self.lang.format_waiting_api_banner(
                        &self.status.controller,
                        self.status
                            .issue
                            .as_ref()
                            .map(|i| self.lang.format_collector_issue(i))
                            .as_deref(),
                    ),
                )),
            ),
            CollectorPhase::SecurityBlocked => (
                Tag::danger().outline().rounded_full().small().child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .child(Icon::new(IconName::CircleX).xsmall())
                        .child(self.lang.format_security_blocked(&self.status.controller)),
                ),
                Some((
                    true,
                    self.status
                        .issue
                        .as_ref()
                        .map(|i| self.lang.format_collector_issue(i))
                        .unwrap_or_default(),
                )),
            ),
            CollectorPhase::AuthFailed => (
                Tag::danger().outline().rounded_full().small().child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .child(Icon::new(IconName::CircleX).xsmall())
                        .child(t.status_auth_failed),
                ),
                Some((
                    true,
                    self.status
                        .issue
                        .as_ref()
                        .map(|i| self.lang.format_collector_issue(i))
                        .unwrap_or_default(),
                )),
            ),
            CollectorPhase::DbError => (
                Tag::danger().outline().rounded_full().small().child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .child(Icon::new(IconName::CircleAlert).xsmall())
                        .child(t.status_db_error),
                ),
                Some((
                    true,
                    self.status
                        .issue
                        .as_ref()
                        .map(|i| self.lang.format_collector_issue(i))
                        .unwrap_or_default(),
                )),
            ),
        }
    }

    pub(super) fn render_title_bar(
        &self,
        is_dark: bool,
        status_tag: Tag,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = self.lang.texts();
        let bar_bg = cx.theme().table;
        let fg = cx.theme().foreground;

        TitleBar::new().bg(bar_bg).child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .pr_2()
                .gap_3()
                .child(
                    h_flex()
                        .flex_shrink_0()
                        .items_center()
                        .gap_2()
                        .child(Icon::default().data(LOGO_SVG).size(px(18.)))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(fg)
                                .whitespace_nowrap()
                                .child(t.app_title),
                        )
                        .child(status_tag),
                )
                .child(div().flex_1())
                .child(
                    h_flex()
                        .id("titlebar-actions")
                        .flex_shrink_0()
                        .items_center()
                        .gap_1p5()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .on_mouse_up(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .when_some(
                            match &self.update_state {
                                UpdateCheckState::UpdateAvailable(info) => Some(
                                    Button::new("btn-title-upgrade")
                                        .primary()
                                        .small()
                                        .icon(gpui_kit::assets::IconName::Download)
                                        .label(
                                            self.lang
                                                .format_upgrade_short_btn(&info.version.to_string()),
                                        )
                                        .on_click({
                                            let info = info.clone();
                                            cx.listener(move |this, _, window, cx| {
                                                this.start_upgrade(info.clone(), window, cx);
                                            })
                                        })
                                        .into_any_element(),
                                ),
                                UpdateCheckState::Downloading {
                                    downloaded, total, ..
                                } => Some(
                                    Button::new("btn-title-upgrading")
                                        .outline()
                                        .small()
                                        .loading(true)
                                        .label(
                                            self.lang
                                                .format_upgrade_downloading(*downloaded, *total),
                                        )
                                        .into_any_element(),
                                ),
                                UpdateCheckState::Verifying(_) => Some(
                                    Button::new("btn-title-verifying")
                                        .outline()
                                        .small()
                                        .loading(true)
                                        .label(t.update_verifying)
                                        .into_any_element(),
                                ),
                                UpdateCheckState::Installing(_) => Some(
                                    Button::new("btn-title-installing")
                                        .outline()
                                        .small()
                                        .loading(true)
                                        .label(t.update_installing)
                                        .into_any_element(),
                                ),
                                _ => None,
                            },
                            |this, btn| this.child(btn),
                        )
                        .child(
                            Button::new("btn-guide")
                                .ghost()
                                .small()
                                .icon(IconName::BookOpen)
                                .label(t.guide_btn)
                                .tooltip(t.guide_tooltip)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_guide(window, cx);
                                })),
                        )
                        .child(
                            Button::new("btn-lang")
                                .ghost()
                                .small()
                                .label(t.lang_btn)
                                .tooltip(t.lang_tooltip)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_lang(window, cx);
                                })),
                        )
                        .child(
                            Switch::new("autostart-switch")
                                .small()
                                .checked(self.autostart_enabled)
                                .label(t.autostart_label)
                                .tooltip(t.autostart_tooltip)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_autostart(window, cx);
                                })),
                        )
                        .child(
                            Button::new("btn-refresh")
                                .ghost()
                                .small()
                                .icon(IconName::RefreshCw)
                                .tooltip(t.refresh_tooltip)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let msg = this.lang.texts().refresh_toast;
                                    this.request_manual_refresh(cx);
                                    window.push_notification(Notification::success(msg), cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("btn-theme")
                                .ghost()
                                .small()
                                .icon(if is_dark {
                                    IconName::Sun
                                } else {
                                    IconName::Moon
                                })
                                .tooltip(if is_dark {
                                    t.theme_to_light
                                } else {
                                    t.theme_to_dark
                                })
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_theme(window, cx);
                                })),
                        ),
                ),
        )
    }

    pub(super) fn render_range_bar(
        &self,
        collector_banner: Option<(bool, String)>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = self.lang.texts();
        let theme = cx.theme();
        let card_bg = theme.table;
        let border = theme.border;
        let muted_fg = theme.muted_foreground;

        let banner = collector_banner.or_else(|| self.db_read_error.clone().map(|m| (true, m)));

        let selected_idx = TimeRange::ALL
            .iter()
            .position(|&r| r == self.range)
            .unwrap_or(0);

        let range_label = if self.snapshot.start_day == self.snapshot.end_day {
            self.snapshot.start_day.clone()
        } else {
            format!("{} ~ {}", self.snapshot.start_day, self.snapshot.end_day)
        };

        v_flex()
            .flex_shrink_0()
            .w_full()
            .gap_2()
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        TabBar::new("range-tabs")
                            .pill()
                            .selected_index(selected_idx)
                            .on_click(cx.listener(|this, ix: &usize, _, cx| {
                                if let Some(&r) = TimeRange::ALL.get(*ix) {
                                    this.set_range(r, cx);
                                }
                            }))
                            .children(
                                TimeRange::ALL
                                    .into_iter()
                                    .map(|r| Tab::new().label(self.lang.range_label(r))),
                            ),
                    )
                    .child({
                        let primary = theme.primary;
                        if let Some(day) = self.selected_day.as_deref() {
                            h_flex()
                                .flex_shrink_0()
                                .items_center()
                                .gap_1p5()
                                .px_2p5()
                                .py_1()
                                .rounded_full()
                                .bg(primary.opacity(0.10))
                                .border_1()
                                .border_color(primary.opacity(0.4))
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(primary)
                                .whitespace_nowrap()
                                .child(Icon::new(IconName::Calendar).xsmall())
                                .child(format!("{}: {day}", t.drilled_day_prefix))
                        } else {
                            h_flex()
                                .flex_shrink_0()
                                .items_center()
                                .gap_1p5()
                                .px_2p5()
                                .py_1()
                                .rounded_full()
                                .bg(card_bg)
                                .border_1()
                                .border_color(border)
                                .text_xs()
                                .text_color(muted_fg)
                                .whitespace_nowrap()
                                .child(Icon::new(IconName::Calendar).xsmall())
                                .child(format!("{}: {}", t.date_range_prefix, range_label))
                        }
                    }),
            )
            .when_some(banner, |this, (is_error, msg)| {
                let alert = if is_error {
                    Alert::error("collector-alert", msg).small()
                } else {
                    Alert::warning("collector-alert", msg).small()
                };
                this.child(alert)
            })
    }
}
