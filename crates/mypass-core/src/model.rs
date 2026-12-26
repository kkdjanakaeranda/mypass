//! Domain models for `MyPass` credential storage.
//!
//! Demonstrates Rust Newtypes, ownership, `ZeroizeOnDrop`, custom redacted
//! `Debug` implementations, enums, and iterator-based querying.

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::error::{VaultError, VaultResult};

/// Strongly-typed unique identifier for a [`VaultEntry`].
///
/// Wraps [`Uuid`] so entry IDs cannot be confused with arbitrary strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EntryId(Uuid);

impl EntryId {
    /// Generates a new random v4 [`EntryId`].
    #[must_use]
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for EntryId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for EntryId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Sensitive string wrapper that scrubs its buffer from memory on drop and
/// redacts itself in `Debug` output.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct SecretString(String);

impl SecretString {
    /// Creates a new [`SecretString`] from any string-like value.
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Returns a borrowed view of the underlying secret string.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// Returns `true` if the secret string is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns the byte length of the secret string.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

/// Logical category for organizing vault entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Category {
    /// Standard website or app login credentials.
    #[default]
    Login,
    /// Banking, cards, or financial accounts.
    Finance,
    /// Work-related credentials.
    Work,
    /// Personal accounts.
    Personal,
    /// Secure text notes.
    Notes,
}

impl Category {
    /// Returns all supported categories in display order.
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &[
            Self::Login,
            Self::Finance,
            Self::Work,
            Self::Personal,
            Self::Notes,
        ]
    }
}

impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Login => "Login",
            Self::Finance => "Finance",
            Self::Work => "Work",
            Self::Personal => "Personal",
            Self::Notes => "Notes",
        };
        f.write_str(label)
    }
}

/// Number of days deleted entries remain in the Recycle Bin before permanent purge.
pub const TRASH_RETENTION_DAYS: u64 = 30;

/// Retention duration in seconds (`30` days).
pub const TRASH_RETENTION_SECS: u64 = TRASH_RETENTION_DAYS * 24 * 60 * 60;

/// Maximum number of previous passwords retained per entry (newest first).
pub const MAX_PASSWORD_HISTORY: usize = 10;

/// A previously used password archived automatically when an entry's password changes.
///
/// The inner password is encrypted inside the `.mypass` vault, zeroized on drop,
/// and redacted in [`fmt::Debug`].
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct PasswordHistoryItem {
    password: SecretString,
    #[zeroize(skip)]
    changed_at: u64,
}

impl fmt::Debug for PasswordHistoryItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PasswordHistoryItem")
            .field("password", &"[REDACTED]")
            .field("changed_at", &self.changed_at)
            .finish()
    }
}

impl PasswordHistoryItem {
    /// Returns a reference to the archived secret password.
    #[must_use]
    pub const fn password(&self) -> &SecretString {
        &self.password
    }

    /// Returns the Unix timestamp (seconds) when this password was replaced.
    #[must_use]
    pub const fn changed_at(&self) -> u64 {
        self.changed_at
    }
}

/// Encrypted payment card metadata attached to a [`VaultEntry`] (e.g. `Category::Finance`).
///
/// Card number and CVV are stored as [`SecretString`], zeroized on drop,
/// and redacted in [`fmt::Debug`].
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct CardDetails {
    cardholder_name: String,
    card_number: SecretString,
    expiry: String,
    cvv: SecretString,
}

impl fmt::Debug for CardDetails {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CardDetails")
            .field("cardholder_name", &self.cardholder_name)
            .field("card_number", &"[REDACTED]")
            .field("expiry", &self.expiry)
            .field("cvv", &"[REDACTED]")
            .finish()
    }
}

impl CardDetails {
    /// Creates a [`CardDetails`] if at least one field is non-empty after trimming.
    #[must_use]
    pub fn new(
        cardholder_name: impl Into<String>,
        card_number: &SecretString,
        expiry: impl Into<String>,
        cvv: &SecretString,
    ) -> Option<Self> {
        let cardholder_name = cardholder_name.into().trim().to_owned();
        let expiry = expiry.into().trim().to_owned();
        if cardholder_name.is_empty()
            && card_number.expose().trim().is_empty()
            && expiry.is_empty()
            && cvv.expose().trim().is_empty()
        {
            return None;
        }
        Some(Self {
            cardholder_name,
            card_number: SecretString::new(card_number.expose().trim()),
            expiry,
            cvv: SecretString::new(cvv.expose().trim()),
        })
    }

