//! Crisp vector SVG brand logos for popular services shown on vault cards.

use std::sync::OnceLock;

use iced::widget::svg;
use iced::Element;

/// Well-known services with dedicated inline SVG brand marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Brand {
    Google,
    GitHub,
    YouTube,
    Figma,
    Spotify,
    Zoom,
    Netflix,
    Discord,
    Stripe,
    Webflow,
    Slack,
    Notion,
    Apple,
    Microsoft,
    Amazon,
    Facebook,
    Instagram,
    LinkedIn,
    X,
}

const SVG_GOOGLE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">
  <path fill="#EA4335" d="M24 9.5c3.54 0 6.71 1.22 9.21 3.6l6.85-6.85C35.9 2.38 30.47 0 24 0 14.62 0 6.51 5.38 2.56 13.22l7.98 6.19C12.43 13.72 17.74 9.5 24 9.5z"/>
  <path fill="#4285F4" d="M46.98 24.55c0-1.57-.15-3.09-.38-4.55H24v9.02h12.94c-.58 2.96-2.26 5.48-4.78 7.18l7.73 6c4.51-4.18 7.09-10.36 7.09-17.65z"/>
  <path fill="#FBBC05" d="M10.53 28.59c-.48-1.45-.76-2.99-.76-4.59s.27-3.14.76-4.59l-7.98-6.19C.92 16.46 0 20.12 0 24c0 3.88.92 7.54 2.56 10.78l7.97-6.19z"/>
  <path fill="#34A853" d="M24 48c6.48 0 11.93-2.13 15.89-5.81l-7.73-6c-2.15 1.45-4.92 2.3-8.16 2.3-6.26 0-11.57-4.22-13.47-9.91l-7.98 6.19C6.51 42.62 14.62 48 24 48z"/>
</svg>"##;

const SVG_GITHUB: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
  <path fill="#24292F" fill-rule="evenodd" d="M12 2C6.477 2 2 6.484 2 12.017c0 4.425 2.865 8.18 6.839 9.504.5.092.682-.217.682-.483 0-.237-.008-.868-.013-1.703-2.782.605-3.369-1.343-3.369-1.343-.454-1.158-1.11-1.466-1.11-1.466-.908-.62.069-.608.069-.608 1.003.07 1.53 1.032 1.53 1.032.892 1.53 2.341 1.088 2.91.832.092-.647.35-1.088.636-1.338-2.22-.253-4.555-1.113-4.555-4.951 0-1.093.39-1.988 1.029-2.688-.103-.253-.446-1.272.098-2.65 0 0 .84-.27 2.75 1.026A9.564 9.564 0 0 1 12 6.844a9.59 9.59 0 0 1 2.504.337c1.909-1.296 2.747-1.027 2.747-1.027.546 1.379.202 2.398.1 2.651.64.7 1.028 1.595 1.028 2.688 0 3.848-2.339 4.695-4.566 4.943.359.309.678.92.678 1.855 0 1.338-.012 2.419-.012 2.747 0 .268.18.58.688.482A10.019 10.019 0 0 0 22 12.017C22 6.484 17.522 2 12 2z"/>
</svg>"##;

const SVG_YOUTUBE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">
  <rect x="4" y="10" width="40" height="28" rx="8" fill="#FF0000"/>
  <polygon points="20,17 33,24 20,31" fill="#FFFFFF"/>
</svg>"##;

const SVG_FIGMA: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 38 57">
  <path fill="#0ACF83" d="M19 28.5A9.5 9.5 0 1 1 28.5 19H19v9.5z"/>
  <path fill="#A259FF" d="M0 28.5A9.5 9.5 0 0 1 9.5 19H19v19H9.5A9.5 9.5 0 0 1 0 28.5z"/>
  <path fill="#F24E1E" d="M0 9.5A9.5 9.5 0 0 1 9.5 0H19v19H9.5A9.5 9.5 0 0 1 0 9.5z"/>
  <path fill="#FF7262" d="M19 0h9.5a9.5 9.5 0 1 1 0 19H19V0z"/>
  <path fill="#1ABCFE" d="M19 28.5a9.5 9.5 0 1 1 19 0 9.5 9.5 0 0 1-19 0z"/>
  <path fill="#0ACF83" d="M0 47.5A9.5 9.5 0 0 1 9.5 38H19v9.5a9.5 9.5 0 1 1-19 0z"/>
</svg>"##;

