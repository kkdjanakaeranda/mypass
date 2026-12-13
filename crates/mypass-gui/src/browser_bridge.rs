//! 1-Click Native Messaging Host registration for Chrome, Edge, and Brave.
//!
//! Writes `com.mypass.host.json` into `%APPDATA%\MyPass` and registers the
//! `HKCU` registry keys so the browser extension can talk to `mypass-host.exe`
//! without requiring PowerShell scripts or administrator privileges.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

const HOST_NAME: &str = "com.mypass.host";

/// Current status of the local browser Native Messaging bridge.
#[derive(Debug, Clone)]
pub struct BridgeStatus {
    /// Whether `com.mypass.host.json` exists with a configured extension origin.
    pub configured: bool,
    /// Currently registered Chrome/Edge extension ID, if any.
    pub extension_id: Option<String>,
    /// Resolved path to `mypass-host.exe`, if found.
    pub host_exe: Option<PathBuf>,
    /// Resolved path to `extensions/mypass-browser`, if found.
    pub extension_dir: Option<PathBuf>,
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

/// Inspects the local system for an existing Native Messaging host configuration.
#[must_use]
pub fn check_status() -> BridgeStatus {
    let host_exe = find_host_exe();
    let extension_dir = find_extension_dir();
    let extension_id = manifest_file_path()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|raw| serde_json::from_str::<NativeHostManifest>(&raw).ok())
        .and_then(|m| extract_extension_id(&m.allowed_origins));

    BridgeStatus {
        configured: extension_id.is_some(),
        extension_id,
        host_exe,
        extension_dir,
    }
}

/// Validates `raw_id`, writes `com.mypass.host.json`, and registers it for Chrome, Edge, and Brave.
///
/// # Errors
/// Returns a user-facing error string if the extension ID is invalid, `mypass-host.exe`
/// cannot be located, or writing the manifest / registry keys fails.
pub fn register_native_host(raw_id: &str) -> Result<String, String> {
    let ext_id = normalize_extension_id(raw_id)?;
    let host_exe = find_host_exe().ok_or_else(|| {
        "mypass-host.exe not found next to mypass-gui.exe. Run `cargo build --release --workspace` first.".to_owned()
    })?;
    let manifest_path = manifest_file_path()
        .ok_or_else(|| "Could not resolve OS application data directory.".to_owned())?;

    if let Some(parent) = manifest_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create MyPass config directory: {e}"))?;
    }

    let manifest = NativeHostManifest {
        name: HOST_NAME.to_owned(),
        description: "MyPass Local Encrypted Vault Native Messaging Host".to_owned(),
        path: host_exe.to_string_lossy().into_owned(),
        host_type: "stdio".to_owned(),
        allowed_origins: vec![format!("chrome-extension://{ext_id}/")],
    };

    let json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("Failed to serialize host manifest: {e}"))?;
    fs::write(&manifest_path, json).map_err(|e| format!("Failed to write host manifest: {e}"))?;

    register_os_keys(&manifest_path)?;

    Ok(ext_id)
}

/// Opens `path` in the OS file manager so the user can load the unpacked extension easily.
#[must_use]
pub fn open_folder(path: &Path) -> bool {
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer").arg(path).spawn().is_ok()
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(path).spawn().is_ok()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open").arg(path).spawn().is_ok()
    }
}

/// Validates and normalizes a 32-character Chrome/Edge extension ID (`a`..=`p`).
///
/// # Errors
/// Returns a descriptive message if the ID does not match the 32-char `a-p` format.
pub fn normalize_extension_id(raw: &str) -> Result<String, String> {
    let cleaned = raw.trim().to_ascii_lowercase();
    if cleaned.len() != 32 || !cleaned.bytes().all(|b| matches!(b, b'a'..=b'p')) {
        return Err(
            "Invalid Extension ID. Copy the 32-letter ID from chrome://extensions or edge://extensions."
                .to_owned(),
        );
    }
    Ok(cleaned)
}

fn manifest_file_path() -> Option<PathBuf> {
    ProjectDirs::from("io", "mypass", "MyPass")
        .map(|dirs| dirs.data_dir().join(format!("{HOST_NAME}.json")))
}

fn find_host_exe() -> Option<PathBuf> {
    let bin_name = if cfg!(target_os = "windows") {
        "mypass-host.exe"
    } else {
        "mypass-host"
    };

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join(bin_name);
            if sibling.is_file() {
                return Some(sibling);
            }
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        for rel in ["target/release", "target/debug"] {
            let candidate = cwd.join(rel).join(bin_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn find_extension_dir() -> Option<PathBuf> {
    if let Ok(cwd) = std::env::current_dir() {
        let direct = cwd.join("extensions").join("mypass-browser");
        if direct.is_dir() {
            return Some(direct);
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        let mut cursor = exe.parent();
        for _ in 0..4 {
            if let Some(dir) = cursor {
                let candidate = dir.join("extensions").join("mypass-browser");
                if candidate.is_dir() {
                    return Some(candidate);
                }
                cursor = dir.parent();
            }
        }
    }
    None
}

fn extract_extension_id(origins: &[String]) -> Option<String> {
    origins.iter().find_map(|origin| {
        origin
            .strip_prefix("chrome-extension://")
            .and_then(|rest| rest.strip_suffix('/'))
            .filter(|id| !id.is_empty())
            .map(str::to_owned)
    })
}

#[cfg(target_os = "windows")]
fn register_os_keys(manifest_path: &Path) -> Result<(), String> {
    let path_str = manifest_path.to_string_lossy().into_owned();
    let keys = [
        format!(r"HKCU\Software\Google\Chrome\NativeMessagingHosts\{HOST_NAME}"),
        format!(r"HKCU\Software\Microsoft\Edge\NativeMessagingHosts\{HOST_NAME}"),
        format!(r"HKCU\Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\{HOST_NAME}"),
    ];

    for key in &keys {
        let status = Command::new("reg")
            .args(["add", key, "/ve", "/t", "REG_SZ", "/d", &path_str, "/f"])
            .status()
            .map_err(|e| format!("Failed to invoke reg.exe: {e}"))?;
        if !status.success() {
            return Err(format!("Failed to register Windows registry key {key}."));
        }
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn register_os_keys(_manifest_path: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_extension_id_accepts_valid_and_rejects_invalid() {
        let valid = "  ABCDEFGHIJKLMNOPabcdefghijklmnop  ";
        assert_eq!(
            normalize_extension_id(valid),
            Ok("abcdefghijklmnopabcdefghijklmnop".to_owned())
        );
        assert!(normalize_extension_id("too-short").is_err());
        assert!(normalize_extension_id("zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz").is_err());
    }
}
