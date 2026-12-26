//! Vault session lifecycle and type-state management.
//!
//! Demonstrates Rust ownership semantics: locking a [`VaultSession`] consumes
//! `self` by value, guaranteeing decrypted state is zeroized and cannot be
//! accessed after lock.

use std::time::SystemTime;

use crate::crypto::{
    derive_key, open_vault, open_vault_with_key, seal_vault, seal_vault_with_key, KdfParams,
    MasterKey, VaultHeader,
};
use crate::csv_io::{is_duplicate_entry, parse_google_csv, CsvImportSummary};
use crate::error::{VaultError, VaultResult};
use crate::model::{
    current_unix_timestamp, CardDetails, Category, CustomField, EntryId, SecretString, Vault,
    VaultEntry,
};
use crate::storage::VaultStorage;

/// Parameter object for updating an existing [`VaultEntry`].
#[derive(Debug, Clone)]
pub struct EntryUpdate {
    /// Updated entry title.
    pub title: String,
    /// Updated username or email.
    pub username: String,
    /// Updated secret password.
    pub password: SecretString,
    /// Updated optional URL.
    pub url: Option<String>,
    /// Updated optional secret notes.
    pub notes: Option<SecretString>,
    /// Updated optional Base32 TOTP secret.
    pub totp_secret: Option<SecretString>,
    /// Updated category.
    pub category: Category,
    /// Updated optional payment card details.
    pub card: Option<CardDetails>,
    /// Updated custom key/value fields.
    pub custom_fields: Vec<CustomField>,
}

/// Represents whether a vault session is currently locked or unlocked.
#[derive(Debug)]
pub enum SessionState<S: VaultStorage> {
    /// Vault is locked; no decrypted keys or entries exist in memory.
    Locked(S),
    /// Vault is unlocked and ready for credential operations.
    Unlocked(VaultSession<S>),
}

/// An active, unlocked vault session holding the decrypted [`Vault`] and [`MasterKey`].
///
/// Consuming `self` via [`VaultSession::lock`] drops and zeroizes all secret material.
#[derive(Debug)]
pub struct VaultSession<S: VaultStorage> {
    storage: S,
    vault: Vault,
    header: VaultHeader,
    key: MasterKey,
    last_known_modified: Option<SystemTime>,
}

impl<S: VaultStorage> VaultSession<S> {
    /// Initializes a brand-new encrypted vault at `storage` with `master_password`.
    ///
    /// # Errors
    /// Returns [`VaultError::VaultAlreadyExists`] if a vault already exists, or
    /// [`VaultError::InvalidPassword`] / I/O errors if initialization fails.
    pub fn create_new(
        storage: S,
        master_password: &SecretString,
        kdf: KdfParams,
    ) -> VaultResult<Self> {
        if storage.exists() {
            return Err(VaultError::VaultAlreadyExists);
        }

        let vault = Vault::new();
        let sealed = seal_vault(&vault, master_password, kdf)?;
        let header = VaultHeader::from_bytes(&sealed)?;
        let key = derive_key(master_password, &header.salt, header.kdf)?;

        storage.write_bytes(&sealed)?;
        let last_known_modified = storage.modified_time();

        Ok(Self {
            storage,
            vault,
            header,
            key,
            last_known_modified,
        })
    }

    /// Unlocks an existing vault from `storage` using `master_password`.
    ///
    /// # Errors
    /// Returns [`VaultError::VaultNotFound`] if missing, or
    /// [`VaultError::AuthenticationFailed`] if the password is wrong or data is corrupted.
    pub fn unlock(storage: S, master_password: &SecretString) -> VaultResult<Self> {
        let raw = storage.read_bytes()?;
        let last_known_modified = storage.modified_time();
        let (vault, header, key) = open_vault(&raw, master_password)?;

        let mut session = Self {
            storage,
            vault,
            header,
            key,
            last_known_modified,
        };
        if session.vault.purge_expired_trash(current_unix_timestamp()) > 0 {
            let _ = session.persist();
        }
        Ok(session)
    }

    /// Locks the vault by consuming `self`, zeroizing all decrypted data and keys.
    #[must_use]
    pub fn lock(self) -> S {
        self.storage
    }

    /// Returns a read-only reference to the decrypted [`Vault`].
    #[must_use]
    pub const fn vault(&self) -> &Vault {
        &self.vault
    }

    /// Returns a reference to the backing storage.
    #[must_use]
    pub const fn storage(&self) -> &S {
        &self.storage
    }

    /// Searches entries in the unlocked vault by query and optional category.
    #[must_use]
    pub fn search(&self, query: &str, category: Option<Category>) -> Vec<&VaultEntry> {
        self.vault.search(query, category)
    }

