//! Storage abstractions and atomic file persistence for `.mypass` vaults.
//!
//! Demonstrates Dependency Inversion via the [`VaultStorage`] trait, allowing
//! deterministic in-memory testing alongside atomic filesystem persistence.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use crate::error::{VaultError, VaultResult};

/// Abstraction over vault byte persistence.
///
/// Decouples `mypass-core` from direct filesystem calls so tests can run
/// deterministically using [`InMemoryStorage`].
pub trait VaultStorage {
    /// Returns `true` if a vault already exists at the backing store.
    fn exists(&self) -> bool;

    /// Reads the entire encrypted vault payload.
    ///
    /// # Errors
    /// Returns [`VaultError::VaultNotFound`] or [`VaultError::Io`] if reading fails.
    fn read_bytes(&self) -> VaultResult<Vec<u8>>;

    /// Atomically persists the encrypted vault payload.
    ///
    /// # Errors
    /// Returns [`VaultError::Io`] if writing or syncing fails.
    fn write_bytes(&self, data: &[u8]) -> VaultResult<()>;

    /// Returns the last-modified timestamp if supported by the storage backend.
    fn modified_time(&self) -> Option<SystemTime>;
}

/// Atomic filesystem storage for `.mypass` vault files.
///
/// Guarantees crash-safe writes by writing to `<path>.tmp`, calling
/// `sync_all()`, optionally creating a `<path>.bak` rolling backup, and
/// atomically renaming over the target path.
#[derive(Debug, Clone)]
pub struct AtomicFileStorage {
    path: PathBuf,
    create_backup: bool,
}

impl AtomicFileStorage {
    /// Creates a new [`AtomicFileStorage`] targeting `path`.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            create_backup: true,
        }
    }

    /// Configures whether a rolling `.bak` backup is created before overwrites.
    #[must_use]
    pub const fn with_backup(mut self, create_backup: bool) -> Self {
        self.create_backup = create_backup;
        self
    }

    /// Returns the target vault file path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn temp_path(&self) -> PathBuf {
        append_extension(&self.path, "tmp")
    }

    fn backup_path(&self) -> PathBuf {
        append_extension(&self.path, "bak")
    }
}

impl VaultStorage for AtomicFileStorage {
    fn exists(&self) -> bool {
        self.path.is_file()
    }

    fn read_bytes(&self) -> VaultResult<Vec<u8>> {
        if !self.exists() {
            return Err(VaultError::VaultNotFound);
        }
        Ok(fs::read(&self.path)?)
    }

    fn write_bytes(&self, data: &[u8]) -> VaultResult<()> {
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }

        if self.create_backup && self.path.is_file() {
            let backup = self.backup_path();
            fs::copy(&self.path, &backup)?;
        }

        let tmp = self.temp_path();
        {
            let mut file = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .open(&tmp)?;
            file.write_all(data)?;
            file.sync_all()?;
        }

        fs::rename(&tmp, &self.path)?;
        Ok(())
    }

    fn modified_time(&self) -> Option<SystemTime> {
        fs::metadata(&self.path).ok()?.modified().ok()
    }
}

/// Thread-safe in-memory [`VaultStorage`] implementation for unit and integration tests.
#[derive(Debug, Clone, Default)]
pub struct InMemoryStorage {
    inner: Arc<Mutex<Option<MemoryEntry>>>,
}

#[derive(Debug, Clone)]
struct MemoryEntry {
    bytes: Vec<u8>,
    modified: SystemTime,
}

impl InMemoryStorage {
    /// Creates an empty [`InMemoryStorage`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Corrupts a byte at `index` inside stored data (useful for tampering tests).
    pub fn tamper_byte(&self, index: usize, xor_mask: u8) {
        if let Ok(mut guard) = self.inner.lock() {
            if let Some(entry) = guard.as_mut() {
                if let Some(byte) = entry.bytes.get_mut(index) {
                    *byte ^= xor_mask;
                }
            }
        }
    }
}

impl VaultStorage for InMemoryStorage {
    fn exists(&self) -> bool {
        self.inner.lock().is_ok_and(|guard| guard.is_some())
    }

    fn read_bytes(&self) -> VaultResult<Vec<u8>> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VaultError::Io(std::io::Error::other("storage mutex poisoned")))?;
        guard
            .as_ref()
            .map(|entry| entry.bytes.clone())
            .ok_or(VaultError::VaultNotFound)
    }

    fn write_bytes(&self, data: &[u8]) -> VaultResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VaultError::Io(std::io::Error::other("storage mutex poisoned")))?;
        *guard = Some(MemoryEntry {
            bytes: data.to_vec(),
            modified: SystemTime::now(),
        });
        Ok(())
    }

    fn modified_time(&self) -> Option<SystemTime> {
        self.inner
            .lock()
            .ok()
            .and_then(|guard| guard.as_ref().map(|entry| entry.modified))
    }
}

fn append_extension(path: &Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(".");
    os.push(suffix);
    PathBuf::from(os)
}

/// Ensures `File` is referenced cleanly without unused import warnings.
const _: fn(&File) -> std::io::Result<()> = File::sync_all;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_memory_storage_roundtrip() -> VaultResult<()> {
        let storage = InMemoryStorage::new();
        assert!(!storage.exists());
        assert!(matches!(
            storage.read_bytes(),
            Err(VaultError::VaultNotFound)
        ));

        storage.write_bytes(b"hello-vault")?;
        assert!(storage.exists());
        assert_eq!(storage.read_bytes()?, b"hello-vault");
        assert!(storage.modified_time().is_some());
        Ok(())
    }

    #[test]
    fn atomic_file_storage_writes_reads_and_creates_backup() -> VaultResult<()> {
        let dir = std::env::temp_dir().join(format!("mypass_test_{}", uuid::Uuid::new_v4()));
        let vault_path = dir.join("personal.mypass");
        let storage = AtomicFileStorage::new(&vault_path);

        assert!(!storage.exists());
        storage.write_bytes(b"v1-data")?;
        assert!(storage.exists());
        assert_eq!(storage.read_bytes()?, b"v1-data");

        // Second write should create .bak containing v1-data and update main file
        storage.write_bytes(b"v2-data")?;
        assert_eq!(storage.read_bytes()?, b"v2-data");
        let backup = fs::read(append_extension(&vault_path, "bak"))?;
        assert_eq!(backup, b"v1-data");

        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
