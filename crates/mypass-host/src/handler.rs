//! Stateful Native Messaging request handler backed by [`VaultSession`].

use std::time::{Duration, Instant};

use mypass_core::{
    current_totp, Category, EntryUpdate, SecretString, VaultEntry, VaultSession, VaultStorage,
};
use zeroize::Zeroize;

use crate::domain::domains_match;
use crate::protocol::{EntrySummary, FillSecret, HostRequest, HostResponse};

/// Auto-lock timeout for the native messaging host (5 minutes of inactivity).
const IDLE_LOCK_DURATION: Duration = Duration::from_secs(300);

/// Handles browser extension requests against any [`VaultStorage`] backend.
pub struct HostService<S: VaultStorage> {
    vault_name: String,
    storage: Option<S>,
    session: Option<VaultSession<S>>,
    last_activity: Instant,
}

impl<S: VaultStorage> HostService<S> {
    /// Creates a new locked [`HostService`] wrapping `storage`.
    #[must_use]
    pub fn new(vault_name: String, storage: S) -> Self {
        Self {
            vault_name,
            storage: Some(storage),
            session: None,
            last_activity: Instant::now(),
        }
    }

    /// Processes a single [`HostRequest`] and returns a [`HostResponse`].
    pub fn handle(&mut self, request: HostRequest) -> HostResponse {
        self.check_idle_lock();

        let response = match request {
            HostRequest::Status => self.handle_status(),
            HostRequest::Unlock {
                mut master_password,
            } => {
                let res = self.handle_unlock(&master_password);
                master_password.zeroize();
                res
            }
            HostRequest::UnlockPasskey => {
                HostResponse::error(false, "Passkey unlock must be handled by the host binary.")
            }
            HostRequest::Lock => {
                self.lock_now();
                HostResponse {
                    ok: true,
                    unlocked: false,
                    vault_name: Some(self.vault_name.clone()),
                    entry_count: None,
                    entries: None,
                    secret: None,
                    message: Some("Vault locked.".to_owned()),
                    theme: None,
                    passkey_available: None,
                }
            }
            HostRequest::Query { domain } => self.handle_query(&domain),
            HostRequest::GetSecret { id, domain } => self.handle_get_secret(&id, &domain),
            HostRequest::Save {
                title,
                username,
                mut password,
                url,
            } => {
                let res = self.handle_save(title, username, &password, &url);
                password.zeroize();
                res
            }
        };

        if self.session.is_some() {
            self.last_activity = Instant::now();
        }
        response
    }

    fn check_idle_lock(&mut self) {
        if self.session.is_some() && self.last_activity.elapsed() >= IDLE_LOCK_DURATION {
            self.lock_now();
        }
    }

    fn lock_now(&mut self) {
        if let Some(session) = self.session.take() {
            self.storage = Some(session.lock());
        }
    }

    fn handle_status(&mut self) -> HostResponse {
        self.sync_if_modified();
        match &self.session {
            Some(session) => HostResponse {
                ok: true,
                unlocked: true,
                vault_name: Some(self.vault_name.clone()),
                entry_count: Some(session.vault().active_len()),
                entries: None,
                secret: None,
                message: None,
                theme: None,
                passkey_available: None,
            },
            None => HostResponse {
                ok: true,
                unlocked: false,
                vault_name: Some(self.vault_name.clone()),
                entry_count: None,
                entries: None,
                secret: None,
                message: None,
                theme: None,
                passkey_available: None,
            },
        }
    }

    fn sync_if_modified(&mut self) {
        if let Some(session) = &mut self.session {
            if session.has_external_modification() {
                let _ = session.reload();
            }
        }
    }

