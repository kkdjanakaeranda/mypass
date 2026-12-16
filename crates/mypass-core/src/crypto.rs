//! Cryptographic primitives for `MyPass`.
//!
//! Implements:
//! - `Argon2id` key derivation with per-vault 32-byte random salts.
//! - `XChaCha20-Poly1305` AEAD encryption with 24-byte random nonces and full
//!   `MYPASS01` header authentication via AAD.
//! - CSPRNG password generation and strength estimation.

use std::fmt;

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand_core::{OsRng, RngCore};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::error::{VaultError, VaultResult};
use crate::model::{SecretString, Vault};

/// 8-byte magic header identifying a `MyPass` v1 vault file.
pub const VAULT_MAGIC: &[u8; 8] = b"MYPASS01";

/// Current binary vault format version.
pub const VAULT_FORMAT_VERSION: u32 = 1;

/// Exact byte length of the serialized [`VaultHeader`]:
/// `8 (magic) + 4 (version) + 12 (kdf params) + 32 (salt) + 24 (nonce) = 80`.
pub const HEADER_LEN: usize = 80;

/// Salt length in bytes (256 bits).
pub const SALT_LEN: usize = 32;

/// `XChaCha20-Poly1305` nonce length in bytes (192 bits).
pub const NONCE_LEN: usize = 24;

/// Derived symmetric key length in bytes (256 bits).
pub const KEY_LEN: usize = 32;

/// 256-bit symmetric master key wrapped in [`Zeroizing`] with redacted `Debug`.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct MasterKey([u8; KEY_LEN]);

impl MasterKey {
    /// Returns a borrowed view of the raw 32-byte key material.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; KEY_LEN] {
        &self.0
    }
}

impl fmt::Debug for MasterKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MasterKey([REDACTED])")
    }
}

/// `Argon2id` key derivation parameters stored in the vault header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KdfParams {
    /// Memory cost in KiB (default: 65,536 KiB = 64 MiB).
    pub m_cost_kib: u32,
    /// Time cost / iterations (default: 3).
    pub t_cost: u32,
    /// Parallelism / lanes (default: 1).
    pub p_cost: u32,
}

impl KdfParams {
    /// Production baseline `Argon2id` parameters (64 MiB, 3 iterations, 1 lane).
    pub const DEFAULT: Self = Self {
        m_cost_kib: 65_536,
        t_cost: 3,
        p_cost: 1,
    };

    /// Lightweight `Argon2id` parameters for deterministic unit tests only.
    #[cfg(test)]
    pub const FAST_FOR_TESTS: Self = Self {
        m_cost_kib: 1_024,
        t_cost: 1,
        p_cost: 1,
    };

    /// Validates parameter bounds before invoking `Argon2id`.
    ///
    /// # Errors
    /// Returns [`VaultError::InvalidFormat`] if any parameter is zero or invalid.
    pub fn validate(self) -> VaultResult<()> {
        if self.m_cost_kib < 8 || self.t_cost == 0 || self.p_cost == 0 {
            return Err(VaultError::InvalidFormat(
                "invalid Argon2id KDF parameters".to_owned(),
            ));
        }
        Ok(())
    }
}

impl Default for KdfParams {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Authenticated 80-byte plaintext header of a `.mypass` vault file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VaultHeader {
    /// Format version number.
    pub version: u32,
    /// `Argon2id` parameters used to derive the [`MasterKey`].
    pub kdf: KdfParams,
    /// Unique 32-byte per-vault salt.
    pub salt: [u8; SALT_LEN],
    /// Unique 24-byte per-save `XChaCha20-Poly1305` nonce.
    pub nonce: [u8; NONCE_LEN],
}

impl VaultHeader {
    /// Creates a new header with a fresh random salt and nonce.
    #[must_use]
    pub fn new_random(kdf: KdfParams) -> Self {
        Self {
            version: VAULT_FORMAT_VERSION,
            kdf,
            salt: random_bytes::<SALT_LEN>(),
            nonce: random_bytes::<NONCE_LEN>(),
        }
    }

