mod commands;
mod db;
#[cfg(windows)]
mod maintenance;
mod models;
mod sync;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::Utc;
use reqwest::Client;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager, WindowEvent,
};
use tauri_plugin_notification::NotificationExt;

use crate::commands::AppState;
use crate::db::LocalDb;

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(windows)]
    let builder = builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(maintenance::Updates::default());
    builder
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .setup(|app| {
            let app_dir = app
                .path()
                .app_data_dir()
                .expect("failed to resolve app data dir");
            let db_path = app_dir.join("todoapp.db");
            let local_db = LocalDb::open(&db_path).expect("failed to open SQLite database");
            let db = Arc::new(Mutex::new(local_db));
            let client = Client::builder()
                .timeout(Duration::from_secs(20))
                .build()
                .expect("failed to build HTTP client");

            app.manage(AppState {
                db: db.clone(),
                client: client.clone(),
            });

            // Build Windows System Tray menu
            let show_item = MenuItem::with_id(app, "show", "Mở TodoApp", true, None::<&str>)?;
            let sync_item = MenuItem::with_id(app, "sync", "Đồng bộ ngay", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Thoát hẳn", true, None::<&str>)?;
            #[cfg(windows)]
            let tray_menu = {
                let check =
                    MenuItem::with_id(app, "update", "Kiểm tra cập nhật", true, None::<&str>)?;
                let remove =
                    MenuItem::with_id(app, "uninstall", "Gỡ cài đặt TodoApp…", true, None::<&str>)?;
                Menu::with_items(app, &[&show_item, &sync_item, &check, &remove, &quit_item])?
            };
            #[cfg(not(windows))]
            let tray_menu = Menu::with_items(app, &[&show_item, &sync_item, &quit_item])?;

            let tray_icon = app
                .default_window_icon()
                .cloned()
                .expect("missing default window icon");

            let db_for_menu = db.clone();
            let client_for_menu = client.clone();

            TrayIconBuilder::with_id("main-tray")
                .icon(tray_icon)
                .tooltip("TodoApp Desktop")
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "show" => show_main_window(app),
                    "sync" => {
                        let db_c = db_for_menu.clone();
                        let client_c = client_for_menu.clone();
                        let app_c = app.clone();
                        tauri::async_runtime::spawn(async move {
                            if let Ok(snap) = sync::sync_with_server(&db_c, &client_c).await {
                                let _ = app_c.emit("workspace-updated", snap);
                            }
                        });
                    }
                    #[cfg(windows)]
                    "update" | "uninstall" => {
                        show_main_window(app);
                        let _ = app.emit("maintenance", event.id.as_ref());
                    }
                    "quit" => {
                        #[cfg(windows)]
                        if let Err(error) = maintenance::install(app, false) {
                            show_main_window(app);
                            let _ = app.emit("maintenance-error", error);
                            return;
                        }
                        app.exit(0);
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
                        show_main_window(tray.app_handle());
                    }
                })
                .build(app)?;

            // Background periodic sync loop (every 45s)
            let app_handle = app.handle().clone();
            let db_for_sync = db.clone();
            tauri::async_runtime::spawn(async move {
                let mut ticker = tokio::time::interval(Duration::from_secs(45));
                loop {
                    ticker.tick().await;
                    let has_token = db_for_sync
                        .lock()
                        .ok()
                        .and_then(|g| g.get_token().ok().flatten())
                        .is_some();
                    if has_token {
                        if let Ok(snap) = sync::sync_with_server(&db_for_sync, &client).await {
                            let _ = app_handle.emit("workspace-updated", snap);
                        }
                    }
                }
            });

            // Background due-date Windows notification loop (every 30s, works while minimized to Tray)
            let app_for_notif = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut ticker = tokio::time::interval(Duration::from_secs(30));
                loop {
                    ticker.tick().await;
                    let due_list = db
                        .lock()
                        .ok()
                        .and_then(|g| g.collect_due_notifications(Utc::now()).ok())
                        .unwrap_or_default();
                    for item in due_list {
                        let _ = app_for_notif
                            .notification()
                            .builder()
                            .title(&item.title)
                            .body(&item.body)
                            .show();
                    }
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            #[cfg(windows)]
            maintenance::check_update,
            #[cfg(windows)]
            maintenance::install_update,
            #[cfg(windows)]
            maintenance::uninstall,
            commands::get_session,
            commands::set_server_url,
            commands::get_ai_settings,
            commands::set_ai_settings,
            commands::login,
            commands::register,
            commands::reset_password,
            commands::change_password,
            commands::regenerate_recovery,
            commands::logout,
            commands::get_snapshot,
            commands::sync_now,
            commands::create_project,
            commands::update_project,
            commands::delete_project,
            commands::create_task,
            commands::update_task,
            commands::toggle_subtask,
            commands::delete_task,
            commands::change_tasks,
            commands::chat_with_miku,
            commands::confirm_miku,
            commands::restore_task,
        ])
        .run(tauri::generate_context!())
        .expect("error while running TodoApp Desktop");
}
