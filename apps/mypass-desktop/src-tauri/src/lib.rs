//! Tauri v2 library entry point for **`MyPass`**.

mod browser_bridge;
mod commands;
mod config;
mod passkey;

use commands::AppState;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};

/// Shows, unminimizes, and focuses the main `MyPass` desktop window.
fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

/// Drops any active unlocked session (zeroizing keys in RAM) and notifies the frontend.
fn lock_vault_from_tray(app: &AppHandle) {
    let state = app.state::<AppState>();
    if let Ok(mut guard) = state.session.lock() {
        *guard = None;
    }
    if let Ok(mut copied) = state.last_copied_secret.lock() {
        *copied = None;
    }
    let _ = app.emit("vault-locked", ());
}

/// Launches the `MyPass` Tauri v2 desktop application with a native system tray.
///
/// # Errors
/// Returns a [`tauri::Error`] if the Tauri runtime or tray menu fails to initialize.
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .manage(AppState::new())
        .setup(|app| {
            let show_item = MenuItem::with_id(app, "show", "Open MyPass", true, None::<&str>)?;
            let lock_item = MenuItem::with_id(app, "lock", "Lock Vault", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit MyPass", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &lock_item, &sep, &quit_item])?;

            let mut tray = TrayIconBuilder::with_id("mypass-tray")
                .tooltip("MyPass — Local Password Wallet")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app_handle, event| match event.id().as_ref() {
                    "show" => show_main_window(app_handle),
                    "lock" => lock_vault_from_tray(app_handle),
                    "quit" => {
                        lock_vault_from_tray(app_handle);
                        app_handle.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray_icon, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray_icon.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon().cloned() {
                tray = tray.icon(icon);
            }
            let _tray_icon = tray.build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_bootstrap_state,
            commands::unlock_vault,
            commands::unlock_with_passkey,
            commands::lock_vault,
            commands::reload_vault,
            commands::get_vault_snapshot,
            commands::save_entry,
            commands::toggle_favorite,
            commands::mark_entry_used,
            commands::move_to_trash,
            commands::restore_from_trash,
            commands::permanent_delete_entry,
            commands::empty_trash,
            commands::get_entry_totp,
            commands::generate_password_cmd,
            commands::copy_to_clipboard,
            commands::clear_clipboard_if_matches,
            commands::pick_vault_file,
            commands::switch_vault_path,
            commands::import_chrome_csv,
            commands::export_chrome_csv,
            commands::change_master_password,
            commands::enable_passkey,
            commands::disable_passkey,
            commands::update_preferences,
            commands::connect_browser_bridge,
            commands::open_extension_folder,
            commands::open_external_url,
        ])
        .run(tauri::generate_context!())
}
