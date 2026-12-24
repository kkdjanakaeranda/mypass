<div align="center">
  <img src="apps/mypass-desktop/src-tauri/icons/icon.png" alt="MyPass Logo" width="96" height="96" />
  <h1>MyPass</h1>
  <p><strong>Local-First, Rust-Powered Desktop Password Wallet &amp; Browser Autofill Suite</strong></p>

  <p>
    <a href="https://mypass.konx.cc/"><img src="https://img.shields.io/badge/website-mypass.konx.cc-F25C54?style=flat-square" alt="Official Website" /></a>
    <img src="https://img.shields.io/badge/version-2.1.0-1E293B?style=flat-square" alt="Version 2.1.0" />
    <img src="https://img.shields.io/badge/desktop-Tauri%20v2%20%2B%20Rust-000000?style=flat-square&logo=rust" alt="Tauri v2 + Rust" />
    <img src="https://img.shields.io/badge/crypto-Argon2id%20%2B%20XChaCha20--Poly1305-10B981?style=flat-square" alt="Crypto" />
    <img src="https://img.shields.io/badge/cloud-100%25%20Offline-2563EB?style=flat-square" alt="100% Offline" />
    <img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-7C3AED?style=flat-square" alt="License" />
  </p>

  <p>
    <a href="https://mypass.konx.cc/"><strong>Official Website &amp; Download (mypass.konx.cc)</strong></a>
  </p>
</div>

---

**MyPass** is a zero-knowledge, offline-first password manager powered by a **Pure Rust cryptographic core** (`mypass-core`), a lightweight **Tauri v2 + React 19 + Tailwind CSS v4** desktop app (`apps/mypass-desktop`), a local Native Messaging bridge (`mypass-host`), and a Manifest V3 **Chrome / Edge / Brave** autofill extension (`extensions/mypass-browser`) — keeping every secret encrypted locally on your machine with zero cloud dependencies and zero Electron bloat (`~3.4 MB` Windows installer).

---

## Features

### Security & Cryptography (`mypass-core`)
- **Argon2id Key Derivation**: Memory-hard KDF (`64 MiB`, `3` iterations, unique 32-byte `OsRng` salt per vault).
- **XChaCha20-Poly1305 AEAD**: 256-bit authenticated encryption with a **fresh 24-byte random nonce on every save**.
- **Header Integrity (AAD)**: The entire 80-byte `MYPASS01` binary header is authenticated as Associated Data; any tampering invalidates decryption.
- **Memory Hygiene**: Keys, passwords, notes, and TOTP secrets use `zeroize::Zeroizing` / `ZeroizeOnDrop` and manual `[REDACTED]` `Debug` implementations.
- **Atomic Persistence**: Writes to `<vault>.tmp`, calls `sync_all()`, creates a rolling `<vault>.bak`, and atomically renames over `<vault>.mypass`.
- **Windows Hello / Passkey Unlock**: Unlock both the desktop app and browser extension with Fingerprint, Face, or Windows PIN via Windows DPAPI (`CurrentUser` scope, zero `unsafe` Rust).
- **30-Day Recycle Bin**: Deleted items move to Trash with automatic 30-day retention, 1-click Restore, and Empty Trash confirmation.
- **Google Chrome CSV Import & Export**: Standard RFC 4180 Chrome CSV (`name,url,username,password,note`) with automatic duplicate skipping.
- **Master Password Rotation**: Re-keys and atomically re-encrypts the vault with a fresh Argon2id salt without losing entries.
- **Zero-Panic Production Code**: Workspace lints forbid `unsafe_code` and deny `clippy::unwrap_used`, `clippy::expect_used`, `clippy::panic`, and `clippy::indexing_slicing`.

### Modern Desktop App (`apps/mypass-desktop` — Tauri v2)
- **Responsive Adaptive Layout**: Frameless custom titlebar, adaptive sidebar (full labeled sidebar on wide displays, slim icon rail on compact windows), auto-flowing card grids, and responsive slide-over Detail Drawer.
- **Obsidian Hero Lock Screen**: Split lock screen with security architecture overview, elevated auth card, multi-vault switcher (`.mypass` files), and instant Windows Hello / Passkey unlock.
- **Dashboard Overview Home**:
  - Live **Circular SVG Security Score Ring** (`0–100`), Saved Logins, Secure Notes, and 2FA Protected KPI cards.
  - Quick Actions strip (`+ New Login`, `Secure Note`, `Generator`, and live Browser Autofill connection pill).
  - Actionable security alerts and recently updated items.
