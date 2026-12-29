use gpui_kit::component::chart::PieChart;
use gpui_kit::component::{ActiveTheme, Icon, IconName, Sizable, h_flex, v_flex};
use gpui_kit::*;

use crate::db::TimeRange;
use crate::i18n::Lang;

use super::format::format_bytes;
use super::TrafficDashboardView;

#[derive(Clone, Copy)]
struct KpiPalette {
    card_bg: Hsla,
    border: Hsla,
    fg: Hsla,
    muted_fg: Hsla,
    proxy: Hsla,
    direct: Hsla,
}

#[derive(Debug, Clone)]
struct RatioSlice {
    name: SharedString,
    value: f32,
    formatted: String,
    color: Hsla,
}

fn build_ratio_slices(
    lang: Lang,
    proxy_bytes: u64,
    direct_bytes: u64,
    proxy_color: Hsla,
    direct_color: Hsla,
    empty_color: Hsla,
) -> (Vec<RatioSlice>, bool) {
    let t = lang.texts();
    if proxy_bytes == 0 && direct_bytes == 0 {
        return (
            vec![RatioSlice {
                name: t.no_traffic.into(),
                value: 1.0,
                formatted: "0 B".to_string(),
                color: empty_color,
            }],
            false,
        );
    }

    let mut slices = Vec::with_capacity(2);
    if proxy_bytes > 0 {
        slices.push(RatioSlice {
            name: t.proxy_short.into(),
            value: proxy_bytes as f32,
            formatted: format_bytes(proxy_bytes),
            color: proxy_color,
        });
    }
    if direct_bytes > 0 {
        slices.push(RatioSlice {
            name: t.direct_short.into(),
            value: direct_bytes as f32,
            formatted: format_bytes(direct_bytes),
            color: direct_color,
        });
    }
    (slices, true)
}

fn kpi_card(
    pal: KpiPalette,
    value_color: Hsla,
    accent: Hsla,
    icon: IconName,
    label: &str,
    value: String,
    sub: String,
) -> impl IntoElement {
    v_flex()
        .flex_1()
        .min_w(px(160.))
        .overflow_hidden()
        .px_3p5()
        .py_2p5()
        .gap_1()
        .rounded_lg()
        .bg(pal.card_bg)
        .border_1()
        .border_color(pal.border)
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(pal.muted_fg)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(label.to_string()),
                )
                .child(
                    div()
                        .p_1p5()
                        .rounded_md()
                        .bg(accent.opacity(0.12))
                        .child(Icon::new(icon).xsmall().text_color(accent)),
                ),
        )
        .child(
            div()
                .text_xl()
                .font_weight(FontWeight::BOLD)
                .text_color(value_color)
                .whitespace_nowrap()
                .child(value),
        )
        .child(
            div()
                .w_full()
                .text_xs()
                .text_color(pal.muted_fg)
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(sub),
        )
}

fn render_ratio_kpi_card(
    lang: Lang,
    pal: KpiPalette,
    proxy_bytes: u64,
    direct_bytes: u64,
    proxy_ratio_percent: f64,
) -> impl IntoElement {
    let t = lang.texts();
    let total = proxy_bytes.saturating_add(direct_bytes);
    let legend_row = if total > 0 {
        let direct_pct = (100.0 - proxy_ratio_percent).clamp(0.0, 100.0);
        h_flex()
            .w_full()
            .items_center()
            .gap_3()
            .overflow_hidden()
            .child(
                h_flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap_1()
                    .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(pal.proxy))
                    .child(
                        div()
                            .text_xs()
                            .text_color(pal.fg)
                            .whitespace_nowrap()
                            .child(format!("{} {proxy_ratio_percent:.1}%", t.proxy_short)),
                    ),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap_1()
                    .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(pal.direct))
                    .child(
                        div()
                            .text_xs()
                            .text_color(pal.fg)
                            .whitespace_nowrap()
                            .child(format!("{} {direct_pct:.1}%", t.direct_short)),
                    ),
            )
            .into_any_element()
    } else {
        div()
            .w_full()
            .text_xs()
            .text_color(pal.muted_fg)
            .child(t.no_traffic)
            .into_any_element()
    };

    let (slices, has_data) =
        build_ratio_slices(lang, proxy_bytes, direct_bytes, pal.proxy, pal.direct, pal.border);
    let slices_len = slices.len();

    h_flex()
        .flex_1()
        .min_w(px(160.))
        .px_3p5()
        .py_2p5()
        .gap_2()
        .items_center()
        .justify_between()
        .rounded_lg()
        .bg(pal.card_bg)
        .border_1()
        .border_color(pal.border)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .text_color(pal.muted_fg)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(t.kpi_total_title),
                )
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(pal.fg)
                        .whitespace_nowrap()
                        .child(format_bytes(total)),
                )
                .child(legend_row),
        )
        .child(
            div().w(px(62.)).h(px(62.)).flex_shrink_0().child(
                PieChart::new(slices)
                    .id("kpi-traffic-ratio-pie")
                    .outer_radius(23.)
                    .inner_radius_ratio(0.56)
                    .pad_angle(if slices_len > 1 { 0.05 } else { 0.0 })
                    .interactive(has_data)
                    .appear(true)
                    .value(|s| s.value)
                    .color(|s| s.color)
                    .tooltip_name(|s| s.name.clone())
                    .tooltip_value(|s, _, share| format!("{} ({share:.1}%)", s.formatted).into()),
            ),
        )
}

