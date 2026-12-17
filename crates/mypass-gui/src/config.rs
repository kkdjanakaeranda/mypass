//! Non-secret application configuration persistence (`config.json`).

use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

/// User-selectable primary accent color theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AccentColor {
    /// Signature warm coral-red (`#F25C54`).
    #[default]
    Coral,
    /// Crisp ocean blue (`#2563EB`).
    Ocean,
    /// Fresh emerald green (`#10B981`).
    Emerald,
    /// Modern electric violet (`#7C3AED`).
    Violet,
}

impl AccentColor {
    /// All supported accent colors in display order.
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &[Self::Coral, Self::Ocean, Self::Emerald, Self::Violet]
    }

    /// Human-readable label for the settings UI.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Coral => "Coral",
            Self::Ocean => "Ocean",
            Self::Emerald => "Emerald",
            Self::Violet => "Violet",
        }
    }
}

/// Non-secret user preferences and recent vault paths.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    /// Path to the last opened `.mypass` vault file.
    pub last_vault_path: PathBuf,
    /// Up to 5 recently used `.mypass` vault paths.
    pub recent_vaults: Vec<PathBuf>,
    /// Whether dark theme is active.
    pub dark_mode: bool,
    /// Whether the dashboard welcome hero banner is visible.
    #[serde(default = "default_true")]
    pub show_welcome_banner: bool,
    /// Active UI accent color.
    #[serde(default)]
    pub accent: AccentColor,
    /// Whether the user permanently dismissed the first-run Browser Extension setup guide popup.
    #[serde(default)]
    pub dismiss_extension_guide: bool,
}

const fn default_true() -> bool {
    true
}

impl Default for AppConfig {
    fn default() -> Self {
        let default_vault = default_vault_path();
        Self {
            last_vault_path: default_vault.clone(),
            recent_vaults: vec![default_vault],
            dark_mode: false,
            show_welcome_banner: true,
            accent: AccentColor::Coral,
            dismiss_extension_guide: false,
        }
    }
}

impl AppConfig {
    /// Loads configuration from disk, falling back to [`AppConfig::default`] on error.
    #[must_use]
    pub fn load() -> Self {
        let Some(path) = config_file_path() else {
            return Self::default();
        };
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    /// Saves configuration to disk (best-effort).
    pub fn save(&self) {
        let Some(path) = config_file_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }

    /// Records `path` as the active vault and updates the recent-vaults list.
    pub fn record_vault(&mut self, path: &Path) {
        self.last_vault_path = path.to_path_buf();
        self.recent_vaults.retain(|p| p != path);
        self.recent_vaults.insert(0, path.to_path_buf());
        self.recent_vaults.truncate(5);
        self.save();
    }
}

/// Resolves the OS-appropriate default vault path (`%APPDATA%\MyPass\default.mypass`).
#[must_use]
pub fn default_vault_path() -> PathBuf {
    ProjectDirs::from("io", "mypass", "MyPass").map_or_else(
        || PathBuf::from("default.mypass"),
        |dirs| dirs.data_dir().join("default.mypass"),
    )
}

fn config_file_path() -> Option<PathBuf> {
    ProjectDirs::from("io", "mypass", "MyPass").map(|dirs| dirs.config_dir().join("config.json"))
}