    /// Adds a new entry and atomically persists the re-encrypted vault.
    ///
    /// # Errors
    /// Returns [`VaultError`] if encryption or storage fails.
    pub fn add_entry(&mut self, entry: VaultEntry) -> VaultResult<EntryId> {
        let id = self.vault.add_entry(entry);
        self.persist()?;
        Ok(id)
    }

    /// Updates an existing entry and atomically persists the re-encrypted vault.
    ///
    /// # Errors
    /// Returns [`VaultError::EntryNotFound`] if `id` does not exist, or validation/I/O errors.
    pub fn update_entry(&mut self, id: EntryId, update: EntryUpdate) -> VaultResult<()> {
        let entry = self
            .vault
            .get_entry_mut(id)
            .ok_or(VaultError::EntryNotFound)?;
        entry.update(
            update.title,
            update.username,
            update.password,
            update.url,
            update.notes,
            update.category,
        )?;
        entry.set_totp_secret(update.totp_secret);
        entry.set_card(update.card);
        entry.set_custom_fields(update.custom_fields);
        self.persist()
    }

    /// Permanently removes an entry by [`EntryId`] and atomically persists the re-encrypted vault.
    ///
    /// # Errors
    /// Returns [`VaultError::EntryNotFound`] or storage errors.
    pub fn remove_entry(&mut self, id: EntryId) -> VaultResult<VaultEntry> {
        let removed = self.vault.remove_entry(id)?;
        self.persist()?;
        Ok(removed)
    }

    /// Moves an entry into the 30-day Recycle Bin and atomically persists the vault.
    ///
    /// # Errors
    /// Returns [`VaultError::EntryNotFound`] or storage errors.
    pub fn move_to_trash(&mut self, id: EntryId) -> VaultResult<()> {
        let entry = self
            .vault
            .get_entry_mut(id)
            .ok_or(VaultError::EntryNotFound)?;
        entry.move_to_trash();
        self.persist()
    }

    /// Restores a trashed entry back into the active vault and atomically persists the vault.
    ///
    /// # Errors
    /// Returns [`VaultError::EntryNotFound`] or storage errors.
    pub fn restore_from_trash(&mut self, id: EntryId) -> VaultResult<()> {
        let entry = self
            .vault
            .get_entry_mut(id)
            .ok_or(VaultError::EntryNotFound)?;
        entry.restore_from_trash();
        self.persist()
    }

    /// Permanently deletes all entries currently in the Recycle Bin and persists the vault.
    ///
    /// # Errors
    /// Returns storage or encryption errors if persistence fails.
    pub fn empty_trash(&mut self) -> VaultResult<usize> {
        let count = self.vault.empty_trash();
        if count > 0 {
            self.persist()?;
        }
        Ok(count)
    }

    /// Toggles the favorite status of an entry and atomically persists the vault.
    ///
    /// # Errors
    /// Returns [`VaultError::EntryNotFound`] or storage errors.
    pub fn toggle_favorite(&mut self, id: EntryId) -> VaultResult<bool> {
        let entry = self
            .vault
            .get_entry_mut(id)
            .ok_or(VaultError::EntryNotFound)?;
        entry.toggle_favorite();
        let is_fav = entry.is_favorite();
        self.persist()?;
        Ok(is_fav)
    }

    /// Marks an entry as used right now and atomically persists the re-encrypted vault.
    ///
    /// # Errors
    /// Returns [`VaultError::EntryNotFound`] if `id` does not exist, or storage errors.
    pub fn mark_entry_used(&mut self, id: EntryId) -> VaultResult<u64> {
        let entry = self
            .vault
            .get_entry_mut(id)
            .ok_or(VaultError::EntryNotFound)?;
        entry.mark_used();
        let used_at = entry.last_used_at().unwrap_or(0);
        self.persist()?;
        Ok(used_at)
    }

    /// Verifies `current_password` and rotates the vault to `new_password` with a fresh salt.
    ///
    /// # Errors
    /// Returns [`VaultError::AuthenticationFailed`] if `current_password` is wrong,
    /// or [`VaultError::InvalidPassword`] if `new_password` is empty.
    pub fn change_master_password(
        &mut self,
        current_password: &SecretString,
        new_password: &SecretString,
    ) -> VaultResult<()> {
        let check_key = derive_key(current_password, &self.header.salt, self.header.kdf)?;
        if check_key.as_bytes() != self.key.as_bytes() {
            return Err(VaultError::AuthenticationFailed);
        }

        let sealed = seal_vault(&self.vault, new_password, self.header.kdf)?;
        let new_header = VaultHeader::from_bytes(&sealed)?;
        let new_key = derive_key(new_password, &new_header.salt, new_header.kdf)?;

        self.storage.write_bytes(&sealed)?;
        self.header = new_header;
        self.key = new_key;
        self.last_known_modified = self.storage.modified_time();
        Ok(())
    }