    /// Returns the cardholder name.
    #[must_use]
    pub fn cardholder_name(&self) -> &str {
        &self.cardholder_name
    }

    /// Returns a reference to the secret card number.
    #[must_use]
    pub const fn card_number(&self) -> &SecretString {
        &self.card_number
    }

    /// Returns the card expiry string (e.g. `08/29`).
    #[must_use]
    pub fn expiry(&self) -> &str {
        &self.expiry
    }

    /// Returns a reference to the secret card CVV/security code.
    #[must_use]
    pub const fn cvv(&self) -> &SecretString {
        &self.cvv
    }
}

/// Encrypted user-defined key/value field attached to a [`VaultEntry`].
///
/// The value is stored as a [`SecretString`], zeroized on drop, and redacted in [`fmt::Debug`].
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct CustomField {
    label: String,
    value: SecretString,
    #[zeroize(skip)]
    #[serde(default)]
    concealed: bool,
}

impl fmt::Debug for CustomField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CustomField")
            .field("label", &self.label)
            .field("value", &"[REDACTED]")
            .field("concealed", &self.concealed)
            .finish()
    }
}

impl CustomField {
    /// Creates a [`CustomField`] if `label` is non-empty after trimming.
    #[must_use]
    pub fn new(label: impl Into<String>, value: SecretString, concealed: bool) -> Option<Self> {
        let label = label.into().trim().to_owned();
        if label.is_empty() {
            return None;
        }
        Some(Self {
            label,
            value,
            concealed,
        })
    }

    /// Returns the custom field label (e.g. `"Recovery Code"` or `"Bank PIN"`).
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Returns a reference to the secret custom field value.
    #[must_use]
    pub const fn value(&self) -> &SecretString {
        &self.value
    }

    /// Returns `true` if the field should be masked by default in the UI.
    #[must_use]
    pub const fn is_concealed(&self) -> bool {
        self.concealed
    }
}

/// A single credential entry stored inside a [`Vault`].
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct VaultEntry {
    #[zeroize(skip)]
    id: EntryId,
    title: String,
    username: String,
    password: SecretString,
    url: Option<String>,
    notes: Option<SecretString>,
    #[serde(default)]
    totp_secret: Option<SecretString>,
    #[zeroize(skip)]
    category: Category,
    #[zeroize(skip)]
    #[serde(default)]
    favorite: bool,
    #[zeroize(skip)]
    created_at: u64,
    #[zeroize(skip)]
    updated_at: u64,
    #[zeroize(skip)]
    #[serde(default)]
    last_used_at: Option<u64>,
    #[zeroize(skip)]
    #[serde(default)]
    deleted_at: Option<u64>,
    #[serde(default)]
    password_history: Vec<PasswordHistoryItem>,
    #[serde(default)]
    card: Option<CardDetails>,
    #[serde(default)]
    custom_fields: Vec<CustomField>,
}

impl fmt::Debug for VaultEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VaultEntry")
            .field("id", &self.id)
            .field("title", &self.title)
            .field("username", &self.username)
            .field("password", &"[REDACTED]")
            .field("url", &self.url)
            .field("notes", &self.notes.as_ref().map(|_| "[REDACTED]"))
            .field(
                "totp_secret",
                &self.totp_secret.as_ref().map(|_| "[REDACTED]"),
            )
            .field("category", &self.category)
            .field("favorite", &self.favorite)
            .field("created_at", &self.created_at)
            .field("updated_at", &self.updated_at)
            .field("last_used_at", &self.last_used_at)
            .field("deleted_at", &self.deleted_at)
            .field("password_history_len", &self.password_history.len())
            .field("has_card", &self.card.is_some())
            .field("custom_fields_len", &self.custom_fields.len())
            .finish()
    }
}

