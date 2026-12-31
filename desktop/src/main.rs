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

use async_channel::{Sender, TrySendError};
use gpui_kit::*;

use crate::app_command::AppCommand;
use crate::collector::{spawn_collector, CollectorHandle};
use crate::config::{default_clash_verge_dir, LaunchOptions};
use crate::db::DashboardQueryCache;
use crate::single_instance::{AcquireResult, SingleInstanceGuard};
use crate::tray::TrayController;
use crate::ui::format::format_bytes;
use crate::ui::{TrafficDashboardView, TrafficViewInit, UiSessionState, ViewSignal};

#[derive(Clone)]
struct AppHandles {
    db_path: PathBuf,
    is_portable: bool,
    session: Arc<Mutex<UiSessionState>>,
    query_cache: Arc<Mutex<DashboardQueryCache>>,
    cmd_tx: Sender<AppCommand>,
    collector: Arc<Mutex<CollectorHandle>>,
    view_tx: Arc<Mutex<Option<Sender<ViewSignal>>>>,
}

fn dispatch_view_signal(slot: &Arc<Mutex<Option<Sender<ViewSignal>>>>, signal: ViewSignal) {
    let Ok(mut guard) = slot.lock() else {
        return;
    };
    if let Some(tx) = guard.as_ref()
        && matches!(tx.try_send(signal), Err(TrySendError::Closed(_)))
    {
        *guard = None;
    }
}

fn open_or_focus_window(handles: &AppHandles, cx: &mut App) {
    if let Some(handle) = cx.windows().into_iter().next() {
        let _ = handle.update(cx, |_, window, _| {
            window.activate_window();
        });
        cx.activate(true);
        return;
    }

    let cur_lang = handles.session.lock().map(|s| s.lang).unwrap_or_default();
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

    let (signal_tx, signal_rx) = async_channel::unbounded::<ViewSignal>();
    if let Ok(mut guard) = handles.view_tx.lock() {
        *guard = Some(signal_tx);
    }

    let init = TrafficViewInit {
        db_path: handles.db_path.clone(),
        is_portable: handles.is_portable,
        session: Arc::clone(&handles.session),
        query_cache: Arc::clone(&handles.query_cache),
        cmd_tx: handles.cmd_tx.clone(),
        collector: Arc::clone(&handles.collector),
        signal_rx,
    };

    gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| TrafficDashboardView::new(init, window, cx))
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
    let query_cache = Arc::new(Mutex::new(DashboardQueryCache::new(db_path.clone())));

    let verge_dir = default_clash_verge_dir();
    let collector = Arc::new(Mutex::new(spawn_collector(
        db_path.clone(),
        verge_dir,
        Some(cmd_tx.clone()),
    )));

    let handles = AppHandles {
        db_path,
        is_portable,
        session,
        query_cache,
        cmd_tx,
        collector,
        view_tx: Arc::new(Mutex::new(None)),
    };

    let start_minimized = opts.minimized;
    let handles_for_reopen = handles.clone();
    let handles_for_loop = handles.clone();

    let app = gpui_kit::application().with_assets(gpui_kit::assets::Assets);
    app.on_reopen(move |cx| {
        open_or_focus_window(&handles_for_reopen, cx);
    });
    app.run(move |cx| {
        gpui_kit::init(cx);

        let tray =
            TrayController::new(initial_autostart, initial_lang, handles.cmd_tx.clone()).ok();
        if tray.is_some() {
            // Keep running in the system tray when the main window is closed.
            cx.set_quit_mode(QuitMode::Explicit);
        }

        if !start_minimized {
            open_or_focus_window(&handles, cx);
        }

        let tray_handle = std::rc::Rc::new(tray);
        cx.spawn(async move |cx| {
            while let Ok(cmd) = cmd_rx.recv().await {
                let mut should_quit = false;
                cx.update(|cx| match cmd {
                    AppCommand::ShowWindow => {
                        open_or_focus_window(&handles_for_loop, cx);
                    }
                    AppCommand::ToggleAutostart => {
                        if let Ok(enabled) = autostart::toggle_autostart() {
                            if let Ok(mut s) = handles_for_loop.session.lock() {
                                s.autostart_enabled = enabled;
                            }
                            if let Some(t) = tray_handle.as_ref() {
                                t.set_autostart_checked(enabled);
                            }
                            dispatch_view_signal(
                                &handles_for_loop.view_tx,
                                ViewSignal::SyncAutostart(enabled),
                            );
                        }
                    }
                    AppCommand::SyncAutostart(enabled) => {
                        if let Ok(mut s) = handles_for_loop.session.lock() {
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
                        refresh_tray_tooltip(
                            &tray_handle,
                            &handles_for_loop.collector,
                            &handles_for_loop.session,
                        );
                    }
                    AppCommand::CollectorUpdated => {
                        if let Ok(c) = handles_for_loop.collector.lock() {
                            c.clear_notify_pending();
                        }
                        refresh_tray_tooltip(
                            &tray_handle,
                            &handles_for_loop.collector,
                            &handles_for_loop.session,
                        );
                        dispatch_view_signal(
                            &handles_for_loop.view_tx,
                            ViewSignal::CollectorUpdated,
                        );
                    }
                    AppCommand::Quit => {
                        if let Ok(mut c) = handles_for_loop.collector.lock() {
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
