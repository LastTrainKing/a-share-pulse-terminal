//! A股热点脉冲终端 · 应用入口。
//!
//! 分层：UI(React) → commands → state(缓存/快照) → 采集/指标/存储 → 数据源。
//! 采集层与 UI 完全解耦，页面切换只订阅事件，不新建采集器。

pub mod collector;
pub mod commands;
pub mod config;
pub mod datasource;
pub mod domain;
pub mod error;
pub mod infra;
pub mod metrics;
pub mod normalize;
pub mod state;
pub mod storage;

use tauri::Manager;
use tracing_subscriber::prelude::*;

fn init_tracing(log_dir: &std::path::Path) {
    use tracing_subscriber::fmt;
    let file_appender = tracing_appender::rolling::daily(log_dir, "app.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);
    // 进程级日志守卫，随进程退出
    Box::leak(Box::new(guard));
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,a_share_pulse=debug"));
    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(fmt::layer().with_writer(non_blocking).with_ansi(false))
        .with(fmt::layer().with_writer(std::io::stderr))
        .try_init();
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_data_dir().map_err(|e| format!("获取数据目录失败: {e}"))?;
            std::fs::create_dir_all(&dir)?;
            init_tracing(&dir.join("logs"));
            tracing::info!("应用启动，数据目录: {}", dir.display());
            let state = state::AppState::new(dir.clone()).map_err(|e| format!("初始化失败: {e}"))?;
            app.manage(state.clone());
            collector::start(app.handle().clone(), state.clone());

            // 系统托盘
            let tray_enabled = state.cfg.read().automation.tray;
            if tray_enabled {
                use tauri::menu::{Menu, MenuItem};
                use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
                let show = MenuItem::with_id(app, "show", "显示主窗口", true, None::<&str>)?;
                let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
                let menu = Menu::with_items(app, &[&show, &quit])?;
                let mut tray = TrayIconBuilder::with_id("pulse-tray")
                    .tooltip("A股热点脉冲 · 实时热点监控")
                    .menu(&menu)
                    .show_menu_on_left_click(false)
                    .on_menu_event(|app, event| match event.id.as_ref() {
                        "quit" => {
                            app.exit(0);
                        }
                        "show" => {
                            if let Some(w) = app.get_webview_window("main") {
                                let _ = w.show();
                                let _ = w.set_focus();
                            }
                        }
                        _ => {}
                    })
                    .on_tray_icon_event(|tray, event| {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            let app = tray.app_handle();
                            if let Some(w) = app.get_webview_window("main") {
                                let _ = w.show();
                                let _ = w.set_focus();
                            }
                        }
                    });
                if let Some(icon) = app.default_window_icon().cloned() {
                    tray = tray.icon(icon);
                }
                tray.build(app)?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::market::get_bootstrap,
            commands::market::get_cockpit,
            commands::market::get_sectors,
            commands::market::get_sector_detail,
            commands::market::manual_refresh,
            commands::market::get_health,
            commands::topics::get_topics,
            commands::topics::get_big_gain,
            commands::topics::get_surge,
            commands::topics::list_watchlist,
            commands::topics::add_watch,
            commands::topics::remove_watch,
            commands::topics::reorder_watch,
            commands::topics::save_layout,
            commands::topics::load_layout,
            commands::topics::export_csv,
            commands::topics::open_data_dir,
            commands::topics::open_path,
            commands::topics::backup_db,
            commands::topics::restore_db,
            commands::topics::read_logs,
            commands::history_cmd::history_days,
            commands::history_cmd::history_day,
            commands::history_cmd::history_sectors,
            commands::history_cmd::history_pool,
            commands::history_cmd::history_minutes,
            commands::history_cmd::history_sector_series,
            commands::history_cmd::server_time,
            commands::settings_cmd::get_settings,
            commands::settings_cmd::save_settings,
            commands::settings_cmd::reset_settings,
            commands::settings_cmd::set_autostart,
            commands::settings_cmd::get_data_dir,
        ])
        .run(tauri::generate_context!())
        .expect("运行 Tauri 应用失败");
}