impl VaultEntry {
    /// Creates a validated [`VaultEntry`].
    ///
    /// # Errors
    /// Returns [`VaultError::Validation`] if `title` is blank after trimming.
    pub fn new(
        title: impl Into<String>,
        username: impl Into<String>,
        password: SecretString,
        url: Option<String>,
        notes: Option<SecretString>,
        category: Category,
    ) -> VaultResult<Self> {
        let title = title.into().trim().to_owned();
        if title.is_empty() {
            return Err(VaultError::Validation(
                "entry title cannot be empty".to_owned(),
            ));
        }

        let now = current_unix_timestamp();
        Ok(Self {
            id: EntryId::new(),
            title,
            username: username.into().trim().to_owned(),
            password,
            url: normalize_optional(url),
            notes: notes.filter(|n| !n.is_empty()),
            totp_secret: None,
            category,
            favorite: false,
            created_at: now,
            updated_at: now,
            last_used_at: None,
            deleted_at: None,
            password_history: Vec::new(),
            card: None,
            custom_fields: Vec::new(),
        })
    }

    /// Returns the entry's unique identifier.
    #[must_use]
    pub const fn id(&self) -> EntryId {
        self.id
    }

    /// Returns the entry title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns the entry username or email.
    #[must_use]
    pub fn username(&self) -> &str {
        &self.username
    }

    /// Returns a reference to the secret password.
    #[must_use]
    pub const fn password(&self) -> &SecretString {
        &self.password
    }

    /// Returns the optional URL.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// Returns the optional secret notes.
    #[must_use]
    pub const fn notes(&self) -> Option<&SecretString> {
        self.notes.as_ref()
    }

    /// Returns the optional Base32 TOTP 2FA secret.
    #[must_use]
    pub const fn totp_secret(&self) -> Option<&SecretString> {
        self.totp_secret.as_ref()
    }

    /// Sets or clears the optional Base32 TOTP 2FA secret.
    pub fn set_totp_secret(&mut self, secret: Option<SecretString>) {
        self.totp_secret = secret.filter(|s| !s.is_empty());
        self.updated_at = current_unix_timestamp();
    }

    /// Returns the entry category.
    #[must_use]
    pub const fn category(&self) -> Category {
        self.category
    }

    /// Returns `true` if the entry is marked as a favorite.
    #[must_use]
    pub const fn is_favorite(&self) -> bool {
        self.favorite
    }

    /// Toggles the favorite flag and refreshes `updated_at`.
    pub fn toggle_favorite(&mut self) {
        self.favorite = !self.favorite;
        self.updated_at = current_unix_timestamp();
    }

    /// Returns the creation timestamp (Unix seconds).
    #[must_use]
    pub const fn created_at(&self) -> u64 {
        self.created_at
    }

    /// Returns the last-updated timestamp (Unix seconds).
    #[must_use]
    pub const fn updated_at(&self) -> u64 {
        self.updated_at
    }

    /// Returns the last-used timestamp (Unix seconds), or `None` if never used.
    #[must_use]
    pub const fn last_used_at(&self) -> Option<u64> {
        self.last_used_at
    }

    /// Records that this entry was just used (copied, revealed, or autofilled).
    ///
    /// Does not alter `updated_at`, which tracks credential edits.
    pub fn mark_used(&mut self) {
        self.last_used_at = Some(current_unix_timestamp());
    }

    /// Returns the Unix timestamp when this entry was moved to the Recycle Bin, if trashed.
    #[must_use]
    pub const fn deleted_at(&self) -> Option<u64> {
        self.deleted_at
    }

    /// Returns `true` if this entry is currently in the Recycle Bin.
    #[must_use]
    pub const fn is_trashed(&self) -> bool {
        self.deleted_at.is_some()
    }

    /// Returns the whole days remaining before this trashed entry is permanently purged.
    #[must_use]
    pub const fn days_remaining_in_trash(&self, now_unix: u64) -> Option<u64> {
        let Some(deleted_at) = self.deleted_at else {
            return None;
        };
        let elapsed = now_unix.saturating_sub(deleted_at);
        let remaining_secs = TRASH_RETENTION_SECS.saturating_sub(elapsed);
        // Round up partial days so freshly deleted items show "30 days left".
        Some(remaining_secs.div_ceil(24 * 60 * 60))
    }

