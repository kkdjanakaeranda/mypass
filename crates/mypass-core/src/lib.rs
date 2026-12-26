//! Core cryptography, domain model, and storage abstractions for **`MyPass`**.
//!
//! This crate is 100% UI-agnostic and enforces strict memory-safety and
//! zero-panic guarantees across all production code paths.

pub mod audit;
pub mod crypto;
pub mod csv_io;
pub mod error;
pub mod model;
pub mod session;
pub mod storage;
pub mod totp;

pub use audit::{audit_vault, VaultHealthReport};
pub use crypto::{
    estimate_strength, generate_password, open_vault, seal_vault, seal_vault_with_key, KdfParams,
    MasterKey, PasswordGeneratorConfig, PasswordStrength, VaultHeader,
};
pub use csv_io::{export_google_csv, parse_google_csv, CsvImportSummary, ParsedCsvImport};
pub use error::{VaultError, VaultResult};
pub use model::{
    CardDetails, Category, CustomField, EntryId, PasswordHistoryItem, SecretString, Vault,
    VaultEntry, MAX_PASSWORD_HISTORY, TRASH_RETENTION_DAYS, TRASH_RETENTION_SECS,
};
pub use session::{EntryUpdate, SessionState, VaultSession};
pub use storage::{AtomicFileStorage, InMemoryStorage, VaultStorage};
pub use totp::{current_totp, totp_at, TotpCode};
