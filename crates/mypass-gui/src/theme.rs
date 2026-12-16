//! Airy coral-accented visual styling, typography, and semantic palette for `MyPass`.

use std::sync::atomic::{AtomicU8, Ordering};

use iced::font::{Family, Weight};
use iced::widget::{
    button, checkbox, container, pick_list, progress_bar, rule, scrollable, slider, text,
    text_editor, text_input,
};
use iced::{Border, Color, Font, Theme};
use mypass_core::{Category, PasswordStrength};

use crate::config::AccentColor;

static ACTIVE_ACCENT: AtomicU8 = AtomicU8::new(0);

/// Sets the active UI [`AccentColor`] used across all theme style helpers.
pub fn set_accent(accent: AccentColor) {
    let code = match accent {
        AccentColor::Coral => 0,
        AccentColor::Ocean => 1,
        AccentColor::Emerald => 2,
        AccentColor::Violet => 3,
    };
    ACTIVE_ACCENT.store(code, Ordering::Relaxed);
}

/// Returns the currently active [`AccentColor`].
#[must_use]
pub fn current_accent() -> AccentColor {
    match ACTIVE_ACCENT.load(Ordering::Relaxed) {
        1 => AccentColor::Ocean,
        2 => AccentColor::Emerald,
        3 => AccentColor::Violet,
        _ => AccentColor::Coral,
    }
}

/// Resolves `(accent, hover, soft_dark, soft_light)` RGB colors for `accent`.
#[must_use]
pub fn accent_tokens(accent: AccentColor) -> (Color, Color, Color, Color) {
    match accent {
        AccentColor::Coral => (
            Color::from_rgb8(242, 92, 84),
            Color::from_rgb8(224, 74, 66),
            Color::from_rgba8(242, 92, 84, 0.16),
            Color::from_rgba8(242, 92, 84, 0.12),
        ),
        AccentColor::Ocean => (
            Color::from_rgb8(37, 99, 235),
            Color::from_rgb8(29, 78, 216),
            Color::from_rgba8(59, 130, 246, 0.18),
            Color::from_rgba8(37, 99, 235, 0.11),
        ),
        AccentColor::Emerald => (
            Color::from_rgb8(16, 185, 129),
            Color::from_rgb8(5, 150, 105),
            Color::from_rgba8(16, 185, 129, 0.17),
            Color::from_rgba8(16, 185, 129, 0.12),
        ),
        AccentColor::Violet => (
            Color::from_rgb8(124, 58, 237),
            Color::from_rgb8(109, 40, 217),
            Color::from_rgba8(139, 92, 246, 0.18),
            Color::from_rgba8(124, 58, 237, 0.12),
        ),
    }
}

/// Bold sans-serif font for headings, brand wordmarks, and titles.
pub const FONT_BOLD: Font = Font {
    weight: Weight::Bold,
    ..Font::DEFAULT
};

/// Semibold sans-serif font for section headers, labels, and button text.
pub const FONT_SEMIBOLD: Font = Font {
    weight: Weight::Semibold,
    ..Font::DEFAULT
};

/// Monospace font for passwords, TOTP codes, and generated secrets.
pub const FONT_MONO: Font = Font {
    family: Family::Monospace,
    ..Font::DEFAULT
};

/// Bold monospace font for prominent TOTP codes and generated password previews.
pub const FONT_MONO_BOLD: Font = Font {
    family: Family::Monospace,
    weight: Weight::Bold,
    ..Font::DEFAULT
};

/// Semantic palette derived from the active [`Theme`].
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub app_bg: Color,
    pub sidebar_bg: Color,
    pub card_bg: Color,
    pub field_bg: Color,
    pub card_border: Color,
    pub subtle_border: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_soft: Color,
    pub success: Color,
    pub success_soft: Color,
    pub warning: Color,
    pub warning_soft: Color,
    pub danger: Color,
    pub danger_hover: Color,
    pub danger_soft: Color,
    pub favorite: Color,
    pub favorite_soft: Color,
    pub selected_bg: Color,
    pub hover_bg: Color,
    pub text: Color,
    pub muted_text: Color,
}