    /// Moves this entry into the 30-day Recycle Bin.
    pub fn move_to_trash(&mut self) {
        self.deleted_at = Some(current_unix_timestamp());
    }

    /// Moves this entry into the Recycle Bin at an explicit timestamp (used in tests).
    #[cfg(test)]
    pub(crate) fn move_to_trash_at(&mut self, timestamp: u64) {
        self.deleted_at = Some(timestamp);
    }

    /// Restores this entry from the Recycle Bin back into the active vault.
    pub fn restore_from_trash(&mut self) {
        self.deleted_at = None;
        self.updated_at = current_unix_timestamp();
    }

    /// Returns the archived previous passwords for this entry (newest first).
    #[must_use]
    pub fn password_history(&self) -> &[PasswordHistoryItem] {
        &self.password_history
    }

    /// Returns the optional encrypted payment card details attached to this entry.
    #[must_use]
    pub const fn card(&self) -> Option<&CardDetails> {
        self.card.as_ref()
    }

    /// Sets or clears the encrypted payment card details for this entry.
    pub fn set_card(&mut self, card: Option<CardDetails>) {
        self.card = card;
        self.updated_at = current_unix_timestamp();
    }

    /// Returns the custom key/value fields attached to this entry.
    #[must_use]
    pub fn custom_fields(&self) -> &[CustomField] {
        &self.custom_fields
    }

    /// Replaces the custom key/value fields for this entry.
    pub fn set_custom_fields(&mut self, fields: Vec<CustomField>) {
        self.custom_fields = fields;
        self.updated_at = current_unix_timestamp();
    }

    /// Updates mutable fields of the entry and refreshes `updated_at`.
    ///
    /// When a non-empty password changes, the previous password is automatically
    /// archived in `password_history` (capped at [`MAX_PASSWORD_HISTORY`]).
    ///
    /// # Errors
    /// Returns [`VaultError::Validation`] if `title` is blank after trimming.
    pub fn update(
        &mut self,
        title: impl Into<String>,
        username: impl Into<String>,
        password: SecretString,
        url: Option<String>,
        notes: Option<SecretString>,
        category: Category,
    ) -> VaultResult<()> {
        let title = title.into().trim().to_owned();
        if title.is_empty() {
            return Err(VaultError::Validation(
                "entry title cannot be empty".to_owned(),
            ));
        }

        let now = current_unix_timestamp();
        if !self.password.is_empty() && self.password.expose() != password.expose() {
            let previous = std::mem::replace(&mut self.password, password);
            self.password_history.insert(
                0,
                PasswordHistoryItem {
                    password: previous,
                    changed_at: now,
                },
            );
            self.password_history.truncate(MAX_PASSWORD_HISTORY);
        } else {
            self.password = password;
        }

        self.title = title;
        username.into().trim().clone_into(&mut self.username);
        self.url = normalize_optional(url);
        self.notes = notes.filter(|n| !n.is_empty());
        self.category = category;
        self.updated_at = now;
        Ok(())
    }

    /// Returns `true` if `query` matches title, username, or URL (case-insensitive).
    #[must_use]
    pub fn matches_query(&self, query: &str) -> bool {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return true;
        }
        self.title.to_lowercase().contains(&needle)
            || self.username.to_lowercase().contains(&needle)
            || self
                .url
                .as_deref()
                .is_some_and(|u| u.to_lowercase().contains(&needle))
    }
}

/// In-memory decrypted representation of a `MyPass` vault.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct Vault {
    entries: Vec<VaultEntry>,
}

impl Vault {
    /// Creates a new empty [`Vault`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Returns all entries as a slice.
    #[must_use]
    pub fn entries(&self) -> &[VaultEntry] {
        &self.entries
    }

    /// Returns the total number of stored entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the vault contains no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Adds a new entry to the vault and returns its [`EntryId`].
    pub fn add_entry(&mut self, entry: VaultEntry) -> EntryId {
        let id = entry.id();
        self.entries.push(entry);
        id
    }

    /// Finds an entry by its [`EntryId`].
    #[must_use]
    pub fn get_entry(&self, id: EntryId) -> Option<&VaultEntry> {
        self.entries.iter().find(|entry| entry.id() == id)
    }

