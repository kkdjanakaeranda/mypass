<div align="center">
  <img src="crates/mypass-gui/assets/logo.png" alt="MyPass Logo" width="96" height="96" />
  <h1>MyPass</h1>
  <p><strong>Local-First, Pure Rust Desktop Password Wallet &amp; Browser Autofill Suite</strong></p>

  <p>
    <a href="https://mypass.konx.cc/"><img src="https://img.shields.io/badge/website-mypass.konx.cc-F25C54?style=flat-square" alt="Official Website" /></a>
    <img src="https://img.shields.io/badge/version-1.0.0-1E293B?style=flat-square" alt="Version 1.0.0" />
    <img src="https://img.shields.io/badge/rust-Pure%20Rust-000000?style=flat-square&logo=rust" alt="Pure Rust" />
    <img src="https://img.shields.io/badge/crypto-Argon2id%20%2B%20XChaCha20--Poly1305-10B981?style=flat-square" alt="Crypto" />
    <img src="https://img.shields.io/badge/cloud-100%25%20Offline-2563EB?style=flat-square" alt="100% Offline" />
    <img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-7C3AED?style=flat-square" alt="License" />
  </p>

  <p>
    <a href="https://mypass.konx.cc/"><strong>Official Website &amp; Download (mypass.konx.cc)</strong></a>
  </p>
</div>

---

**MyPass** is a zero-knowledge, offline-first password manager engineered in **Pure Rust**. It combines a decoupled cryptographic core (`mypass-core`), a modern frameless desktop interface (`mypass-gui` built with `iced`), a local Native Messaging bridge (`mypass-host`), and a Manifest V3 **Chrome / Edge / Brave** autofill extension (`extensions/mypass-browser`) — keeping every secret encrypted locally on your machine with zero cloud dependencies.

---

## Features

### Security & Cryptography (`mypass-core`)
- **Argon2id Key Derivation**: Memory-hard KDF (`64 MiB`, `3` iterations, unique 32-byte `OsRng` salt per vault).
- **XChaCha20-Poly1305 AEAD**: 256-bit authenticated encryption with a **fresh 24-byte random nonce on every save**.
- **Header Integrity (AAD)**: The entire 80-byte `MYPASS01` binary header is authenticated as Associated Data; any tampering invalidates decryption.
- **Memory Hygiene**: Keys, passwords, notes, and TOTP secrets use `zeroize::Zeroizing` / `ZeroizeOnDrop` and manual `[REDACTED]` `Debug` implementations.
- **Atomic Persistence**: Writes to `<vault>.tmp`, calls `sync_all()`, creates a rolling `<vault>.bak`, and atomically renames over `<vault>.mypass`.
- **Master Password Rotation**: Re-keys and atomically re-encrypts the vault with a fresh Argon2id salt without losing entries.
- **Zero-Panic Production Code**: Workspace lints forbid `unsafe_code` and deny `clippy::unwrap_used`, `clippy::expect_used`, `clippy::panic`, and `clippy::indexing_slicing`.

### Modern Desktop App (`mypass-gui`)
- **Frameless Dark & Light Titlebar**: Custom draggable window chrome with native minimize, maximize, and close controls that seamlessly match your active theme.
- **Edge-to-Edge Split Unlock Screen**: Auto-focused master password input, vault creation strength meter, and multi-vault switcher (`.mypass` files).
- **Dashboard Overview Home**:
  - Live **Circular SVG Security Score Ring** (`0–100`), Saved Credentials, Secure Notes, and 2FA Protected KPI cards.
  - Quick Actions bar (`+ New Login`, `+ Secure Note`, `Generate Password`, and live Browser Autofill connection status).
  - Actionable security alerts for weak/reused passwords, category breakdown tiles, pinned favorites, and recently updated items.
- **3-Column Brand Card Grid**:
  - 19 built-in **vector SVG brand logos** (Google, GitHub, YouTube, Figma, Spotify, Zoom, Netflix, Discord, Stripe, Webflow, Slack, Notion, Apple, Microsoft, AWS, Facebook, Instagram, LinkedIn, X) with brand-colored top accent strips.
  - **1-Click Quick-Copy** password button right on each card plus a slide-in detail drawer.
- **Dedicated Secure Notes**: Multi-line editor (`text_editor`), preview snippet cards, 1-click copy, and automatic exemption from weak-password audit penalties.
- **Built-In 2FA / TOTP Authenticator**: RFC 6238 SHA-1 TOTP generator with live 30-second countdown bar and one-click code copy.
- **CSPRNG Password Generator & Security Health Audit**: Configurable 8–64 character generator with strength estimation, plus live vault auditing for weak/fair and reused passwords.
- **Appearance & Ergonomics**: Light/Dark mode, 4 Accent Color themes (`Coral`, `Ocean`, `Emerald`, `Violet`), inline green **`Copied!`** feedback, 5-minute idle auto-lock, and 20-second automatic clipboard clearing.

### Chrome / Edge / Brave Browser Autofill (`mypass-host` + Extension)
- **Inline Autofill Popup**: Automatically appears when focusing email, username, or password fields on websites — unlock inline if locked, or autofill username + password (and copy live 2FA codes) in one click.
- **Auto-Save Login Toast**: Offers to save new or updated credentials straight into your encrypted `.mypass` vault on form submit.
- **Phishing-Resistant Domain Matching**: Matches exact hostnames and valid subdomains while rejecting lookalike domains (e.g. `evil-github.com`).
- **1-Click Setup Inside Settings**: Register the local Native Messaging host directly from **MyPass → Settings → Browser Autofill Integration** without touching PowerShell.

