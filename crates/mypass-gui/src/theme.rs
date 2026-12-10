//! Custom visual styling and semantic color palette for `MyPass`.

use iced::widget::{button, container};
use iced::{Border, Color, Shadow, Theme};
use mypass_core::PasswordStrength;

/// Semantic palette derived from the active [`Theme`].
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub sidebar_bg: Color,
    pub list_bg: Color,
    pub card_bg: Color,
    pub card_border: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub danger: Color,
    pub danger_hover: Color,
    pub selected_bg: Color,
    pub hover_bg: Color,
    pub text: Color,
}

impl Palette {
    /// Resolves colors for either [`Theme::Dark`] or [`Theme::Light`].
    #[must_use]
    pub fn from_theme(theme: &Theme) -> Self {
        if matches!(theme, Theme::Dark) {
            Self {
                sidebar_bg: Color::from_rgb8(18, 22, 30),
                list_bg: Color::from_rgb8(24, 29, 40),
                card_bg: Color::from_rgb8(31, 37, 51),
                card_border: Color::from_rgb8(49, 58, 79),
                accent: Color::from_rgb8(59, 130, 246),
                accent_hover: Color::from_rgb8(37, 99, 235),
                danger: Color::from_rgb8(220, 38, 38),
                danger_hover: Color::from_rgb8(185, 28, 28),
                selected_bg: Color::from_rgb8(37, 52, 82),
                hover_bg: Color::from_rgb8(36, 43, 60),
                text: Color::from_rgb8(241, 245, 249),
            }
        } else {
            Self {
                sidebar_bg: Color::from_rgb8(241, 245, 249),
                list_bg: Color::from_rgb8(248, 250, 252),
                card_bg: Color::WHITE,
                card_border: Color::from_rgb8(226, 232, 240),
                accent: Color::from_rgb8(37, 99, 235),
                accent_hover: Color::from_rgb8(29, 78, 216),
                danger: Color::from_rgb8(220, 38, 38),
                danger_hover: Color::from_rgb8(185, 28, 28),
                selected_bg: Color::from_rgb8(219, 234, 254),
                hover_bg: Color::from_rgb8(226, 232, 240),
                text: Color::from_rgb8(15, 23, 42),
            }
        }
    }
}

/// Sidebar container style.
#[must_use]
pub fn sidebar_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.sidebar_bg.into()),
        border: Border {
            color: p.card_border,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

/// Middle entry-list pane style.
#[must_use]
pub fn list_pane_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.list_bg.into()),
        border: Border {
            color: p.card_border,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

/// Elevated rounded card container style.
#[must_use]
pub fn card_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.card_bg.into()),
        border: Border {
            color: p.card_border,
            width: 1.0,
            radius: 12.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.16),
            offset: iced::Vector::new(0.0, 2.0),
            blur_radius: 8.0,
        },
        ..Default::default()
    }
}

/// Colored circular-ish initial badge for an entry title.
#[must_use]
pub fn avatar_badge_style(title: &str) -> container::Style {
    const COLORS: [Color; 6] = [
        Color::from_rgb(0.23, 0.51, 0.96),
        Color::from_rgb(0.06, 0.72, 0.51),
        Color::from_rgb(0.55, 0.36, 0.96),
        Color::from_rgb(0.96, 0.62, 0.04),
        Color::from_rgb(0.93, 0.29, 0.60),
        Color::from_rgb(0.08, 0.72, 0.65),
    ];
    let hash = title
        .bytes()
        .fold(0_usize, |acc, b| acc.wrapping_add(b as usize));
    let color = COLORS
        .get(hash % COLORS.len())
        .copied()
        .unwrap_or(COLORS[0]);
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

/// Primary accent button style.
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
            radius: 8.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Danger / destructive action button style.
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
            radius: 8.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Subtle secondary button style.
#[must_use]
pub fn secondary_button(theme: &Theme, status: button::Status) -> button::Style {
    let p = Palette::from_theme(theme);
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => p.hover_bg,
        _ => p.card_bg,
    };
    button::Style {
        background: Some(bg.into()),
        text_color: p.text,
        border: Border {
            color: p.card_border,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

/// Sidebar navigation item button style.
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
                radius: 8.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

/// Entry list item button style.
pub fn entry_item_button(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let p = Palette::from_theme(theme);
        let bg = if selected {
            p.selected_bg
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            p.hover_bg
        } else {
            p.card_bg
        };
        button::Style {
            background: Some(bg.into()),
            text_color: p.text,
            border: Border {
                color: if selected { p.accent } else { p.card_border },
                width: 1.0,
                radius: 10.0.into(),
            },
            ..Default::default()
        }
    }
}

/// Maps [`PasswordStrength`] to a semantic color and 0..=100 progress score.
#[must_use]
pub const fn strength_visuals(strength: PasswordStrength) -> (Color, f32) {
    match strength {
        PasswordStrength::Weak => (Color::from_rgb(0.92, 0.30, 0.30), 25.0),
        PasswordStrength::Fair => (Color::from_rgb(0.96, 0.62, 0.04), 50.0),
        PasswordStrength::Strong => (Color::from_rgb(0.23, 0.51, 0.96), 75.0),
        PasswordStrength::VeryStrong => (Color::from_rgb(0.13, 0.77, 0.37), 100.0),
    }
}
