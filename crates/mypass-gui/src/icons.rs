//! Minimalist SVG vector icons for the left icon rail and search bar.
//!
//! Uses `iced::widget::svg` (`resvg` + `tiny-skia`) so icons render crisply
//! inside both buttons and scrollables without `canvas` transform issues.

use std::sync::{Mutex, OnceLock};

use iced::widget::svg;
use iced::{Color, Element};

use crate::config::AccentColor;
use crate::theme;

/// Supported minimalist UI icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    /// 2x2 grid icon for Dashboard / All Items.
    Dashboard,
    /// Star icon for Favorites.
    Star,
    /// Shield icon for Login credentials.
    Shield,
    /// Card icon for Finance credentials.
    Finance,
    /// Briefcase icon for Work credentials.
    Work,
    /// User silhouette icon for Personal credentials.
    Personal,
    /// Document icon for Secure Notes.
    Notes,
    /// Trash can icon for 30-day Recycle Bin.
    Trash,
    /// Key icon for Password Generator.
    Key,
    /// Shield-check icon for Security Audit.
    Audit,
    /// Gear icon for Master Password & Settings.
    Settings,
    /// Magnifying glass icon for Search input.
    Search,
    /// Minimize window dash icon.
    WinMinimize,
    /// Maximize / restore window square icon.
    WinMaximize,
    /// Close window cross icon.
    WinClose,
}

const SVG_DASHBOARD: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor">
  <rect x="3" y="3" width="8" height="8" rx="2"/>
  <rect x="13" y="3" width="8" height="8" rx="2"/>
  <rect x="3" y="13" width="8" height="8" rx="2"/>
  <rect x="13" y="13" width="8" height="8" rx="2"/>
</svg>"#;

const SVG_STAR: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/>
</svg>"#;

const SVG_SHIELD: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/>
  <circle cx="12" cy="11" r="2"/>
</svg>"#;

const SVG_FINANCE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <rect x="2" y="5" width="20" height="14" rx="2"/>
  <line x1="2" y1="10" x2="22" y2="10"/>
</svg>"#;

const SVG_WORK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <rect x="2" y="7" width="20" height="14" rx="2"/>
  <path d="M16 7V5a2 2 0 0 0-2-2h-4a2 2 0 0 0-2 2v2"/>
</svg>"#;

const SVG_PERSONAL: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="12" cy="8" r="4"/>
  <path d="M4 20c0-4 3.6-6 8-6s8 2 8 6"/>
</svg>"#;

const SVG_NOTES: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/>
  <polyline points="14 2 14 8 20 8"/>
  <line x1="8" y1="13" x2="16" y2="13"/>
  <line x1="8" y1="17" x2="13" y2="17"/>
</svg>"#;

const SVG_TRASH: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <polyline points="3 6 5 6 21 6"/>
  <path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/>
  <path d="M10 11v6"/>
  <path d="M14 11v6"/>
  <path d="M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2"/>
</svg>"#;

const SVG_KEY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="7.5" cy="15.5" r="4.5"/>
  <path d="M21 2l-9.6 9.6"/>
  <path d="M15.5 7.5l3 3"/>
  <path d="M18 5l2.5 2.5"/>
</svg>"#;

const SVG_AUDIT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/>
  <polyline points="9 12 11 14 15 10"/>
</svg>"#;

const SVG_SETTINGS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="12" cy="12" r="3"/>
  <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/>
</svg>"#;

const SVG_SEARCH: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="11" cy="11" r="7"/>
  <line x1="20" y1="20" x2="16.65" y2="16.65"/>
</svg>"#;

const SVG_WIN_MINIMIZE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
  <line x1="5" y1="12" x2="19" y2="12"/>
</svg>"#;

const SVG_WIN_MAXIMIZE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <rect x="5" y="5" width="14" height="14" rx="2"/>
</svg>"#;

const SVG_WIN_CLOSE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round">
  <line x1="6" y1="6" x2="18" y2="18"/>
  <line x1="18" y1="6" x2="6" y2="18"/>
</svg>"#;

