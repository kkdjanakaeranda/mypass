//! Desktop binary entry point for **`MyPass`** (Tauri v2).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Err(err) = mypass_tauri_lib::run() {
        eprintln!("MyPass failed to start: {err}");
    }
}