impl TrafficDashboardView {
    pub(super) fn render_kpis(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.lang.texts();
        let theme = cx.theme();
        let pal = KpiPalette {
            card_bg: theme.table,
            border: theme.border,
            fg: theme.foreground,
            muted_fg: theme.muted_foreground,
            proxy: theme.blue,
            direct: theme.green,
        };

        let kpi = &self.snapshot.kpi;
        let overlay_pending = self.range == TimeRange::Today
            && self.selected_day.is_none()
            && self.status.pending_today_iso == self.snapshot.end_day
            && self.status.flush_gen == self.loaded_flush_gen;
        let (proxy_up, proxy_down, direct_up, direct_down) = if overlay_pending {
            let p = &self.status.pending_today;
            (
                kpi.proxy_up.saturating_add(p.proxy_up),
                kpi.proxy_down.saturating_add(p.proxy_down),
                kpi.direct_up.saturating_add(p.direct_up),
                kpi.direct_down.saturating_add(p.direct_down),
            )
        } else {
            (kpi.proxy_up, kpi.proxy_down, kpi.direct_up, kpi.direct_down)
        };
        let proxy_total = proxy_up.saturating_add(proxy_down);
        let direct_total = direct_up.saturating_add(direct_down);
        let combined_total = proxy_total.saturating_add(direct_total);
        let proxy_ratio = if combined_total == 0 {
            0.0
        } else {
            (proxy_total as f64 / combined_total as f64) * 100.0
        };
        let top_app_text = self
            .lang
            .format_top_proxy_app(kpi.top_proxy_app.as_deref(), &format_bytes(kpi.top_proxy_bytes));

        h_flex()
            .flex_shrink_0()
            .w_full()
            .gap_2p5()
            .child(kpi_card(
                pal,
                pal.proxy,
                pal.proxy,
                IconName::Globe,
                t.kpi_proxy_title,
                format_bytes(proxy_total),
                format!(
                    "↓ {} / ↑ {}",
                    format_bytes(proxy_down),
                    format_bytes(proxy_up)
                ),
            ))
            .child(kpi_card(
                pal,
                pal.direct,
                pal.direct,
                IconName::Network,
                t.kpi_direct_title,
                format_bytes(direct_total),
                format!(
                    "↓ {} / ↑ {}",
                    format_bytes(direct_down),
                    format_bytes(direct_up)
                ),
            ))
            .child(render_ratio_kpi_card(
                self.lang,
                pal,
                proxy_total,
                direct_total,
                proxy_ratio,
            ))
            .child(kpi_card(
                pal,
                pal.fg,
                pal.muted_fg,
                IconName::LayoutDashboard,
                t.kpi_apps_title,
                kpi.active_apps.to_string(),
                top_app_text,
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[core::prelude::v1::test]
    fn ratio_slices_handle_empty_single_and_mixed_traffic() {
        let proxy_color: Hsla = rgb(0x2563eb).into();
        let direct_color: Hsla = rgb(0x059669).into();
        let empty_color: Hsla = rgb(0xe2e8f0).into();

        // Empty / zero traffic -> placeholder ring, non-interactive
        let (empty, has_data) =
            build_ratio_slices(Lang::Zh, 0, 0, proxy_color, direct_color, empty_color);
        assert!(!has_data);
        assert_eq!(empty.len(), 1);
        assert_eq!(empty[0].value, 1.0);
        assert_eq!(empty[0].color, empty_color);
        assert_eq!(empty[0].name.as_ref(), "暂无流量");

        // Proxy-only (Chinese)
        let (proxy_only, has_data) =
            build_ratio_slices(Lang::Zh, 500, 0, proxy_color, direct_color, empty_color);
        assert!(has_data);
        assert_eq!(proxy_only.len(), 1);
        assert_eq!(proxy_only[0].name.as_ref(), "代理");
        assert_eq!(proxy_only[0].color, proxy_color);

        // Direct-only (English)
        let (direct_only, has_data) =
            build_ratio_slices(Lang::En, 0, 500, proxy_color, direct_color, empty_color);
        assert!(has_data);
        assert_eq!(direct_only.len(), 1);
        assert_eq!(direct_only[0].name.as_ref(), "Direct");
        assert_eq!(direct_only[0].color, direct_color);

        // Mixed (Chinese & English)
        let (mixed_zh, has_data) =
            build_ratio_slices(Lang::Zh, 441, 559, proxy_color, direct_color, empty_color);
        assert!(has_data);
        assert_eq!(mixed_zh.len(), 2);
        assert_eq!(mixed_zh[0].name.as_ref(), "代理");
        assert_eq!(mixed_zh[1].name.as_ref(), "直连");
        assert!(mixed_zh[0].value.is_finite() && mixed_zh[0].value > 0.0);
        assert!(mixed_zh[1].value.is_finite() && mixed_zh[1].value > 0.0);

        let (mixed_en, _) =
            build_ratio_slices(Lang::En, 441, 559, proxy_color, direct_color, empty_color);
        assert_eq!(mixed_en[0].name.as_ref(), "Proxy");
        assert_eq!(mixed_en[1].name.as_ref(), "Direct");
    }
}