const SVG_SPOTIFY: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">
  <circle cx="24" cy="24" r="21" fill="#1DB954"/>
  <path d="M14 18.5c7-2 15-1.5 21 1.5" stroke="#FFFFFF" stroke-width="3.2" stroke-linecap="round" fill="none"/>
  <path d="M15.5 25c5.8-1.6 12.5-1.2 17.5 1.3" stroke="#FFFFFF" stroke-width="2.8" stroke-linecap="round" fill="none"/>
  <path d="M17 31c4.5-1.2 9.8-.8 13.8 1.2" stroke="#FFFFFF" stroke-width="2.5" stroke-linecap="round" fill="none"/>
</svg>"##;

const SVG_ZOOM: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">
  <rect x="4" y="4" width="40" height="40" rx="12" fill="#2D8CFF"/>
  <rect x="11" y="16" width="18" height="16" rx="4" fill="#FFFFFF"/>
  <polygon points="30,21 38,16 38,32 30,27" fill="#FFFFFF"/>
</svg>"##;

const SVG_NETFLIX: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">
  <rect x="4" y="4" width="40" height="40" rx="10" fill="#141414"/>
  <path d="M15 37V11h5l8 16V11h5v26h-5l-8-16v16h-5z" fill="#E50914"/>
</svg>"##;

const SVG_DISCORD: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">
  <rect x="4" y="4" width="40" height="40" rx="12" fill="#5865F2"/>
  <path d="M15 17c3-2 6-2 9-2s6 0 9 2c2 4 3 9 2 14-3 2-6 3-8 3l-1-2c-1 .3-3 .3-4 0l-1 2c-2 0-5-1-8-3-1-5 0-10 2-14z" fill="#FFFFFF"/>
  <circle cx="19.5" cy="24.5" r="2.3" fill="#5865F2"/>
  <circle cx="28.5" cy="24.5" r="2.3" fill="#5865F2"/>
</svg>"##;

const SVG_STRIPE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">
  <rect x="4" y="4" width="40" height="40" rx="11" fill="#635BFF"/>
  <path d="M29.5 19.5c0-2-1.8-3-4.6-3-2.6 0-5.4.8-7.4 2v-4.2c2.2-1 4.9-1.6 7.7-1.6 5.5 0 9.1 2.7 9.1 7.1 0 7.1-9.7 5.9-9.7 9 0 1.4 1.3 2 3.4 2 2.8 0 6-1 8.2-2.4v4.4c-2.5 1.3-5.4 2-8.4 2-5.7 0-9.3-2.7-9.3-7.1 0-7.6 9.7-6.3 9.7-9.2z" fill="#FFFFFF"/>
</svg>"##;

const SVG_WEBFLOW: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">
  <rect x="4" y="4" width="40" height="40" rx="11" fill="#4353FF"/>
  <path d="M36 16l-6.5 17h-5.3l2.6-7.6h-.1c-2 3.8-5.3 6.3-9.7 7.6l1.7-7.4h-6.7l2-5.5h5.2l1.2-4.1h5.3l-1.5 6.3h.1l3.6-6.3h5.1l-1.3 6.1h.1L31.4 16H36z" fill="#FFFFFF"/>
</svg>"##;

const SVG_SLACK: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">
  <rect x="19" y="6" width="6" height="16" rx="3" fill="#36C5F0"/>
  <rect x="26" y="19" width="16" height="6" rx="3" fill="#2EB67D"/>
  <rect x="23" y="26" width="6" height="16" rx="3" fill="#ECB22E"/>
  <rect x="6" y="23" width="16" height="6" rx="3" fill="#E01E5A"/>
</svg>"##;

const SVG_NOTION: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">
  <rect x="6" y="6" width="36" height="36" rx="8" fill="#FFFFFF" stroke="#1E293B" stroke-width="3"/>
  <path d="M17 34V14h4l10 13V14h4v20h-4L21 21v13h-4z" fill="#1E293B"/>
</svg>"##;