    /// Returns `true` if the underlying vault file was modified externally since last load/save.
    #[must_use]
    pub fn has_external_modification(&self) -> bool {
        match (self.last_known_modified, self.storage.modified_time()) {
            (Some(known), Some(current)) => current > known,
            _ => false,
        }
    }

    /// Imports credentials from a Google Chrome / Edge / Brave CSV string, skipping duplicates,
    /// and persists the vault once atomically.
    ///
    /// # Errors
    /// Returns [`VaultError::InvalidFormat`] if the CSV header is invalid, or storage errors
    /// if persisting the updated vault fails.
    pub fn import_google_csv(&mut self, csv_text: &str) -> VaultResult<CsvImportSummary> {
        let parsed = parse_google_csv(csv_text)?;
        let mut imported = 0_usize;
        let mut skipped_duplicates = 0_usize;

        for entry in parsed.entries {
            if is_duplicate_entry(&self.vault, &entry) {
                skipped_duplicates += 1;
            } else {
                self.vault.add_entry(entry);
                imported += 1;
            }
        }

        if imported > 0 {
            self.persist()?;
        }

        Ok(CsvImportSummary {
            imported,
            skipped_duplicates,
            skipped_invalid: parsed.skipped_invalid,
        })
    }

    /// Reloads and re-authenticates the vault from backing storage using the session's [`MasterKey`].
    ///
    /// Picks up changes written by another local process (e.g., `mypass-host` browser extension).
    ///
    /// # Errors
    /// Returns [`VaultError::AuthenticationFailed`] if the vault was re-keyed externally or
    /// tampered with, or I/O/format errors if storage cannot be read.
    pub fn reload(&mut self) -> VaultResult<()> {
        let raw = self.storage.read_bytes()?;
        let (mut vault, header) = open_vault_with_key(&raw, &self.key)?;
        let purged = vault.purge_expired_trash(current_unix_timestamp());
        self.vault = vault;
        self.header = header;
        self.last_known_modified = self.storage.modified_time();
        if purged > 0 {
            let _ = self.persist();
        }
        Ok(())
    }

