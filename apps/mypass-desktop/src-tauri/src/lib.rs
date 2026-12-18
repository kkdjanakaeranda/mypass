//! Tauri v2 library entry point for **`MyPass`**.

mod browser_bridge;
mod commands;
mod config;
mod passkey;

use commands::AppState;

/// Launches the `MyPass` Tauri v2 desktop application.
///
/// # Errors
/// Returns a [`tauri::Error`] if the Tauri runtime fails to initialize.
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .manage(AppState::new())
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
