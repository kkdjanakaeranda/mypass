//! Typed Tauri v2 IPC commands delegating all cryptography, persistence,
//! audit, TOTP, CSV, and 30-day Recycle Bin operations to `mypass-core`.

// `#[tauri::command]` requires `State<'_, T>` and deserialized arguments by value.
#![allow(clippy::needless_pass_by_value)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use arboard::Clipboard;
use mypass_core::{
    audit_vault, current_totp, estimate_strength, export_google_csv, generate_password,
    AtomicFileStorage, CardDetails, Category, CustomField, EntryId, EntryUpdate, KdfParams,
    PasswordGeneratorConfig, SecretString, VaultEntry, VaultSession, VaultStorage,
    TRASH_RETENTION_DAYS,
};
use rfd::FileDialog;
use serde::{Deserialize, Serialize};
use tauri::State;
use zeroize::Zeroize;

use crate::browser_bridge::{self, BridgeStatus};
use crate::config::{AccentColor, AppConfig};
use crate::passkey;

/// Thread-safe application state managed by Tauri.
pub struct AppState {
    /// Active unlocked vault session (zeroized when dropped on lock).
    pub session: Mutex<Option<VaultSession<AtomicFileStorage>>>,
    /// Non-secret user preferences persisted in `config.json`.
    pub config: Mutex<AppConfig>,
    /// Last secret copied to clipboard for safe auto-clear verification.
    pub last_copied_secret: Mutex<Option<SecretString>>,
}

