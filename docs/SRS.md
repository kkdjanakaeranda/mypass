# Software Requirements Specification (SRS) — MyPass

**Version:** 1.0.0  
**Status:** Approved Baseline  
**Target Platform:** Windows (Primary), Linux, macOS (Pure Rust)

---

## 1. Introduction

### 1.1 Purpose
**MyPass** is a local-first, offline, Pure Rust desktop password wallet designed to store and manage sensitive credentials securely without cloud dependencies. Beyond production utility, the codebase is architected to demonstrate idiomatic, senior-level Rust engineering and core language principles.

### 1.2 Scope
The system consists of a Cargo workspace split into two crates:
1. **`mypass-core`** (Library crate): Cryptographic engine, domain models, memory hygiene, storage abstraction, password generator, and comprehensive test suites.
2. **`mypass-gui`** (Binary crate): Cross-platform Pure Rust desktop user interface built with `iced` (Elm architecture).

### 1.3 Definitions & Acronyms
- **AEAD**: Authenticated Encryption with Associated Data (`XChaCha20-Poly1305`).
- **AAD**: Additional Authenticated Data (header bytes authenticated but not encrypted).
- **CSPRNG**: Cryptographically Secure Pseudorandom Number Generator (`OsRng`).
- **KDF**: Key Derivation Function (`Argon2id`).
- **Master Password**: The single user-memorized secret used to derive the vault encryption key.

---

## 2. System Architecture & Rust Engineering Principles

### 2.1 Workspace Layout
```text
mypass/
├── Cargo.toml                  # Workspace root + shared lints & dependencies
├── AGENTS.md                   # Engineering, security, and git commit rules
├── docs/
│   └── SRS.md                  # This specification
└── crates/
    ├── mypass-core/            # Pure logic, crypto, domain, storage traits
    │   └── src/
    │       ├── lib.rs
    │       ├── error.rs        # Typed error hierarchy (thiserror)
    │       ├── crypto.rs       # Argon2id, XChaCha20-Poly1305, CSPRNG generator
    │       ├── model.rs        # Newtypes, Entry, Category, Vault, redacted Debug
    │       ├── storage.rs      # VaultStorage trait + AtomicFileStorage + MemoryStorage
    │       └── session.rs      # Type-state / Enum Locked vs Unlocked session
    └── mypass-gui/             # Pure Rust desktop app (iced)
        └── src/
            ├── main.rs
            ├── app.rs          # State, Message, update, view, subscriptions
            ├── theme.rs        # Consistent dark/light palette
            └── views/          # Unlock, Init, VaultList, EntryEditor, Generator
```

### 2.2 Rust Principles Matrix
Every core Rust principle must be cleanly demonstrated in `mypass`:
- **Ownership, Borrowing & Lifetimes**: Borrowed slices (`&str`, `&[u8]`) for zero-copy parsing and searching; RAII cleanup via `Drop` / `ZeroizeOnDrop`.
- **Type-State & Enums**: `SessionState::Locked` vs `SessionState::Unlocked` ensures vault entries cannot be accessed while locked.
- **Traits & Generics**: `VaultStorage` trait decouples persistence from business logic (`AtomicFileStorage` in production, `InMemoryStorage` in unit tests).
- **Newtype Pattern & Encapsulation**: Strong types (`EntryId`, `MasterKey`, `SecretString`, `VaultHeader`) prevent parameter mix-ups at compile time.
- **Error Handling**: `Result<T, VaultError>` with `thiserror` and `?` propagation; zero `.unwrap()` or `.expect()` in production paths.
- **Iterators & Closures**: Idiomatic filtering, searching, sorting, and password character-set generation.
- **Redacted `Debug` & `Display`**: Sensitive types implement `Debug` manually to print `"[REDACTED]"`.

---

## 3. Functional Requirements

### FR-1: Vault Initialization & Multi-Vault Support
- **FR-1.1**: Vault files shall use the `.mypass` extension (e.g., `default.mypass`, `work.mypass`).
- **FR-1.2**: On first launch (when no vault file exists), the system shall default to the OS application data directory (`%APPDATA%\MyPass\default.mypass` on Windows) or allow the user to create/open any `.mypass` file via a native file dialog.
- **FR-1.3**: A non-secret `config.json` in the OS app config directory may store recent vault paths and UI preferences (never passwords or keys).
- **FR-1.4**: The user shall be prompted to create a Master Password and confirm it, with minimum length/strength feedback before creation.
- **FR-1.5**: A unique 32-byte random salt shall be generated via `OsRng`, an empty `Vault` initialized, encrypted, and saved atomically.

