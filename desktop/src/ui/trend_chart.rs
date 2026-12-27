use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, IconName, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::format::format_bytes;
use super::TrafficDashboardView;

const CHART_BAR_HEIGHT: f32 = 68.0;

impl TrafficDashboardView {
    pub(super) fn render_trend_chart(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.lang.texts();
        let theme = cx.theme();
        let card_bg = theme.table;
        let border = theme.border;
        let fg = theme.foreground;
        let muted_fg = theme.muted_foreground;
        let selected_bg = theme.secondary;
        let proxy_color = theme.blue;
        let direct_color = theme.green;

        let series = &self.snapshot.daily_series;
        let max_total = series.iter().map(|d| d.total()).max().unwrap_or(0);
        let label_step = match series.len() {
            0..=14 => 1,
            15..=31 => 3,
            32..=60 => 6,
            _ => 10,
        };

        let selected_point = self
            .selected_day
            .as_deref()
            .and_then(|day| series.iter().find(|p| p.day == day));
        let has_drill = selected_point.is_some();

        let subtitle = match selected_point {
            Some(pt) => self.lang.format_trend_subtitle(
                &pt.day,
                &format_bytes(pt.proxy_bytes),
                &format_bytes(pt.direct_bytes),
                &format_bytes(pt.total()),
            ),
            None if !series.is_empty() => {
                let sum_proxy = series.iter().fold(0u64, |acc, p| acc.saturating_add(p.proxy_bytes));
                let sum_direct = series.iter().fold(0u64, |acc, p| acc.saturating_add(p.direct_bytes));
                self.lang.format_range_summary(
                    self.lang.range_label(self.range),
                    &format_bytes(sum_proxy),
                    &format_bytes(sum_direct),
                )
            }
            None => t.trend_no_data.to_string(),
        };

        let title = if self.snapshot.chart_truncated_to_90d {
            t.trend_title_90d
        } else {
            t.trend_title
        };

        let chart_body: Option<AnyElement> = if self.chart_collapsed {
            None
        } else {
            Some(
                h_flex()
                    .w_full()
                    .h(px(CHART_BAR_HEIGHT + 20.0))
                    .items_end()
                    .gap(px(3.))
                    .children(series.iter().enumerate().map(|(idx, pt)| {
                        let total = pt.total();
                        let scale = if max_total == 0 {
                            0.0
                        } else {
                            (total as f32 / max_total as f32).clamp(0.0, 1.0)
                        };
                        let bar_h = if total > 0 {
                            (scale * CHART_BAR_HEIGHT).max(4.0)
                        } else {
                            2.0
                        };
                        let proxy_h = if total > 0 {
                            bar_h * (pt.proxy_bytes as f32 / total as f32)
                        } else {
                            0.0
                        };
                        let direct_h = (bar_h - proxy_h).max(0.0);

                        let is_selected = self.selected_day.as_deref() == Some(pt.day.as_str());
                        let show_label =
                            is_selected || idx % label_step == 0 || idx + 1 == series.len();
                        let short_day = if pt.day.len() >= 10 {
                            pt.day[5..10].to_string()
                        } else {
                            pt.day.clone()
                        };
                        let day_click = pt.day.clone();

                        v_flex()
                            .id(SharedString::from(format!("bar-{}", pt.day)))
                            .flex_1()
                            .min_w(px(6.))
                            .h_full()
                            .justify_end()
                            .items_center()
                            .gap_0p5()
                            .cursor_pointer()
                            .rounded_md()
                            .when(is_selected, |this| {
                                this.bg(proxy_color.opacity(0.10))
                                    .border_1()
                                    .border_color(proxy_color)
                            })
                            .when(!is_selected, |this| this.hover(|s| s.bg(selected_bg)))
                            .when(has_drill && !is_selected, |this| this.opacity(0.42))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toggle_drill_day(day_click.clone(), cx);
                            }))
                            .child(
                                v_flex()
                                    .w_full()
                                    .max_w(px(28.))
                                    .h(px(bar_h))
                                    .rounded(px(3.))
                                    .overflow_hidden()
                                    .when(total == 0, |this| this.bg(border))
                                    .when(proxy_h > 0.0, |this| {
                                        this.child(div().w_full().h(px(proxy_h)).bg(proxy_color))
                                    })
                                    .when(direct_h > 0.0, |this| {
                                        this.child(div().w_full().h(px(direct_h)).bg(direct_color))
                                    }),
                            )
                            .child(
                                div()
                                    .h(px(14.))
                                    .text_size(px(10.))
                                    .when(is_selected, |this| this.font_weight(FontWeight::SEMIBOLD))
                                    .text_color(if is_selected { proxy_color } else { muted_fg })
                                    .whitespace_nowrap()
                                    .child(if show_label { short_day } else { String::new() }),
                            )
                    }))
                    .into_any_element(),
            )
        };

        v_flex()
            .flex_shrink_0()
            .w_full()
            .px_3p5()
            .py_2p5()
            .gap_2()
            .rounded_lg()
            .bg(card_bg)
            .border_1()
            .border_color(border)
            .child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2p5()
                            .min_w_0()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(fg)
                                    .whitespace_nowrap()
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted_fg)
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(subtitle),
                            ),
                    )
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap_3()
                            .text_xs()
                            .text_color(muted_fg)
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_1()
                                    .child(div().w(px(7.)).h(px(7.)).rounded(px(2.)).bg(proxy_color))
                                    .child(t.proxy_short),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_1()
                                    .child(div().w(px(7.)).h(px(7.)).rounded(px(2.)).bg(direct_color))
                                    .child(t.direct_short),
                            )
                            .child(
                                Button::new("btn-toggle-chart")
                                    .ghost()
                                    .xsmall()
                                    .icon(if self.chart_collapsed {
                                        IconName::ChevronDown
                                    } else {
                                        IconName::ChevronUp
                                    })
                                    .label(if self.chart_collapsed {
                                        t.trend_expand
                                    } else {
                                        t.trend_collapse
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_chart_collapsed(cx);
                                    })),
                            ),
                    ),
            )
            .when_some(chart_body, |this, el| this.child(el))
    }
}