impl AppState {
    /// Creates a new locked [`AppState`] initialized from persisted `config.json`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            session: Mutex::new(None),
            config: Mutex::new(AppConfig::load()),
            last_copied_secret: Mutex::new(None),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

/// Initial bootstrap metadata sent to the frontend on load or vault switch.
#[derive(Debug, Serialize)]
pub struct BootstrapState {
    /// Whether a vault is currently unlocked.
    pub unlocked: bool,
    /// Full path to the active `.mypass` vault file.
    pub vault_path: String,
    /// Display filename of the active vault (e.g. `default.mypass`).
    pub vault_name: String,
    /// Whether the active vault file already exists on disk.
    pub vault_exists: bool,
    /// Whether Windows Hello / Passkey unlock is enrolled for the active vault.
    pub passkey_enrolled: bool,
    /// Persisted UI preferences & recent vaults.
    pub config: AppConfig,
    /// Chrome / Edge browser autofill bridge status.
    pub bridge_status: BridgeStatus,
    /// Application version string.
    pub app_version: &'static str,
    /// Developer name.
    pub developer: &'static str,
    /// Official website URL.
    pub website_url: &'static str,
    /// Developer portfolio URL.
    pub portfolio_url: &'static str,
    /// Recycle Bin retention days (`30`).
    pub trash_retention_days: u64,
}

/// Serializable payment card details exposed to the local `WebView`.
#[derive(Debug, Serialize, Deserialize)]
pub struct CardDetailsDto {
    /// Cardholder full name.
    pub cardholder_name: String,
    /// Card number string.
    pub card_number: String,
    /// Expiry date (e.g. `08/29`).
    pub expiry: String,
    /// Card security code (CVV/CVC).
    pub cvv: String,
}

/// Serializable user-defined custom field exposed to the local `WebView`.
#[derive(Debug, Serialize, Deserialize)]
pub struct CustomFieldDto {
    /// Field label (e.g. `Recovery PIN`).
    pub label: String,
    /// Field value.
    pub value: String,
    /// Whether the value should be masked by default.
    #[serde(default)]
    pub concealed: bool,
}

/// Serializable archived password history entry exposed to the local `WebView`.
#[derive(Debug, Serialize)]
pub struct PasswordHistoryDto {
    /// Previously used secret password.
    pub password: String,
    /// Unix timestamp (seconds) when this password was replaced.
    pub changed_at: u64,
}

/// Serializable entry DTO exposed to the local Tauri `WebView`.
#[derive(Debug, Serialize)]
pub struct EntryDto {
    /// Entry UUID string.
    pub id: String,
    /// Entry display title.
    pub title: String,
    /// Username or email.
    pub username: String,
    /// Secret password.
    pub password: String,
    /// Password strength label (`Weak`, `Fair`, `Good`, `Strong`).
    pub strength: String,
    /// Optional URL.
    pub url: Option<String>,
    /// Optional secret notes.
    pub notes: Option<String>,
    /// Whether a 2FA TOTP secret is configured.
    pub has_totp: bool,
    /// Optional raw Base32 TOTP secret (for edit form).
    pub totp_secret: Option<String>,
    /// Category string (`Login`, `Finance`, `Work`, `Personal`, `Notes`).
    pub category: String,
    /// Favorite flag.
    pub favorite: bool,
    /// Created Unix timestamp (seconds).
    pub created_at: u64,
    /// Updated Unix timestamp (seconds).
    pub updated_at: u64,
    /// Last used Unix timestamp (seconds).
    pub last_used_at: Option<u64>,
    /// Deleted Unix timestamp (seconds), if in Recycle Bin.
    pub deleted_at: Option<u64>,
    /// Days remaining before permanent purge, if in Recycle Bin.
    pub days_remaining_in_trash: Option<u64>,
    /// Previously used passwords archived on password changes (newest first).
    pub password_history: Vec<PasswordHistoryDto>,
    /// Optional payment card details (typically for `Finance` entries).
    pub card: Option<CardDetailsDto>,
    /// User-defined encrypted custom key/value fields.
    pub custom_fields: Vec<CustomFieldDto>,
}

/// Serializable security audit summary.
#[derive(Debug, Serialize)]
pub struct AuditDto {
    /// Total active entries audited.
    pub total_entries: usize,
    /// Entry IDs with weak or fair passwords.
    pub weak_ids: Vec<String>,
    /// Groups of entry IDs sharing identical passwords.
    pub reused_groups: Vec<Vec<String>>,
    /// Overall health score (`0..=100`).
    pub health_score: u8,
}

/// Complete unlocked vault state returned after mutations or unlock.
#[derive(Debug, Serialize)]
pub struct VaultSnapshot {
    /// Active (non-trashed) entries.
    pub entries: Vec<EntryDto>,
    /// Entries currently in the 30-day Recycle Bin.
    pub trashed: Vec<EntryDto>,
    /// Security audit report across active entries.
    pub audit: AuditDto,
    /// Updated bootstrap metadata.
    pub bootstrap: BootstrapState,
}

/// Input payload for creating or updating a credential / secure note.
#[derive(Debug, Deserialize)]
pub struct SaveEntryInput {
    /// Existing entry UUID string when editing, or `None` to create new.
    pub id: Option<String>,
    /// Entry title.
    pub title: String,
    /// Username or email.
    pub username: String,
    /// Password.
    pub password: String,
    /// Optional website URL.
    pub url: Option<String>,
    /// Optional notes body.
    pub notes: Option<String>,
    /// Optional Base32 TOTP secret.
    pub totp_secret: Option<String>,
    /// Category name (`Login`, `Finance`, `Work`, `Personal`, `Notes`).
    pub category: String,
    /// Optional payment card details.
    #[serde(default)]
    pub card: Option<CardDetailsDto>,
    /// Custom key/value fields.
    #[serde(default)]
    pub custom_fields: Vec<CustomFieldDto>,
}

/// Live 6-digit TOTP response.
#[derive(Debug, Serialize)]
pub struct TotpDto {
    /// Current 6-digit code.
    pub code: String,
    /// Seconds remaining in the current 30-second window.
    pub remaining_seconds: u64,
}

/// Password generator options from the UI.
#[derive(Debug, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct GeneratorInput {
    /// Desired password length (`8..=64`).
    pub length: usize,
    /// Include uppercase letters.
    pub uppercase: bool,
    /// Include lowercase letters.
    pub lowercase: bool,
    /// Include digits.
    pub digits: bool,
    /// Include symbols.
    pub symbols: bool,
    /// Exclude ambiguous characters.
    pub exclude_ambiguous: bool,
}

/// Generated password + strength rating.
#[derive(Debug, Serialize)]
pub struct GeneratedPasswordDto {
    /// Generated password string.
    pub password: String,
    /// Estimated strength label.
    pub strength: String,
}

/// Result of a Google Chrome CSV import.
#[derive(Debug, Serialize)]
pub struct CsvImportResultDto {
    /// Newly imported entries.
    pub imported: usize,
    /// Duplicate entries skipped.
    pub skipped_duplicates: usize,
    /// Invalid/blank rows skipped.
    pub skipped_invalid: usize,
    /// Fresh vault snapshot.
    pub snapshot: VaultSnapshot,
}

