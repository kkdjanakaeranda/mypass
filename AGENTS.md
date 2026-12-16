# AGENTS.md — Engineering, Security & Commit Guidelines

This file governs all AI agents and contributors working in the **MyPass** repository. Read [docs/SRS.md](docs/SRS.md) before designing or implementing any feature.

---

## 1. Project Identity & Core Mandate

- **Project**: **MyPass** — Local-first, Pure Rust Desktop Password Wallet (`mypass-core` + `mypass-gui` with `iced`).
- **Standard**: Senior Rust Software Engineer quality. Every module should be production-grade **and** clearly demonstrate idiomatic Rust principles (ownership, borrowing, lifetimes, type-state enums, traits/generics, newtypes, `thiserror`, iterators, doc comments, and unit/integration tests).

---

## 2. Architecture Boundaries

1. **Strict Separation (`core` vs `gui`)**:
   - `crates/mypass-core` MUST remain 100% UI-agnostic. Never depend on `iced` or any GUI/windowing crate inside `mypass-core`.
   - `crates/mypass-gui` MUST delegate all cryptography, serialization, validation, password generation, and persistence to `mypass-core`.
2. **Dependency Inversion**:
   - Persistence must go through the `VaultStorage` trait so `mypass-core` can be tested deterministically with an in-memory implementation (`InMemoryStorage`) alongside `AtomicFileStorage`.

---

## 3. Rust Coding Standards

- **Zero Panics in Production**:
  - Do NOT use `.unwrap()`, `.expect()`, `panic!()`, `todo!()`, or unchecked indexing (`slice[i]`) in non-test code.
  - Propagate typed errors via `Result<T, VaultError>` using `thiserror` and `?`.
- **Lint Discipline**:
  - Workspace lints should enforce `#![deny(clippy::unwrap_used)]`, `#![deny(clippy::expect_used)]`, and `#![warn(clippy::pedantic)]`.
- **Type Safety & Newtypes**:
  - Wrap primitives in domain Newtypes (`EntryId`, `MasterKey`, `SecretString`, `VaultHeader`) with private inner fields and validated constructors.
  - Use enums / type-state (`SessionState::Locked` vs `SessionState::Unlocked`) to make invalid states unrepresentable.
- **Documentation**:
  - Every `pub` module, struct, enum, trait, and function MUST have concise `///` doc comments explaining *what* it guarantees and *why* (plus `# Errors` when returning `Result`).
- **Keep Functions Focused**:
  - Small, single-purpose functions with early returns and shallow nesting. Avoid duplicating logic across modules.

---

## 4. Security & Cryptography Non-Negotiables

1. **Algorithms**:
   - KDF: `Argon2id` only (unique 32-byte salt per vault via `OsRng`).
   - AEAD: `XChaCha20-Poly1305` only (unique 24-byte random nonce on **every** save/re-encryption).
   - Header Authentication: Pass the entire `MYPASS01` header as AAD to AEAD encryption/decryption.
2. **Memory Hygiene**:
   - All keys, master passwords, and secret fields must use `zeroize::Zeroizing` or derive `Zeroize + ZeroizeOnDrop`.
   - Implement `Debug` manually on any type containing secrets so it prints `"[REDACTED]"`.
   - Never log, `println!`, `dbg!`, or include secrets in `VaultError` messages.
3. **Atomic Persistence**:
   - Always write to a temporary file (`*.tmp`), `sync_all()`, and atomically rename over the target vault file.

---

## 5. Testing & Verification Gates

Before committing any Rust code change, run and verify all checks pass with zero warnings:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

- Never claim tests pass unless you ran them after your final edit and observed all tests pass.
- Every new feature or bug fix in `mypass-core` requires corresponding unit/integration tests (including negative/error-path tests such as wrong password or tampered header/ciphertext).

---

## 6. Git & Commit Guidelines

### 6.1 Commit Message Format (Conventional Commits)
All commits MUST follow [Conventional Commits](https://www.conventionalcommits.org/):

```text
<type>(<scope>): <imperative summary in lowercase, max 72 chars>

[optional body explaining WHY, not just WHAT]
```

**Allowed `<type>` values:**
- `feat`: A new feature (e.g., `feat(core): add argon2id key derivation and xchacha20-poly1305 cipher`)
- `fix`: A bug fix (e.g., `fix(storage): fsync temp file before atomic rename`)
- `docs`: Documentation changes (`docs: add SRS and agent engineering guidelines`)
- `refactor`: Code restructuring without behavior change
- `test`: Adding or updating tests
- `chore`: Tooling, Cargo workspace setup, CI, `.gitignore`, dependencies
- `style`: Formatting (`cargo fmt`) with no logic changes

**Recommended `<scope>` values:** `core`, `crypto`, `storage`, `model`, `gui`, `docs`, `workspace`.

### 6.2 Commit Hygiene Rules
1. **Atomic Commits**: Each commit must represent one logical, self-contained change. Do not mix unrelated refactors with features.
2. **Clean Working Tree**: Never commit `target/`, `*.mypass`, `*.dat`, `*.vault`, `*.tmp`, `*.bak`, `.env`, or any real/test user secrets.
3. **Never Bypass Hooks or Checks**: Fix lint/test failures properly instead of suppressing warnings without a documented justification.
4. **Verify Before Commit**: Always inspect `git status` and `git diff --staged` before running `git commit`.

---

## 7. Release & Versioning Workflow (GitHub Actions)

Releases are automated via `.github/workflows/release.yml` and integrated with the official website (`mypass-web`).

1. **Version Bump Checklist** (before tagging a new release `vX.Y.Z`):
   - Update `version` in `Cargo.toml` (`[workspace.package]`).
   - Update `version` in `extensions/mypass-browser/manifest.json`.
   - Update `$version` and assembly version attributes in `scripts/build-installer.ps1`.
2. **Pre-Release Verification**:
   - Ensure `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` all pass.
3. **Publish via Git Tag**:
   ```powershell
   git tag vX.Y.Z
   git push origin vX.Y.Z
   ```
4. **Artifact Contract with `mypass-web`**:
   - The release workflow preserves all previous releases and uploads **both** `MyPass-Setup.exe` (unversioned latest pointer used by `mypass-web`'s `releases/latest/download/MyPass-Setup.exe`) and `MyPass-Setup-X.Y.Z.exe`. Never remove or rename `MyPass-Setup.exe` from the release assets.