impl Palette {
    /// Resolves colors for either [`Theme::Dark`] or [`Theme::Light`].
    #[must_use]
    pub fn from_theme(theme: &Theme) -> Self {
        let active = current_accent();
        let (accent, accent_hover, soft_dark, soft_light) = accent_tokens(active);
        if matches!(theme, Theme::Dark) {
            let (app_bg, sidebar_bg, card_bg, field_bg, card_border) = dark_surfaces(active);
            Self {
                app_bg,
                sidebar_bg,
                card_bg,
                field_bg,
                card_border,
                subtle_border: field_bg,
                accent,
                accent_hover,
                accent_soft: soft_dark,
                success: Color::from_rgb8(46, 204, 113),
                success_soft: Color::from_rgba8(46, 204, 113, 0.16),
                warning: Color::from_rgb8(245, 166, 35),
                warning_soft: Color::from_rgba8(245, 166, 35, 0.16),
                danger: Color::from_rgb8(239, 68, 68),
                danger_hover: Color::from_rgb8(220, 38, 38),
                danger_soft: Color::from_rgba8(239, 68, 68, 0.15),
                favorite: Color::from_rgb8(251, 191, 36),
                favorite_soft: Color::from_rgba8(251, 191, 36, 0.16),
                selected_bg: soft_dark,
                hover_bg: field_bg,
                text: Color::from_rgb8(241, 245, 249),
                muted_text: Color::from_rgb8(148, 163, 184),
            }
        } else {
            let (app_bg, field_bg, card_border, subtle_border) = light_surfaces(active);
            Self {
                app_bg,
                sidebar_bg: Color::WHITE,
                card_bg: Color::WHITE,
                field_bg,
                card_border,
                subtle_border,
                accent,
                accent_hover,
                accent_soft: soft_light,
                success: Color::from_rgb8(22, 163, 74),
                success_soft: Color::from_rgba8(22, 163, 74, 0.12),
                warning: Color::from_rgb8(217, 119, 6),
                warning_soft: Color::from_rgba8(217, 119, 6, 0.12),
                danger: Color::from_rgb8(220, 38, 38),
                danger_hover: Color::from_rgb8(185, 28, 28),
                danger_soft: Color::from_rgba8(220, 38, 38, 0.10),
                favorite: Color::from_rgb8(217, 119, 6),
                favorite_soft: Color::from_rgba8(245, 158, 11, 0.14),
                selected_bg: soft_light,
                hover_bg: field_bg,
                text: Color::from_rgb8(30, 41, 59),
                muted_text: Color::from_rgb8(116, 128, 146),
            }
        }
    }
}

fn dark_surfaces(accent: AccentColor) -> (Color, Color, Color, Color, Color) {
    match accent {
        AccentColor::Coral => (
            Color::from_rgb8(13, 16, 26),
            Color::from_rgb8(18, 22, 35),
            Color::from_rgb8(24, 30, 47),
            Color::from_rgb8(31, 39, 58),
            Color::from_rgb8(46, 52, 74),
        ),
        AccentColor::Ocean => (
            Color::from_rgb8(10, 17, 30),
            Color::from_rgb8(14, 23, 40),
            Color::from_rgb8(20, 32, 54),
            Color::from_rgb8(27, 41, 66),
            Color::from_rgb8(39, 56, 86),
        ),
        AccentColor::Emerald => (
            Color::from_rgb8(10, 20, 22),
            Color::from_rgb8(14, 27, 29),
            Color::from_rgb8(20, 37, 40),
            Color::from_rgb8(26, 47, 50),
            Color::from_rgb8(38, 66, 68),
        ),
        AccentColor::Violet => (
            Color::from_rgb8(15, 13, 28),
            Color::from_rgb8(21, 18, 39),
            Color::from_rgb8(29, 25, 53),
            Color::from_rgb8(38, 33, 68),
            Color::from_rgb8(54, 47, 92),
        ),
    }
}

