//! Chrome/Edge Native Messaging framing and typed JSON request/response protocol.

use std::fmt;
use std::io::{self, Read, Write};

use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

/// Maximum accepted Native Messaging frame size (1 MiB per Chrome specification).
const MAX_FRAME_BYTES: usize = 1024 * 1024;

/// Incoming JSON message from the browser extension.
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum HostRequest {
    /// Query current lock state and vault metadata.
    Status,
    /// Unlock the vault with the user's master password.
    Unlock {
        /// Master password (scrubbed after use).
        master_password: String,
    },
    /// Unlock the vault via Windows Hello / Passkey (DPAPI-protected token).
    UnlockPasskey,
    /// Lock the vault and zeroize keys from RAM immediately.
    Lock,
    /// Find entries matching a browser tab's domain (metadata only, no passwords).
    Query {
        /// Current tab hostname (e.g. `github.com`).
        domain: String,
    },
    /// Retrieve credentials for a specific entry ID selected by the user.
    GetSecret {
        /// Entry UUID string.
        id: String,
        /// Current tab hostname for domain verification.
        domain: String,
    },
    /// Save or update a login credential captured from a browser form.
    Save {
        /// Display title (e.g. `GitHub`).
        title: String,
        /// Login username or email.
        username: String,
        /// Login password.
        password: String,
        /// Page URL or origin.
        url: String,
    },
}

impl fmt::Debug for HostRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Status => f.write_str("HostRequest::Status"),
            Self::Unlock { .. } => {
                f.write_str("HostRequest::Unlock { master_password: [REDACTED] }")
            }
            Self::UnlockPasskey => f.write_str("HostRequest::UnlockPasskey"),
            Self::Lock => f.write_str("HostRequest::Lock"),
            Self::Query { domain } => f
                .debug_struct("HostRequest::Query")
                .field("domain", domain)
                .finish(),
            Self::GetSecret { id, domain } => f
                .debug_struct("HostRequest::GetSecret")
                .field("id", id)
                .field("domain", domain)
                .finish(),
            Self::Save { title, url, .. } => f
                .debug_struct("HostRequest::Save")
                .field("title", title)
                .field("url", url)
                .field("password", &"[REDACTED]")
                .finish(),
        }
    }
}

/// Non-secret metadata for a matching vault entry shown in the browser popup.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EntrySummary {
    /// Entry UUID string.
    pub id: String,
    /// Human-readable entry title.
    pub title: String,
    /// Username or email.
    pub username: String,
    /// Stored URL, if any.
    pub url: Option<String>,
    /// Whether this entry has a 2FA/TOTP secret configured.
    pub has_totp: bool,
}

/// Secret payload returned only when the user explicitly triggers autofill.
#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct FillSecret {
    /// Username or email to fill.
    pub username: String,
    /// Password to fill.
    pub password: String,
    /// Current 6-digit TOTP code if configured.
    pub totp_code: Option<String>,
}

impl fmt::Debug for FillSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FillSecret")
            .field("username", &self.username)
            .field("password", &"[REDACTED]")
            .field("totp_code", &self.totp_code.as_ref().map(|_| "[REDACTED]"))
            .finish()
    }
}

/// Active desktop UI appearance preferences synced to the browser extension.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiTheme {
    /// Whether dark mode is enabled in `MyPass`.
    pub dark_mode: bool,
    /// Accent color name (`"coral"`, `"ocean"`, `"emerald"`, or `"violet"`).
    pub accent: String,
}

/// Outgoing JSON message sent back to the browser extension.
#[derive(Debug, Serialize, Deserialize)]
pub struct HostResponse {
    /// Whether the request succeeded.
    pub ok: bool,
    /// Whether the vault is currently unlocked.
    pub unlocked: bool,
    /// Active vault filename (e.g. `default.mypass`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vault_name: Option<String>,
    /// Total number of entries when unlocked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry_count: Option<usize>,
    /// Matching entry metadata for `query`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entries: Option<Vec<EntrySummary>>,
    /// Autofill secret payload for `get_secret`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret: Option<FillSecret>,
    /// Optional status or error message (never contains raw secrets).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Current `MyPass` desktop UI theme (accent color & dark/light mode).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<UiTheme>,
    /// Whether Windows Hello / Passkey unlock is enrolled for the active vault.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub passkey_available: Option<bool>,
}

impl HostResponse {
    /// Constructs a failure response without leaking secrets.
    #[must_use]
    pub fn error(unlocked: bool, msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            unlocked,
            vault_name: None,
            entry_count: None,
            entries: None,
            secret: None,
            message: Some(msg.into()),
            theme: None,
            passkey_available: None,
        }
    }
}

/// Reads a single length-prefixed Native Messaging JSON frame from `reader`.
///
/// Returns `Ok(None)` cleanly on EOF (browser closed the native port).
///
/// # Errors
/// Returns an `io::Error` if the frame is truncated, exceeds 1 MiB, or contains invalid JSON.
pub fn read_frame<R: Read>(reader: &mut R) -> io::Result<Option<HostRequest>> {
    let mut len_buf = [0_u8; 4];
    match reader.read_exact(&mut len_buf) {
        Ok(()) => {}
        Err(err) if err.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(err) => return Err(err),
    }

    let len = u32::from_le_bytes(len_buf) as usize;
    if len == 0 || len > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid native messaging frame length",
        ));
    }

    let mut payload = vec![0_u8; len];
    reader.read_exact(&mut payload)?;

    let req = serde_json::from_slice(&payload)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    payload.zeroize();
    Ok(Some(req))
}

/// Writes a single length-prefixed Native Messaging JSON frame to `writer`.
///
/// # Errors
/// Returns an `io::Error` if serialization fails or writing to `writer` fails.
pub fn write_frame<W: Write>(writer: &mut W, response: &HostResponse) -> io::Result<()> {
    let mut payload = serde_json::to_vec(response)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;

    let len = u32::try_from(payload.len()).map_err(|_| {
        io::Error::new(io::ErrorKind::InvalidData, "response exceeds 32-bit length")
    })?;

    writer.write_all(&len.to_le_bytes())?;
    writer.write_all(&payload)?;
    writer.flush()?;
    payload.zeroize();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn native_messaging_frame_roundtrip() -> io::Result<()> {
        let mut buf = Vec::new();
        let resp = HostResponse {
            ok: true,
            unlocked: true,
            vault_name: Some("default.mypass".to_owned()),
            entry_count: Some(3),
            entries: None,
            secret: None,
            message: None,
            theme: None,
            passkey_available: None,
        };
        write_frame(&mut buf, &resp)?;

        let header: [u8; 4] = buf
            .get(..4)
            .and_then(|s| s.try_into().ok())
            .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "short frame"))?;
        let len = u32::from_le_bytes(header) as usize;
        assert_eq!(len + 4, buf.len());

        let req_json = br#"{"action":"query","domain":"github.com"}"#;
        let req_len = u32::try_from(req_json.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "len overflow"))?;
        let mut req_bytes = Vec::new();
        req_bytes.extend_from_slice(&req_len.to_le_bytes());
        req_bytes.extend_from_slice(req_json);

        let mut cursor = Cursor::new(req_bytes);
        let decoded = read_frame(&mut cursor)?;
        assert!(matches!(
            decoded,
            Some(HostRequest::Query { ref domain }) if domain == "github.com"
        ));
        Ok(())
    }
}
