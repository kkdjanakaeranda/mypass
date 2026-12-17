//! Google Chrome / Edge / Brave compatible CSV password import and export.
//!
//! Uses the standard Chrome Password Manager CSV schema:
//! `name,url,username,password,note` (also accepts legacy 4-column exports
//! without `note`). Implements RFC 4180 quoting and escaping with zero
//! external dependencies and zero panics.

use zeroize::Zeroizing;

use crate::error::{VaultError, VaultResult};
use crate::model::{Category, SecretString, Vault, VaultEntry};

/// Summary of a CSV password import operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CsvImportSummary {
    /// Number of newly imported credential entries.
    pub imported: usize,
    /// Number of entries skipped because an identical entry already existed.
    pub skipped_duplicates: usize,
    /// Number of blank or malformed rows skipped during import.
    pub skipped_invalid: usize,
}

/// Result of parsing a Google Chrome CSV payload before deduplication.
#[derive(Debug)]
pub struct ParsedCsvImport {
    /// Validated credential entries parsed from the CSV.
    pub entries: Vec<VaultEntry>,
    /// Count of blank or invalid rows skipped.
    pub skipped_invalid: usize,
}

/// Exports all non-note credential entries in `vault` to a Google Chrome-compatible CSV string.
///
/// The returned buffer is wrapped in [`Zeroizing`] so plaintext passwords are
/// scrubbed from memory once written to disk.
#[must_use]
pub fn export_google_csv(vault: &Vault) -> (Zeroizing<String>, usize) {
    let mut out = Zeroizing::new(String::from("name,url,username,password,note\n"));
    let mut count = 0_usize;

    for entry in vault.active_entries() {
        // Pure passwordless secure notes have no Chrome password equivalent.
        if entry.category() == Category::Notes
            && entry.username().is_empty()
            && entry.password().is_empty()
        {
            continue;
        }

        let name = csv_escape(entry.title());
        let url = csv_escape(entry.url().unwrap_or_default());
        let username = csv_escape(entry.username());
        let password = csv_escape(entry.password().expose());
        let note = csv_escape(entry.notes().map_or("", SecretString::expose));

        out.push_str(&name);
        out.push(',');
        out.push_str(&url);
        out.push(',');
        out.push_str(&username);
        out.push(',');
        out.push_str(&password);
        out.push(',');
        out.push_str(&note);
        out.push('\n');
        count += 1;
    }

    (out, count)
}

/// Parses a Google Chrome / Edge / Brave password CSV string into validated [`VaultEntry`] items.
///
/// Accepts both 5-column (`name,url,username,password,note`) and 4-column
/// (`name,url,username,password`) headers, with optional UTF-8 BOM and CRLF/LF endings.
///
/// # Errors
/// Returns [`VaultError::InvalidFormat`] if the CSV is empty or missing required Chrome columns.
pub fn parse_google_csv(csv_text: &str) -> VaultResult<ParsedCsvImport> {
    let cleaned = csv_text.strip_prefix('\u{feff}').unwrap_or(csv_text);
    let rows = parse_rfc4180_rows(cleaned);

    let Some(header) = rows.first() else {
        return Err(VaultError::InvalidFormat("CSV file is empty".to_owned()));
    };

    let cols = ColumnMap::from_header(header)?;
    let mut entries = Vec::new();
    let mut skipped_invalid = 0_usize;

    for row in rows.iter().skip(1) {
        if row.iter().all(|cell| cell.trim().is_empty()) {
            continue;
        }

        let name = cols.get(row, cols.name).trim();
        let url = cols.get(row, cols.url).trim();
        let username = cols.get(row, cols.username).trim();
        let password = cols.get(row, cols.password);
        let note = cols.note.map_or("", |idx| cols.get(row, idx).trim());

        if username.is_empty() && password.is_empty() {
            skipped_invalid += 1;
            continue;
        }

        let title = if !name.is_empty() {
            name.to_owned()
        } else if let Some(host) = extract_title_from_url(url) {
            host
        } else {
            "Imported Login".to_owned()
        };

        let url_opt = (!url.is_empty()).then(|| url.to_owned());
        let note_opt = (!note.is_empty()).then(|| SecretString::new(note));

        match VaultEntry::new(
            title,
            username,
            SecretString::new(password),
            url_opt,
            note_opt,
            Category::Login,
        ) {
            Ok(entry) => entries.push(entry),
            Err(_) => skipped_invalid += 1,
        }
    }

    Ok(ParsedCsvImport {
        entries,
        skipped_invalid,
    })
}

/// Returns `true` if `vault` already contains an entry matching `candidate`'s site, username,
/// and password.
#[must_use]
pub(crate) fn is_duplicate_entry(vault: &Vault, candidate: &VaultEntry) -> bool {
    let cand_url = candidate
        .url()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let cand_title = candidate.title().trim().to_ascii_lowercase();
    let cand_user = candidate.username().trim().to_ascii_lowercase();
    let cand_pass = candidate.password().expose();

    vault.active_entries().any(|existing| {
        let same_user = existing.username().trim().to_ascii_lowercase() == cand_user;
        let same_pass = existing.password().expose() == cand_pass;
        if !same_user || !same_pass {
            return false;
        }
        let ex_url = existing
            .url()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if !cand_url.is_empty() && !ex_url.is_empty() {
            ex_url == cand_url
        } else {
            existing.title().trim().to_ascii_lowercase() == cand_title
        }
    })
}