fn cached_icon_handle(icon: Icon) -> svg::Handle {
    static HANDLES: OnceLock<[svg::Handle; 15]> = OnceLock::new();
    let arr = HANDLES.get_or_init(|| {
        [
            svg::Handle::from_memory(SVG_DASHBOARD),
            svg::Handle::from_memory(SVG_STAR),
            svg::Handle::from_memory(SVG_SHIELD),
            svg::Handle::from_memory(SVG_FINANCE),
            svg::Handle::from_memory(SVG_WORK),
            svg::Handle::from_memory(SVG_PERSONAL),
            svg::Handle::from_memory(SVG_NOTES),
            svg::Handle::from_memory(SVG_TRASH),
            svg::Handle::from_memory(SVG_KEY),
            svg::Handle::from_memory(SVG_AUDIT),
            svg::Handle::from_memory(SVG_SETTINGS),
            svg::Handle::from_memory(SVG_SEARCH),
            svg::Handle::from_memory(SVG_WIN_MINIMIZE),
            svg::Handle::from_memory(SVG_WIN_MAXIMIZE),
            svg::Handle::from_memory(SVG_WIN_CLOSE),
        ]
    });
    let idx = match icon {
        Icon::Dashboard => 0,
        Icon::Star => 1,
        Icon::Shield => 2,
        Icon::Finance => 3,
        Icon::Work => 4,
        Icon::Personal => 5,
        Icon::Notes => 6,
        Icon::Trash => 7,
        Icon::Key => 8,
        Icon::Audit => 9,
        Icon::Settings => 10,
        Icon::Search => 11,
        Icon::WinMinimize => 12,
        Icon::WinMaximize => 13,
        Icon::WinClose => 14,
    };
    arr.get(idx)
        .cloned()
        .unwrap_or_else(|| svg::Handle::from_memory(SVG_DASHBOARD))
}

/// Renders an [`Icon`] at `size x size` logical pixels tinted with `color`.
#[must_use]
pub fn view<'a, Message: 'a>(icon: Icon, size: u16, color: Color) -> Element<'a, Message> {
    let dim = f32::from(size);
    svg(cached_icon_handle(icon))
        .width(dim)
        .height(dim)
        .style(move |_theme, _status| svg::Style { color: Some(color) })
        .into()
}

/// Renders a crisp circular SVG donut progress ring for a 0..=100 security health score.
#[must_use]
pub fn health_ring<'a, Message: 'a>(score: u8, size: u16, dark_mode: bool) -> Element<'a, Message> {
    type RingKey = (u8, bool, AccentColor);
    static RING_CACHE: OnceLock<Mutex<Option<(RingKey, svg::Handle)>>> = OnceLock::new();

    let clamped = score.min(100);
    let accent = theme::current_accent();
    let key = (clamped, dark_mode, accent);

    let cache = RING_CACHE.get_or_init(|| Mutex::new(None));
    let handle = cache.lock().map_or_else(
        |_| build_health_ring_handle(clamped, dark_mode, accent),
        |mut guard| {
            if let Some((cached_key, cached_handle)) = guard.as_ref() {
                if *cached_key == key {
                    return cached_handle.clone();
                }
            }
            let fresh = build_health_ring_handle(clamped, dark_mode, accent);
            *guard = Some((key, fresh.clone()));
            fresh
        },
    );

    let dim = f32::from(size);
    svg(handle).width(dim).height(dim).into()
}

fn build_health_ring_handle(clamped: u8, dark_mode: bool, accent: AccentColor) -> svg::Handle {
    let circumference = 2.0 * std::f32::consts::PI * 18.0;
    let filled = circumference * (f32::from(clamped) / 100.0);
    let remaining = (circumference - filled).max(0.0);

    let (ring_hex, track_hex) = match accent {
        AccentColor::Coral => ("#F25C54", if dark_mode { "#2E344A" } else { "#ECE2E4" }),
        AccentColor::Ocean => ("#3B82F6", if dark_mode { "#273856" } else { "#DCE6F4" }),
        AccentColor::Emerald => ("#10B981", if dark_mode { "#264244" } else { "#D8ECE4" }),
        AccentColor::Violet => ("#8B5CF6", if dark_mode { "#362F5C" } else { "#E4DEF5" }),
    };

    let svg_markup = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">
  <circle cx="24" cy="24" r="18" fill="none" stroke="{track_hex}" stroke-width="4.5"/>
  <circle cx="24" cy="24" r="18" fill="none" stroke="{ring_hex}" stroke-width="4.5" stroke-linecap="round" stroke-dasharray="{filled:.2} {remaining:.2}" transform="rotate(-90 24 24)"/>
</svg>"#
    );
    svg::Handle::from_memory(svg_markup.into_bytes())
}