    /// Serializes the header into its canonical 80-byte little-endian layout.
    #[must_use]
    pub fn to_bytes(&self) -> [u8; HEADER_LEN] {
        let mut buf = [0_u8; HEADER_LEN];
        let mut offset = 0;

        write_chunk(&mut buf, &mut offset, VAULT_MAGIC);
        write_chunk(&mut buf, &mut offset, &self.version.to_le_bytes());
        write_chunk(&mut buf, &mut offset, &self.kdf.m_cost_kib.to_le_bytes());
        write_chunk(&mut buf, &mut offset, &self.kdf.t_cost.to_le_bytes());
        write_chunk(&mut buf, &mut offset, &self.kdf.p_cost.to_le_bytes());
        write_chunk(&mut buf, &mut offset, &self.salt);
        write_chunk(&mut buf, &mut offset, &self.nonce);

        buf
    }

    /// Parses a [`VaultHeader`] from the leading 80 bytes of a vault blob.
    ///
    /// # Errors
    /// Returns [`VaultError::InvalidFormat`] if magic bytes, length, version,
    /// or KDF parameters are invalid.
    pub fn from_bytes(bytes: &[u8]) -> VaultResult<Self> {
        let header_slice = bytes
            .get(..HEADER_LEN)
            .ok_or_else(|| VaultError::InvalidFormat("vault file is truncated".to_owned()))?;

        let (magic, rest) = split_exact::<8>(header_slice)?;
        if &magic != VAULT_MAGIC {
            return Err(VaultError::InvalidFormat(
                "unrecognized vault magic bytes".to_owned(),
            ));
        }

        let (version_bytes, rest) = split_exact::<4>(rest)?;
        let version = u32::from_le_bytes(version_bytes);
        if version != VAULT_FORMAT_VERSION {
            return Err(VaultError::InvalidFormat(format!(
                "unsupported vault version: {version}"
            )));
        }

        let (m_bytes, rest) = split_exact::<4>(rest)?;
        let (t_bytes, rest) = split_exact::<4>(rest)?;
        let (p_bytes, rest) = split_exact::<4>(rest)?;

        let kdf = KdfParams {
            m_cost_kib: u32::from_le_bytes(m_bytes),
            t_cost: u32::from_le_bytes(t_bytes),
            p_cost: u32::from_le_bytes(p_bytes),
        };
        kdf.validate()?;

        let (salt, rest) = split_exact::<SALT_LEN>(rest)?;
        let (nonce, _) = split_exact::<NONCE_LEN>(rest)?;

        Ok(Self {
            version,
            kdf,
            salt,
            nonce,
        })
    }
}

/// Derives a 256-bit [`MasterKey`] from `password`, `salt`, and [`KdfParams`] using `Argon2id`.
///
/// # Errors
/// Returns [`VaultError::InvalidPassword`] if `password` is empty, or
/// [`VaultError::Crypto`] / [`VaultError::InvalidFormat`] if KDF fails.
pub fn derive_key(
    password: &SecretString,
    salt: &[u8; SALT_LEN],
    kdf: KdfParams,
) -> VaultResult<MasterKey> {
    if password.is_empty() {
        return Err(VaultError::InvalidPassword(
            "master password cannot be empty".to_owned(),
        ));
    }
    kdf.validate()?;

    let params = Params::new(kdf.m_cost_kib, kdf.t_cost, kdf.p_cost, Some(KEY_LEN))
        .map_err(|_| VaultError::Crypto)?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);

    let mut raw_key = Zeroizing::new([0_u8; KEY_LEN]);
    argon2
        .hash_password_into(password.expose().as_bytes(), salt, raw_key.as_mut())
        .map_err(|_| VaultError::Crypto)?;

    Ok(MasterKey(*raw_key))
}

