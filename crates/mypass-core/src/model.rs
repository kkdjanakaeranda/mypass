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

    /// Updates mutable fields of the entry and refreshes `updated_at`.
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

        self.title = title;
        username.into().trim().clone_into(&mut self.username);
        self.password = password;
        self.url = normalize_optional(url);
        self.notes = notes.filter(|n| !n.is_empty());
        self.category = category;
        self.updated_at = current_unix_timestamp();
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

    /// Filters entries by optional category and search query, sorting favorites first
    /// and then alphabetically by title.
    #[must_use]
    pub fn search(&self, query: &str, category: Option<Category>) -> Vec<&VaultEntry> {
        let mut results: Vec<&VaultEntry> = self
            .entries
            .iter()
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

fn current_unix_timestamp() -> u64 {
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

        Ok(())
    }
}