const SVG_APPLE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">
  <path fill="#334155" d="M31.5 10.5c1.5-1.8 2.5-4.3 2.2-6.8-2.2.1-4.8 1.5-6.3 3.3-1.4 1.6-2.6 4.1-2.2 6.6 2.4.2 4.9-1.2 6.3-3.1zM36.8 25.4c0-4.4 3.6-6.5 3.8-6.6-2.1-3-5.3-3.4-6.4-3.5-2.7-.3-5.3 1.6-6.7 1.6-1.4 0-3.5-1.6-5.8-1.5-3 0-5.7 1.7-7.2 4.4-3.1 5.4-.8 13.4 2.2 17.8 1.5 2.1 3.2 4.5 5.5 4.4 2.2-.1 3.1-1.4 5.7-1.4 2.7 0 3.4 1.4 5.8 1.4 2.4 0 3.9-2.2 5.3-4.3 1.7-2.5 2.4-4.9 2.4-5-.1-.1-4.6-1.8-4.6-7.3z"/>
</svg>"##;

const SVG_MICROSOFT: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">
  <rect x="6" y="6" width="16.5" height="16.5" rx="2" fill="#F25022"/>
  <rect x="25.5" y="6" width="16.5" height="16.5" rx="2" fill="#7FBA00"/>
  <rect x="6" y="25.5" width="16.5" height="16.5" rx="2" fill="#00A4EF"/>
  <rect x="25.5" y="25.5" width="16.5" height="16.5" rx="2" fill="#FFB900"/>
</svg>"##;

const SVG_AMAZON: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">
  <rect x="4" y="4" width="40" height="40" rx="11" fill="#232F3E"/>
  <path d="M12 29c6.5 4.5 16.5 4.5 24 0" stroke="#FF9900" stroke-width="3.4" stroke-linecap="round" fill="none"/>
  <path d="M32 26l4.5 2.5-2.5 4.5" stroke="#FF9900" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" fill="none"/>
  <text x="15" y="24" font-family="sans-serif" font-size="13" font-weight="bold" fill="#FFFFFF">aws</text>
</svg>"##;

const SVG_FACEBOOK: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">
  <circle cx="24" cy="24" r="20" fill="#1877F2"/>
  <path fill="#FFFFFF" d="M26.5 38V25.5h4.2l.7-4.8h-4.9v-3c0-1.4.4-2.3 2.4-2.3h2.6v-4.3c-.5-.1-2-.2-3.8-.2-3.8 0-6.3 2.3-6.3 6.5v3.3h-4.2v4.8h4.2V38h5.1z"/>
</svg>"##;

const SVG_INSTAGRAM: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">
  <defs>
    <linearGradient id="ig" x1="0%" y1="100%" x2="100%" y2="0%">
      <stop offset="0%" stop-color="#F58529"/>
      <stop offset="50%" stop-color="#DD2A7B"/>
      <stop offset="100%" stop-color="#8134AF"/>
    </linearGradient>
  </defs>
  <rect x="4" y="4" width="40" height="40" rx="12" fill="url(#ig)"/>
  <rect x="12" y="12" width="24" height="24" rx="7" fill="none" stroke="#FFFFFF" stroke-width="3"/>
  <circle cx="24" cy="24" r="5.5" fill="none" stroke="#FFFFFF" stroke-width="3"/>
  <circle cx="31.5" cy="16.5" r="1.8" fill="#FFFFFF"/>
</svg>"##;

const SVG_LINKEDIN: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">
  <rect x="4" y="4" width="40" height="40" rx="10" fill="#0A66C2"/>
  <circle cx="15" cy="15" r="2.8" fill="#FFFFFF"/>
  <rect x="12.5" y="20" width="5" height="15" rx="1" fill="#FFFFFF"/>
  <path fill="#FFFFFF" d="M22 20h4.8v2.2c.9-1.5 2.7-2.6 5.2-2.6 4.2 0 6.5 2.6 6.5 7.2V35h-5v-7.2c0-2.1-.9-3.4-2.8-3.4-1.9 0-3.2 1.3-3.2 3.5V35H22V20z"/>
</svg>"##;

const SVG_X: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">
  <rect x="4" y="4" width="40" height="40" rx="11" fill="#0F172A"/>
  <path fill="#FFFFFF" d="M13 13h5.2l6.2 8.4L31.4 13H35l-8.7 10.1L36 35h-5.2l-6.8-9.2L16.3 35h-3.6l9.4-10.9L13 13z"/>
</svg>"##;