/// Encrypts and authenticates `vault` into a complete `.mypass` binary payload.
///
/// Generates a fresh random 32-byte salt and 24-byte nonce, derives the key,
/// and authenticates the 80-byte header as AAD.
///
/// # Errors
/// Returns [`VaultError`] if password is empty, serialization fails, or encryption fails.
pub fn seal_vault(
    vault: &Vault,
    master_password: &SecretString,
    kdf: KdfParams,
) -> VaultResult<Vec<u8>> {
    let header = VaultHeader::new_random(kdf);
    let key = derive_key(master_password, &header.salt, header.kdf)?;
    seal_vault_with_key(vault, &key, header)
}

/// Re-encrypts `vault` using an already-derived [`MasterKey`] and a fresh random nonce.
///
/// Preserves the existing `salt` and `kdf` while rotating `nonce` on every save.
///
/// # Errors
/// Returns [`VaultError`] if serialization or AEAD encryption fails.
pub fn seal_vault_with_key(
    vault: &Vault,
    key: &MasterKey,
    mut header: VaultHeader,
) -> VaultResult<Vec<u8>> {
    header.nonce = random_bytes::<NONCE_LEN>();
    let header_bytes = header.to_bytes();

    let plaintext = Zeroizing::new(serde_json::to_vec(vault)?);
    let cipher = XChaCha20Poly1305::new(key.as_bytes().into());
    let nonce = XNonce::from_slice(&header.nonce);

    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plaintext.as_slice(),
                aad: &header_bytes,
            },
        )
        .map_err(|_| VaultError::Crypto)?;

    let mut out = Vec::with_capacity(HEADER_LEN + ciphertext.len());
    out.extend_from_slice(&header_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

/// Decrypts and authenticates a `.mypass` binary payload using `master_password`.
///
/// # Errors
/// Returns [`VaultError::InvalidFormat`] if the header is malformed, or
/// [`VaultError::AuthenticationFailed`] if the password is wrong or data was tampered with.
pub fn open_vault(
    data: &[u8],
    master_password: &SecretString,
) -> VaultResult<(Vault, VaultHeader, MasterKey)> {
    let header = VaultHeader::from_bytes(data)?;
    let key = derive_key(master_password, &header.salt, header.kdf)?;
    let (vault, verified_header) = open_vault_with_key(data, &key)?;
    Ok((vault, verified_header, key))
}

/// Decrypts and authenticates a `.mypass` binary payload using an already-derived [`MasterKey`].
///
/// Useful for reloading a vault modified by another local process (such as the browser host)
/// without re-running Argon2id. Returns [`VaultError::AuthenticationFailed`] if the vault's
/// master password/salt was rotated externally.
///
/// # Errors
/// Returns [`VaultError::InvalidFormat`] if the header/payload is malformed, or
/// [`VaultError::AuthenticationFailed`] if decryption/authentication fails.
pub fn open_vault_with_key(data: &[u8], key: &MasterKey) -> VaultResult<(Vault, VaultHeader)> {
    let header = VaultHeader::from_bytes(data)?;
    let ciphertext = data
        .get(HEADER_LEN..)
        .ok_or_else(|| VaultError::InvalidFormat("missing ciphertext payload".to_owned()))?;
    if ciphertext.is_empty() {
        return Err(VaultError::InvalidFormat(
            "empty ciphertext payload".to_owned(),
        ));
    }

    let header_bytes = header.to_bytes();
    let cipher = XChaCha20Poly1305::new(key.as_bytes().into());
    let nonce = XNonce::from_slice(&header.nonce);

    let plaintext = Zeroizing::new(
        cipher
            .decrypt(
                nonce,
                Payload {
                    msg: ciphertext,
                    aad: &header_bytes,
                },
            )
            .map_err(|_| VaultError::AuthenticationFailed)?,
    );

    let vault: Vault = serde_json::from_slice(plaintext.as_slice())?;
    Ok((vault, header))
}

/// Configuration for CSPRNG password generation.
// Independent UI toggle options map 1:1 to these boolean flags.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PasswordGeneratorConfig {
    /// Desired password length (supported range: 8..=128).
    pub length: usize,
    /// Include uppercase ASCII letters (`A-Z`).
    pub uppercase: bool,
    /// Include lowercase ASCII letters (`a-z`).
    pub lowercase: bool,
    /// Include ASCII digits (`0-9`).
    pub digits: bool,
    /// Include punctuation symbols.
    pub symbols: bool,
    /// Exclude visually ambiguous characters (`0`, `O`, `o`, `1`, `l`, `I`).
    pub exclude_ambiguous: bool,
}

