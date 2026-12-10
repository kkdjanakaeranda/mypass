//! Pure Rust RFC 6238 Time-based One-Time Password (TOTP) generator.

use std::time::{SystemTime, UNIX_EPOCH};

use hmac::{Hmac, Mac};
use sha1::Sha1;
use zeroize::Zeroizing;

use crate::error::{VaultError, VaultResult};

const TOTP_PERIOD_SECS: u64 = 30;
const TOTP_MODULO: u32 = 1_000_000;

/// Live 6-digit TOTP code and remaining validity window in seconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TotpCode {
    /// Zero-padded 6-digit code.
    pub code: String,
    /// Seconds remaining until the next 30-second window.
    pub remaining_seconds: u64,
}

/// Generates the current 6-digit TOTP code for a Base32-encoded `secret`.
///
/// # Errors
/// Returns [`VaultError::Validation`] if `secret` is empty or invalid Base32.
pub fn current_totp(secret: &str) -> VaultResult<TotpCode> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    totp_at(secret, now)
}

/// Generates a 6-digit TOTP code for a Base32-encoded `secret` at `unix_secs`.
///
/// # Errors
/// Returns [`VaultError::Validation`] if `secret` is empty or invalid Base32.
pub fn totp_at(secret: &str, unix_secs: u64) -> VaultResult<TotpCode> {
    let key = decode_base32(secret)?;
    let counter = unix_secs / TOTP_PERIOD_SECS;
    let remaining_seconds = TOTP_PERIOD_SECS - (unix_secs % TOTP_PERIOD_SECS);

    let mut mac = Hmac::<Sha1>::new_from_slice(key.as_slice()).map_err(|_| VaultError::Crypto)?;
    mac.update(&counter.to_be_bytes());
    let result = mac.finalize().into_bytes();

    let offset = usize::from(result.get(19).copied().ok_or(VaultError::Crypto)? & 0x0F);
    let b0 = u32::from(result.get(offset).copied().ok_or(VaultError::Crypto)? & 0x7F);
    let b1 = u32::from(result.get(offset + 1).copied().ok_or(VaultError::Crypto)?);
    let b2 = u32::from(result.get(offset + 2).copied().ok_or(VaultError::Crypto)?);
    let b3 = u32::from(result.get(offset + 3).copied().ok_or(VaultError::Crypto)?);

    let binary = (b0 << 24) | (b1 << 16) | (b2 << 8) | b3;
    let otp = binary % TOTP_MODULO;

    Ok(TotpCode {
        code: format!("{otp:06}"),
        remaining_seconds,
    })
}

fn decode_base32(input: &str) -> VaultResult<Zeroizing<Vec<u8>>> {
    let cleaned: String = input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '=')
        .collect();
    if cleaned.is_empty() {
        return Err(VaultError::Validation(
            "TOTP secret cannot be empty".to_owned(),
        ));
    }

    let mut out = Zeroizing::new(Vec::with_capacity((cleaned.len() * 5) / 8));
    let mut buffer: u32 = 0;
    let mut bits_left: u8 = 0;

    for ch in cleaned.chars() {
        let val = match ch.to_ascii_uppercase() {
            'A'..='Z' => u32::from(ch.to_ascii_uppercase() as u8 - b'A'),
            '2'..='7' => u32::from(ch as u8 - b'2' + 26),
            _ => {
                return Err(VaultError::Validation(
                    "TOTP secret must be valid Base32 (A-Z, 2-7)".to_owned(),
                ));
            }
        };

        buffer = (buffer << 5) | val;
        bits_left += 5;

        if bits_left >= 8 {
            bits_left -= 8;
            let byte =
                u8::try_from((buffer >> bits_left) & 0xFF).map_err(|_| VaultError::Crypto)?;
            out.push(byte);
        }
    }

    if out.is_empty() {
        return Err(VaultError::Validation(
            "TOTP secret is too short".to_owned(),
        ));
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc6238_sha1_test_vector_matches() -> VaultResult<()> {
        // RFC 6238 ASCII secret "12345678901234567890" -> Base32 "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"
        let secret = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
        // At t = 59s, SHA1 8-digit is 94287082 -> 6-digit is 287082
        let res = totp_at(secret, 59)?;
        assert_eq!(res.code, "287082");
        assert_eq!(res.remaining_seconds, 1);
        Ok(())
    }

    #[test]
    fn invalid_base32_is_rejected() {
        assert!(matches!(
            totp_at("INVALID!189", 100),
            Err(VaultError::Validation(_))
        ));
    }
}
