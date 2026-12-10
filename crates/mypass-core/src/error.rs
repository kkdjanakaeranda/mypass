//! Typed error hierarchy for `mypass-core`.
//!
//! All fallible operations return [`VaultResult<T>`] and never panic or leak
//! sensitive cryptographic material in error messages.

use thiserror::Error;

/// Convenience alias for `Result<T, VaultError>`.
pub type VaultResult<T> = Result<T, VaultError>;

/// Domain-specific errors produced by vault operations.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum VaultError {
    /// Provided master password is empty or does not meet policy requirements.
    #[error("invalid master password: {0}")]
    InvalidPassword(String),

    /// Authentication failed during AEAD decryption (wrong password or tampered data).
    #[error("authentication failed: incorrect master password or corrupted vault")]
    AuthenticationFailed,

    /// Vault file header is malformed, truncated, or uses an unsupported version.
    #[error("invalid vault format: {0}")]
    InvalidFormat(String),

    /// Requested credential entry was not found in the vault.
    #[error("entry not found")]
    EntryNotFound,

    /// Validation error on a domain model field (e.g., empty title).
    #[error("validation error: {0}")]
    Validation(String),

    /// Key derivation or cryptographic primitive failure.
    #[error("cryptographic operation failed")]
    Crypto,

    /// Serialization or deserialization failure.
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    /// Underlying storage I/O failure.
    #[error("storage I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Vault is currently locked and cannot be accessed.
    #[error("vault is locked")]
    VaultLocked,

    /// Vault already exists at the target location.
    #[error("vault already exists")]
    VaultAlreadyExists,

    /// Vault file was not found at the target location.
    #[error("vault file not found")]
    VaultNotFound,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_messages_never_contain_raw_secrets() {
        let err = VaultError::AuthenticationFailed;
        assert_eq!(
            err.to_string(),
            "authentication failed: incorrect master password or corrupted vault"
        );
    }
}
