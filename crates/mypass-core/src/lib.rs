//! Core cryptography, domain model, and storage abstractions for **`MyPass`**.
//!
//! This crate is 100% UI-agnostic and enforces strict memory-safety and
//! zero-panic guarantees across all production code paths.

pub mod error;
pub mod model;

pub use error::{VaultError, VaultResult};
pub use model::{Category, EntryId, SecretString, Vault, VaultEntry};