fn light_surfaces(accent: AccentColor) -> (Color, Color, Color, Color) {
    match accent {
        AccentColor::Coral => (
            Color::from_rgb8(246, 242, 243),
            Color::from_rgb8(249, 245, 246),
            Color::from_rgb8(236, 226, 228),
            Color::from_rgb8(242, 234, 236),
        ),
        AccentColor::Ocean => (
            Color::from_rgb8(238, 243, 250),
            Color::from_rgb8(243, 247, 253),
            Color::from_rgb8(220, 230, 244),
            Color::from_rgb8(231, 239, 249),
        ),
        AccentColor::Emerald => (
            Color::from_rgb8(237, 246, 243),
            Color::from_rgb8(242, 249, 246),
            Color::from_rgb8(216, 236, 228),
            Color::from_rgb8(228, 243, 237),
        ),
        AccentColor::Violet => (
            Color::from_rgb8(242, 240, 250),
            Color::from_rgb8(246, 244, 253),
            Color::from_rgb8(228, 222, 245),
            Color::from_rgb8(236, 232, 249),
        ),
    }
}

/// Root canvas background style.
#[must_use]
pub fn app_bg_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.app_bg.into()),
        text_color: Some(p.text),
        ..Default::default()
    }
}

/// Slim left icon-rail style.
#[must_use]
pub fn rail_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.sidebar_bg.into()),
        text_color: Some(p.text),
        ..Default::default()
    }
}

/// Integrated frameless window titlebar style matching the active theme.
#[must_use]
pub fn titlebar_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.sidebar_bg.into()),
        text_color: Some(p.text),
        ..Default::default()
    }
}

/// Window control button (minimize / maximize) on the custom titlebar.
#[must_use]
pub fn window_ctrl_button(theme: &Theme, status: button::Status) -> button::Style {
    let p = Palette::from_theme(theme);
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: hovered.then_some(p.hover_bg.into()),
        text_color: if hovered { p.text } else { p.muted_text },
        border: Border {
            radius: 6.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Close window button on the custom titlebar (turns red on hover).
#[must_use]
pub fn window_close_button(theme: &Theme, status: button::Status) -> button::Style {
    let p = Palette::from_theme(theme);
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: hovered.then_some(p.danger.into()),
        text_color: if hovered { Color::WHITE } else { p.muted_text },
        border: Border {
            radius: 6.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Pure white/elevated rounded search bar wrapper.
#[must_use]
pub fn search_box_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.card_bg.into()),
        text_color: Some(p.text),
        border: Border {
            color: p.card_border,
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

/// Main rounded card / dashboard panel container (no `Shadow` to avoid `tiny-skia` artifacts).
#[must_use]
pub fn card_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.card_bg.into()),
        text_color: Some(p.text),
        border: Border {
            color: p.card_border,
            width: 1.0,
            radius: 14.0.into(),
        },
        ..Default::default()
    }
}

/// Full-height left brand hero panel for the edge-to-edge split opening screen.
#[must_use]
pub fn auth_hero_left_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    if matches!(theme, Theme::Dark) {
        container::Style {
            background: Some(p.sidebar_bg.into()),
            text_color: Some(p.text),
            ..Default::default()
        }
    } else {
        container::Style {
            background: Some(p.accent.into()),
            text_color: Some(Color::WHITE),
            ..Default::default()
        }
    }
}

/// Full-height right unlock canvas for the edge-to-edge split opening screen.
#[must_use]
pub fn auth_hero_right_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(
            if matches!(theme, Theme::Dark) {
                p.app_bg
            } else {
                Color::WHITE
            }
            .into(),
        ),
        text_color: Some(p.text),
        ..Default::default()
    }
}