- **Same-Site Grouped Brand Cards**:
  - Automatic grouping of multiple accounts per site (e.g., `GitHub • 2 accounts`) with brand-colored top strips, `last_used_at` tracking, and inline green **`✓ Copied`** quick-copy feedback.
- **Dedicated Secure Notes**: Multi-line editor, snippet preview cards, 1-click copy, and automatic exemption from weak-password audit penalties.
- **Built-In 2FA / TOTP Authenticator**: RFC 6238 SHA-1 TOTP generator with live 30-second countdown progress bar and one-click code copy.
- **CSPRNG Password Generator & Security Health Audit**: Configurable 8–64 character generator with strength bar, plus live vault auditing for weak/fair passwords and reused password groups.
- **Appearance & Ergonomics**: Light/Dark mode, 4 Accent Color themes (`Coral`, `Ocean`, `Emerald`, `Violet`) synced live to the browser extension, 5-minute idle auto-lock, and 20-second automatic clipboard clearing.

### Chrome / Edge / Brave Browser Autofill (`mypass-host` + Extension)
- **Inline Autofill Popup**: Automatically appears when focusing email, username, or password fields on websites — unlock with Master Password or Windows Hello inline, or autofill username + password in one click.
- **Auto-Save Login Toast**: Offers to save new or updated credentials straight into your encrypted `.mypass` vault on form submit (even across post-login redirects).
- **Phishing-Resistant Domain Matching**: Matches exact hostnames and valid subdomains while rejecting lookalike domains (e.g. `evil-github.com`).
- **Live Theme Sync**: Popup UI and Chrome toolbar icon dynamically mirror your desktop Dark/Light mode and Accent theme.
- **Interactive 3-Step Setup Guide**: Register the local Native Messaging host directly from **MyPass → Settings → Browser Autofill** without touching PowerShell.

---

## Workspace Architecture

```text
mypass/
├── Cargo.toml                              # Workspace manifest & strict lints (v2.1.0)
├── AGENTS.md                               # Engineering, security & commit guidelines
├── docs/
│   └── SRS.md                              # Software Requirements Specification
├── crates/
│   ├── mypass-core/                        # 100% UI-agnostic Rust library
│   │   └── src/
│   │       ├── crypto.rs                   # Argon2id, XChaCha20-Poly1305, CSPRNG generator
│   │       ├── model.rs                    # Newtypes (EntryId, SecretString, Vault, Category)
│   │       ├── storage.rs                  # VaultStorage trait, AtomicFileStorage, InMemoryStorage
│   │       ├── session.rs                  # Locked/Unlocked session, reload, trash, key rotation
│   │       ├── totp.rs                     # RFC 6238 SHA-1 TOTP 2FA generator
│   │       ├── audit.rs                    # Vault security health score & reuse detection
│   │       ├── csv_io.rs                   # RFC 4180 Google Chrome CSV import & export
│   │       └── error.rs                    # Typed VaultError hierarchy (thiserror)
│   └── mypass-host/                        # Local Chrome/Edge Native Messaging host
│       └── src/
│           ├── main.rs                     # Stdin/stdout framed JSON event loop
│           ├── protocol.rs                 # 4-byte LE framing & redacted request types
│           ├── domain.rs                   # Hostname normalization & subdomain matcher
│           ├── passkey.rs                  # Windows Hello / DPAPI unlock for extension
│           └── handler.rs                  # Stateful VaultSession handler with auto-sync
├── apps/
│   └── mypass-desktop/                     # Tauri v2 + React 19 + TypeScript + Tailwind CSS v4
│       ├── src/                            # Responsive desktop UI components & IPC client
│       └── src-tauri/                      # Rust Tauri v2 backend commands over mypass-core
├── extensions/
│   └── mypass-browser/                     # Manifest V3 Chrome / Edge / Brave extension
│       ├── manifest.json
│       ├── background.js                   # Native Messaging service worker & theme icon sync
│       ├── content.js / content.css        # Inline autofill dropdown & save-login toast
│       ├── popup.html / popup.js / .css    # Toolbar vault popup with Windows Hello
│       └── install-host.ps1                # Optional CLI Windows registry installer
└── scripts/
    └── build-installer.ps1                 # Single-file 4-step Windows Setup Wizard builder
```

---

## Vault Binary Format (`MYPASS01`)

