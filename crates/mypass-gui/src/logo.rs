//! Vector `MyPass` shield-and-keyhole brand logo rendered via `iced` [`svg`].

use iced::widget::svg;
use iced::Element;

/// Embedded 64x64 RGBA icon bytes for the native OS window and taskbar icon.
pub const WINDOW_ICON_RGBA: &[u8] = include_bytes!("../assets/logo_64.rgba");

/// Width and height in pixels of [`WINDOW_ICON_RGBA`].
pub const WINDOW_ICON_SIZE: u32 = 64;

const LOGO_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128">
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

/// Renders the `MyPass` shield-and-keyhole logo at `size x size` logical pixels.
#[must_use]
pub fn view<'a, Message: 'a>(size: u16) -> Element<'a, Message> {
    let dim = f32::from(size);
    svg(svg::Handle::from_memory(LOGO_SVG))
        .width(dim)
        .height(dim)
        .into()
}
