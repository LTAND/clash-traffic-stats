use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme, Icon, IconName, Sizable, WindowExt, h_flex, v_flex};
use gpui_kit::*;

use crate::collector::CollectorPhase;
use crate::ui::format::format_bytes;
use crate::updater::{self, UpdateCheckState};

use super::TrafficDashboardView;

const LOGO_SVG: &[u8] = include_bytes!("../../assets/logo.svg");

fn phase_label(phase: CollectorPhase) -> &'static str {
    match phase {
        CollectorPhase::Starting => "Starting",
        CollectorPhase::Connected => "Connected",
        CollectorPhase::WaitingApi => "WaitingApi",
        CollectorPhase::SecurityBlocked => "SecurityBlocked",
        CollectorPhase::AuthFailed => "AuthFailed",
        CollectorPhase::DbError => "DbError",
    }
}

fn guide_block(
    border: Hsla,
    fg: Hsla,
    muted_fg: Hsla,
    first: bool,
    title: &'static str,
    body: &'static str,
    extra: Option<AnyElement>,
) -> impl IntoElement {
    let mut section = v_flex().w_full().gap_1p5();
    if !first {
        section = section.pt_4().border_t_1().border_color(border);
    }
    section = section
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(fg)
                .child(title),
        )
        .child(
            div()
                .text_xs()
                .line_height(px(19.))
                .text_color(muted_fg)
                .child(body),
        );
    if let Some(el) = extra {
        section = section.child(el);
    }
    section
}

fn kv_row(muted_fg: Hsla, fg: Hsla, label: &'static str, value: String) -> impl IntoElement {
    h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap_3()
        .pt_1()
        .text_xs()
        .child(div().text_color(muted_fg).child(label))
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .font_weight(FontWeight::MEDIUM)
                .text_color(fg)
                .child(value),
        )
}