### FR-2: Vault Unlock & Lock
- **FR-2.1**: On subsequent launches, the user shall unlock the vault using the Master Password.
- **FR-2.2**: Invalid passwords shall return a clear authentication error without leaking cryptographic details.
- **FR-2.3**: The user shall be able to manually lock the vault at any time, immediately zeroizing decrypted keys and entries from RAM.

### FR-3: Credential Management (CRUD)
- **FR-3.1**: Create new credential entries (`title`, `username`, `password`, optional `url`, optional `notes`, `category`, `created_at`, `updated_at`).
- **FR-3.2**: View entries with masked passwords by default and an explicit Show/Hide toggle.
- **FR-3.3**: Edit existing entries and update `updated_at` timestamp.
- **FR-3.4**: Delete entries with user confirmation.
- **FR-3.5**: Any mutation (create, update, delete) shall re-encrypt the vault with a **fresh random 24-byte nonce** and persist atomically.

### FR-4: Search & Filtering
- **FR-4.1**: Real-time case-insensitive search across `title`, `username`, and `url`.
- **FR-4.2**: Filter entries by category (e.g., All, Login, Finance, Work, Personal, Notes).

### FR-5: Password Generator & Strength Estimator
- **FR-5.1**: CSPRNG-backed password generator with configurable length (8–128) and character classes (uppercase, lowercase, digits, symbols, exclude ambiguous characters).
- **FR-5.2**: Real-time password strength indicator (Weak / Fair / Strong / Very Strong).

### FR-6: Desktop Security UX
- **FR-6.1**: **Auto-Lock Timer**: Automatically lock the vault and wipe RAM after a configurable idle timeout (default: 5 minutes).
- **FR-6.2**: **Clipboard Auto-Clear**: Copying a password copies it to the system clipboard and clears the clipboard automatically after a configurable delay (default: 20 seconds) if the clipboard still contains that secret.

### FR-7: Master Password Rotation
- **FR-7.1**: Allow the user to change the Master Password while unlocked (requires verifying the current Master Password, generating a new salt + key, and atomically re-saving).

---

## 4. Non-Functional Requirements

### NFR-1: Cryptography & File Format
- **KDF**: `Argon2id` (default baseline: `m_cost = 65536 KiB` / 64 MiB, `t_cost = 3` iterations, `p_cost = 1` or `4` lanes; stored in header).
- **Cipher**: `XChaCha20-Poly1305` (256-bit key, 192-bit / 24-byte random nonce, 128-bit / 16-byte authentication tag).
- **Vault Binary Format (`MYPASS01`)**:
  ```text
  +----------------------------------------------------------+
  | Magic Bytes: "MYPASS01" (8 bytes)                        |
  | Format Version: u32 (4 bytes, little-endian)             |
  | Argon2 Memory KiB: u32 (4 bytes)                         |
  | Argon2 Iterations: u32 (4 bytes)                         |
  | Argon2 Parallelism: u32 (4 bytes)                        |
  | Salt: [u8; 32] (32 bytes)                                |
  | Nonce: [u8; 24] (24 bytes)                               |
  | Ciphertext + Poly1305 Tag: [u8; N + 16]                  |
  +----------------------------------------------------------+
  ```
- **AAD**: All 80 header bytes (`Magic .. Nonce`) MUST be passed as Associated Authenticated Data (AAD) to `XChaCha20-Poly1305`. Tampering with any header field invalidates decryption.

### NFR-2: Memory Hygiene
- Keys and sensitive strings must be wrapped in `zeroize::Zeroizing` or derive `Zeroize + ZeroizeOnDrop`.
- Secrets must never be logged, printed to stdout/stderr, or included in error messages.

### NFR-3: Storage Reliability (Atomic Writes)
- Persistence must write to `<vault>.tmp`, call `sync_all()`, and atomically rename over `<vault>`.
- Optional rolling backup (`<vault>.bak`) before overwrite.

### NFR-4: Code Quality & Verification
- Must pass `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` with zero warnings.
- Minimum test coverage in `mypass-core`:
  - Encrypt/decrypt roundtrip
  - Wrong master password rejection
  - Header/AAD tampering rejection
  - Nonce uniqueness across saves
  - Atomic storage read/write/missing-file tests
  - Password generator constraints & entropy checks