/// Soft circular halo behind the large brand logo on the opening screen hero.
#[must_use]
pub fn auth_hero_halo_style(theme: &Theme) -> container::Style {
    let bg = if matches!(theme, Theme::Dark) {
        Palette::from_theme(theme).accent_soft
    } else {
        Color::from_rgba8(255, 255, 255, 0.20)
    };
    container::Style {
        background: Some(bg.into()),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Subtle translucent pill badge on the left brand hero panel.
#[must_use]
pub fn auth_hero_pill_style(theme: &Theme) -> container::Style {
    if matches!(theme, Theme::Dark) {
        let p = Palette::from_theme(theme);
        container::Style {
            background: Some(p.accent_soft.into()),
            text_color: Some(p.accent),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    } else {
        container::Style {
            background: Some(Color::from_rgba8(255, 255, 255, 0.22).into()),
            text_color: Some(Color::WHITE),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

/// Muted secondary text on the left brand hero panel.
#[must_use]
pub fn auth_hero_subtext_style(theme: &Theme) -> text::Style {
    if matches!(theme, Theme::Dark) {
        text::Style {
            color: Some(Color::from_rgb8(148, 163, 184)),
        }
    } else {
        text::Style {
            color: Some(Color::from_rgba8(255, 255, 255, 0.85)),
        }
    }
}

/// Subtle ghost link button on the left brand hero panel.
#[must_use]
pub fn auth_hero_link_button(theme: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    if matches!(theme, Theme::Dark) {
        let p = Palette::from_theme(theme);
        button::Style {
            background: hovered.then_some(p.hover_bg.into()),
            text_color: p.accent,
            border: Border {
                radius: 8.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    } else {
        button::Style {
            background: hovered.then_some(Color::from_rgba8(255, 255, 255, 0.18).into()),
            text_color: Color::WHITE,
            border: Border {
                radius: 8.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

/// Soft circular halo behind the welcome banner emblem.
#[must_use]
pub fn welcome_circle_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.accent_soft.into()),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Subtle inset container for credential field rows & stat tiles.
#[must_use]
pub fn field_row_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.field_bg.into()),
        text_color: Some(p.text),
        border: Border {
            color: p.subtle_border,
            width: 1.0,
            radius: 11.0.into(),
        },
        ..Default::default()
    }
}

/// Highlighted inset box for generated passwords or live codes.
#[must_use]
pub fn code_display_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.field_bg.into()),
        text_color: Some(p.text),
        border: Border {
            color: p.card_border,
            width: 1.2,
            radius: 12.0.into(),
        },
        ..Default::default()
    }
}

/// Accent-tinted alert banner style that harmonizes with the active [`AccentColor`].
#[must_use]
pub fn accent_banner_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.accent_soft.into()),
        text_color: Some(p.text),
        border: Border {
            color: p.accent,
            width: 1.0,
            radius: 12.0.into(),
        },
        ..Default::default()
    }
}

/// Warning-tinted container for destructive confirmations.
#[must_use]
pub fn warning_bar_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.danger_soft.into()),
        text_color: Some(p.text),
        border: Border {
            color: p.danger,
            width: 1.0,
            radius: 11.0.into(),
        },
        ..Default::default()
    }
}

/// Toast / status bar container style.
pub fn toast_banner_style(is_error: bool) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let p = Palette::from_theme(theme);
        let (bg, border) = if is_error {
            (p.danger_soft, p.danger)
        } else {
            (p.success_soft, p.success)
        };
        container::Style {
            background: Some(bg.into()),
            text_color: Some(p.text),
            border: Border {
                color: border,
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        }
    }
}

/// Small rounded accent pill badge.
#[must_use]
pub fn pill_badge_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.accent_soft.into()),
        text_color: Some(p.accent),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Muted pill badge for neutral metadata.
#[must_use]
pub fn muted_pill_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.field_bg.into()),
        text_color: Some(p.muted_text),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Semantic warning pill badge.
#[must_use]
pub fn warning_pill_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.warning_soft.into()),
        text_color: Some(p.warning),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Semantic colored pill badge for strength or health score indicators.
