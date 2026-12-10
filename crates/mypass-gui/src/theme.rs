//! Modern visual styling and semantic color palette for `MyPass`.

use iced::widget::{
    button, checkbox, container, pick_list, progress_bar, rule, scrollable, slider, text_input,
};
use iced::{Border, Color, Shadow, Theme};
use mypass_core::PasswordStrength;

/// Semantic palette derived from the active [`Theme`].
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub app_bg: Color,
    pub sidebar_bg: Color,
    pub list_bg: Color,
    pub card_bg: Color,
    pub field_bg: Color,
    pub card_border: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_soft: Color,
    pub danger: Color,
    pub danger_hover: Color,
    pub selected_bg: Color,
    pub hover_bg: Color,
    pub text: Color,
    pub muted_text: Color,
}

impl Palette {
    /// Resolves colors for either [`Theme::Dark`] or [`Theme::Light`].
    #[must_use]
    pub fn from_theme(theme: &Theme) -> Self {
        if matches!(theme, Theme::Dark) {
            Self {
                app_bg: Color::from_rgb8(11, 15, 23),
                sidebar_bg: Color::from_rgb8(15, 20, 30),
                list_bg: Color::from_rgb8(19, 25, 37),
                card_bg: Color::from_rgb8(26, 33, 48),
                field_bg: Color::from_rgb8(17, 22, 33),
                card_border: Color::from_rgb8(43, 53, 74),
                accent: Color::from_rgb8(56, 139, 253),
                accent_hover: Color::from_rgb8(37, 99, 235),
                accent_soft: Color::from_rgba8(56, 139, 253, 0.16),
                danger: Color::from_rgb8(229, 72, 77),
                danger_hover: Color::from_rgb8(205, 43, 49),
                selected_bg: Color::from_rgb8(31, 49, 82),
                hover_bg: Color::from_rgb8(33, 41, 59),
                text: Color::from_rgb8(240, 246, 252),
                muted_text: Color::from_rgb8(139, 148, 158),
            }
        } else {
            Self {
                app_bg: Color::from_rgb8(243, 246, 250),
                sidebar_bg: Color::from_rgb8(250, 251, 253),
                list_bg: Color::from_rgb8(246, 248, 251),
                card_bg: Color::WHITE,
                field_bg: Color::from_rgb8(248, 250, 252),
                card_border: Color::from_rgb8(221, 228, 238),
                accent: Color::from_rgb8(37, 99, 235),
                accent_hover: Color::from_rgb8(29, 78, 216),
                accent_soft: Color::from_rgba8(37, 99, 235, 0.12),
                danger: Color::from_rgb8(220, 38, 38),
                danger_hover: Color::from_rgb8(185, 28, 28),
                selected_bg: Color::from_rgb8(224, 236, 255),
                hover_bg: Color::from_rgb8(232, 238, 246),
                text: Color::from_rgb8(15, 23, 42),
                muted_text: Color::from_rgb8(100, 116, 139),
            }
        }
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

/// Top header bar style.
#[must_use]
pub fn top_bar_style(theme: &Theme) -> container::Style {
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
            radius: 16.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.25),
            offset: iced::Vector::new(0.0, 6.0),
            blur_radius: 18.0,
        },
        ..Default::default()
    }
}

/// Subtle inset container for individual credential field rows & stat tiles.
#[must_use]
pub fn field_row_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.field_bg.into()),
        border: Border {
            color: p.card_border,
            width: 1.0,
            radius: 11.0.into(),
        },
        ..Default::default()
    }
}

/// Small rounded category / status pill badge.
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
        background: Some(p.hover_bg.into()),
        text_color: Some(p.muted_text),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Colored rounded initial badge for an entry title.
#[must_use]
pub fn avatar_badge_style(title: &str) -> container::Style {
    const COLORS: [Color; 6] = [
        Color::from_rgb(0.22, 0.54, 0.98),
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
            radius: 11.0.into(),
            ..Default::default()
        },
        text_color: Some(Color::WHITE),
        ..Default::default()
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
        selection: p.selected_bg,
    }
}

/// Subtle horizontal divider rule.
#[must_use]
pub fn subtle_rule(theme: &Theme) -> rule::Style {
    let p = Palette::from_theme(theme);
    rule::Style {
        color: p.card_border,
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
            radius: 10.0.into(),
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
            radius: 10.0.into(),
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
        _ => p.field_bg,
    };
    button::Style {
        background: Some(bg.into()),
        text_color: p.text,
        border: Border {
            color: p.card_border,
            width: 1.0,
            radius: 10.0.into(),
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
                radius: 9.0.into(),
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
                width: if selected { 1.5 } else { 1.0 },
                radius: 11.0.into(),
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