struct ColumnMap {
    name: usize,
    url: usize,
    username: usize,
    password: usize,
    note: Option<usize>,
}

impl ColumnMap {
    fn from_header(header: &[String]) -> VaultResult<Self> {
        let find = |candidates: &[&str]| -> Option<usize> {
            header.iter().position(|col| {
                let norm = col.trim().to_ascii_lowercase();
                candidates.iter().any(|c| norm == *c)
            })
        };

        let url = find(&["url", "origin", "website"]);
        let name = find(&["name", "title"]).or(url);
        let username = find(&["username", "login", "email"]);
        let password = find(&["password"]);
        let note = find(&["note", "notes", "extra"]);

        let (Some(name), Some(url), Some(username), Some(password)) =
            (name, url, username, password)
        else {
            return Err(VaultError::InvalidFormat(
                "CSV header must include Chrome columns: name,url,username,password".to_owned(),
            ));
        };

        Ok(Self {
            name,
            url,
            username,
            password,
            note,
        })
    }

    fn get<'a>(&self, row: &'a [String], idx: usize) -> &'a str {
        let _ = self;
        row.get(idx).map_or("", String::as_str)
    }
}

fn csv_escape(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        let escaped = field.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        field.to_owned()
    }
}

fn extract_title_from_url(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(trimmed);
    let host = rest.split(['/', '?', '#']).next()?.trim();
    let clean = host.strip_prefix("www.").unwrap_or(host);
    (!clean.is_empty()).then(|| clean.to_owned())
}

/// RFC 4180 CSV parser supporting quoted fields, `""` escapes, and embedded newlines.
fn parse_rfc4180_rows(input: &str) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut current_field = String::new();
    let mut in_quotes = false;
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    let _ = chars.next();
                    current_field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                current_field.push(ch);
            }
            continue;
        }

        match ch {
            '"' if current_field.is_empty() => {
                in_quotes = true;
            }
            ',' => {
                current_row.push(std::mem::take(&mut current_field));
            }
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    let _ = chars.next();
                }
                current_row.push(std::mem::take(&mut current_field));
                rows.push(std::mem::take(&mut current_row));
            }
            '\n' => {
                current_row.push(std::mem::take(&mut current_field));
                rows.push(std::mem::take(&mut current_row));
            }
            other => {
                current_field.push(other);
            }
        }
    }

    if !current_field.is_empty() || !current_row.is_empty() {
        current_row.push(current_field);
        rows.push(current_row);
    }

    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn google_csv_roundtrip_handles_commas_quotes_and_multiline_notes() -> VaultResult<()> {
        let mut vault = Vault::new();
        let entry = VaultEntry::new(
            "GitHub, Inc.",
            "dev@example.com",
            SecretString::new("P@ss,\"word\",123"),
            Some("https://github.com/login".to_owned()),
            Some(SecretString::new("Line 1\nLine \"2\", ok")),
            Category::Work,
        )?;
        let pure_note = VaultEntry::new(
            "Private Memo",
            "",
            SecretString::new(""),
            None,
            Some(SecretString::new("keep local")),
            Category::Notes,
        )?;
        vault.add_entry(entry);
        vault.add_entry(pure_note);

        let (csv, exported_count) = export_google_csv(&vault);
        assert_eq!(exported_count, 1);
        assert!(csv.starts_with("name,url,username,password,note\n"));

        let parsed = parse_google_csv(&csv)?;
        assert_eq!(parsed.skipped_invalid, 0);
        assert_eq!(parsed.entries.len(), 1);

        let first = parsed.entries.first().ok_or(VaultError::EntryNotFound)?;
        assert_eq!(first.title(), "GitHub, Inc.");
        assert_eq!(first.url(), Some("https://github.com/login"));
        assert_eq!(first.username(), "dev@example.com");
        assert_eq!(first.password().expose(), "P@ss,\"word\",123");
        assert_eq!(
            first.notes().map(SecretString::expose),
            Some("Line 1\nLine \"2\", ok")
        );
        Ok(())
    }

    #[test]
    fn parses_legacy_four_column_chrome_csv_with_bom_and_crlf() -> VaultResult<()> {
        let csv = "\u{feff}name,url,username,password\r\n,https://www.konx.cc/login,user@konx.cc,MySecret!99\r\n,,,\r\n";
        let parsed = parse_google_csv(csv)?;
        assert_eq!(parsed.entries.len(), 1);
        let first = parsed.entries.first().ok_or(VaultError::EntryNotFound)?;
        assert_eq!(first.title(), "konx.cc");
        assert_eq!(first.username(), "user@konx.cc");
        assert_eq!(first.password().expose(), "MySecret!99");
        Ok(())
    }

    #[test]
    fn rejects_invalid_csv_header() {
        let res = parse_google_csv("foo,bar,baz\n1,2,3\n");
        assert!(matches!(res, Err(VaultError::InvalidFormat(_))));
    }
}