pub fn colored_pill_style(fg: Color, bg: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(bg.into()),
        text_color: Some(fg),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Category-specific subtle pill badge style.
pub fn category_badge_style(category: Category) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let is_dark = matches!(theme, Theme::Dark);
        let alpha = if is_dark { 0.16 } else { 0.11 };
        let (fg, bg) = match category {
            Category::Login => (
                Color::from_rgb8(59, 130, 246),
                Color::from_rgba8(59, 130, 246, alpha),
            ),
            Category::Finance => (
                Color::from_rgb8(16, 185, 129),
                Color::from_rgba8(16, 185, 129, alpha),
            ),
            Category::Work => (
                Color::from_rgb8(139, 92, 246),
                Color::from_rgba8(139, 92, 246, alpha),
            ),
            Category::Personal => (
                Color::from_rgb8(242, 92, 84),
                Color::from_rgba8(242, 92, 84, alpha),
            ),
            Category::Notes => (
                Color::from_rgb8(245, 158, 11),
                Color::from_rgba8(245, 158, 11, alpha),
            ),
        };
        container::Style {
            background: Some(bg.into()),
            text_color: Some(fg),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

/// Returns a signature brand color for well-known services or a curated hash color.
#[must_use]
pub fn brand_color(title: &str, url: Option<&str>) -> Color {
    let hay = format!(
        "{} {}",
        title.to_ascii_lowercase(),
        url.unwrap_or_default().to_ascii_lowercase()
    );
    if hay.contains("youtube") {
        Color::from_rgb8(229, 45, 39)
    } else if hay.contains("spotify") {
        Color::from_rgb8(29, 185, 84)
    } else if hay.contains("zoom") {
        Color::from_rgb8(45, 140, 255)
    } else if hay.contains("webflow") {
        Color::from_rgb8(67, 83, 255)
    } else if hay.contains("figma") {
        Color::from_rgb8(162, 89, 255)
    } else if hay.contains("quickbooks") || hay.contains("intuit") {
        Color::from_rgb8(44, 160, 28)
    } else if hay.contains("dribbble") {
        Color::from_rgb8(234, 76, 137)
    } else if hay.contains("vimeo") {
        Color::from_rgb8(26, 183, 234)
    } else if hay.contains("google") || hay.contains("gmail") || hay.contains("g suite") {
        Color::from_rgb8(66, 133, 244)
    } else if hay.contains("github") {
        Color::from_rgb8(51, 65, 85)
    } else if hay.contains("netflix") {
        Color::from_rgb8(229, 9, 20)
    } else if hay.contains("stripe") {
        Color::from_rgb8(99, 91, 255)
    } else if hay.contains("discord") {
        Color::from_rgb8(88, 101, 242)
    } else if hay.contains("aws") || hay.contains("amazon") {
        Color::from_rgb8(255, 153, 0)
    } else if hay.contains("slack") {
        Color::from_rgb8(74, 21, 75)
    } else {
        const CURATED: [Color; 6] = [
            Color::from_rgb(0.26, 0.33, 1.00),
            Color::from_rgb(0.95, 0.36, 0.33),
            Color::from_rgb(0.06, 0.73, 0.51),
            Color::from_rgb(0.55, 0.36, 0.96),
            Color::from_rgb(0.05, 0.65, 0.91),
            Color::from_rgb(0.92, 0.35, 0.05),
        ];
        let hash = title
            .bytes()
            .fold(0_usize, |acc, b| acc.wrapping_add(b as usize));
        CURATED
            .get(hash % CURATED.len())
            .copied()
            .unwrap_or(CURATED[0])
    }
}

/// Colored rounded initial badge for an entry title.
#[must_use]
pub fn avatar_badge_style(title: &str) -> container::Style {
    let color = brand_color(title, None);
    container::Style {
        background: Some(color.into()),
        border: Border {
            radius: 10.0.into(),
            ..Default::default()
        },
        text_color: Some(Color::WHITE),
        ..Default::default()
    }
}

/// Muted secondary text style for labels, subtitles, and metadata.
#[must_use]
pub fn muted_text_style(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(Palette::from_theme(theme).muted_text),
    }
}

/// Accent coral-red text style.
#[must_use]
pub fn accent_text_style(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(Palette::from_theme(theme).accent),
    }
}

/// Favorite gold text style.
#[must_use]
pub fn favorite_text_style(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(Palette::from_theme(theme).favorite),
    }
}

/// Danger text style.
#[must_use]
pub fn danger_text_style(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(Palette::from_theme(theme).danger),
    }
}

/// Success text style.
#[must_use]
pub fn success_text_style(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(Palette::from_theme(theme).success),
    }
}

/// Sleek rounded text input style with focus highlight.
#[must_use]
pub fn styled_input(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let p = Palette::from_theme(theme);
    let border_color = match status {
        text_input::Status::Focused => p.accent,
        text_input::Status::Hovered => p.muted_text,
        _ => p.card_border,
    };
    text_input::Style {
        background: p.field_bg.into(),
        border: Border {
            color: border_color,
            width: if matches!(status, text_input::Status::Focused) {
                1.5
            } else {
                1.0
            },
            radius: 10.0.into(),
        },
        icon: p.muted_text,
        placeholder: p.muted_text,
        value: p.text,
        selection: p.accent_soft,
    }
}

