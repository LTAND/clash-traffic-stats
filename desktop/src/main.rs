#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod collector;
mod config;
mod db;
mod i18n;
mod pe_meta;
mod settings;
mod single_instance;
mod tray;
mod ui;
mod updater;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui_kit::*;

use crate::collector::{spawn_collector, CollectorHandle};
use crate::config::{default_clash_verge_dir, LaunchOptions};
use crate::i18n::Lang;
use crate::single_instance::{AcquireResult, AppCommand, SingleInstanceGuard};
use crate::tray::TrayController;
use crate::ui::format::format_bytes;
use crate::ui::TrafficDashboardView;

fn open_or_focus_window(
    db_path: PathBuf,
    is_portable: bool,
    shared_lang: Arc<AtomicU8>,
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

    let cur_lang = Lang::from_u8(shared_lang.load(Ordering::Relaxed));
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
        cx.new(|cx| TrafficDashboardView::new(db_path, is_portable, shared_lang, collector, window, cx))
    })
    .detach_and_log_err(cx);
    cx.activate(true);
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

    let (cmd_tx, cmd_rx) = crossbeam_channel::unbounded::<AppCommand>();
    let _instance_guard = match SingleInstanceGuard::acquire(cmd_tx.clone()) {
        AcquireResult::Primary(guard) => guard,
        AcquireResult::AlreadyRunning => {
            // Existing instance was signaled via Win32 event to focus its window
            return;
        }
    };

    let db_path = opts.db_path;
    let is_portable = opts.is_portable;
    let initial_lang = settings::load_settings(&db_path).parsed_lang();
    let shared_lang = Arc::new(AtomicU8::new(initial_lang.as_u8()));

    let verge_dir = default_clash_verge_dir();
    let collector = Arc::new(Mutex::new(spawn_collector(db_path.clone(), verge_dir)));
    let collector_for_exit = Arc::clone(&collector);
    let collector_for_loop = Arc::clone(&collector);
    let db_path_for_loop = db_path.clone();
    let shared_lang_for_loop = Arc::clone(&shared_lang);
    let start_minimized = opts.minimized;

    let db_for_reopen = db_path.clone();
    let lang_for_reopen = Arc::clone(&shared_lang);
    let coll_for_reopen = Arc::clone(&collector);

    let app = gpui_kit::application().with_assets(gpui_kit::assets::Assets);
    app.on_reopen(move |cx| {
        open_or_focus_window(
            db_for_reopen.clone(),
            is_portable,
            Arc::clone(&lang_for_reopen),
            Arc::clone(&coll_for_reopen),
            cx,
        );
    });
    app.run(move |cx| {
            gpui_kit::init(cx);

            let tray = TrayController::new(autostart::is_autostart_enabled(), initial_lang).ok();
            if tray.is_some() {
                // Keep running in the system tray when the main window is closed.
                cx.set_quit_mode(QuitMode::Explicit);
            }

            if !start_minimized {
                open_or_focus_window(
                    db_path.clone(),
                    is_portable,
                    Arc::clone(&shared_lang),
                    Arc::clone(&collector),
                    cx,
                );
            }

            // Pump tray events, menu actions, language sync, and single-instance events on the UI thread
            let tray_handle = std::rc::Rc::new(tray);
            cx.spawn(async move |cx| {
                let mut last_tooltip = Instant::now() - Duration::from_secs(10);
                let mut last_tray_lang = initial_lang;
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(150))
                        .await;

                    let mut cmds = Vec::new();
                    while let Ok(c) = cmd_rx.try_recv() {
                        cmds.push(c);
                    }
                    if let Some(t) = tray_handle.as_ref() {
                        cmds.extend(t.drain_commands());
                    }

                    let mut should_quit = false;
                    cx.update(|cx| {
                        let cur_lang = Lang::from_u8(shared_lang_for_loop.load(Ordering::Relaxed));
                        if cur_lang != last_tray_lang {
                            last_tray_lang = cur_lang;
                            if let Some(t) = tray_handle.as_ref() {
                                t.set_lang(cur_lang);
                                // Refresh tooltip immediately in the new language
                                last_tooltip = Instant::now() - Duration::from_secs(10);
                            }
                        }

                        for cmd in cmds {
                            match cmd {
                                AppCommand::ShowWindow => {
                                    open_or_focus_window(
                                        db_path_for_loop.clone(),
                                        is_portable,
                                        Arc::clone(&shared_lang_for_loop),
                                        Arc::clone(&collector_for_loop),
                                        cx,
                                    );
                                }
                                AppCommand::ToggleAutostart => {
                                    if let Ok(enabled) = autostart::toggle_autostart()
                                        && let Some(t) = tray_handle.as_ref()
                                    {
                                        t.set_autostart_checked(enabled);
                                    }
                                }
                                AppCommand::Quit => {
                                    should_quit = true;
                                }
                            }
                        }

                        if last_tooltip.elapsed() >= Duration::from_secs(5) {
                            last_tooltip = Instant::now();
                            if let Some(t) = tray_handle.as_ref() {
                                if let Ok(c) = collector_for_loop.lock() {
                                    let st = c.snapshot_status();
                                    let tip = cur_lang.format_tray_tooltip(
                                        &format_bytes(st.today_proxy_bytes),
                                        &format_bytes(st.today_direct_bytes),
                                    );
                                    t.set_tooltip(&tip);
                                }
                                t.set_autostart_checked(autostart::is_autostart_enabled());
                            }
                        }

                        if should_quit {
                            if let Ok(mut c) = collector_for_exit.lock() {
                                c.shutdown();
                            }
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
