//! 1-Click Chrome / Edge / Brave Native Messaging bridge registration.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

const HOST_NAME: &str = "com.mypass.host";

/// Snapshot of the local browser autofill bridge setup.
#[derive(Debug, Clone, Serialize)]
pub struct BridgeStatus {
    /// Whether the native messaging manifest has been written.
    pub configured: bool,
    /// Registered Chrome/Edge extension ID, if any.
    pub extension_id: Option<String>,
    /// Resolved path to `mypass-host.exe`.
    pub host_exe: Option<String>,
    /// Resolved path to `extensions/mypass-browser`.
    pub extension_dir: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct NativeHostManifest {
    name: String,
    description: String,
    path: String,
    #[serde(rename = "type")]
    host_type: String,
    allowed_origins: Vec<String>,
}

/// Inspects the current browser bridge registration status.
#[must_use]
pub fn check_status() -> BridgeStatus {
    let host_exe = find_host_exe().map(|p| p.display().to_string());
    let extension_dir = find_extension_dir().map(|p| p.display().to_string());
    let manifest_path = manifest_file_path();

    let extension_id = manifest_path
        .as_ref()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|raw| serde_json::from_str::<NativeHostManifest>(&raw).ok())
        .and_then(|m| {
            m.allowed_origins.first().and_then(|origin| {
                origin
                    .strip_prefix("chrome-extension://")
                    .and_then(|s| s.strip_suffix('/'))
                    .map(str::to_owned)
            })
        });

    BridgeStatus {
        configured: extension_id.is_some() && host_exe.is_some(),
        extension_id,
        host_exe,
        extension_dir,
    }
}

/// Registers `mypass-host` for Chrome, Edge, and Brave with `raw_extension_id`.
///
/// # Errors
/// Returns an error message if the extension ID is invalid or `mypass-host.exe` is missing.
pub fn register_native_host(raw_extension_id: &str) -> Result<BridgeStatus, String> {
    let ext_id = normalize_extension_id(raw_extension_id)?;
    let host_exe = find_host_exe()
        .ok_or_else(|| "Could not find mypass-host.exe. Build the workspace first.".to_owned())?;
    let manifest_path = manifest_file_path()
        .ok_or_else(|| "Could not resolve AppData directory for native manifest.".to_owned())?;

    if let Some(parent) = manifest_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Could not create manifest dir: {e}"))?;
    }

    let manifest = NativeHostManifest {
        name: HOST_NAME.to_owned(),
        description: "MyPass Local Encrypted Password Wallet Native Messaging Host".to_owned(),
        path: host_exe.display().to_string(),
        host_type: "stdio".to_owned(),
        allowed_origins: vec![format!("chrome-extension://{ext_id}/")],
    };

    let json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("Failed to serialize manifest: {e}"))?;
    fs::write(&manifest_path, json).map_err(|e| format!("Failed to write manifest: {e}"))?;

    register_windows_registry_keys(&manifest_path)?;
    Ok(check_status())
}

/// Opens `folder` in the OS file explorer.
#[must_use]
pub fn open_folder(folder: &Path) -> bool {
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer.exe").arg(folder).spawn().is_ok()
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(folder).spawn().is_ok()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open").arg(folder).spawn().is_ok()
    }
}

fn normalize_extension_id(raw: &str) -> Result<String, String> {
    let trimmed = raw
        .trim()
        .strip_prefix("chrome-extension://")
        .unwrap_or_else(|| raw.trim())
        .trim_end_matches('/')
        .to_ascii_lowercase();

    let valid = trimmed.len() == 32 && trimmed.bytes().all(|b| matches!(b, b'a'..=b'p'));
    if !valid {
        return Err(
            "Invalid Extension ID — copy the exact 32-letter ID from chrome://extensions."
                .to_owned(),
        );
    }
    Ok(trimmed)
}

fn manifest_file_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA").map(|dir| {
            PathBuf::from(dir)
                .join("MyPass")
                .join(format!("{HOST_NAME}.json"))
        })
    }
    #[cfg(not(target_os = "windows"))]
    {
        directories::ProjectDirs::from("io", "mypass", "MyPass")
            .map(|d| d.config_dir().join(format!("{HOST_NAME}.json")))
    }
}

fn find_host_exe() -> Option<PathBuf> {
    let exe_name = if cfg!(target_os = "windows") {
        "mypass-host.exe"
    } else {
        "mypass-host"
    };

    if let Ok(current) = std::env::current_exe() {
        if let Some(dir) = current.parent() {
            let sibling = dir.join(exe_name);
            if sibling.exists() {
                return Some(sibling);
            }
        }
    }

    let candidates = [
        PathBuf::from("target").join("release").join(exe_name),
        PathBuf::from("target").join("debug").join(exe_name),
        PathBuf::from("..")
            .join("..")
            .join("..")
            .join("target")
            .join("release")
            .join(exe_name),
        PathBuf::from("..")
            .join("..")
            .join("..")
            .join("target")
            .join("debug")
            .join(exe_name),
    ];
    candidates.into_iter().find(|p| p.exists())
}

fn find_extension_dir() -> Option<PathBuf> {
    if let Ok(current) = std::env::current_exe() {
        if let Some(dir) = current.parent() {
            let bundled = dir.join("extensions").join("mypass-browser");
            if bundled.exists() {
                return Some(bundled);
            }
        }
    }

    let candidates = [
        PathBuf::from("extensions").join("mypass-browser"),
        PathBuf::from("..")
            .join("..")
            .join("extensions")
            .join("mypass-browser"),
        PathBuf::from("..")
            .join("..")
            .join("..")
            .join("extensions")
            .join("mypass-browser"),
    ];
    candidates
        .into_iter()
        .find(|p| p.exists())
        .and_then(|p| fs::canonicalize(p).ok())
}

#[cfg(target_os = "windows")]
fn register_windows_registry_keys(manifest_path: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let keys = [
        format!("HKCU\\Software\\Google\\Chrome\\NativeMessagingHosts\\{HOST_NAME}"),
        format!("HKCU\\Software\\Microsoft\\Edge\\NativeMessagingHosts\\{HOST_NAME}"),
        format!("HKCU\\Software\\BraveSoftware\\Brave-Browser\\NativeMessagingHosts\\{HOST_NAME}"),
    ];
    let manifest_str = manifest_path.display().to_string();

    for key in keys {
        let status = Command::new("reg.exe")
            .args([
                "add",
                &key,
                "/ve",
                "/t",
                "REG_SZ",
                "/d",
                &manifest_str,
                "/f",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("Failed to run reg.exe: {e}"))?;
        if !status.success() {
            return Err(format!("Failed to register Windows registry key {key}."));
        }
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn register_windows_registry_keys(_manifest_path: &Path) -> Result<(), String> {
    Ok(())
}
