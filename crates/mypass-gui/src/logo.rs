//! Vector `MyPass` shield-and-keyhole brand logo rendered via `iced` [`svg`].
//!
//! Automatically adapts its shield gradient to the active [`AccentColor`].

use std::sync::OnceLock;

use iced::widget::svg;
use iced::{window, Element};

use crate::config::AccentColor;
use crate::theme;

const ICON_CORAL_RGBA: &[u8] = include_bytes!("../assets/logo_64.rgba");
const ICON_OCEAN_RGBA: &[u8] = include_bytes!("../assets/logo_ocean_64.rgba");
const ICON_EMERALD_RGBA: &[u8] = include_bytes!("../assets/logo_emerald_64.rgba");
const ICON_VIOLET_RGBA: &[u8] = include_bytes!("../assets/logo_violet_64.rgba");

/// Width and height in pixels of the embedded RGBA taskbar icons.
const WINDOW_ICON_SIZE: u32 = 64;

/// Builds a native OS window / taskbar [`window::Icon`] matching `accent`.
#[must_use]
pub fn window_icon(accent: AccentColor) -> Option<window::Icon> {
    let bytes = match accent {
        AccentColor::Coral => ICON_CORAL_RGBA,
        AccentColor::Ocean => ICON_OCEAN_RGBA,
        AccentColor::Emerald => ICON_EMERALD_RGBA,
        AccentColor::Violet => ICON_VIOLET_RGBA,
    };
    window::icon::from_rgba(bytes.to_vec(), WINDOW_ICON_SIZE, WINDOW_ICON_SIZE).ok()
}

const LOGO_CORAL: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128">
  <defs>
    <linearGradient id="bg" x1="0%" y1="100%" x2="100%" y2="0%">
      <stop offset="0%" stop-color="#D9383A"/>
      <stop offset="55%" stop-color="#F25C54"/>
      <stop offset="100%" stop-color="#FF7E6B"/>
    </linearGradient>
    <linearGradient id="bevel" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#FECACA"/>
      <stop offset="100%" stop-color="#FEE2E2"/>
    </linearGradient>
  </defs>
  <rect x="0" y="0" width="128" height="128" rx="28" fill="url(#bg)"/>
  <path d="M64 18 L102 34 C102 74 88 97 64 111 C40 97 26 74 26 34 Z" fill="#FFFFFF"/>
  <path d="M64 25 L95 38 C95 71 83 91 64 103 C45 91 33 71 33 38 Z" fill="url(#bevel)"/>
  <path d="M64 30 L91 41 C91 70 80 87 64 98 C48 87 37 70 37 41 Z" fill="#FFFFFF"/>
  <circle cx="64" cy="57" r="10.5" fill="#1E293B"/>
  <path d="M59 63 L69 63 L72 82 L56 82 Z" fill="#1E293B"/>
</svg>"##;

const LOGO_OCEAN: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128">
  <defs>
    <linearGradient id="bg" x1="0%" y1="100%" x2="100%" y2="0%">
      <stop offset="0%" stop-color="#1D4ED8"/>
      <stop offset="55%" stop-color="#2563EB"/>
      <stop offset="100%" stop-color="#38BDF8"/>
    </linearGradient>
    <linearGradient id="bevel" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#BFDBFE"/>
      <stop offset="100%" stop-color="#DBEAFE"/>
    </linearGradient>
  </defs>
  <rect x="0" y="0" width="128" height="128" rx="28" fill="url(#bg)"/>
  <path d="M64 18 L102 34 C102 74 88 97 64 111 C40 97 26 74 26 34 Z" fill="#FFFFFF"/>
  <path d="M64 25 L95 38 C95 71 83 91 64 103 C45 91 33 71 33 38 Z" fill="url(#bevel)"/>
  <path d="M64 30 L91 41 C91 70 80 87 64 98 C48 87 37 70 37 41 Z" fill="#FFFFFF"/>
  <circle cx="64" cy="57" r="10.5" fill="#1E293B"/>
  <path d="M59 63 L69 63 L72 82 L56 82 Z" fill="#1E293B"/>
</svg>"##;

const LOGO_EMERALD: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128">
  <defs>
    <linearGradient id="bg" x1="0%" y1="100%" x2="100%" y2="0%">
      <stop offset="0%" stop-color="#047857"/>
      <stop offset="55%" stop-color="#10B981"/>
      <stop offset="100%" stop-color="#34D399"/>
    </linearGradient>
    <linearGradient id="bevel" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#A7F3D0"/>
      <stop offset="100%" stop-color="#D1FAE5"/>
    </linearGradient>
  </defs>
  <rect x="0" y="0" width="128" height="128" rx="28" fill="url(#bg)"/>
  <path d="M64 18 L102 34 C102 74 88 97 64 111 C40 97 26 74 26 34 Z" fill="#FFFFFF"/>
  <path d="M64 25 L95 38 C95 71 83 91 64 103 C45 91 33 71 33 38 Z" fill="url(#bevel)"/>
  <path d="M64 30 L91 41 C91 70 80 87 64 98 C48 87 37 70 37 41 Z" fill="#FFFFFF"/>
  <circle cx="64" cy="57" r="10.5" fill="#1E293B"/>
  <path d="M59 63 L69 63 L72 82 L56 82 Z" fill="#1E293B"/>
</svg>"##;

const LOGO_VIOLET: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128">
  <defs>
    <linearGradient id="bg" x1="0%" y1="100%" x2="100%" y2="0%">
      <stop offset="0%" stop-color="#5B21B6"/>
      <stop offset="55%" stop-color="#7C3AED"/>
      <stop offset="100%" stop-color="#A78BFA"/>
    </linearGradient>
    <linearGradient id="bevel" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#DDD6FE"/>
      <stop offset="100%" stop-color="#EDE9FE"/>
    </linearGradient>
  </defs>
  <rect x="0" y="0" width="128" height="128" rx="28" fill="url(#bg)"/>
  <path d="M64 18 L102 34 C102 74 88 97 64 111 C40 97 26 74 26 34 Z" fill="#FFFFFF"/>
  <path d="M64 25 L95 38 C95 71 83 91 64 103 C45 91 33 71 33 38 Z" fill="url(#bevel)"/>
  <path d="M64 30 L91 41 C91 70 80 87 64 98 C48 87 37 70 37 41 Z" fill="#FFFFFF"/>
  <circle cx="64" cy="57" r="10.5" fill="#1E293B"/>
  <path d="M59 63 L69 63 L72 82 L56 82 Z" fill="#1E293B"/>
</svg>"##;

/// Renders the `MyPass` shield-and-keyhole logo at `size x size` logical pixels,
/// tinted to match the active [`AccentColor`].
#[must_use]
pub fn view<'a, Message: 'a>(size: u16) -> Element<'a, Message> {
    static HANDLES: OnceLock<[svg::Handle; 4]> = OnceLock::new();
    let arr = HANDLES.get_or_init(|| {
        [
            svg::Handle::from_memory(LOGO_CORAL),
            svg::Handle::from_memory(LOGO_OCEAN),
            svg::Handle::from_memory(LOGO_EMERALD),
            svg::Handle::from_memory(LOGO_VIOLET),
        ]
    });
    let idx = match theme::current_accent() {
        AccentColor::Coral => 0,
        AccentColor::Ocean => 1,
        AccentColor::Emerald => 2,
        AccentColor::Violet => 3,
    };
    let handle = arr
        .get(idx)
        .cloned()
        .unwrap_or_else(|| svg::Handle::from_memory(LOGO_CORAL));
    let dim = f32::from(size);
    svg(handle).width(dim).height(dim).into()
}