    fn handle_unlock(&mut self, master_password: &str) -> HostResponse {
        if self.session.is_some() {
            return self.handle_status();
        }
        let Some(storage) = self.storage.take() else {
            return HostResponse::error(false, "Vault storage unavailable.");
        };

        if !storage.exists() {
            self.storage = Some(storage);
            return HostResponse::error(
                false,
                "No MyPass vault found. Create one in the MyPass desktop app first.",
            );
        }

        let secret = SecretString::new(master_password);
        match VaultSession::unlock(storage, &secret) {
            Ok(session) => {
                let count = session.vault().len();
                self.session = Some(session);
                self.last_activity = Instant::now();
                HostResponse {
                    ok: true,
                    unlocked: true,
                    vault_name: Some(self.vault_name.clone()),
                    entry_count: Some(count),
                    entries: None,
                    secret: None,
                    message: Some("Vault unlocked.".to_owned()),
                    theme: None,
                    passkey_available: None,
                }
            }
            Err(err) => {
                // VaultSession::unlock consumes storage on error; we cannot recover generic S
                // unless caller recreates it, so report clearly.
                HostResponse::error(false, err.to_string())
            }
        }
    }

    fn handle_query(&mut self, domain: &str) -> HostResponse {
        self.sync_if_modified();
        let Some(session) = &self.session else {
            return HostResponse::error(false, "Vault is locked.");
        };

        let mut matches: Vec<EntrySummary> = session
            .vault()
            .active_entries()
            .filter(|entry| entry.category() != Category::Notes)
            .filter(|entry| entry_matches_domain(entry, domain))
            .map(|entry| EntrySummary {
                id: entry.id().to_string(),
                title: entry.title().to_owned(),
                username: entry.username().to_owned(),
                url: entry.url().map(str::to_owned),
                has_totp: entry.totp_secret().is_some(),
            })
            .collect();

        matches.sort_by(|a, b| {
            a.title
                .to_ascii_lowercase()
                .cmp(&b.title.to_ascii_lowercase())
        });

        HostResponse {
            ok: true,
            unlocked: true,
            vault_name: Some(self.vault_name.clone()),
            entry_count: Some(session.vault().len()),
            entries: Some(matches),
            secret: None,
            message: None,
            theme: None,
            passkey_available: None,
        }
    }

    fn handle_get_secret(&mut self, id: &str, domain: &str) -> HostResponse {
        self.sync_if_modified();
        let Some(session) = &mut self.session else {
            return HostResponse::error(false, "Vault is locked.");
        };

        let Some((entry_id, username, password, totp_code)) = session
            .vault()
            .active_entries()
            .find(|e| e.id().to_string() == id)
            .map(|entry| {
                let domain_ok = domain.trim().is_empty() || entry_matches_domain(entry, domain);
                let totp_code = entry
                    .totp_secret()
                    .and_then(|sec| current_totp(sec.expose()).ok())
                    .map(|t| t.code);
                (
                    domain_ok.then_some(entry.id()),
                    entry.username().to_owned(),
                    entry.password().expose().to_owned(),
                    totp_code,
                )
            })
        else {
            return HostResponse::error(true, "Credential entry not found.");
        };

        let Some(entry_id) = entry_id else {
            return HostResponse::error(true, "Entry domain does not match active tab.");
        };

        // Best-effort update of last_used_at; never block autofill if disk write fails.
        let _ = session.mark_entry_used(entry_id);

        HostResponse {
            ok: true,
            unlocked: true,
            vault_name: Some(self.vault_name.clone()),
            entry_count: Some(session.vault().len()),
            entries: None,
            secret: Some(FillSecret {
                username,
                password,
                totp_code,
            }),
            message: None,
            theme: None,
            passkey_available: None,
        }
    }