/// Detects a known [`Brand`] from an entry's title and optional URL.
#[must_use]
pub fn detect(title: &str, url: Option<&str>) -> Option<Brand> {
    let hay = format!(
        "{} {}",
        title.to_ascii_lowercase(),
        url.unwrap_or_default().to_ascii_lowercase()
    );
    if hay.contains("youtube") {
        Some(Brand::YouTube)
    } else if hay.contains("figma") {
        Some(Brand::Figma)
    } else if hay.contains("spotify") {
        Some(Brand::Spotify)
    } else if hay.contains("zoom") {
        Some(Brand::Zoom)
    } else if hay.contains("github") {
        Some(Brand::GitHub)
    } else if hay.contains("google") || hay.contains("gmail") || hay.contains("g suite") {
        Some(Brand::Google)
    } else if hay.contains("netflix") {
        Some(Brand::Netflix)
    } else if hay.contains("discord") {
        Some(Brand::Discord)
    } else if hay.contains("stripe") {
        Some(Brand::Stripe)
    } else if hay.contains("webflow") {
        Some(Brand::Webflow)
    } else if hay.contains("slack") {
        Some(Brand::Slack)
    } else if hay.contains("notion") {
        Some(Brand::Notion)
    } else if hay.contains("apple") || hay.contains("icloud") {
        Some(Brand::Apple)
    } else if hay.contains("microsoft") || hay.contains("outlook") || hay.contains("azure") {
        Some(Brand::Microsoft)
    } else if hay.contains("aws") || hay.contains("amazon") {
        Some(Brand::Amazon)
    } else if hay.contains("facebook") || hay.contains("meta.com") {
        Some(Brand::Facebook)
    } else if hay.contains("instagram") {
        Some(Brand::Instagram)
    } else if hay.contains("linkedin") {
        Some(Brand::LinkedIn)
    } else if hay.contains("twitter") || hay.contains("x.com") {
        Some(Brand::X)
    } else {
        None
    }
}

/// Renders a detected [`Brand`] SVG mark at `size x size` logical pixels.
#[must_use]
pub fn view<'a, Message: 'a>(brand: Brand, size: u16) -> Element<'a, Message> {
    static HANDLES: OnceLock<[svg::Handle; 19]> = OnceLock::new();
    let arr = HANDLES.get_or_init(|| {
        [
            svg::Handle::from_memory(SVG_GOOGLE),
            svg::Handle::from_memory(SVG_GITHUB),
            svg::Handle::from_memory(SVG_YOUTUBE),
            svg::Handle::from_memory(SVG_FIGMA),
            svg::Handle::from_memory(SVG_SPOTIFY),
            svg::Handle::from_memory(SVG_ZOOM),
            svg::Handle::from_memory(SVG_NETFLIX),
            svg::Handle::from_memory(SVG_DISCORD),
            svg::Handle::from_memory(SVG_STRIPE),
            svg::Handle::from_memory(SVG_WEBFLOW),
            svg::Handle::from_memory(SVG_SLACK),
            svg::Handle::from_memory(SVG_NOTION),
            svg::Handle::from_memory(SVG_APPLE),
            svg::Handle::from_memory(SVG_MICROSOFT),
            svg::Handle::from_memory(SVG_AMAZON),
            svg::Handle::from_memory(SVG_FACEBOOK),
            svg::Handle::from_memory(SVG_INSTAGRAM),
            svg::Handle::from_memory(SVG_LINKEDIN),
            svg::Handle::from_memory(SVG_X),
        ]
    });
    let idx = match brand {
        Brand::Google => 0,
        Brand::GitHub => 1,
        Brand::YouTube => 2,
        Brand::Figma => 3,
        Brand::Spotify => 4,
        Brand::Zoom => 5,
        Brand::Netflix => 6,
        Brand::Discord => 7,
        Brand::Stripe => 8,
        Brand::Webflow => 9,
        Brand::Slack => 10,
        Brand::Notion => 11,
        Brand::Apple => 12,
        Brand::Microsoft => 13,
        Brand::Amazon => 14,
        Brand::Facebook => 15,
        Brand::Instagram => 16,
        Brand::LinkedIn => 17,
        Brand::X => 18,
    };
    let handle = arr
        .get(idx)
        .cloned()
        .unwrap_or_else(|| svg::Handle::from_memory(SVG_GOOGLE));
    let dim = f32::from(size);
    svg(handle).width(dim).height(dim).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_known_brands_from_title_or_url() {
        assert_eq!(
            detect("My Repo", Some("https://github.com/login")),
            Some(Brand::GitHub)
        );
        assert_eq!(detect("Figma Design", None), Some(Brand::Figma));
        assert_eq!(
            detect("Custom Local App", Some("https://intranet.local")),
            None
        );
    }
}
