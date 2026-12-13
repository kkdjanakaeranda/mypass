//! Domain extraction and phishing-resistant hostname matching for browser autofill.

/// Extracts the normalized lowercase hostname (without port) from a URL or bare host.
#[must_use]
pub fn extract_host(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }

    let without_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(trimmed);

    let authority = without_scheme.split(['/', '?', '#']).next()?;
    let host_port = authority.rsplit('@').next()?;
    let host = host_port.split(':').next()?.trim().trim_end_matches('.');

    if host.is_empty() || host.contains(char::is_whitespace) {
        return None;
    }

    let lower = host.to_ascii_lowercase();
    Some(lower.strip_prefix("www.").unwrap_or(&lower).to_owned())
}

/// Returns `true` if `entry_url` belongs to the same site/domain as `tab_domain`.
///
/// Matches exact hostnames and subdomain relationships on `.` boundaries
/// (e.g. `app.github.com` matches `github.com`), while rejecting lookalike
/// phishing domains such as `evil-github.com`.
#[must_use]
pub fn domains_match(entry_url: &str, tab_domain: &str) -> bool {
    let (Some(entry_host), Some(tab_host)) = (extract_host(entry_url), extract_host(tab_domain))
    else {
        return false;
    };

    if entry_host == tab_host {
        return true;
    }

    is_subdomain_of(&tab_host, &entry_host) || is_subdomain_of(&entry_host, &tab_host)
}

fn is_subdomain_of(candidate: &str, parent: &str) -> bool {
    if !parent.contains('.') {
        return false;
    }
    candidate
        .strip_suffix(parent)
        .is_some_and(|prefix| prefix.ends_with('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_host_normalizes_scheme_www_port_and_path() {
        assert_eq!(
            extract_host("https://www.GitHub.com:443/login?next=/"),
            Some("github.com".to_owned())
        );
        assert_eq!(
            extract_host("http://localhost:3000/signin"),
            Some("localhost".to_owned())
        );
        assert_eq!(extract_host("figma.com"), Some("figma.com".to_owned()));
        assert_eq!(extract_host("   "), None);
    }

    #[test]
    fn domains_match_allows_subdomains_and_rejects_phishing() {
        assert!(domains_match("https://github.com/login", "github.com"));
        assert!(domains_match("https://github.com", "gist.github.com"));
        assert!(domains_match("https://app.figma.com", "www.figma.com"));
        assert!(!domains_match("https://github.com", "evil-github.com"));
        assert!(!domains_match("https://github.com", "github.com.evil.net"));
    }
}