/// Result of a Google Chrome CSV export.
#[derive(Debug, Serialize)]
pub struct CsvExportResultDto {
    /// Number of exported credentials.
    pub exported: usize,
    /// Exported filename.
    pub filename: String,
}

/// Result of emptying the Recycle Bin.
#[derive(Debug, Serialize)]
pub struct EmptyTrashResultDto {
    /// Number of permanently erased items.
    pub erased: usize,
    /// Fresh vault snapshot.
    pub snapshot: VaultSnapshot,
}

/// User preference update payload.
#[derive(Debug, Deserialize)]
pub struct PreferencesInput {
    /// Dark mode flag.
    pub dark_mode: Option<bool>,
    /// Accent theme (`Coral`, `Ocean`, `Emerald`, `Violet`).
    pub accent: Option<AccentColor>,
    /// Welcome banner visibility.
    pub show_welcome_banner: Option<bool>,
    /// Permanently dismiss extension setup guide.
    pub dismiss_extension_guide: Option<bool>,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn file_label(path: &Path) -> String {
    path.file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("default.mypass")
        .to_owned()
}

fn parse_category(raw: &str) -> Category {
    match raw {
        "Finance" => Category::Finance,
        "Work" => Category::Work,
        "Personal" => Category::Personal,
        "Notes" => Category::Notes,
        _ => Category::Login,
    }
}

fn parse_entry_id(raw: &str) -> Result<EntryId, String> {
    serde_json::from_value::<EntryId>(serde_json::Value::String(raw.trim().to_owned()))
        .map_err(|_| "Invalid entry identifier.".to_owned())
}

fn entry_to_dto(entry: &VaultEntry, now: u64) -> EntryDto {
    let pw = entry.password().expose();
    EntryDto {
        id: entry.id().to_string(),
        title: entry.title().to_owned(),
        username: entry.username().to_owned(),
        password: pw.to_owned(),
        strength: estimate_strength(pw).to_string(),
        url: entry.url().map(str::to_owned),
        notes: entry.notes().map(|n| n.expose().to_owned()),
        has_totp: entry.totp_secret().is_some(),
        totp_secret: entry.totp_secret().map(|t| t.expose().to_owned()),
        category: entry.category().to_string(),
        favorite: entry.is_favorite(),
        created_at: entry.created_at(),
        updated_at: entry.updated_at(),
        last_used_at: entry.last_used_at(),
        deleted_at: entry.deleted_at(),
        days_remaining_in_trash: entry.days_remaining_in_trash(now),
        password_history: entry
            .password_history()
            .iter()
            .map(|h| PasswordHistoryDto {
                password: h.password().expose().to_owned(),
                changed_at: h.changed_at(),
            })
            .collect(),
        card: entry.card().map(|c| CardDetailsDto {
            cardholder_name: c.cardholder_name().to_owned(),
            card_number: c.card_number().expose().to_owned(),
            expiry: c.expiry().to_owned(),
            cvv: c.cvv().expose().to_owned(),
        }),
        custom_fields: entry
            .custom_fields()
            .iter()
            .map(|f| CustomFieldDto {
                label: f.label().to_owned(),
                value: f.value().expose().to_owned(),
                concealed: f.is_concealed(),
            })
            .collect(),
    }
}

fn build_bootstrap(unlocked: bool, config: &AppConfig) -> BootstrapState {
    let path = &config.last_vault_path;
    BootstrapState {
        unlocked,
        vault_path: path.display().to_string(),
        vault_name: file_label(path),
        vault_exists: AtomicFileStorage::new(path).exists(),
        passkey_enrolled: passkey::is_enrolled(path),
        config: config.clone(),
        bridge_status: browser_bridge::check_status(),
        app_version: env!("CARGO_PKG_VERSION"),
        developer: "Janaka Eranda",
        website_url: "https://mypass.konx.cc/",
        portfolio_url: "https://janakaeranda.konx.cc/",
        trash_retention_days: TRASH_RETENTION_DAYS,
    }
}

fn build_snapshot(session: &VaultSession<AtomicFileStorage>, config: &AppConfig) -> VaultSnapshot {
    let now = now_unix();
    let entries = session
        .vault()
        .active_entries()
        .map(|e| entry_to_dto(e, now))
        .collect();
    let trashed = session
        .vault()
        .trashed_entries()
        .into_iter()
        .map(|e| entry_to_dto(e, now))
        .collect();
    let report = audit_vault(session.vault());
    let audit = AuditDto {
        total_entries: report.total_entries,
        weak_ids: report
            .weak_entries
            .into_iter()
            .map(|id| id.to_string())
            .collect(),
        reused_groups: report
            .reused_groups
            .into_iter()
            .map(|g| g.into_iter().map(|id| id.to_string()).collect())
            .collect(),
        health_score: report.health_score,
    };

    VaultSnapshot {
        entries,
        trashed,
        audit,
        bootstrap: build_bootstrap(true, config),
    }
}

/// Returns initial bootstrap state (lock state, active vault, preferences, bridge status).
#[tauri::command]
pub fn get_bootstrap_state(state: State<'_, AppState>) -> Result<BootstrapState, String> {
    let unlocked = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned.".to_owned())?
        .is_some();
    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned.".to_owned())?;
    Ok(build_bootstrap(unlocked, &cfg))
}

/// Unlocks an existing vault or creates a brand-new encrypted vault at the active path.
#[tauri::command]
pub fn unlock_vault(
    state: State<'_, AppState>,
    mut master_password: String,
    mut confirm_password: Option<String>,
) -> Result<VaultSnapshot, String> {
    let path = {
        let cfg = state
            .config
            .lock()
            .map_err(|_| "Config lock poisoned.".to_owned())?;
        cfg.last_vault_path.clone()
    };

    let storage = AtomicFileStorage::new(&path);
    let exists = storage.exists();

    if !exists {
        let confirm = confirm_password.as_deref().unwrap_or_default();
        if master_password != confirm {
            master_password.zeroize();
            if let Some(c) = confirm_password.as_mut() {
                c.zeroize();
            }
            return Err("Master passwords do not match.".to_owned());
        }
    }

    let secret = SecretString::new(&master_password);
    master_password.zeroize();
    if let Some(c) = confirm_password.as_mut() {
        c.zeroize();
    }

    let session = if exists {
        VaultSession::unlock(storage, &secret).map_err(|e| e.to_string())?
    } else {
        VaultSession::create_new(storage, &secret, KdfParams::DEFAULT).map_err(|e| e.to_string())?
    };

    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned.".to_owned())?;
    cfg.record_vault(&path);
    let snap = build_snapshot(&session, &cfg);

    let mut guard = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned.".to_owned())?;
    *guard = Some(session);

    Ok(snap)
}

/// Unlocks the active vault using Windows Hello / Passkey (DPAPI-protected token).
#[tauri::command]
pub fn unlock_with_passkey(state: State<'_, AppState>) -> Result<VaultSnapshot, String> {
    let path = {
        let cfg = state
            .config
            .lock()
            .map_err(|_| "Config lock poisoned.".to_owned())?;
        cfg.last_vault_path.clone()
    };

    let secret = passkey::unlock(&path)?;
    let storage = AtomicFileStorage::new(&path);
    let session = VaultSession::unlock(storage, &secret).map_err(|e| {
        format!(
            "Passkey verified, but vault unlock failed ({e}). Use Master Password and re-enable Windows Hello."
        )
    })?;

    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned.".to_owned())?;
    cfg.record_vault(&path);
    let snap = build_snapshot(&session, &cfg);

    let mut guard = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned.".to_owned())?;
    *guard = Some(session);

    Ok(snap)
}

/// Locks the vault immediately, dropping and zeroizing all decrypted secrets from RAM.
#[tauri::command]
pub fn lock_vault(state: State<'_, AppState>) -> Result<BootstrapState, String> {
    let mut guard = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned.".to_owned())?;
    if let Some(session) = guard.take() {
        let _storage = session.lock();
    }
    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned.".to_owned())?;
    Ok(build_bootstrap(false, &cfg))
}

/// Reloads the encrypted vault from disk to pick up external browser extension changes.
#[tauri::command]
pub fn reload_vault(state: State<'_, AppState>) -> Result<VaultSnapshot, String> {
    let mut guard = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned.".to_owned())?;
    let session = guard
        .as_mut()
        .ok_or_else(|| "Vault is locked.".to_owned())?;
    session.reload().map_err(|e| e.to_string())?;
    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned.".to_owned())?;
    Ok(build_snapshot(session, &cfg))
}

/// Returns the current unlocked vault snapshot.
#[tauri::command]
pub fn get_vault_snapshot(state: State<'_, AppState>) -> Result<VaultSnapshot, String> {
    let guard = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned.".to_owned())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "Vault is locked.".to_owned())?;
    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned.".to_owned())?;
    Ok(build_snapshot(session, &cfg))
}

/// Creates a new credential/note or updates an existing entry and atomically persists the vault.
#[tauri::command]
pub fn save_entry(
    state: State<'_, AppState>,
    input: SaveEntryInput,
) -> Result<VaultSnapshot, String> {
    let mut guard = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned.".to_owned())?;
    let session = guard
        .as_mut()
        .ok_or_else(|| "Vault is locked.".to_owned())?;

    let category = parse_category(&input.category);
    let url = input
        .url
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    let notes = input
        .notes
        .filter(|s| !s.trim().is_empty())
        .map(SecretString::new);
    let totp_secret = input
        .totp_secret
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .map(SecretString::new);
    let card = input.card.and_then(|c| {
        CardDetails::new(
            c.cardholder_name,
            &SecretString::new(c.card_number),
            c.expiry,
            &SecretString::new(c.cvv),
        )
    });
    let custom_fields: Vec<CustomField> = input
        .custom_fields
        .into_iter()
        .filter_map(|f| CustomField::new(f.label, SecretString::new(f.value), f.concealed))
        .collect();

    if let Some(id_str) = input.id {
        let id = parse_entry_id(&id_str)?;
        session
            .update_entry(
                id,
                EntryUpdate {
                    title: input.title,
                    username: input.username,
                    password: SecretString::new(input.password),
                    url,
                    notes,
                    totp_secret,
                    category,
                    card,
                    custom_fields,
                },
            )
            .map_err(|e| e.to_string())?;
    } else {
        let mut entry = VaultEntry::new(
            input.title,
            input.username,
            SecretString::new(input.password),
            url,
            notes,
            category,
        )
        .map_err(|e| e.to_string())?;
        entry.set_totp_secret(totp_secret);
        entry.set_card(card);
        entry.set_custom_fields(custom_fields);
        session.add_entry(entry).map_err(|e| e.to_string())?;
    }

    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned.".to_owned())?;
    Ok(build_snapshot(session, &cfg))
}

/// Toggles the favorite flag on an entry.
#[tauri::command]
pub fn toggle_favorite(state: State<'_, AppState>, id: String) -> Result<VaultSnapshot, String> {
    let entry_id = parse_entry_id(&id)?;
    let mut guard = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned.".to_owned())?;
    let session = guard
        .as_mut()
        .ok_or_else(|| "Vault is locked.".to_owned())?;
    session
        .toggle_favorite(entry_id)
        .map_err(|e| e.to_string())?;
    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned.".to_owned())?;
    Ok(build_snapshot(session, &cfg))
}

/// Marks an entry as used right now (`last_used_at`).
#[tauri::command]
pub fn mark_entry_used(state: State<'_, AppState>, id: String) -> Result<VaultSnapshot, String> {
    let entry_id = parse_entry_id(&id)?;
    let mut guard = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned.".to_owned())?;
    let session = guard
        .as_mut()
        .ok_or_else(|| "Vault is locked.".to_owned())?;
    session
        .mark_entry_used(entry_id)
        .map_err(|e| e.to_string())?;
    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned.".to_owned())?;
    Ok(build_snapshot(session, &cfg))
}

/// Moves an entry into the 30-day Recycle Bin.
#[tauri::command]
pub fn move_to_trash(state: State<'_, AppState>, id: String) -> Result<VaultSnapshot, String> {
    let entry_id = parse_entry_id(&id)?;
    let mut guard = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned.".to_owned())?;
    let session = guard
        .as_mut()
        .ok_or_else(|| "Vault is locked.".to_owned())?;
    session.move_to_trash(entry_id).map_err(|e| e.to_string())?;
    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned.".to_owned())?;
    Ok(build_snapshot(session, &cfg))
}

/// Restores a soft-deleted entry from the Recycle Bin.
#[tauri::command]
pub fn restore_from_trash(state: State<'_, AppState>, id: String) -> Result<VaultSnapshot, String> {
    let entry_id = parse_entry_id(&id)?;
    let mut guard = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned.".to_owned())?;
    let session = guard
        .as_mut()
        .ok_or_else(|| "Vault is locked.".to_owned())?;
    session
        .restore_from_trash(entry_id)
        .map_err(|e| e.to_string())?;
    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned.".to_owned())?;
    Ok(build_snapshot(session, &cfg))
}

/// Permanently deletes an entry from the vault.
#[tauri::command]
pub fn permanent_delete_entry(
    state: State<'_, AppState>,
    id: String,
) -> Result<VaultSnapshot, String> {
    let entry_id = parse_entry_id(&id)?;
    let mut guard = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned.".to_owned())?;
    let session = guard
        .as_mut()
        .ok_or_else(|| "Vault is locked.".to_owned())?;
    session.remove_entry(entry_id).map_err(|e| e.to_string())?;
    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned.".to_owned())?;
    Ok(build_snapshot(session, &cfg))
}

/// Permanently erases all entries currently in the Recycle Bin.
#[tauri::command]
pub fn empty_trash(state: State<'_, AppState>) -> Result<EmptyTrashResultDto, String> {
    let mut guard = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned.".to_owned())?;
    let session = guard
        .as_mut()
        .ok_or_else(|| "Vault is locked.".to_owned())?;
    let erased = session.empty_trash().map_err(|e| e.to_string())?;
    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned.".to_owned())?;
    Ok(EmptyTrashResultDto {
        erased,
        snapshot: build_snapshot(session, &cfg),
    })
}

/// Computes the live 6-digit TOTP 2FA code for an entry.
#[tauri::command]
pub fn get_entry_totp(state: State<'_, AppState>, id: String) -> Result<Option<TotpDto>, String> {
    let entry_id = parse_entry_id(&id)?;
    let guard = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned.".to_owned())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "Vault is locked.".to_owned())?;
    let Some(secret) = session
        .vault()
        .get_entry(entry_id)
        .and_then(VaultEntry::totp_secret)
    else {
        return Ok(None);
    };
    let totp = current_totp(secret.expose()).map_err(|e| e.to_string())?;
    Ok(Some(TotpDto {
        code: totp.code,
        remaining_seconds: totp.remaining_seconds,
    }))
}

/// Generates a CSPRNG password with the requested character policy.
#[tauri::command]
pub fn generate_password_cmd(input: GeneratorInput) -> Result<GeneratedPasswordDto, String> {
    let cfg = PasswordGeneratorConfig {
        length: input.length.clamp(8, 64),
        uppercase: input.uppercase,
        lowercase: input.lowercase,
        digits: input.digits,
        symbols: input.symbols,
        exclude_ambiguous: input.exclude_ambiguous,
    };
    let secret = generate_password(&cfg).map_err(|e| e.to_string())?;
    let password = secret.expose().to_owned();
    let strength = estimate_strength(&password).to_string();
    Ok(GeneratedPasswordDto { password, strength })
}

/// Copies `value` to the OS clipboard and optionally marks `entry_id` as used.
#[tauri::command]
pub fn copy_to_clipboard(
    state: State<'_, AppState>,
    value: String,
    is_secret: bool,
    entry_id: Option<String>,
) -> Result<Option<VaultSnapshot>, String> {
    Clipboard::new()
        .and_then(|mut cb| cb.set_text(value.clone()))
        .map_err(|e| format!("Clipboard error: {e}"))?;

    if is_secret {
        if let Ok(mut copied) = state.last_copied_secret.lock() {
            *copied = Some(SecretString::new(value));
        }
    }

    if let Some(id_str) = entry_id {
        if let Ok(eid) = parse_entry_id(&id_str) {
            let mut guard = state
                .session
                .lock()
                .map_err(|_| "Session lock poisoned.".to_owned())?;
            if let Some(session) = guard.as_mut() {
                let _ = session.mark_entry_used(eid);
                let cfg = state
                    .config
                    .lock()
                    .map_err(|_| "Config lock poisoned.".to_owned())?;
                return Ok(Some(build_snapshot(session, &cfg)));
            }
        }
    }

    Ok(None)
}

/// Clears the OS clipboard if it still contains the last copied secret.
#[tauri::command]
pub fn clear_clipboard_if_matches(state: State<'_, AppState>) -> Result<bool, String> {
    let secret = {
        let mut guard = state
            .last_copied_secret
            .lock()
            .map_err(|_| "Clipboard lock poisoned.".to_owned())?;
        guard.take()
    };

    if let Some(secret) = secret {
        if let Ok(mut cb) = Clipboard::new() {
            if let Ok(current) = cb.get_text() {
                if current == secret.expose() {
                    let _ = cb.set_text(String::new());
                    return Ok(true);
                }
            }
        }
    }
    Ok(false)
}

/// Opens a native file dialog to pick an existing or new `.mypass` vault file.
#[tauri::command]
pub fn pick_vault_file(
    state: State<'_, AppState>,
    create_mode: bool,
) -> Result<Option<BootstrapState>, String> {
    let dialog = FileDialog::new()
        .add_filter("MyPass Vault", &["mypass"])
        .set_title(if create_mode {
            "Create New MyPass Vault"
        } else {
            "Open MyPass Vault"
        });
    let picked = if create_mode {
        dialog.set_file_name("personal.mypass").save_file()
    } else {
        dialog.pick_file()
    };

    let Some(path) = picked else {
        return Ok(None);
    };
    switch_to_vault(&state, path).map(Some)
}

/// Switches the active vault to `path` and locks any open session.
#[tauri::command]
pub fn switch_vault_path(
    state: State<'_, AppState>,
    path: String,
) -> Result<BootstrapState, String> {
    switch_to_vault(&state, PathBuf::from(path))
}

fn switch_to_vault(state: &State<'_, AppState>, path: PathBuf) -> Result<BootstrapState, String> {
    {
        let mut guard = state
            .session
            .lock()
            .map_err(|_| "Session lock poisoned.".to_owned())?;
        if let Some(session) = guard.take() {
            let _ = session.lock();
        }
    }
    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned.".to_owned())?;
    cfg.record_vault(&path);
    Ok(build_bootstrap(false, &cfg))
}

/// Imports credentials from a Google Chrome / Edge / Brave CSV file via native file picker.
#[tauri::command]
pub fn import_chrome_csv(state: State<'_, AppState>) -> Result<Option<CsvImportResultDto>, String> {
    let Some(path) = FileDialog::new()
        .set_title("Import Passwords from Google Chrome CSV")
        .add_filter("CSV Files", &["csv"])
        .pick_file()
    else {
        return Ok(None);
    };

    let mut raw =
        std::fs::read_to_string(&path).map_err(|e| format!("Could not read CSV file: {e}"))?;

    let mut guard = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned.".to_owned())?;
    let session = guard
        .as_mut()
        .ok_or_else(|| "Vault is locked.".to_owned())?;

    let res = session.import_google_csv(&raw);
    raw.zeroize();
    let summary = res.map_err(|e| e.to_string())?;

    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned.".to_owned())?;
    Ok(Some(CsvImportResultDto {
        imported: summary.imported,
        skipped_duplicates: summary.skipped_duplicates,
        skipped_invalid: summary.skipped_invalid,
        snapshot: build_snapshot(session, &cfg),
    }))
}

/// Exports active credentials to a Google Chrome-compatible CSV file via native save picker.
#[tauri::command]
pub fn export_chrome_csv(state: State<'_, AppState>) -> Result<Option<CsvExportResultDto>, String> {
    let Some(path) = FileDialog::new()
        .set_title("Export Passwords to Google Chrome CSV")
        .set_file_name("mypass-passwords.csv")
        .add_filter("CSV Files", &["csv"])
        .save_file()
    else {
        return Ok(None);
    };

    let guard = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned.".to_owned())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "Vault is locked.".to_owned())?;

    let (csv_buf, exported) = export_google_csv(session.vault());
    std::fs::write(&path, csv_buf.as_bytes()).map_err(|e| format!("Export failed: {e}"))?;

    Ok(Some(CsvExportResultDto {
        exported,
        filename: file_label(&path),
    }))
}

/// Rotates the vault master password with a fresh Argon2id salt and resets any stale passkey.
#[tauri::command]
pub fn change_master_password(
    state: State<'_, AppState>,
    mut current: String,
    mut next: String,
) -> Result<bool, String> {
    let cur_sec = SecretString::new(&current);
    let next_sec = SecretString::new(&next);
    current.zeroize();
    next.zeroize();

    let mut guard = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned.".to_owned())?;
    let session = guard
        .as_mut()
        .ok_or_else(|| "Vault is locked.".to_owned())?;
    session
        .change_master_password(&cur_sec, &next_sec)
        .map_err(|e| e.to_string())?;

    let path = session.storage().path().to_path_buf();
    let had_passkey = passkey::is_enrolled(&path);
    if had_passkey {
        passkey::disable(&path);
    }
    Ok(had_passkey)
}

/// Verifies `master_password` against the active vault and enrolls Windows Hello / Passkey unlock.
#[tauri::command]
pub fn enable_passkey(
    state: State<'_, AppState>,
    mut master_password: String,
) -> Result<BootstrapState, String> {
    let path = {
        let cfg = state
            .config
            .lock()
            .map_err(|_| "Config lock poisoned.".to_owned())?;
        cfg.last_vault_path.clone()
    };

    let secret = SecretString::new(&master_password);
    master_password.zeroize();

    let verified = VaultSession::unlock(AtomicFileStorage::new(&path), &secret)
        .map_err(|_| "Incorrect master password — Windows Hello not enabled.".to_owned())?;
    let _ = verified.lock();

    passkey::enroll(&path, &secret)?;

    let unlocked = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned.".to_owned())?
        .is_some();
    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned.".to_owned())?;
    Ok(build_bootstrap(unlocked, &cfg))
}

/// Disables Windows Hello / Passkey unlock for the active vault.
#[tauri::command]
pub fn disable_passkey(state: State<'_, AppState>) -> Result<BootstrapState, String> {
    let cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned.".to_owned())?;
    passkey::disable(&cfg.last_vault_path);
    let unlocked = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned.".to_owned())?
        .is_some();
    Ok(build_bootstrap(unlocked, &cfg))
}

/// Updates UI preferences (`dark_mode`, `accent`, banners) and persists `config.json`.
#[tauri::command]
pub fn update_preferences(
    state: State<'_, AppState>,
    input: PreferencesInput,
) -> Result<BootstrapState, String> {
    let mut cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock poisoned.".to_owned())?;
    if let Some(dark) = input.dark_mode {
        cfg.dark_mode = dark;
    }
    if let Some(accent) = input.accent {
        cfg.accent = accent;
    }
    if let Some(banner) = input.show_welcome_banner {
        cfg.show_welcome_banner = banner;
    }
    if let Some(dismiss) = input.dismiss_extension_guide {
        cfg.dismiss_extension_guide = dismiss;
    }
    cfg.save();

    let unlocked = state
        .session
        .lock()
        .map_err(|_| "Session lock poisoned.".to_owned())?
        .is_some();
    Ok(build_bootstrap(unlocked, &cfg))
}

/// Registers the local `mypass-host` native messaging bridge for Chrome, Edge, and Brave.
#[tauri::command]
pub fn connect_browser_bridge(extension_id: String) -> Result<BridgeStatus, String> {
    browser_bridge::register_native_host(&extension_id)
}

/// Opens the bundled `extensions/mypass-browser` folder in the OS file explorer.
#[tauri::command]
pub fn open_extension_folder() -> Result<(), String> {
    let status = browser_bridge::check_status();
    let dir = status
        .extension_dir
        .ok_or_else(|| "Could not locate extensions/mypass-browser folder.".to_owned())?;
    if browser_bridge::open_folder(Path::new(&dir)) {
        Ok(())
    } else {
        Err("Could not open extension folder.".to_owned())
    }
}

/// Opens an `http://` or `https://` URL in the user's default browser.
#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    let target = if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        trimmed.to_owned()
    } else {
        format!("https://{trimmed}")
    };

    #[cfg(target_os = "windows")]
    let ok = Command::new("cmd")
        .args(["/C", "start", "", &target])
        .spawn()
        .is_ok();
    #[cfg(target_os = "macos")]
    let ok = Command::new("open").arg(&target).spawn().is_ok();
    #[cfg(all(unix, not(target_os = "macos")))]
    let ok = Command::new("xdg-open").arg(&target).spawn().is_ok();

    if ok {
        Ok(())
    } else {
        Err("Could not launch default browser.".to_owned())
    }
}
