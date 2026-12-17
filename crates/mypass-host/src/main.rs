//! `MyPass` Native Messaging Host (`mypass-host`).
//!
//! Bridges the Chrome / Edge browser extension to the local encrypted `.mypass`
//! vault over stdin/stdout using Chrome's 4-byte length-prefixed JSON framing.

mod domain;
mod handler;
mod passkey;
mod protocol;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use mypass_core::AtomicFileStorage;
use serde::Deserialize;

use crate::handler::HostService;
use crate::protocol::{read_frame, write_frame, HostRequest, HostResponse, UiTheme};

#[derive(Deserialize)]
struct PartialAppConfig {
    last_vault_path: Option<PathBuf>,
    dark_mode: Option<bool>,
    accent: Option<String>,
}

fn main() {
    let vault_path = resolve_active_vault_path();
    let vault_name = file_label(&vault_path);
    let mut service = HostService::new(vault_name, AtomicFileStorage::new(&vault_path));

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = stdin.lock();
    let mut writer = stdout.lock();

    loop {
        match read_frame(&mut reader) {
            Ok(Some(request)) => {
                let mut response = match request {
                    HostRequest::UnlockPasskey => match passkey::unlock(&vault_path) {
                        Ok(master_password) => {
                            service.handle(HostRequest::Unlock { master_password })
                        }
                        Err(err) => HostResponse::error(false, err),
                    },
                    other => service.handle(other),
                };
                response.theme = Some(load_ui_theme());
                response.passkey_available = Some(passkey::is_enrolled(&vault_path));
                service.restore_storage(AtomicFileStorage::new(&vault_path));
                if write_frame(&mut writer, &response).is_err() {
                    break;
                }
            }
            Ok(None) => break,
            Err(err) => {
                let mut resp = HostResponse::error(false, format!("Protocol error: {err}"));
                resp.theme = Some(load_ui_theme());
                resp.passkey_available = Some(passkey::is_enrolled(&vault_path));
                let _ = write_frame(&mut writer, &resp);
                break;
            }
        }
    }
}

fn load_partial_config() -> Option<PartialAppConfig> {
    let dirs = ProjectDirs::from("io", "mypass", "MyPass")?;
    let cfg_path = dirs.config_dir().join("config.json");
    let raw = fs::read_to_string(cfg_path).ok()?;
    serde_json::from_str::<PartialAppConfig>(&raw).ok()
}

fn load_ui_theme() -> UiTheme {
    let cfg = load_partial_config();
    let dark_mode = cfg.as_ref().and_then(|c| c.dark_mode).unwrap_or(false);
    let accent = cfg
        .and_then(|c| c.accent)
        .map(|s| s.to_ascii_lowercase())
        .filter(|s| matches!(s.as_str(), "coral" | "ocean" | "emerald" | "violet"))
        .unwrap_or_else(|| "coral".to_owned());
    UiTheme { dark_mode, accent }
}

fn resolve_active_vault_path() -> PathBuf {
    if let Some(path) = load_partial_config().and_then(|c| c.last_vault_path) {
        return path;
    }
    if let Some(dirs) = ProjectDirs::from("io", "mypass", "MyPass") {
        return dirs.data_dir().join("default.mypass");
    }
    PathBuf::from("default.mypass")
}

fn file_label(path: &Path) -> String {
    path.file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("default.mypass")
        .to_owned()
}
