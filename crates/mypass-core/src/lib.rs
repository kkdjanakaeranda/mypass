//! Core cryptography, domain model, and storage abstractions for **`MyPass`**.
//!
//! This crate is 100% UI-agnostic and enforces strict memory-safety and
//! zero-panic guarantees across all production code paths.

pub mod crypto;
pub mod error;
pub mod model;
pub mod session;
pub mod storage;

pub use crypto::{
    estimate_strength, generate_password, open_vault, seal_vault, seal_vault_with_key, KdfParams,
    MasterKey, PasswordGeneratorConfig, PasswordStrength, VaultHeader,
};
pub use error::{VaultError, VaultResult};
pub use model::{Category, EntryId, SecretString, Vault, VaultEntry};
pub use session::{EntryUpdate, SessionState, VaultSession};
pub use storage::{AtomicFileStorage, InMemoryStorage, VaultStorage};
