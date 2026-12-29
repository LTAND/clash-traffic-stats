#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app_catalog;
mod app_command;
mod autostart;
mod collector;
mod config;
mod db;
mod i18n;
mod platform;
mod settings;
mod single_instance;
mod tray;
mod ui;
mod updater;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_channel::Sender;
use gpui_kit::*;

use crate::app_command::AppCommand;
use crate::collector::{spawn_collector, CollectorHandle};
use crate::config::{default_clash_verge_dir, LaunchOptions};
use crate::single_instance::{AcquireResult, SingleInstanceGuard};
use crate::tray::TrayController;
use crate::ui::format::format_bytes;
use crate::ui::{TrafficDashboardView, UiSessionState};

fn open_or_focus_window(
    db_path: PathBuf,
    is_portable: bool,
    session: Arc<Mutex<UiSessionState>>,
    cmd_tx: Sender<AppCommand>,
    collector: Arc<Mutex<CollectorHandle>>,
    cx: &mut App,
) {
    if let Some(handle) = cx.windows().into_iter().next() {
        let _ = handle.update(cx, |_, window, _| {
            window.activate_window();
        });
        cx.activate(true);
        return;
    }

    let cur_lang = session.lock().map(|s| s.lang).unwrap_or_default();
    let bounds = Bounds::centered(None, size(px(1120.), px(740.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(880.), px(560.))),
        titlebar: Some(TitlebarOptions {
            title: Some(cur_lang.texts().app_title.into()),
            ..gpui_kit::component::TitleBar::title_bar_options()
        }),
        ..gpui_kit::component::TitleBar::window_options()
    };

    gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| {
            TrafficDashboardView::new(db_path, is_portable, session, cmd_tx, collector, window, cx)
        })
    })
    .detach_and_log_err(cx);
    cx.activate(true);
}

fn refresh_tray_tooltip(
    tray: &Option<TrayController>,
    collector: &Arc<Mutex<CollectorHandle>>,
    session: &Arc<Mutex<UiSessionState>>,
) {
    let Some(t) = tray.as_ref() else {
        return;
    };
    let lang = session.lock().map(|s| s.lang).unwrap_or_default();
    if let Ok(c) = collector.lock() {
        let st = c.snapshot_status();
        let tip = lang.format_tray_tooltip(
            &format_bytes(st.today_proxy_bytes),
            &format_bytes(st.today_direct_bytes),
        );
        t.set_tooltip(&tip);
    }
}

fn main() {
    let opts = LaunchOptions::from_env();

    if opts.quit {
        let _ = single_instance::signal_quit_and_wait(Duration::from_secs(3));
        return;
    }

    if opts.self_test {
        match collector::run_self_test() {
            Ok(()) => {
                println!("self-test passed");
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("self-test failed: {e}");
                std::process::exit(1);
            }
        }
    }

    let (cmd_tx, cmd_rx) = async_channel::unbounded::<AppCommand>();
    let _instance_guard = match SingleInstanceGuard::acquire(cmd_tx.clone()) {
        AcquireResult::Primary(guard) => guard,
        AcquireResult::AlreadyRunning => return,
    };

    let db_path = opts.db_path;
    let is_portable = opts.is_portable;
    let initial_settings = settings::load_settings(&db_path);
    let initial_lang = initial_settings.parsed_lang();
    let initial_autostart = autostart::is_autostart_enabled();
    let session = Arc::new(Mutex::new(UiSessionState::from_settings(
        &initial_settings,
        initial_autostart,
    )));

    let verge_dir = default_clash_verge_dir();
    let collector = Arc::new(Mutex::new(spawn_collector(
        db_path.clone(),
        verge_dir,
        Some(cmd_tx.clone()),
    )));

    let start_minimized = opts.minimized;
    let db_for_reopen = db_path.clone();
    let session_for_reopen = Arc::clone(&session);
    let tx_for_reopen = cmd_tx.clone();
    let coll_for_reopen = Arc::clone(&collector);

    let db_for_loop = db_path.clone();
    let session_for_loop = Arc::clone(&session);
    let tx_for_loop = cmd_tx.clone();
    let coll_for_loop = Arc::clone(&collector);
    let coll_for_exit = Arc::clone(&collector);

    let app = gpui_kit::application().with_assets(gpui_kit::assets::Assets);
    app.on_reopen(move |cx| {
        open_or_focus_window(
            db_for_reopen.clone(),
            is_portable,
            Arc::clone(&session_for_reopen),
            tx_for_reopen.clone(),
            Arc::clone(&coll_for_reopen),
            cx,
        );
    });
    app.run(move |cx| {
        gpui_kit::init(cx);

        let tray = TrayController::new(initial_autostart, initial_lang, cmd_tx.clone()).ok();
        if tray.is_some() {
            // Keep running in the system tray when the main window is closed.
            cx.set_quit_mode(QuitMode::Explicit);
        }

        if !start_minimized {
            open_or_focus_window(
                db_path.clone(),
                is_portable,
                Arc::clone(&session),
                cmd_tx.clone(),
                Arc::clone(&collector),
                cx,
            );
        }

        let tray_handle = std::rc::Rc::new(tray);
        cx.spawn(async move |cx| {
            while let Ok(cmd) = cmd_rx.recv().await {
                let mut should_quit = false;
                cx.update(|cx| match cmd {
                    AppCommand::ShowWindow => {
                        open_or_focus_window(
                            db_for_loop.clone(),
                            is_portable,
                            Arc::clone(&session_for_loop),
                            tx_for_loop.clone(),
                            Arc::clone(&coll_for_loop),
                            cx,
                        );
                    }
                    AppCommand::ToggleAutostart => {
                        if let Ok(enabled) = autostart::toggle_autostart() {
                            if let Ok(mut s) = session_for_loop.lock() {
                                s.autostart_enabled = enabled;
                            }
                            if let Some(t) = tray_handle.as_ref() {
                                t.set_autostart_checked(enabled);
                            }
                            if let Some(handle) = cx.windows().into_iter().next() {
                                let _ = handle.update(cx, |_, _, cx| {
                                    cx.refresh_windows();
                                });
                            }
                        }
                    }
                    AppCommand::SyncAutostart(enabled) => {
                        if let Ok(mut s) = session_for_loop.lock() {
                            s.autostart_enabled = enabled;
                        }
                        if let Some(t) = tray_handle.as_ref() {
                            t.set_autostart_checked(enabled);
                        }
                    }
                    AppCommand::SyncLang(lang) => {
                        if let Some(t) = tray_handle.as_ref() {
                            t.set_lang(lang);
                        }
                        refresh_tray_tooltip(&tray_handle, &coll_for_loop, &session_for_loop);
                    }
                    AppCommand::RefreshTrayTooltip => {
                        refresh_tray_tooltip(&tray_handle, &coll_for_loop, &session_for_loop);
                    }
                    AppCommand::Quit => {
                        if let Ok(mut c) = coll_for_exit.lock() {
                            c.shutdown();
                        }
                        should_quit = true;
                        cx.quit();
                    }
                });
                if should_quit {
                    break;
                }
            }
        })
        .detach();
    });
}
