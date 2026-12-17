//! Windows Hello / Passkey biometric & PIN unlock using native Windows
//! `UserConsentVerifier` and `CurrentUser` DPAPI (`ProtectedData`).
//!
//! Keeps the vault's `Argon2id + XChaCha20-Poly1305` cryptography intact while
//! allowing 1-tap Fingerprint, Face, or PIN unlock without any `unsafe` Rust.

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use mypass_core::SecretString;
use zeroize::Zeroize;

/// Returns `true` if Windows Hello / Passkey unlock is enrolled for `vault_path`.
#[must_use]
pub fn is_enrolled(vault_path: &Path) -> bool {
    blob_path_for(vault_path).is_some_and(|p| p.exists())
}

/// Removes any enrolled Windows Hello / Passkey credential for `vault_path`.
pub fn disable(vault_path: &Path) {
    if let Some(path) = blob_path_for(vault_path) {
        let _ = fs::remove_file(path);
    }
}

/// Prompts for Windows Hello / Passkey verification, then protects `master_password`
/// with Windows `CurrentUser` DPAPI for `vault_path`.
///
/// # Errors
/// Returns a human-readable error if Windows Hello is unavailable, canceled, or DPAPI fails.
#[cfg(target_os = "windows")]
pub fn enroll(vault_path: &Path, master_password: &SecretString) -> Result<(), String> {
    if master_password.is_empty() {
        return Err("Master password cannot be empty.".to_owned());
    }

    verify_windows_hello("Enable Windows Hello / Passkey unlock for MyPass")?;

    let protected_b64 = dpapi_protect(master_password.expose())?;
    let path = blob_path_for(vault_path)
        .ok_or_else(|| "Could not resolve MyPass config directory.".to_owned())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Could not create config dir: {e}"))?;
    }
    fs::write(path, protected_b64).map_err(|e| format!("Could not save passkey token: {e}"))
}

/// Prompts for Windows Hello / Passkey verification and unwraps the DPAPI-protected
/// master password for `vault_path`.
///
/// # Errors
/// Returns a human-readable error if not enrolled, canceled, or DPAPI unprotect fails.
#[cfg(target_os = "windows")]
pub fn unlock(vault_path: &Path) -> Result<SecretString, String> {
    let path = blob_path_for(vault_path)
        .ok_or_else(|| "Could not resolve MyPass config directory.".to_owned())?;
    let protected_b64 = fs::read_to_string(&path)
        .map_err(|_| "Windows Hello / Passkey is not enabled for this vault.".to_owned())?;

    verify_windows_hello("Unlock MyPass Vault")?;

    let mut plain = dpapi_unprotect(protected_b64.trim())?;
    let secret = SecretString::new(&plain);
    plain.zeroize();
    Ok(secret)
}

#[cfg(not(target_os = "windows"))]
pub fn enroll(_vault_path: &Path, _master_password: &SecretString) -> Result<(), String> {
    Err("Windows Hello / Passkey unlock is currently supported on Windows.".to_owned())
}

#[cfg(not(target_os = "windows"))]
pub fn unlock(_vault_path: &Path) -> Result<SecretString, String> {
    Err("Windows Hello / Passkey unlock is currently supported on Windows.".to_owned())
}

fn blob_path_for(vault_path: &Path) -> Option<PathBuf> {
    let dirs = ProjectDirs::from("io", "mypass", "MyPass")?;
    let mut hasher = DefaultHasher::new();
    vault_path
        .to_string_lossy()
        .to_ascii_lowercase()
        .hash(&mut hasher);
    let key = hasher.finish();
    Some(dirs.config_dir().join(format!("passkey-{key:016x}.dat")))
}

