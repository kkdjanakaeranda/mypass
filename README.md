# MyPass

**MyPass** is a professional, local-first, Pure Rust desktop password wallet built with a decoupled core library (`mypass-core`) and an `iced` desktop GUI (`mypass-gui`).

## Documentation

- [Software Requirements Specification (SRS)](docs/SRS.md)
- [Agent & Engineering Guidelines](AGENTS.md)

## Architecture

- `crates/mypass-core` — Domain models, Argon2id + XChaCha20-Poly1305 cryptography, memory zeroization, atomic storage, password generation, and tests.
- `crates/mypass-gui` — Pure Rust desktop application built with `iced` (Elm architecture).