    /// Finds a mutable reference to an entry by its [`EntryId`].
    #[must_use]
    pub fn get_entry_mut(&mut self, id: EntryId) -> Option<&mut VaultEntry> {
        self.entries.iter_mut().find(|entry| entry.id() == id)
    }

    /// Removes an entry by its [`EntryId`].
    ///
    /// # Errors
    /// Returns [`VaultError::EntryNotFound`] if no matching entry exists.
    pub fn remove_entry(&mut self, id: EntryId) -> VaultResult<VaultEntry> {
        let pos = self
            .entries
            .iter()
            .position(|entry| entry.id() == id)
            .ok_or(VaultError::EntryNotFound)?;
        Ok(self.entries.swap_remove(pos))
    }

    /// Returns all active (non-trashed) entries.
    pub fn active_entries(&self) -> impl Iterator<Item = &VaultEntry> {
        self.entries.iter().filter(|e| !e.is_trashed())
    }

    /// Returns the number of active (non-trashed) entries.
    #[must_use]
    pub fn active_len(&self) -> usize {
        self.active_entries().count()
    }

    /// Returns all trashed entries sorted most-recently-deleted first.
    #[must_use]
    pub fn trashed_entries(&self) -> Vec<&VaultEntry> {
        let mut trashed: Vec<&VaultEntry> =
            self.entries.iter().filter(|e| e.is_trashed()).collect();
        trashed.sort_by_key(|e| std::cmp::Reverse(e.deleted_at().unwrap_or(0)));
        trashed
    }

    /// Returns the number of entries currently in the Recycle Bin.
    #[must_use]
    pub fn trashed_len(&self) -> usize {
        self.entries.iter().filter(|e| e.is_trashed()).count()
    }

    /// Permanently removes all trashed entries older than [`TRASH_RETENTION_SECS`] (30 days).
    ///
    /// Returns the number of expired entries permanently erased.
    pub fn purge_expired_trash(&mut self, now_unix: u64) -> usize {
        let before = self.entries.len();
        self.entries.retain(|entry| {
            entry
                .deleted_at()
                .is_none_or(|deleted_at| now_unix.saturating_sub(deleted_at) < TRASH_RETENTION_SECS)
        });
        before.saturating_sub(self.entries.len())
    }

    /// Permanently removes all entries currently in the Recycle Bin.
    ///
    /// Returns the number of trashed entries erased.
    pub fn empty_trash(&mut self) -> usize {
        let before = self.entries.len();
        self.entries.retain(|entry| !entry.is_trashed());
        before.saturating_sub(self.entries.len())
    }

    /// Filters active (non-trashed) entries by optional category and search query,
    /// sorting favorites first and then alphabetically by title.
    #[must_use]
    pub fn search(&self, query: &str, category: Option<Category>) -> Vec<&VaultEntry> {
        let mut results: Vec<&VaultEntry> = self
            .entries
            .iter()
            .filter(|entry| !entry.is_trashed())
            .filter(|entry| category.is_none_or(|cat| entry.category() == cat))
            .filter(|entry| entry.matches_query(query))
            .collect();

        results.sort_by_key(|a| (!a.is_favorite(), a.title().to_lowercase()));
        results
    }
}

fn normalize_optional(value: Option<String>) -> Option<String> {
    value.and_then(|s| {
        let trimmed = s.trim().to_owned();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    })
}