    fn handle_save(
        &mut self,
        title: String,
        username: String,
        password: &str,
        url: &str,
    ) -> HostResponse {
        self.sync_if_modified();
        let Some(session) = &mut self.session else {
            return HostResponse::error(false, "Vault is locked.");
        };

        let clean_title = if title.trim().is_empty() {
            url.to_owned()
        } else {
            title
        };
        let clean_url = (!url.trim().is_empty()).then(|| url.trim().to_owned());

        // If an active entry with the same domain & username already exists, update its password.
        let existing_id = session.vault().active_entries().find_map(|e| {
            let same_user = e.username().eq_ignore_ascii_case(username.trim());
            let same_site = clean_url
                .as_deref()
                .is_some_and(|u| entry_matches_domain(e, u));
            (same_user && same_site).then_some(e.id())
        });

        let result = if let Some(id) = existing_id {
            let existing = session.vault().get_entry(id);
            let existing_notes = existing.and_then(|e| e.notes().cloned());
            let existing_totp = existing.and_then(|e| e.totp_secret().cloned());
            let existing_cat = existing.map_or(Category::Login, VaultEntry::category);
            let existing_card = existing.and_then(|e| e.card().cloned());
            let existing_custom_fields =
                existing.map_or_else(Vec::new, |e| e.custom_fields().to_vec());

            session.update_entry(
                id,
                EntryUpdate {
                    title: clean_title,
                    username,
                    password: SecretString::new(password),
                    url: clean_url,
                    notes: existing_notes,
                    totp_secret: existing_totp,
                    category: existing_cat,
                    card: existing_card,
                    custom_fields: existing_custom_fields,
                },
            )
        } else {
            VaultEntry::new(
                clean_title,
                username,
                SecretString::new(password),
                clean_url,
                None,
                Category::Login,
            )
            .and_then(|entry| session.add_entry(entry).map(|_| ()))
        };

        match result {
            Ok(()) => HostResponse {
                ok: true,
                unlocked: true,
                vault_name: Some(self.vault_name.clone()),
                entry_count: Some(session.vault().active_len()),
                entries: None,
                secret: None,
                message: Some("Saved to MyPass vault.".to_owned()),
                theme: None,
                passkey_available: None,
            },
            Err(err) => HostResponse::error(true, err.to_string()),
        }
    }

    /// Restores a fresh storage instance after a failed unlock attempt.
    pub fn restore_storage(&mut self, storage: S) {
        if self.session.is_none() && self.storage.is_none() {
            self.storage = Some(storage);
        }
    }
}

fn entry_matches_domain(entry: &VaultEntry, domain: &str) -> bool {
    if domain.trim().is_empty() {
        return false;
    }
    if let Some(url) = entry.url() {
        if domains_match(url, domain) {
            return true;
        }
    }
    domains_match(entry.title(), domain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mypass_core::{InMemoryStorage, KdfParams, VaultResult};

    #[test]
    fn host_service_unlock_save_query_get_secret_lock_flow() -> VaultResult<()> {
        let storage = InMemoryStorage::new();
        let master = SecretString::new("Master-Pass-2026!");
        let session = VaultSession::create_new(storage, &master, KdfParams::DEFAULT)?;
        let storage = session.lock();

        let mut service = HostService::new("test.mypass".to_owned(), storage);

        let st = service.handle(HostRequest::Status);
        assert!(st.ok);
        assert!(!st.unlocked);

        let unlocked = service.handle(HostRequest::Unlock {
            master_password: "Master-Pass-2026!".to_owned(),
        });
        assert!(unlocked.ok);
        assert!(unlocked.unlocked);

        let saved = service.handle(HostRequest::Save {
            title: "GitHub".to_owned(),
            username: "dev@example.com".to_owned(),
            password: "Super-Strong-Password!99".to_owned(),
            url: "https://github.com/login".to_owned(),
        });
        assert!(saved.ok);

        let queried = service.handle(HostRequest::Query {
            domain: "gist.github.com".to_owned(),
        });
        assert!(queried.ok);
        let entries = queried.entries.unwrap_or_default();
        assert_eq!(entries.len(), 1);

        let id = entries.first().map_or_else(String::new, |e| e.id.clone());

        // Cross-domain phishing attempt must be rejected.
        let phishing = service.handle(HostRequest::GetSecret {
            id: id.clone(),
            domain: "evil-github.com".to_owned(),
        });
        assert!(!phishing.ok);
        assert!(phishing.secret.is_none());

        // Matching domain succeeds and records last_used_at.
        let secret_resp = service.handle(HostRequest::GetSecret {
            id,
            domain: "github.com".to_owned(),
        });
        assert!(secret_resp.ok);
        let sec = secret_resp.secret;
        assert!(sec.as_ref().is_some_and(
            |s| s.username == "dev@example.com" && s.password == "Super-Strong-Password!99"
        ));
        assert!(service
            .session
            .as_ref()
            .and_then(|s| s.vault().entries().first())
            .and_then(VaultEntry::last_used_at)
            .is_some());

        let locked = service.handle(HostRequest::Lock);
        assert!(locked.ok);
        assert!(!locked.unlocked);
        Ok(())
    }
}
