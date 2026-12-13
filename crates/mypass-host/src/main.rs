//! `MyPass` Native Messaging Host (`mypass-host`).
//!
//! Bridges the Chrome / Edge browser extension to the local encrypted `.mypass`
//! vault over stdin/stdout using Chrome's 4-byte length-prefixed JSON framing.

mod domain;
mod handler;
mod protocol;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use mypass_core::AtomicFileStorage;
use serde::Deserialize;

use crate::handler::HostService;
use crate::protocol::{read_frame, write_frame, HostResponse};

#[derive(Deserialize)]
struct PartialAppConfig {
    last_vault_path: Option<PathBuf>,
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
                let response = service.handle(request);
                service.restore_storage(AtomicFileStorage::new(&vault_path));
                if write_frame(&mut writer, &response).is_err() {
                    break;
                }
            }
            Ok(None) => break,
            Err(err) => {
                let resp = HostResponse::error(false, format!("Protocol error: {err}"));
                let _ = write_frame(&mut writer, &resp);
                break;
            }
        }
    }
}

fn resolve_active_vault_path() -> PathBuf {
    if let Some(dirs) = ProjectDirs::from("io", "mypass", "MyPass") {
        let cfg_path = dirs.config_dir().join("config.json");
        if let Ok(raw) = fs::read_to_string(cfg_path) {
            if let Ok(cfg) = serde_json::from_str::<PartialAppConfig>(&raw) {
                if let Some(path) = cfg.last_vault_path {
                    return path;
                }
            }
        }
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