impl Default for PasswordGeneratorConfig {
    fn default() -> Self {
        Self {
            length: 20,
            uppercase: true,
            lowercase: true,
            digits: true,
            symbols: true,
            exclude_ambiguous: false,
        }
    }
}

/// Generates a cryptographically secure random password using `OsRng`.
///
/// Guarantees at least one character from each enabled character class when
/// `length` is at least the number of enabled classes.
///
/// # Errors
/// Returns [`VaultError::Validation`] if `length` is outside `8..=128` or no
/// character classes are enabled.
pub fn generate_password(config: &PasswordGeneratorConfig) -> VaultResult<SecretString> {
    if !(8..=128).contains(&config.length) {
        return Err(VaultError::Validation(
            "password length must be between 8 and 128".to_owned(),
        ));
    }

    let pools = build_char_pools(config);
    if pools.is_empty() {
        return Err(VaultError::Validation(
            "at least one character class must be enabled".to_owned(),
        ));
    }

    let combined: Vec<u8> = pools.iter().flat_map(|p| p.iter().copied()).collect();
    let mut chars: Vec<u8> = Vec::with_capacity(config.length);

    // Ensure at least one character from each enabled pool
    for pool in &pools {
        chars.push(pick_random_byte(pool)?);
    }

    while chars.len() < config.length {
        chars.push(pick_random_byte(&combined)?);
    }

    // Fisher-Yates shuffle using OsRng so guaranteed characters aren't predictable
    fisher_yates_shuffle(&mut chars);

    let password = String::from_utf8(chars).map_err(|_| VaultError::Crypto)?;
    Ok(SecretString::new(password))
}

/// Qualitative password strength classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PasswordStrength {
    /// Easily guessed or too short.
    Weak,
    /// Acceptable for low-risk use, but could be stronger.
    Fair,
    /// Good entropy for general accounts.
    Strong,
    /// High entropy suitable for a master password.
    VeryStrong,
}

impl fmt::Display for PasswordStrength {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Weak => "Weak",
            Self::Fair => "Fair",
            Self::Strong => "Strong",
            Self::VeryStrong => "Very Strong",
        };
        f.write_str(label)
    }
}

/// Estimates the strength of a candidate password based on length and character diversity.
#[must_use]
pub fn estimate_strength(password: &str) -> PasswordStrength {
    let len = password.chars().count();
    if len < 8 {
        return PasswordStrength::Weak;
    }

    let has_lower = password.chars().any(|c| c.is_ascii_lowercase());
    let has_upper = password.chars().any(|c| c.is_ascii_uppercase());
    let has_digit = password.chars().any(|c| c.is_ascii_digit());
    let has_symbol = password
        .chars()
        .any(|c| !c.is_ascii_alphanumeric() && !c.is_whitespace());

    let classes = [has_lower, has_upper, has_digit, has_symbol]
        .into_iter()
        .filter(|&present| present)
        .count();

    match (len, classes) {
        (16.., 3..) | (20.., 2..) => PasswordStrength::VeryStrong,
        (12.., 3..) | (14.., 2..) => PasswordStrength::Strong,
        (8.., 2..) => PasswordStrength::Fair,
        _ => PasswordStrength::Weak,
    }
}