pub(super) fn open_usage_guide(
    view: Entity<TrafficDashboardView>,
    window: &mut Window,
    cx: &mut App,
) {
    let version = updater::current_app_version();

    window.open_sheet(cx, move |sheet, _window, cx| {
        let (lang, db_path_text, is_portable, ctrl_display, phase, update_state) = {
            let state = view.read(cx);
            (
                state.lang,
                state.db_path.display().to_string(),
                state.is_portable,
                state.status.controller.clone(),
                state.status.phase,
                state.update_state.clone(),
            )
        };
        let t = lang.texts();
        let theme = cx.theme();
        let border = theme.border;
        let fg = theme.foreground;
        let muted_fg = theme.muted_foreground;
        let track_bg = theme.secondary;
        let accent = theme.primary;
        let danger = theme.danger;
        let proxy_color = theme.blue;
        let direct_color = theme.green;
        let db_for_copy = db_path_text.clone();
        let is_busy = matches!(
            update_state,
            UpdateCheckState::Checking
                | UpdateCheckState::Downloading { .. }
                | UpdateCheckState::Verifying(_)
                | UpdateCheckState::Installing(_)
        );
        let view_for_check = view.clone();
        let diag_phase = phase_label(phase);
        let version_for_diag = version.clone();

        let title = h_flex()
            .items_center()
            .gap_2()
            .child(Icon::default().data(LOGO_SVG).size(px(18.)))
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(fg)
                    .child(t.guide_title),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted_fg)
                    .child(format!("v{version}")),
            );

        let s1_extra = kv_row(muted_fg, fg, t.guide_s1_controller_label, ctrl_display);

        let s2_extra = h_flex()
            .pt_1()
            .items_center()
            .gap_4()
            .text_xs()
            .child(
                h_flex()
                    .items_center()
                    .gap_1p5()
                    .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(proxy_color))
                    .child(div().text_color(fg).child(t.proxy_short)),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_1p5()
                    .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(direct_color))
                    .child(div().text_color(fg).child(t.direct_short)),
            );

        let mode_label = if is_portable {
            t.guide_mode_portable
        } else {
            t.guide_mode_installed
        };

        let s3_extra = v_flex()
            .gap_2()
            .child(kv_row(
                muted_fg,
                fg,
                t.guide_mode_label,
                mode_label.to_string(),
            ))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_2()
                    .px_2p5()
                    .py_1p5()
                    .rounded_md()
                    .bg(theme.table)
                    .border_1()
                    .border_color(border)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(fg)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(db_path_text),
                    )
                    .child(
                        Button::new("guide-copy-db-path")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Copy)
                            .label(t.guide_copy_db_path)
                            .on_click(move |_, window, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    db_for_copy.clone(),
                                ));
                                window.push_notification(
                                    Notification::success(lang.format_copied(&db_for_copy)),
                                    cx,
                                );
                            }),
                    ),
            );

        let status_row: Option<AnyElement> = match update_state {
            UpdateCheckState::Idle => None,
            UpdateCheckState::Checking => Some(
                div()
                    .text_xs()
                    .text_color(muted_fg)
                    .child(t.update_checking)
                    .into_any_element(),
            ),
            UpdateCheckState::UpToDate { latest } => Some(
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg)
                    .child(lang.format_update_up_to_date(&latest.to_string()))
                    .into_any_element(),
            ),
            UpdateCheckState::UpdateAvailable(info) => {
                let ver = info.version.to_string();
                let view_for_upgrade = view.clone();
                Some(
                    h_flex()
                        .w_full()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(fg)
                                .child(lang.format_update_available_badge(&ver)),
                        )
                        .child(
                            Button::new("guide-upgrade-now")
                                .primary()
                                .xsmall()
                                .icon(gpui_kit::assets::IconName::Download)
                                .label(lang.format_upgrade_btn(&ver))
                                .on_click(move |_, window, cx| {
                                    let info = info.clone();
                                    view_for_upgrade.update(cx, |v, cx| {
                                        v.start_upgrade(info, window, cx);
                                    });
                                }),
                        )
                        .into_any_element(),
                )
            }
            UpdateCheckState::Downloading {
                downloaded, total, ..
            } => {
                let ratio = if total > 0 {
                    (downloaded.min(total) as f32 / total as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let size_text = if total > 0 {
                    format!("{} / {}", format_bytes(downloaded), format_bytes(total))
                } else {
                    format_bytes(downloaded)
                };
                Some(
                    v_flex()
                        .w_full()
                        .gap_1p5()
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .text_xs()
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(fg)
                                        .child(lang.format_upgrade_downloading(downloaded, total)),
                                )
                                .child(div().text_color(muted_fg).child(size_text)),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(4.))
                                .rounded_full()
                                .bg(track_bg)
                                .overflow_hidden()
                                .child(div().h_full().w(relative(ratio)).bg(accent)),
                        )
                        .into_any_element(),
                )
            }
            UpdateCheckState::Verifying(_) => Some(
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg)
                    .child(t.update_verifying)
                    .into_any_element(),
            ),
            UpdateCheckState::Installing(_) => Some(
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg)
                    .child(t.update_installing)
                    .into_any_element(),
            ),
            UpdateCheckState::OpenedPackage { info, path } => Some(
                v_flex()
                    .w_full()
                    .gap_0p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(fg)
                            .child(
                                lang.format_upgrade_opened_pkg(&info.version.to_string(), &path),
                            ),
                    )
                    .into_any_element(),
            ),
            UpdateCheckState::Failed {
                message,
                retry_info,
            } => {
                let is_upgrade_err = retry_info.is_some();
                let mut col = v_flex()
                    .w_full()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(danger)
                            .child(if is_upgrade_err {
                                t.update_upgrade_failed_title
                            } else {
                                t.update_error_title
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .line_height(px(17.))
                            .text_color(muted_fg)
                            .child(message),
                    );
                if let Some(info) = retry_info {
                    let view_for_retry = view.clone();
                    let manual_url = info.html_url.clone();
                    col = col.child(
                        h_flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("guide-retry-upgrade")
                                    .primary()
                                    .xsmall()
                                    .icon(IconName::RefreshCw)
                                    .label(t.update_retry_upgrade_btn)
                                    .on_click(move |_, window, cx| {
                                        let info = info.clone();
                                        view_for_retry.update(cx, |v, cx| {
                                            v.start_upgrade(info, window, cx);
                                        });
                                    }),
                            )
                            .child(
                                Button::new("guide-manual-download")
                                    .ghost()
                                    .xsmall()
                                    .icon(gpui_kit::assets::IconName::ExternalLink)
                                    .label(t.update_manual_download_btn)
                                    .on_click(move |_, window, cx| {
                                        TrafficDashboardView::open_github_url(
                                            lang,
                                            &manual_url,
                                            window,
                                            cx,
                                        );
                                    }),
                            ),
                    );
                }
                Some(col.into_any_element())
            }
        };

        let mut s4_extra = v_flex().pt_1().gap_2p5();
        if let Some(row) = status_row {
            s4_extra = s4_extra.child(row);
        }
        s4_extra = s4_extra.child(
            h_flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    Button::new("guide-check-update")
                        .outline()
                        .xsmall()
                        .icon(IconName::RefreshCw)
                        .loading(is_busy)
                        .label(if is_busy {
                            t.update_checking
                        } else {
                            t.update_check_btn
                        })
                        .on_click(move |_, window, cx| {
                            view_for_check.update(cx, |v, cx| {
                                v.check_for_updates(window, cx);
                            });
                        }),
                )
                .child(
                    Button::new("guide-report-issue")
                        .ghost()
                        .xsmall()
                        .icon(gpui_kit::assets::IconName::MessageSquare)
                        .label(t.feedback_issue_btn)
                        .on_click(move |_, window, cx| {
                            TrafficDashboardView::open_github_url(
                                lang,
                                updater::ISSUES_PAGE_URL,
                                window,
                                cx,
                            );
                        }),
                )
                .child(
                    Button::new("guide-copy-diag")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Copy)
                        .label(t.feedback_copy_diag_btn)
                        .on_click(move |_, window, cx| {
                            let diag = updater::build_diagnostic_info(
                                &version_for_diag,
                                is_portable,
                                diag_phase,
                            );
                            cx.write_to_clipboard(ClipboardItem::new_string(diag));
                            window.push_notification(
                                Notification::success(t.feedback_diag_copied),
                                cx,
                            );
                        }),
                ),
        );

        sheet.size(px(440.)).title(title).child(
            v_flex()
                .w_full()
                .gap_4()
                .pb_4()
                .child(guide_block(
                    border,
                    fg,
                    muted_fg,
                    true,
                    t.guide_s1_title,
                    t.guide_s1_body,
                    Some(s1_extra.into_any_element()),
                ))
                .child(guide_block(
                    border,
                    fg,
                    muted_fg,
                    false,
                    t.guide_s2_title,
                    t.guide_s2_body,
                    Some(s2_extra.into_any_element()),
                ))
                .child(guide_block(
                    border,
                    fg,
                    muted_fg,
                    false,
                    t.guide_s3_title,
                    t.guide_s3_body,
                    Some(s3_extra.into_any_element()),
                ))
                .child(guide_block(
                    border,
                    fg,
                    muted_fg,
                    false,
                    t.guide_s4_title,
                    t.guide_s4_body,
                    Some(s4_extra.into_any_element()),
                )),
        )
    });
}