/// Borderless input used inside [`search_box_style`].
#[must_use]
pub fn borderless_input(theme: &Theme, _status: text_input::Status) -> text_input::Style {
    let p = Palette::from_theme(theme);
    text_input::Style {
        background: Color::TRANSPARENT.into(),
        border: Border::default(),
        icon: p.muted_text,
        placeholder: p.muted_text,
        value: p.text,
        selection: p.accent_soft,
    }
}

/// Multi-line rounded text editor style for Secure Notes.
#[must_use]
pub fn styled_editor(theme: &Theme, status: text_editor::Status) -> text_editor::Style {
    let p = Palette::from_theme(theme);
    let border_color = match status {
        text_editor::Status::Focused => p.accent,
        text_editor::Status::Hovered => p.muted_text,
        _ => p.card_border,
    };
    text_editor::Style {
        background: p.field_bg.into(),
        border: Border {
            color: border_color,
            width: if matches!(status, text_editor::Status::Focused) {
                1.5
            } else {
                1.0
            },
            radius: 10.0.into(),
        },
        icon: p.muted_text,
        placeholder: p.muted_text,
        value: p.text,
        selection: p.accent_soft,
    }
}

/// Subtle divider rule between panes and card sections.
#[must_use]
pub fn subtle_rule(theme: &Theme) -> rule::Style {
    let p = Palette::from_theme(theme);
    rule::Style {
        color: p.subtle_border,
        width: 1,
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
    }
}

/// Modern rounded checkbox style.
#[must_use]
pub fn styled_checkbox(theme: &Theme, status: checkbox::Status) -> checkbox::Style {
    let p = Palette::from_theme(theme);
    let is_checked = matches!(
        status,
        checkbox::Status::Active { is_checked: true }
            | checkbox::Status::Hovered { is_checked: true }
    );
    let is_hovered = matches!(status, checkbox::Status::Hovered { .. });
    checkbox::Style {
        background: if is_checked {
            p.accent.into()
        } else {
            p.field_bg.into()
        },
        icon_color: Color::WHITE,
        border: Border {
            color: if is_checked || is_hovered {
                p.accent
            } else {
                p.card_border
            },
            width: 1.2,
            radius: 6.0.into(),
        },
        text_color: Some(p.text),
    }
}

/// Modern slider style.
#[must_use]
pub fn styled_slider(theme: &Theme, _status: slider::Status) -> slider::Style {
    let p = Palette::from_theme(theme);
    slider::Style {
        rail: slider::Rail {
            backgrounds: (p.accent.into(), p.hover_bg.into()),
            width: 5.0,
            border: Border {
                radius: 3.0.into(),
                ..Default::default()
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: 8.0 },
            background: p.accent.into(),
            border_width: 2.0,
            border_color: Color::WHITE,
        },
    }
}

/// Modern dropdown (`pick_list`) style.
#[must_use]
pub fn styled_pick_list(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let p = Palette::from_theme(theme);
    let border_color = match status {
        pick_list::Status::Opened | pick_list::Status::Hovered => p.accent,
        pick_list::Status::Active => p.card_border,
    };
    pick_list::Style {
        text_color: p.text,
        placeholder_color: p.muted_text,
        handle_color: p.muted_text,
        background: p.field_bg.into(),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 10.0.into(),
        },
    }
}

/// Vertical accent pill bar indicating the active left icon-rail item.
#[must_use]
pub fn rail_indicator_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.accent.into()),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Green confirmation button style for inline `"Copied!"` micro-interaction feedback.
#[must_use]
pub fn success_button(theme: &Theme, _status: button::Status) -> button::Style {
    let p = Palette::from_theme(theme);
    button::Style {
        background: Some(p.success_soft.into()),
        text_color: p.success,
        border: Border {
            color: p.success,
            width: 1.0,
            radius: 9.0.into(),
        },
        ..Default::default()
    }
}