fn build_char_pools(config: &PasswordGeneratorConfig) -> Vec<Vec<u8>> {
    const UPPER: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    const LOWER: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
    const DIGITS: &[u8] = b"0123456789";
    const SYMBOLS: &[u8] = b"!@#$%^&*()-_=+[]{};:,.<>?";
    const AMBIGUOUS: &[u8] = b"0Oo1lI";

    let filter_pool = |raw: &[u8]| -> Vec<u8> {
        raw.iter()
            .copied()
            .filter(|b| !config.exclude_ambiguous || !AMBIGUOUS.contains(b))
            .collect()
    };

    let mut pools = Vec::new();
    if config.uppercase {
        pools.push(filter_pool(UPPER));
    }
    if config.lowercase {
        pools.push(filter_pool(LOWER));
    }
    if config.digits {
        pools.push(filter_pool(DIGITS));
    }
    if config.symbols {
        pools.push(filter_pool(SYMBOLS));
    }
    pools.retain(|p| !p.is_empty());
    pools
}

fn pick_random_byte(pool: &[u8]) -> VaultResult<u8> {
    if pool.is_empty() {
        return Err(VaultError::Validation("empty character pool".to_owned()));
    }
    // Rejection sampling avoids modulo bias
    let len = u32::try_from(pool.len()).map_err(|_| VaultError::Crypto)?;
    let limit = u32::MAX - (u32::MAX % len);
    loop {
        let candidate = OsRng.next_u32();
        if candidate < limit {
            let idx = usize::try_from(candidate % len).map_err(|_| VaultError::Crypto)?;
            if let Some(&byte) = pool.get(idx) {
                return Ok(byte);
            }
        }
    }
}

fn fisher_yates_shuffle(bytes: &mut [u8]) {
    let n = bytes.len();
    for i in (1..n).rev() {
        let Ok(bound) = u32::try_from(i + 1) else {
            continue;
        };
        let limit = u32::MAX - (u32::MAX % bound);
        let j = loop {
            let candidate = OsRng.next_u32();
            if candidate < limit {
                if let Ok(idx) = usize::try_from(candidate % bound) {
                    break idx;
                }
            }
        };
        bytes.swap(i, j);
    }
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut buf = [0_u8; N];
    OsRng.fill_bytes(&mut buf);
    buf
}

fn write_chunk(dest: &mut [u8], offset: &mut usize, src: &[u8]) {
    let end = *offset + src.len();
    if let Some(target) = dest.get_mut(*offset..end) {
        target.copy_from_slice(src);
        *offset = end;
    }
}

