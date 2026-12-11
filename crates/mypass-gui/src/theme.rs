//! Modern visual styling, typography constants, and semantic color palette for `MyPass`.

use iced::font::{Family, Weight};
use iced::widget::{
    button, checkbox, container, pick_list, progress_bar, rule, scrollable, slider, text,
    text_input,
};
use iced::{Border, Color, Font, Theme};
use mypass_core::{Category, PasswordStrength};

/// Bold sans-serif font for headings and titles.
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
    pub list_bg: Color,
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
        if matches!(theme, Theme::Dark) {
            Self {
                app_bg: Color::from_rgb8(10, 14, 22),
                sidebar_bg: Color::from_rgb8(14, 19, 29),
                list_bg: Color::from_rgb8(17, 23, 35),
                card_bg: Color::from_rgb8(23, 30, 44),
                field_bg: Color::from_rgb8(15, 20, 31),
                card_border: Color::from_rgb8(39, 49, 69),
                subtle_border: Color::from_rgb8(31, 40, 56),
                accent: Color::from_rgb8(68, 147, 248),
                accent_hover: Color::from_rgb8(47, 129, 247),
                accent_soft: Color::from_rgba8(68, 147, 248, 0.16),
                success: Color::from_rgb8(46, 204, 113),
                success_soft: Color::from_rgba8(46, 204, 113, 0.15),
                warning: Color::from_rgb8(245, 166, 35),
                warning_soft: Color::from_rgba8(245, 166, 35, 0.16),
                danger: Color::from_rgb8(239, 68, 68),
                danger_hover: Color::from_rgb8(220, 38, 38),
                danger_soft: Color::from_rgba8(239, 68, 68, 0.14),
                favorite: Color::from_rgb8(251, 191, 36),
                favorite_soft: Color::from_rgba8(251, 191, 36, 0.16),
                selected_bg: Color::from_rgb8(28, 45, 76),
                hover_bg: Color::from_rgb8(30, 39, 57),
                text: Color::from_rgb8(241, 245, 249),
                muted_text: Color::from_rgb8(148, 163, 184),
            }
        } else {
            Self {
                app_bg: Color::from_rgb8(241, 245, 249),
                sidebar_bg: Color::from_rgb8(248, 250, 252),
                list_bg: Color::from_rgb8(244, 247, 251),
                card_bg: Color::WHITE,
                field_bg: Color::from_rgb8(248, 250, 252),
                card_border: Color::from_rgb8(219, 227, 238),
                subtle_border: Color::from_rgb8(229, 235, 243),
                accent: Color::from_rgb8(37, 99, 235),
                accent_hover: Color::from_rgb8(29, 78, 216),
                accent_soft: Color::from_rgba8(37, 99, 235, 0.11),
                success: Color::from_rgb8(22, 163, 74),
                success_soft: Color::from_rgba8(22, 163, 74, 0.12),
                warning: Color::from_rgb8(217, 119, 6),
                warning_soft: Color::from_rgba8(217, 119, 6, 0.12),
                danger: Color::from_rgb8(220, 38, 38),
                danger_hover: Color::from_rgb8(185, 28, 28),
                danger_soft: Color::from_rgba8(220, 38, 38, 0.10),
                favorite: Color::from_rgb8(217, 119, 6),
                favorite_soft: Color::from_rgba8(245, 158, 11, 0.14),
                selected_bg: Color::from_rgb8(224, 236, 255),
                hover_bg: Color::from_rgb8(233, 239, 247),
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

/// Top header bar style (uses an explicit divider below to prevent double borders).
#[must_use]
pub fn top_bar_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.sidebar_bg.into()),
        text_color: Some(p.text),
        ..Default::default()
    }
}

/// Sidebar container style.
#[must_use]
pub fn sidebar_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.sidebar_bg.into()),
        text_color: Some(p.text),
        ..Default::default()
    }
}

/// Middle entry-list pane style.
#[must_use]
pub fn list_pane_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.list_bg.into()),
        text_color: Some(p.text),
        ..Default::default()
    }
}

/// Elevated rounded card container style (no `Shadow` to avoid `tiny-skia` artifacts).
#[must_use]
pub fn card_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.card_bg.into()),
        text_color: Some(p.text),
        border: Border {
            color: p.card_border,
            width: 1.0,
            radius: 16.0.into(),
        },
        ..Default::default()
    }
}

/// Prominent centered card style for the lock screen and hero empty states.
#[must_use]
pub fn elevated_card_style(theme: &Theme) -> container::Style {
    let p = Palette::from_theme(theme);
    container::Style {
        background: Some(p.card_bg.into()),
        text_color: Some(p.text),
        border: Border {
            color: p.card_border,
            width: 1.2,
            radius: 20.0.into(),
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
        text_color: Some(p.text),
        border: Border {
            color: p.subtle_border,
            width: 1.0,
            radius: 12.0.into(),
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
            radius: 12.0.into(),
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
        background: Some(p.hover_bg.into()),
        text_color: Some(p.muted_text),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Semantic warning pill badge (e.g., low auto-lock time or active clipboard countdown).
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
        let (fg, bg) = match category {
            Category::Login => (
                Color::from_rgb8(68, 147, 248),
                Color::from_rgba8(68, 147, 248, if is_dark { 0.16 } else { 0.12 }),
            ),
            Category::Finance => (
                Color::from_rgb8(16, 185, 129),
                Color::from_rgba8(16, 185, 129, if is_dark { 0.16 } else { 0.12 }),
            ),
            Category::Work => (
                Color::from_rgb8(139, 92, 246),
                Color::from_rgba8(139, 92, 246, if is_dark { 0.16 } else { 0.12 }),
            ),
            Category::Personal => (
                Color::from_rgb8(236, 72, 153),
                Color::from_rgba8(236, 72, 153, if is_dark { 0.16 } else { 0.12 }),
            ),
            Category::Notes => (
                Color::from_rgb8(245, 158, 11),
                Color::from_rgba8(245, 158, 11, if is_dark { 0.16 } else { 0.12 }),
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

/// Sidebar item count badge style.
pub fn count_badge_style(active: bool) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let p = Palette::from_theme(theme);
        let (bg, fg) = if active {
            (p.accent_soft, p.accent)
        } else {
            (p.hover_bg, p.muted_text)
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

/// Colored rounded initial badge for an entry title.
#[must_use]
pub fn avatar_badge_style(title: &str) -> container::Style {
    const COLORS: [Color; 6] = [
        Color::from_rgb(0.22, 0.54, 0.98),
        Color::from_rgb(0.06, 0.72, 0.51),
        Color::from_rgb(0.55, 0.36, 0.96),
        Color::from_rgb(0.92, 0.55, 0.08),
        Color::from_rgb(0.91, 0.28, 0.58),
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

/// Muted secondary text style for labels, subtitles, and metadata.
#[must_use]
pub fn muted_text_style(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(Palette::from_theme(theme).muted_text),
    }
}

/// Accent text style.
#[must_use]
pub fn accent_text_style(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(Palette::from_theme(theme).accent),
    }
}

/// Favorite star text style.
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
        selection: p.selected_bg,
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
            radius: 10.0.into(),
            ..Default::default()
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
            radius: 10.0.into(),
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

/// Transparent ghost button for inline icon/clear/dismiss controls.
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
            p.hover_bg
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
                    p.card_border
                },
                width: 1.0,
                radius: 10.0.into(),
            },
            ..Default::default()
        }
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
                color: if selected { p.accent } else { p.subtle_border },
                width: if selected { 1.5 } else { 1.0 },
                radius: 12.0.into(),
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