---

## Workspace Architecture

```text
mypass/
├── Cargo.toml                              # Workspace manifest & strict lints (v1.0.0)
├── AGENTS.md                               # Engineering, security & commit guidelines
├── docs/
│   └── SRS.md                              # Software Requirements Specification
├── crates/
│   ├── mypass-core/                        # 100% UI-agnostic Rust library
│   │   └── src/
│   │       ├── crypto.rs                   # Argon2id, XChaCha20-Poly1305, CSPRNG generator
│   │       ├── model.rs                    # Newtypes (EntryId, SecretString, Vault, Category)
│   │       ├── storage.rs                  # VaultStorage trait, AtomicFileStorage, InMemoryStorage
│   │       ├── session.rs                  # Locked/Unlocked session & master password rotation
│   │       ├── totp.rs                     # RFC 6238 SHA-1 TOTP 2FA generator
│   │       ├── audit.rs                    # Vault security health score & reuse detection
│   │       └── error.rs                    # Typed VaultError hierarchy (thiserror)
│   ├── mypass-gui/                         # Pure Rust desktop app (iced 0.13)
│   │   ├── assets/                         # Coral shield logo (PNG, ICO, 64x64 RGBA)
│   │   ├── build.rs                        # Embeds Windows .ico & PE version metadata
│   │   └── src/
│   │       ├── main.rs                     # Frameless window bootstrap & native icon
│   │       ├── app.rs                      # Elm-architecture state, views & shortcuts
│   │       ├── theme.rs                    # Light/Dark palettes & 4 accent color themes
│   │       ├── icons.rs                    # Crisp SVG UI icons & circular health ring
│   │       ├── brands.rs                   # 19 vector SVG service brand logos
│   │       ├── logo.rs                     # Vector SVG MyPass shield emblem
│   │       ├── config.rs                   # Non-secret user preferences (config.json)
│   │       └── browser_bridge.rs           # 1-click Native Messaging host registration
│   └── mypass-host/                        # Local Chrome/Edge Native Messaging host
│       └── src/
│           ├── main.rs                     # Stdin/stdout framed JSON event loop
│           ├── protocol.rs                 # 4-byte LE framing & redacted request types
│           ├── domain.rs                   # Hostname normalization & subdomain matcher
│           └── handler.rs                  # Stateful VaultSession handler with auto-lock
├── extensions/
│   └── mypass-browser/                     # Manifest V3 Chrome / Edge / Brave extension
│       ├── manifest.json
│       ├── background.js                   # Native Messaging service worker bridge
│       ├── content.js / content.css        # Inline autofill dropdown & save-login toast
│       ├── popup.html / popup.js / .css    # Toolbar vault popup
│       ├── assets/                         # 16px, 48px, 128px extension icons
│       └── install-host.ps1                # Optional CLI Windows registry installer
└── scripts/
    └── build-installer.ps1                 # Single-file Windows Setup builder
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
- **Windows 10/11** (primary target; `mypass-core` and `mypass-gui` also compile cross-platform on Linux/macOS)

### Run from Source
```powershell
# Launch the desktop app (release mode)
cargo run --release -p mypass-gui
```

### Build Release Binaries
```powershell
cargo build --release --workspace
```
Outputs:
- `target\release\mypass-gui.exe` — Desktop password wallet
- `target\release\mypass-host.exe` — Local browser Native Messaging host

### Build the Windows Setup Installer
Generate a standalone single-file Windows installer (`installer-dist\MyPass-Setup-1.0.0.exe`) with Desktop & Start Menu shortcuts, embedded icon, and Windows Apps & Features uninstaller:
```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-installer.ps1
```

---

## Browser Extension Setup (Chrome / Edge / Brave)

1. Open `chrome://extensions` (or `edge://extensions` / `brave://extensions`).
2. Enable **Developer mode** and click **Load unpacked**.
3. Select the `extensions\mypass-browser` folder (or `%LOCALAPPDATA%\Programs\MyPass\extensions\mypass-browser` if installed via Setup).
4. Copy the generated 32-letter **Extension ID**.
5. Open **MyPass → Settings → Browser Autofill Integration**, paste the Extension ID, and click **Connect Browser** *(or run `.\extensions\mypass-browser\install-host.ps1 -ExtensionId "<ID>"`)*.
6. Click **Reload (↻)** on the extension card and click any website email/password field!

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl + F` | Focus vault search bar |
| `Ctrl + N` | Create a new credential (or Secure Note when on Notes tab) |
| `Ctrl + L` | Lock vault immediately and wipe keys from RAM |
| `Esc` | Close detail drawer / cancel form / clear search |
| `Enter` | Submit unlock / creation form |

---

## Verification & Quality Gates

All workspace crates are verified against strict formatting, pedantic Clippy lints, and unit/integration tests:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Test coverage (**26 passing tests** across `mypass-core`, `mypass-gui`, and `mypass-host`):
- Encrypt/decrypt roundtrip, wrong-password rejection, header AAD tampering, ciphertext tampering, and nonce rotation
- Atomic file storage writes/backups & in-memory storage roundtrip
- Full session lifecycle (create, CRUD, lock/unlock, master password rotation)
- RFC 6238 TOTP vectors & invalid Base32 rejection
- Vault health audit (weak/reused detection + passwordless Secure Notes exemption)
- Native Messaging 4-byte framing, phishing-resistant domain matching, and full host unlock/save/query/secret/lock flow
- Brand detection and Chrome/Edge extension ID validation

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