fn split_exact<const N: usize>(input: &[u8]) -> VaultResult<([u8; N], &[u8])> {
    let head = input
        .get(..N)
        .ok_or_else(|| VaultError::InvalidFormat("unexpected end of vault header".to_owned()))?;
    let tail = input
        .get(N..)
        .ok_or_else(|| VaultError::InvalidFormat("unexpected end of vault header".to_owned()))?;
    let mut array = [0_u8; N];
    array.copy_from_slice(head);
    Ok((array, tail))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Category, VaultEntry};

    #[test]
    fn seal_and_open_vault_roundtrip() -> VaultResult<()> {
        let mut vault = Vault::new();
        vault.add_entry(VaultEntry::new(
            "GitHub",
            "janaka",
            SecretString::new("gh_pass_123"),
            Some("https://github.com".to_owned()),
            None,
            Category::Work,
        )?);

        let master = SecretString::new("CorrectHorseBatteryStaple!");
        let sealed = seal_vault(&vault, &master, KdfParams::FAST_FOR_TESTS)?;
        let (opened, header, _key) = open_vault(&sealed, &master)?;

        assert_eq!(header.version, VAULT_FORMAT_VERSION);
        assert_eq!(opened, vault);
        Ok(())
    }

    #[test]
    fn wrong_password_is_rejected() -> VaultResult<()> {
        let vault = Vault::new();
        let master = SecretString::new("RightPassword!123");
        let wrong = SecretString::new("WrongPassword!123");

        let sealed = seal_vault(&vault, &master, KdfParams::FAST_FOR_TESTS)?;
        let res = open_vault(&sealed, &wrong);
        assert!(matches!(res, Err(VaultError::AuthenticationFailed)));
        Ok(())
    }

    #[test]
    fn tampered_header_aad_is_rejected() -> VaultResult<()> {
        let vault = Vault::new();
        let master = SecretString::new("RightPassword!123");
        let mut sealed = seal_vault(&vault, &master, KdfParams::FAST_FOR_TESTS)?;

        // Flip a bit in the salt (inside the 80-byte AAD header)
        if let Some(byte) = sealed.get_mut(25) {
            *byte ^= 0xFF;
        }

        let res = open_vault(&sealed, &master);
        assert!(matches!(res, Err(VaultError::AuthenticationFailed)));
        Ok(())
    }

    #[test]
    fn tampered_ciphertext_is_rejected() -> VaultResult<()> {
        let vault = Vault::new();
        let master = SecretString::new("RightPassword!123");
        let mut sealed = seal_vault(&vault, &master, KdfParams::FAST_FOR_TESTS)?;

        let last_idx = sealed.len().saturating_sub(1);
        if let Some(byte) = sealed.get_mut(last_idx) {
            *byte ^= 0x01;
        }

        let res = open_vault(&sealed, &master);
        assert!(matches!(res, Err(VaultError::AuthenticationFailed)));
        Ok(())
    }

    #[test]
    fn truncated_or_bad_magic_header_fails_format_check() {
        let master = SecretString::new("Password123!");
        assert!(matches!(
            open_vault(b"SHORT", &master),
            Err(VaultError::InvalidFormat(_))
        ));

        let mut bad_magic = vec![0_u8; HEADER_LEN + 16];
        if let Some(prefix) = bad_magic.get_mut(..8) {
            prefix.copy_from_slice(b"NOTMYPAS");
        }
        assert!(matches!(
            open_vault(&bad_magic, &master),
            Err(VaultError::InvalidFormat(_))
        ));
    }

    #[test]
    fn nonce_rotates_on_every_save() -> VaultResult<()> {
        let vault = Vault::new();
        let master = SecretString::new("MasterPass!99");
        let sealed_1 = seal_vault(&vault, &master, KdfParams::FAST_FOR_TESTS)?;
        let (_, header_1, key) = open_vault(&sealed_1, &master)?;

        let sealed_2 = seal_vault_with_key(&vault, &key, header_1)?;
        let header_2 = VaultHeader::from_bytes(&sealed_2)?;

        assert_ne!(header_1.nonce, header_2.nonce);
        Ok(())
    }

    #[test]
    fn password_generator_respects_config_and_excludes_ambiguous() -> VaultResult<()> {
        let cfg = PasswordGeneratorConfig {
            length: 24,
            uppercase: true,
            lowercase: true,
            digits: true,
            symbols: true,
            exclude_ambiguous: true,
        };
        let pw = generate_password(&cfg)?;
        let raw = pw.expose();
        assert_eq!(raw.len(), 24);
        assert!(raw.chars().any(|c| c.is_ascii_uppercase()));
        assert!(raw.chars().any(|c| c.is_ascii_lowercase()));
        assert!(raw.chars().any(|c| c.is_ascii_digit()));
        assert!(raw.chars().any(|c| !c.is_ascii_alphanumeric()));
        for forbidden in ['0', 'O', 'o', '1', 'l', 'I'] {
            assert!(!raw.contains(forbidden));
        }
        Ok(())
    }

    #[test]
    fn strength_estimator_classifies_passwords() {
        assert_eq!(estimate_strength("12345"), PasswordStrength::Weak);
        assert_eq!(estimate_strength("abcdefgh12"), PasswordStrength::Fair);
        assert_eq!(estimate_strength("Abcdefgh1234!"), PasswordStrength::Strong);
        assert_eq!(
            estimate_strength("Correct-Horse-Battery-99!"),
            PasswordStrength::VeryStrong
        );
    }
}