#[cfg(target_os = "windows")]
fn verify_windows_hello(prompt: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let safe_prompt = prompt.replace('\'', "''");
    let script = format!(
        concat!(
            "$ErrorActionPreference='Stop';",
            "Add-Type -AssemblyName System.Runtime.WindowsRuntime;",
            "$asTaskGeneric=([System.WindowsRuntimeSystemExtensions].GetMethods() | ",
            "Where-Object {{ $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and ",
            "$_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' }})[0];",
            "Function Await($WinRtTask,$ResultType){{",
            "$asTask=$asTaskGeneric.MakeGenericMethod($ResultType);",
            "$netTask=$asTask.Invoke($null,@($WinRtTask));",
            "$netTask.Wait(-1)|Out-Null;$netTask.Result}};",
            "[Windows.Security.Credentials.UI.UserConsentVerifier,Windows.Security.Credentials.UI,ContentType=WindowsRuntime]|Out-Null;",
            "$avail=Await ([Windows.Security.Credentials.UI.UserConsentVerifier]::CheckAvailabilityAsync()) ([Windows.Security.Credentials.UI.UserConsentVerifierAvailability]);",
            "if($avail -ne 'Available'){{Write-Output ('UNAVAILABLE:'+$avail);exit 0}};",
            "$res=Await ([Windows.Security.Credentials.UI.UserConsentVerifier]::RequestVerificationAsync('{}')) ([Windows.Security.Credentials.UI.UserConsentVerificationResult]);",
            "Write-Output $res"
        ),
        safe_prompt
    );

    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Could not launch Windows Hello verifier: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if stdout == "Verified" {
        Ok(())
    } else if stdout.starts_with("UNAVAILABLE:") {
        Err("Windows Hello / Passkey is not configured on this PC. Enable PIN, Fingerprint, or Face in Windows Settings -> Sign-in options.".to_owned())
    } else if stdout == "Canceled" {
        Err("Windows Hello verification was canceled.".to_owned())
    } else {
        Err(format!(
            "Windows Hello verification did not succeed ({}).",
            if stdout.is_empty() {
                "unknown error"
            } else {
                &stdout
            }
        ))
    }
}

#[cfg(target_os = "windows")]
fn dpapi_protect(plaintext: &str) -> Result<String, String> {
    use std::io::Write;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let script = concat!(
        "$ErrorActionPreference='Stop';",
        "Add-Type -AssemblyName System.Security;",
        "$raw=[Console]::In.ReadToEnd();",
        "$bytes=[System.Text.Encoding]::UTF8.GetBytes($raw);",
        "$entropy=[System.Text.Encoding]::UTF8.GetBytes('MyPass-WindowsHello-v1');",
        "$enc=[System.Security.Cryptography.ProtectedData]::Protect($bytes,$entropy,[System.Security.Cryptography.DataProtectionScope]::CurrentUser);",
        "[Convert]::ToBase64String($enc)"
    );

    let mut child = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            script,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Could not launch DPAPI helper: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(plaintext.as_bytes())
            .map_err(|e| format!("Could not pass secret to DPAPI helper: {e}"))?;
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("DPAPI protect failed: {e}"))?;

    if !output.status.success() {
        return Err("Windows DPAPI encryption failed.".to_owned());
    }

    let encoded = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if encoded.is_empty() {
        return Err("Windows DPAPI returned empty output.".to_owned());
    }
    Ok(encoded)
}

#[cfg(target_os = "windows")]
fn dpapi_unprotect(encoded_b64: &str) -> Result<String, String> {
    use std::io::Write;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let script = concat!(
        "$ErrorActionPreference='Stop';",
        "Add-Type -AssemblyName System.Security;",
        "$b64=([Console]::In.ReadToEnd()).Trim();",
        "$enc=[Convert]::FromBase64String($b64);",
        "$entropy=[System.Text.Encoding]::UTF8.GetBytes('MyPass-WindowsHello-v1');",
        "$dec=[System.Security.Cryptography.ProtectedData]::Unprotect($enc,$entropy,[System.Security.Cryptography.DataProtectionScope]::CurrentUser);",
        "[System.Text.Encoding]::UTF8.GetString($dec)"
    );

    let mut child = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            script,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Could not launch DPAPI helper: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(encoded_b64.as_bytes())
            .map_err(|e| format!("Could not pass token to DPAPI helper: {e}"))?;
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("DPAPI unprotect failed: {e}"))?;

    if !output.status.success() {
        return Err(
            "Could not decrypt Windows Hello token. Unlock with your Master Password instead."
                .to_owned(),
        );
    }

    String::from_utf8(output.stdout)
        .map(|s| s.trim_end_matches(['\r', '\n']).to_owned())
        .map_err(|_| "Corrupted Windows Hello token.".to_owned())
}