/// Accent swatch pill button in the Appearance settings card.
pub fn accent_choice_button(
    accent: AccentColor,
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let p = Palette::from_theme(theme);
        let (swatch, _, _, _) = accent_tokens(accent);
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(
                if selected {
                    p.selected_bg
                } else if hovered {
                    p.hover_bg
                } else {
                    p.field_bg
                }
                .into(),
            ),
            text_color: if selected { swatch } else { p.text },
            border: Border {
                color: if selected { swatch } else { p.card_border },
                width: if selected { 1.6 } else { 1.0 },
                radius: 10.0.into(),
            },
            ..Default::default()
        }
    }
}

/// Solid circular color dot for an accent swatch.
pub fn swatch_dot_style(accent: AccentColor) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let (swatch, _, _, _) = accent_tokens(accent);
        container::Style {
            background: Some(swatch.into()),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

/// Primary accent CTA button style.
#[must_use]
pub fn primary_button(theme: &Theme, status: button::Status) -> button::Style {
    let p = Palette::from_theme(theme);
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => p.accent_hover,
        _ => p.accent,
    };
    button::Style {
        background: Some(bg.into()),
        text_color: Color::WHITE,
        border: Border {
            radius: 9.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Solid danger button style for confirmed destructive actions.
#[must_use]
pub fn danger_button(theme: &Theme, status: button::Status) -> button::Style {
    let p = Palette::from_theme(theme);
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => p.danger_hover,
        _ => p.danger,
    };
    button::Style {
        background: Some(bg.into()),
        text_color: Color::WHITE,
        border: Border {
            radius: 9.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Soft-tinted accent button that harmonizes with the active [`AccentColor`].
#[must_use]
pub fn accent_subtle_button(theme: &Theme, status: button::Status) -> button::Style {
    let p = Palette::from_theme(theme);
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(if hovered { p.accent } else { p.accent_soft }.into()),
        text_color: if hovered { Color::WHITE } else { p.accent },
        border: Border {
            color: if hovered {
                p.accent
            } else {
                Color::TRANSPARENT
            },
            width: 1.0,
            radius: 9.0.into(),
        },
        ..Default::default()
    }
}

/// Soft-tinted danger button that stays calm until hovered.
#[must_use]
pub fn danger_subtle_button(theme: &Theme, status: button::Status) -> button::Style {
    let p = Palette::from_theme(theme);
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(if hovered { p.danger } else { p.danger_soft }.into()),
        text_color: if hovered { Color::WHITE } else { p.danger },
        border: Border {
            color: if hovered {
                p.danger
            } else {
                Color::TRANSPARENT
            },
            width: 1.0,
            radius: 9.0.into(),
        },
        ..Default::default()
    }
}

/// Soft cool-gray secondary button style (like "Maybe Later" / "Sort By").
#[must_use]
pub fn secondary_button(theme: &Theme, status: button::Status) -> button::Style {
    let p = Palette::from_theme(theme);
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => p.card_border,
        _ => p.field_bg,
    };
    button::Style {
        background: Some(bg.into()),
        text_color: p.text,
        border: Border {
            color: p.subtle_border,
            width: 1.0,
            radius: 9.0.into(),
        },
        ..Default::default()
    }
}

/// Transparent ghost button for inline close/clear controls.
#[must_use]
pub fn ghost_button(theme: &Theme, status: button::Status) -> button::Style {
    let p = Palette::from_theme(theme);
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: hovered.then_some(p.hover_bg.into()),
        text_color: if hovered { p.text } else { p.muted_text },
        border: Border {
            radius: 8.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Favorite toggle button style with warm gold highlight when active.
pub fn favorite_button(is_favorite: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let p = Palette::from_theme(theme);
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if is_favorite {
            p.favorite_soft
        } else if hovered {
            p.card_border
        } else {
            p.field_bg
        };
        button::Style {
            background: Some(bg.into()),
            text_color: if is_favorite { p.favorite } else { p.text },
            border: Border {
                color: if is_favorite {
                    p.favorite
                } else {
                    p.subtle_border
                },
                width: 1.0,
                radius: 9.0.into(),
            },
            ..Default::default()
        }
    }
}

/// Slim left icon-rail navigation button style.
pub fn rail_nav_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let p = Palette::from_theme(theme);
        let bg = if active {
            Some(p.selected_bg.into())
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            Some(p.hover_bg.into())
        } else {
            None
        };
        button::Style {
            background: bg,
            text_color: if active { p.accent } else { p.muted_text },
            border: Border {
                radius: 10.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

/// Recent-vault list button style on the lock screen.
pub fn nav_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let p = Palette::from_theme(theme);
        let bg = if active {
            Some(p.selected_bg.into())
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            Some(p.hover_bg.into())
        } else {
            None
        };
        button::Style {
            background: bg,
            text_color: if active { p.accent } else { p.text },
            border: Border {
                color: if active {
                    p.accent_soft
                } else {
                    Color::TRANSPARENT
                },
                width: 1.0,
                radius: 10.0.into(),
            },
            ..Default::default()
        }
    }
}

/// Thin brand-colored accent bar along the top of a vault credential card.
pub fn brand_strip_style(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color.into()),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Clean brand card tile button in the 3-column vault dashboard grid.
pub fn grid_card_button(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let p = Palette::from_theme(theme);
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(p.card_bg.into()),
            text_color: p.text,
            border: Border {
                color: if selected {
                    p.accent
                } else if hovered {
                    p.muted_text
                } else {
                    p.card_border
                },
                width: if selected { 1.8 } else { 1.0 },
                radius: 13.0.into(),
            },
            ..Default::default()
        }
    }
}

/// Colored progress bar style.
pub fn colored_bar(bar_color: Color) -> impl Fn(&Theme) -> progress_bar::Style {
    move |theme| {
        let p = Palette::from_theme(theme);
        progress_bar::Style {
            background: p.hover_bg.into(),
            bar: bar_color.into(),
            border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
        }
    }
}

/// Thin modern scrollbar style.
#[must_use]
pub fn thin_scrollable(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let p = Palette::from_theme(theme);
    let scroller_color = match status {
        scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. } => p.muted_text,
        scrollable::Status::Active => p.card_border,
    };
    let rail = scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            color: scroller_color,
            border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
        },
    };
    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
    }
}

