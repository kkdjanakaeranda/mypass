//! Password health & security audit for [`Vault`].
//!
//! Evaluates weak passwords and reused passwords across entries without ever
//! exposing plaintext passwords in the resulting [`VaultHealthReport`].

use std::collections::HashMap;

use crate::crypto::{estimate_strength, PasswordStrength};
use crate::model::{Category, EntryId, Vault};

/// Summary of password hygiene across all entries in a [`Vault`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultHealthReport {
    /// Total number of entries audited.
    pub total_entries: usize,
    /// Entries with `Weak` or `Fair` passwords.
    pub weak_entries: Vec<EntryId>,
    /// Groups of 2 or more entries sharing the same password.
    pub reused_groups: Vec<Vec<EntryId>>,
    /// Overall health score from `0` to `100`.
    pub health_score: u8,
}

/// Audits all active (non-trashed) entries in `vault` for weak and reused passwords.
#[must_use]
pub fn audit_vault(vault: &Vault) -> VaultHealthReport {
    let entries: Vec<_> = vault.active_entries().collect();
    let total_entries = entries.len();
    if total_entries == 0 {
        return VaultHealthReport {
            total_entries: 0,
            weak_entries: Vec::new(),
            reused_groups: Vec::new(),
            health_score: 100,
        };
    }

    let mut audited_credentials = 0_usize;
    let mut weak_entries = Vec::new();
    let mut by_password: HashMap<&str, Vec<EntryId>> = HashMap::new();

    for entry in entries {
        let pw = entry.password().expose();
        if (entry.category() == Category::Notes || entry.card().is_some()) && pw.is_empty() {
            continue;
        }
        audited_credentials += 1;
        if matches!(
            estimate_strength(pw),
            PasswordStrength::Weak | PasswordStrength::Fair
        ) {
            weak_entries.push(entry.id());
        }
        if !pw.is_empty() {
            by_password.entry(pw).or_default().push(entry.id());
        }
    }

    let reused_groups: Vec<Vec<EntryId>> = by_password
        .into_values()
        .filter(|ids| ids.len() > 1)
        .collect();

    let reused_count: usize = reused_groups.iter().map(Vec::len).sum();
    let weak_penalty = (weak_entries.len() * 60)
        .checked_div(audited_credentials)
        .unwrap_or(0);
    let reuse_penalty = (reused_count * 40)
        .checked_div(audited_credentials)
        .unwrap_or(0);
    let raw_score = 100_usize
        .saturating_sub(weak_penalty)
        .saturating_sub(reuse_penalty);
    let health_score = u8::try_from(raw_score).unwrap_or(0);

    VaultHealthReport {
        total_entries,
        weak_entries,
        reused_groups,
        health_score,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Category, SecretString, VaultEntry};
    use crate::VaultResult;

    #[test]
    fn audit_detects_weak_and_reused_passwords() -> VaultResult<()> {
        let mut vault = Vault::new();
        let e1 = VaultEntry::new(
            "Site A",
            "a",
            SecretString::new("123456"),
            None,
            None,
            Category::Login,
        )?;
        let e2 = VaultEntry::new(
            "Site B",
            "b",
            SecretString::new("123456"),
            None,
            None,
            Category::Login,
        )?;
        let e3 = VaultEntry::new(
            "Strong Site",
            "c",
            SecretString::new("Correct-Horse-Battery-99!"),
            None,
            None,
            Category::Work,
        )?;

        vault.add_entry(e1);
        vault.add_entry(e2);
        vault.add_entry(e3);

        let report = audit_vault(&vault);
        assert_eq!(report.total_entries, 3);
        assert_eq!(report.weak_entries.len(), 2);
        assert_eq!(report.reused_groups.len(), 1);
        assert!(report.health_score < 100);
        Ok(())
    }

    #[test]
    fn audit_ignores_passwordless_secure_notes() -> VaultResult<()> {
        let mut vault = Vault::new();
        let note = VaultEntry::new(
            "Recovery Codes",
            "",
            SecretString::new(""),
            None,
            Some(SecretString::new("ABCD-1234\nEFGH-5678")),
            Category::Notes,
        )?;
        vault.add_entry(note);

        let report = audit_vault(&vault);
        assert_eq!(report.total_entries, 1);
        assert_eq!(report.weak_entries.len(), 0);
        assert_eq!(report.reused_groups.len(), 0);
        assert_eq!(report.health_score, 100);
        Ok(())
    }
}