    fn persist(&mut self) -> VaultResult<()> {
        let sealed = seal_vault_with_key(&self.vault, &self.key, self.header)?;
        self.header = VaultHeader::from_bytes(&sealed)?;
        self.storage.write_bytes(&sealed)?;
        self.last_known_modified = self.storage.modified_time();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::InMemoryStorage;

    #[test]
    fn full_session_lifecycle_create_crud_lock_unlock_rotate() -> VaultResult<()> {
        let storage = InMemoryStorage::new();
        let master = SecretString::new("InitialMaster!123");

        let mut session = VaultSession::create_new(storage, &master, KdfParams::FAST_FOR_TESTS)?;
        let entry = VaultEntry::new(
            "Gmail",
            "user@gmail.com",
            SecretString::new("mail_secret"),
            Some("https://mail.google.com".to_owned()),
            None,
            Category::Personal,
        )?;
        let id = session.add_entry(entry)?;
        assert_eq!(session.vault().len(), 1);

        // Lock consumes session and returns storage
        let storage = session.lock();

        // Wrong password fails
        let wrong = SecretString::new("Wrong!");
        assert!(matches!(
            VaultSession::unlock(storage.clone(), &wrong),
            Err(VaultError::AuthenticationFailed)
        ));

        // Unlock with right password succeeds and sees entry
        let mut session = VaultSession::unlock(storage, &master)?;
        assert_eq!(session.vault().len(), 1);

        // Update entry
        session.update_entry(
            id,
            EntryUpdate {
                title: "Gmail Work".to_owned(),
                username: "work@gmail.com".to_owned(),
                password: SecretString::new("new_mail_secret"),
                url: None,
                notes: None,
                totp_secret: None,
                category: Category::Work,
                card: None,
                custom_fields: Vec::new(),
            },
        )?;
        assert_eq!(
            session.vault().get_entry(id).map(VaultEntry::title),
            Some("Gmail Work")
        );

        // Rotate master password
        let new_master = SecretString::new("RotatedMaster!456");
        assert!(matches!(
            session.change_master_password(&wrong, &new_master),
            Err(VaultError::AuthenticationFailed)
        ));
        session.change_master_password(&master, &new_master)?;

        let storage = session.lock();
        assert!(matches!(
            VaultSession::unlock(storage.clone(), &master),
            Err(VaultError::AuthenticationFailed)
        ));
        let mut reopened = VaultSession::unlock(storage, &new_master)?;
        assert_eq!(reopened.vault().len(), 1);

        // Remove entry
        reopened.remove_entry(id)?;
        assert!(reopened.vault().is_empty());

        Ok(())
    }

    #[test]
    fn tampered_storage_cannot_be_unlocked() -> VaultResult<()> {
        let storage = InMemoryStorage::new();
        let master = SecretString::new("Master!123");
        let session = VaultSession::create_new(storage, &master, KdfParams::FAST_FOR_TESTS)?;
        let storage = session.lock();

        storage.tamper_byte(90, 0xFF);
        assert!(matches!(
            VaultSession::unlock(storage, &master),
            Err(VaultError::AuthenticationFailed)
        ));
        Ok(())
    }

    #[test]
    fn mark_entry_used_persists_timestamp_and_rejects_unknown_id() -> VaultResult<()> {
        let storage = InMemoryStorage::new();
        let master = SecretString::new("Master!123");
        let mut session = VaultSession::create_new(storage, &master, KdfParams::FAST_FOR_TESTS)?;
        let entry = VaultEntry::new(
            "GitHub",
            "dev@example.com",
            SecretString::new("gh_pass"),
            None,
            None,
            Category::Work,
        )?;
        let id = session.add_entry(entry)?;
        assert_eq!(
            session
                .vault()
                .get_entry(id)
                .and_then(VaultEntry::last_used_at),
            None
        );

        let used_at = session.mark_entry_used(id)?;
        assert!(used_at > 0);

        // Unknown entry returns EntryNotFound
        assert!(matches!(
            session.mark_entry_used(EntryId::new()),
            Err(VaultError::EntryNotFound)
        ));

        // Persisted across lock/unlock
        let storage = session.lock();
        let reopened = VaultSession::unlock(storage, &master)?;
        assert_eq!(
            reopened
                .vault()
                .get_entry(id)
                .and_then(VaultEntry::last_used_at),
            Some(used_at)
        );
        Ok(())
    }

    #[test]
    fn reload_picks_up_external_changes_without_reunlocking() -> VaultResult<()> {
        let storage = InMemoryStorage::new();
        let master = SecretString::new("Master!123");
        let mut session_a =
            VaultSession::create_new(storage.clone(), &master, KdfParams::FAST_FOR_TESTS)?;
        let mut session_b = VaultSession::unlock(storage, &master)?;

        let added = VaultEntry::new(
            "BrowserSaved",
            "user@site.com",
            SecretString::new("BrowserPass!99"),
            Some("https://site.com".to_owned()),
            None,
            Category::Login,
        )?;
        let added_id = session_b.add_entry(added)?;
        assert_eq!(session_a.vault().len(), 0);

        session_a.reload()?;
        assert_eq!(session_a.vault().len(), 1);
        assert_eq!(
            session_a.vault().get_entry(added_id).map(VaultEntry::title),
            Some("BrowserSaved")
        );
        Ok(())
    }

    #[test]
    fn import_google_csv_persists_entries_and_skips_duplicates() -> VaultResult<()> {
        let storage = InMemoryStorage::new();
        let master = SecretString::new("Master!123");
        let mut session = VaultSession::create_new(storage, &master, KdfParams::FAST_FOR_TESTS)?;

        let csv = "name,url,username,password,note\nGitHub,https://github.com,dev@example.com,GhPass!1,work\nFacebook,https://facebook.com,me@fb.com,FbPass!2,\n";
        let first = session.import_google_csv(csv)?;
        assert_eq!(first.imported, 2);
        assert_eq!(first.skipped_duplicates, 0);
        assert_eq!(session.vault().len(), 2);

        // Re-importing the exact same CSV skips both duplicates
        let second = session.import_google_csv(csv)?;
        assert_eq!(second.imported, 0);
        assert_eq!(second.skipped_duplicates, 2);
        assert_eq!(session.vault().len(), 2);

        // Persisted across lock/unlock
        let storage = session.lock();
        let reopened = VaultSession::unlock(storage, &master)?;
        assert_eq!(reopened.vault().len(), 2);
        Ok(())
    }

    #[test]
    fn session_trash_restore_and_empty_persist_correctly() -> VaultResult<()> {
        let storage = InMemoryStorage::new();
        let master = SecretString::new("Master!123");
        let mut session = VaultSession::create_new(storage, &master, KdfParams::FAST_FOR_TESTS)?;
        let id = session.add_entry(VaultEntry::new(
            "Temp",
            "u",
            SecretString::new("p"),
            None,
            None,
            Category::Login,
        )?)?;

        session.move_to_trash(id)?;
        assert_eq!(session.vault().active_len(), 0);
        assert_eq!(session.vault().trashed_len(), 1);

        session.restore_from_trash(id)?;
        assert_eq!(session.vault().active_len(), 1);
        assert_eq!(session.vault().trashed_len(), 0);

        session.move_to_trash(id)?;
        let emptied = session.empty_trash()?;
        assert_eq!(emptied, 1);
        assert!(session.vault().is_empty());
        Ok(())
    }
}