/// Selectable vault card container style with accent border when active.
pub fn selectable_card_style(selected: bool) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let p = Palette::from_theme(theme);
        container::Style {
            background: Some(p.card_bg.into()),
            text_color: Some(p.text),
            border: Border {
                color: if selected { p.accent } else { p.card_border },
                width: if selected { 1.8 } else { 1.0 },
                radius: 13.0.into(),
            },
            ..Default::default()
        }
    }
}

/// Maps [`PasswordStrength`] to a semantic foreground color, soft background color, and 0..=100 score.
#[must_use]
pub const fn strength_visuals(strength: PasswordStrength) -> (Color, Color, f32) {
    match strength {
        PasswordStrength::Weak => (
            Color::from_rgb(0.94, 0.27, 0.27),
            Color::from_rgba(0.94, 0.27, 0.27, 0.16),
            25.0,
        ),
        PasswordStrength::Fair => (
            Color::from_rgb(0.96, 0.62, 0.04),
            Color::from_rgba(0.96, 0.62, 0.04, 0.16),
            50.0,
        ),
        PasswordStrength::Strong => (
            Color::from_rgb(0.27, 0.58, 0.97),
            Color::from_rgba(0.27, 0.58, 0.97, 0.16),
            75.0,
        ),
        PasswordStrength::VeryStrong => (
            Color::from_rgb(0.18, 0.80, 0.44),
            Color::from_rgba(0.18, 0.80, 0.44, 0.16),
            100.0,
        ),
    }
}

/// Maps a 0..=100 security health score to a foreground color and soft pill background.
#[must_use]
pub const fn health_score_colors(score: u8) -> (Color, Color) {
    match score {
        80..=100 => (
            Color::from_rgb(0.18, 0.80, 0.44),
            Color::from_rgba(0.18, 0.80, 0.44, 0.16),
        ),
        50..=79 => (
            Color::from_rgb(0.96, 0.62, 0.04),
            Color::from_rgba(0.96, 0.62, 0.04, 0.16),
        ),
        _ => (
            Color::from_rgb(0.94, 0.27, 0.27),
            Color::from_rgba(0.94, 0.27, 0.27, 0.16),
        ),
    }
}
