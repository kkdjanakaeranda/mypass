//! Vector `MyPass` shield-and-keyhole brand logo rendered via `iced` [`canvas`].

use iced::mouse;
use iced::widget::canvas::{self, gradient, Frame, Geometry, Path};
use iced::{Color, Element, Point, Rectangle, Renderer, Size, Theme};

/// Embedded 64x64 RGBA icon bytes for the native OS window and taskbar icon.
pub const WINDOW_ICON_RGBA: &[u8] = include_bytes!("../assets/logo_64.rgba");

/// Width and height in pixels of [`WINDOW_ICON_RGBA`].
pub const WINDOW_ICON_SIZE: u32 = 64;

/// Renders the `MyPass` shield-and-keyhole logo at `size x size` logical pixels.
#[must_use]
pub fn view<'a, Message: 'a>(size: u16) -> Element<'a, Message> {
    let dim = f32::from(size);
    canvas::Canvas::new(LogoProgram)
        .width(dim)
        .height(dim)
        .into()
}

struct LogoProgram;

impl<Message> canvas::Program<Message> for LogoProgram {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry<Renderer>> {
        let mut frame = Frame::new(renderer, bounds.size());
        let s = bounds.width.min(bounds.height);
        let radius = s * 0.22;

        // 1. Rounded squircle background with deep-navy -> electric-blue gradient.
        let bg_path = rounded_rect_path(Point::ORIGIN, Size::new(s, s), radius);
        let bg_gradient = gradient::Linear::new(Point::new(0.0, s), Point::new(s, 0.0))
            .add_stop(0.0, Color::from_rgb8(11, 21, 56))
            .add_stop(0.55, Color::from_rgb8(29, 78, 216))
            .add_stop(1.0, Color::from_rgb8(56, 189, 248));
        frame.fill(&bg_path, bg_gradient);

        // 2. Outer crisp white security shield.
        let outer_shield = shield_path(s, 0.0);
        frame.fill(&outer_shield, Color::WHITE);

        // 3. Subtle ice-cyan inner bevel accent on the shield.
        let bevel_shield = shield_path(s, s * 0.055);
        let bevel_gradient =
            gradient::Linear::new(Point::new(0.0, s * 0.2), Point::new(s, s * 0.8))
                .add_stop(0.0, Color::from_rgb8(147, 197, 253))
                .add_stop(1.0, Color::from_rgb8(219, 234, 254));
        frame.fill(&bevel_shield, bevel_gradient);

        // 4. Inner bright white shield face.
        let inner_shield = shield_path(s, s * 0.088);
        frame.fill(&inner_shield, Color::WHITE);

        // 5. Minimalist dark-navy keyhole (circle + tapered base).
        let keyhole_color = Color::from_rgb8(15, 23, 42);
        let key_circle = Path::circle(Point::new(s * 0.50, s * 0.445), s * 0.082);
        frame.fill(&key_circle, keyhole_color);

        let key_slot = Path::new(|b| {
            b.move_to(Point::new(s * 0.462, s * 0.495));
            b.line_to(Point::new(s * 0.538, s * 0.495));
            b.line_to(Point::new(s * 0.562, s * 0.642));
            b.line_to(Point::new(s * 0.438, s * 0.642));
            b.close();
        });
        frame.fill(&key_slot, keyhole_color);

        vec![frame.into_geometry()]
    }
}

fn shield_path(s: f32, inset: f32) -> Path {
    let cx = s * 0.50;
    let top_y = s * 0.145 + inset;
    let shoulder_y = s * 0.265 + inset * 0.85;
    let left_x = s * 0.20 + inset;
    let right_x = s * 0.80 - inset;
    let mid_y = s * 0.56;
    let bottom_y = s * 0.865 - inset * 1.1;

    Path::new(|b| {
        b.move_to(Point::new(cx, top_y));
        b.line_to(Point::new(right_x, shoulder_y));
        b.quadratic_curve_to(
            Point::new(right_x, mid_y + s * 0.14),
            Point::new(cx, bottom_y),
        );
        b.quadratic_curve_to(
            Point::new(left_x, mid_y + s * 0.14),
            Point::new(left_x, shoulder_y),
        );
        b.close();
    })
}

fn rounded_rect_path(origin: Point, size: Size, radius: f32) -> Path {
    let left = origin.x;
    let top = origin.y;
    let right = left + size.width;
    let bottom = top + size.height;
    let rad = radius.min(size.width * 0.5).min(size.height * 0.5);

    Path::new(|builder| {
        builder.move_to(Point::new(left + rad, top));
        builder.line_to(Point::new(right - rad, top));
        builder.quadratic_curve_to(Point::new(right, top), Point::new(right, top + rad));
        builder.line_to(Point::new(right, bottom - rad));
        builder.quadratic_curve_to(Point::new(right, bottom), Point::new(right - rad, bottom));
        builder.line_to(Point::new(left + rad, bottom));
        builder.quadratic_curve_to(Point::new(left, bottom), Point::new(left, bottom - rad));
        builder.line_to(Point::new(left, top + rad));
        builder.quadratic_curve_to(Point::new(left, top), Point::new(left + rad, top));
        builder.close();
    })
}