```text
+----------------------------------------------------------+
| Magic Bytes: "MYPASS01" (8 bytes)                        |
| Format Version: u32 (4 bytes, little-endian)             |
| Argon2 Memory KiB: u32 (4 bytes)                         |
| Argon2 Iterations: u32 (4 bytes)                         |
| Argon2 Parallelism: u32 (4 bytes)                        |
| Salt: [u8; 32] (32 bytes, OsRng)                         |
| Nonce: [u8; 24] (24 bytes, fresh OsRng per save)         |
| Ciphertext + Poly1305 Tag: [u8; N + 16] (AAD = 80B hdr)  |
+----------------------------------------------------------+
```

---

## Quick Start

### Download Pre-Built Windows Installer
Download the latest ready-to-install Windows Setup directly from the official website:
- **Official Website**: [https://mypass.konx.cc/](https://mypass.konx.cc/)

### Build from Source — Prerequisites
- **Rust** (`rustup` / `cargo` 1.75+ stable)
- **Node.js** (20+ LTS) for building the Tauri v2 frontend
- **Windows 10/11** (WebView2 is built in; `mypass-core` and Tauri v2 also support Linux/macOS)

### Build Frontend & Release Binaries
```powershell
# 1. Build React + Tailwind frontend
Push-Location apps\mypass-desktop
npm ci
npm run build
Pop-Location

# 2. Build Rust release binaries (Tauri v2 desktop app + Native Messaging host)
cargo build --release -p mypass-tauri -p mypass-host
```
Outputs:
- `target\release\mypass-tauri.exe` — Desktop password wallet (Tauri v2)
- `target\release\mypass-host.exe` — Local browser Native Messaging host

### Build the Windows Setup Installer
Generate a standalone single-file Windows installer (`installer-dist\MyPass-Setup-2.1.0.exe`) with Desktop & Start Menu shortcuts, embedded icon, bundled Chrome/Edge extension, and Windows Apps & Features uninstaller:
```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-installer.ps1
```

---

## Browser Extension Setup (Chrome / Edge / Brave)

1. Open `chrome://extensions` (or `edge://extensions` / `brave://extensions`).
2. Enable **Developer mode** and click **Load unpacked**.
3. Select the `extensions\mypass-browser` folder (or `%LOCALAPPDATA%\Programs\MyPass\extensions\mypass-browser` if installed via Setup).
4. Copy the generated 32-letter **Extension ID**.
5. Open **MyPass → Settings → Browser Autofill**, paste the Extension ID, and click **Connect Browser** *(or run `.\extensions\mypass-browser\install-host.ps1 -ExtensionId "<ID>"`)*.
6. Click **Reload (↻)** on the extension card and click any website email/password field!

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl + K` or `/` | Focus vault search bar |
| `Ctrl + N` | Create a new credential (or Secure Note when on Notes tab) |
| `Ctrl + L` | Lock vault immediately and wipe keys from RAM |
| `Esc` | Close modal / detail drawer / clear search |
| `Enter` | Submit unlock / creation form |

---

## Verification & Quality Gates

All workspace crates are verified against strict formatting, pedantic Clippy lints, and unit/integration tests:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Test coverage (**33 passing tests** across `mypass-core` and `mypass-host`):
- Encrypt/decrypt roundtrip, wrong-password rejection, header AAD tampering, ciphertext tampering, and nonce rotation
- Atomic file storage writes/backups & in-memory storage roundtrip
- Full session lifecycle (create, CRUD, reload, trash/restore/purge, `last_used_at`, lock/unlock, master password rotation)
- RFC 4180 Google Chrome CSV import/export roundtrip and deduplication
- RFC 6238 TOTP vectors & invalid Base32 rejection
- Vault health audit (weak/reused detection + passwordless Secure Notes & Trash exemption)
- Native Messaging 4-byte framing, phishing-resistant domain matching, and full host unlock/save/query/secret/lock flow

---

## Documentation

- [Software Requirements Specification (SRS)](docs/SRS.md)
- [Engineering, Security & Commit Guidelines](AGENTS.md)

---

## Author & License

- **Official Website**: [https://mypass.konx.cc/](https://mypass.konx.cc/)
- **Developer**: **Janaka Eranda** — [janakaeranda.konx.cc](https://janakaeranda.konx.cc/)

Dual-licensed under either of:
- [MIT License](https://opensource.org/licenses/MIT)
- [Apache License, Version 2.0](https://www.apache.org/licenses/LICENSE-2.0)