pub(crate) fn current_unix_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_string_redacts_debug_output() {
        let secret = SecretString::new("SuperSecret123!");
        assert_eq!(format!("{secret:?}"), "[REDACTED]");
        assert_eq!(secret.expose(), "SuperSecret123!");
    }

    #[test]
    fn vault_entry_rejects_empty_title() {
        let res = VaultEntry::new(
            "   ",
            "user@example.com",
            SecretString::new("pass"),
            None,
            None,
            Category::Login,
        );
        assert!(matches!(res, Err(VaultError::Validation(_))));
    }

    #[test]
    fn vault_crud_and_search_work_correctly() -> VaultResult<()> {
        let mut vault = Vault::new();
        let github = VaultEntry::new(
            "GitHub",
            "dev@example.com",
            SecretString::new("gh_secret"),
            Some("https://github.com".to_owned()),
            Some(SecretString::new("2FA enabled")),
            Category::Work,
        )?;
        let bank = VaultEntry::new(
            "Commercial Bank",
            "janaka",
            SecretString::new("bank_secret"),
            None,
            None,
            Category::Finance,
        )?;

        let github_id = vault.add_entry(github);
        let bank_id = vault.add_entry(bank);
        assert_eq!(vault.len(), 2);

        // Debug output on entry must redact password and notes
        let entry_ref = vault
            .get_entry(github_id)
            .ok_or(VaultError::EntryNotFound)?;
        let debug_str = format!("{entry_ref:?}");
        assert!(!debug_str.contains("gh_secret"));
        assert!(!debug_str.contains("2FA enabled"));

        // Search & category filter
        let work_hits = vault.search("github", Some(Category::Work));
        assert_eq!(work_hits.len(), 1);

        let all_sorted = vault.search("", None);
        assert_eq!(
            all_sorted.first().map(|e| e.title()),
            Some("Commercial Bank")
        );

        // Remove
        let removed = vault.remove_entry(bank_id)?;
        assert_eq!(removed.title(), "Commercial Bank");
        assert_eq!(vault.len(), 1);
        assert!(matches!(
            vault.remove_entry(bank_id),
            Err(VaultError::EntryNotFound)
        ));

        Ok(())
    }

    #[test]
    fn last_used_at_tracks_usage_and_deserializes_legacy_entries() -> VaultResult<()> {
        let mut entry = VaultEntry::new(
            "KonX",
            "user@konx.cc",
            SecretString::new("secret"),
            Some("https://konx.cc".to_owned()),
            None,
            Category::Login,
        )?;
        assert_eq!(entry.last_used_at(), None);
        let original_updated = entry.updated_at();

        entry.mark_used();
        assert!(entry
            .last_used_at()
            .is_some_and(|ts| ts >= original_updated));
        assert_eq!(entry.updated_at(), original_updated);

        // Legacy JSON without `last_used_at` must deserialize cleanly as `None`.
        let mut value = serde_json::to_value(&entry)?;
        if let Some(obj) = value.as_object_mut() {
            obj.remove("last_used_at");
        }
        let legacy: VaultEntry = serde_json::from_value(value)?;
        assert_eq!(legacy.last_used_at(), None);
        assert_eq!(legacy.deleted_at(), None);

        Ok(())
    }

    #[test]
    fn recycle_bin_hides_restores_and_purges_after_30_days() -> VaultResult<()> {
        let mut vault = Vault::new();
        let mut recent = VaultEntry::new(
            "Recent Deleted",
            "a@example.com",
            SecretString::new("p1"),
            None,
            None,
            Category::Login,
        )?;
        let mut expired = VaultEntry::new(
            "Expired Deleted",
            "b@example.com",
            SecretString::new("p2"),
            None,
            None,
            Category::Login,
        )?;
        let active = VaultEntry::new(
            "Active Entry",
            "c@example.com",
            SecretString::new("p3"),
            None,
            None,
            Category::Login,
        )?;

        let now = 2_000_000_000_u64;
        recent.move_to_trash_at(now - 5 * 24 * 60 * 60); // 5 days ago -> 25 days left
        expired.move_to_trash_at(now - TRASH_RETENTION_SECS - 1); // > 30 days ago

        assert_eq!(recent.days_remaining_in_trash(now), Some(25));
        assert_eq!(expired.days_remaining_in_trash(now), Some(0));

        let recent_id = vault.add_entry(recent);
        vault.add_entry(expired);
        vault.add_entry(active);

        // Search excludes trashed items
        assert_eq!(vault.search("", None).len(), 1);
        assert_eq!(vault.active_len(), 1);
        assert_eq!(vault.trashed_len(), 2);

        // Auto-purge removes only the >30-day item
        let purged = vault.purge_expired_trash(now);
        assert_eq!(purged, 1);
        assert_eq!(vault.trashed_len(), 1);

        // Restore brings it back to active search
        let entry = vault
            .get_entry_mut(recent_id)
            .ok_or(VaultError::EntryNotFound)?;
        entry.restore_from_trash();
        assert_eq!(vault.active_len(), 2);
        assert_eq!(vault.trashed_len(), 0);

        Ok(())
    }

    #[test]
    fn password_history_records_changes_caps_at_limit_and_redacts_debug() -> VaultResult<()> {
        let mut entry = VaultEntry::new(
            "GitHub",
            "dev@example.com",
            SecretString::new("initial-secret-0"),
            None,
            None,
            Category::Work,
        )?;
        assert_eq!(entry.password_history(), []);

        // Editing title without changing password must not add history
        entry.update(
            "GitHub Work",
            "dev@example.com",
            SecretString::new("initial-secret-0"),
            None,
            None,
            Category::Work,
        )?;
        assert_eq!(entry.password_history(), []);

        // Rotate password 12 times -> history must cap at MAX_PASSWORD_HISTORY (10), newest first
        for i in 1..=12_u32 {
            entry.update(
                "GitHub Work",
                "dev@example.com",
                SecretString::new(format!("rotated-secret-{i}")),
                None,
                None,
                Category::Work,
            )?;
        }

        assert_eq!(entry.password().expose(), "rotated-secret-12");
        assert_eq!(entry.password_history().len(), MAX_PASSWORD_HISTORY);
        assert_eq!(
            entry
                .password_history()
                .first()
                .map(|h| h.password().expose()),
            Some("rotated-secret-11")
        );
        assert_eq!(
            entry
                .password_history()
                .last()
                .map(|h| h.password().expose()),
            Some("rotated-secret-2")
        );

        // Debug output must never leak any historical password
        let debug_str = format!("{entry:?}");
        assert!(!debug_str.contains("rotated-secret-"));
        assert!(!debug_str.contains("initial-secret-0"));
        if let Some(first) = entry.password_history().first() {
            let item_dbg = format!("{first:?}");
            assert!(item_dbg.contains("[REDACTED]"));
            assert!(!item_dbg.contains("rotated-secret-11"));
        }

        // Legacy JSON without `password_history` must still deserialize cleanly
        let mut value = serde_json::to_value(&entry)?;
        if let Some(obj) = value.as_object_mut() {
            obj.remove("password_history");
        }
        let legacy: VaultEntry = serde_json::from_value(value)?;
        assert_eq!(legacy.password_history(), []);

        Ok(())
    }

    #[test]
    fn card_details_and_custom_fields_redact_debug_and_roundtrip() -> VaultResult<()> {
        // Blank card returns None
        assert_eq!(
            CardDetails::new("  ", &SecretString::new(""), " ", &SecretString::new("")),
            None
        );

        let card = CardDetails::new(
            "Alex Morgan",
            &SecretString::new("4242 4242 4242 4242"),
            "08/29",
            &SecretString::new("987"),
        )
        .ok_or_else(|| VaultError::Validation("card expected".to_owned()))?;

        let card_dbg = format!("{card:?}");
        assert!(card_dbg.contains("Alex Morgan"));
        assert!(!card_dbg.contains("4242"));
        assert!(!card_dbg.contains("987"));

        let field = CustomField::new("Recovery PIN", SecretString::new("739104"), true)
            .ok_or_else(|| VaultError::Validation("field expected".to_owned()))?;
        let field_dbg = format!("{field:?}");
        assert!(field_dbg.contains("Recovery PIN"));
        assert!(!field_dbg.contains("739104"));

        let mut entry = VaultEntry::new(
            "Visa Platinum",
            "",
            SecretString::new(""),
            None,
            None,
            Category::Finance,
        )?;
        entry.set_card(Some(card));
        entry.set_custom_fields(vec![field]);

        let entry_dbg = format!("{entry:?}");
        assert!(!entry_dbg.contains("4242"));
        assert!(!entry_dbg.contains("739104"));

        // JSON roundtrip & backwards compatibility
        let json = serde_json::to_value(&entry)?;
        let decoded: VaultEntry = serde_json::from_value(json)?;
        assert_eq!(decoded.card().map(CardDetails::expiry), Some("08/29"));
        assert_eq!(decoded.custom_fields().len(), 1);

        Ok(())
    }
}
