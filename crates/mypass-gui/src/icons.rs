//! Minimalist vector icons rendered via `iced` [`canvas`] for the icon rail and search bar.

use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, LineCap, LineJoin, Path, Stroke};
use iced::{Color, Element, Point, Rectangle, Renderer, Size, Theme};

/// Supported minimalist UI icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    /// 2x2 grid icon for Dashboard / All Items.
    Dashboard,
    /// Star icon for Favorites.
    Star,
    /// Shield icon for Login credentials.
    Shield,
    /// Card / wallet icon for Finance credentials.
    Finance,
    /// Briefcase icon for Work credentials.
    Work,
    /// User silhouette icon for Personal credentials.
    Personal,
    /// Document icon for Secure Notes.
    Notes,
    /// Key icon for Password Generator.
    Key,
    /// Check-shield icon for Security Audit.
    Audit,
    /// Gear / lock-settings icon for Master Password & Settings.
    Settings,
    /// Magnifying glass icon for Search input.
    Search,
}

/// Renders an [`Icon`] at `size x size` pixels tinted with `color`.
#[must_use]
pub fn view<'a, Message: 'a>(icon: Icon, size: u16, color: Color) -> Element<'a, Message> {
    let dim = f32::from(size);
    canvas::Canvas::new(IconProgram { icon, color })
        .width(dim)
        .height(dim)
        .into()
}

struct IconProgram {
    icon: Icon,
    color: Color,
}

impl<Message> canvas::Program<Message> for IconProgram {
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
        let stroke = Stroke {
            style: canvas::Style::Solid(self.color),
            width: (s * 0.095).max(1.5),
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };

        match self.icon {
            Icon::Dashboard => draw_dashboard(&mut frame, s, self.color),
            Icon::Star => draw_star(&mut frame, s, stroke),
            Icon::Shield => draw_shield(&mut frame, s, stroke),
            Icon::Finance => draw_finance(&mut frame, s, stroke),
            Icon::Work => draw_work(&mut frame, s, stroke),
            Icon::Personal => draw_personal(&mut frame, s, stroke),
            Icon::Notes => draw_notes(&mut frame, s, stroke),
            Icon::Key => draw_key(&mut frame, s, stroke),
            Icon::Audit => draw_audit(&mut frame, s, stroke),
            Icon::Settings => draw_settings(&mut frame, s, stroke),
            Icon::Search => draw_search(&mut frame, s, stroke),
        }

        vec![frame.into_geometry()]
    }
}

fn draw_dashboard(frame: &mut Frame<Renderer>, s: f32, color: Color) {
    let gap = s * 0.12;
    let pad = s * 0.14;
    let cell = (s - pad * 2.0 - gap) * 0.5;
    let coords = [
        (pad, pad),
        (pad + cell + gap, pad),
        (pad, pad + cell + gap),
        (pad + cell + gap, pad + cell + gap),
    ];
    for (left, top) in coords {
        let rect = Path::rectangle(Point::new(left, top), Size::new(cell, cell));
        frame.fill(&rect, color);
    }
}

fn draw_star(frame: &mut Frame<Renderer>, s: f32, stroke: Stroke<'_>) {
    let cx = s * 0.5;
    let cy = s * 0.52;
    let outer = s * 0.36;
    let inner = s * 0.16;
    let path = Path::new(|b| {
        for idx in 0_u8..10 {
            let angle = -std::f32::consts::FRAC_PI_2 + f32::from(idx) * std::f32::consts::PI / 5.0;
            let rad = if idx % 2 == 0 { outer } else { inner };
            let pt = Point::new(cx + rad * angle.cos(), cy + rad * angle.sin());
            if idx == 0 {
                b.move_to(pt);
            } else {
                b.line_to(pt);
            }
        }
        b.close();
    });
    frame.stroke(&path, stroke);
}

fn draw_shield(frame: &mut Frame<Renderer>, s: f32, stroke: Stroke<'_>) {
    let path = Path::new(|b| {
        b.move_to(Point::new(s * 0.50, s * 0.14));
        b.line_to(Point::new(s * 0.82, s * 0.27));
        b.quadratic_curve_to(
            Point::new(s * 0.82, s * 0.68),
            Point::new(s * 0.50, s * 0.86),
        );
        b.quadratic_curve_to(
            Point::new(s * 0.18, s * 0.68),
            Point::new(s * 0.18, s * 0.27),
        );
        b.close();
    });
    frame.stroke(&path, stroke);
}

fn draw_finance(frame: &mut Frame<Renderer>, s: f32, stroke: Stroke<'_>) {
    let card = Path::rectangle(
        Point::new(s * 0.14, s * 0.24),
        Size::new(s * 0.72, s * 0.52),
    );
    frame.stroke(&card, stroke);
    let stripe = Path::line(
        Point::new(s * 0.14, s * 0.42),
        Point::new(s * 0.86, s * 0.42),
    );
    frame.stroke(&stripe, stroke);
}

fn draw_work(frame: &mut Frame<Renderer>, s: f32, stroke: Stroke<'_>) {
    let body = Path::rectangle(
        Point::new(s * 0.15, s * 0.32),
        Size::new(s * 0.70, s * 0.50),
    );
    frame.stroke(&body, stroke);
    let handle = Path::new(|b| {
        b.move_to(Point::new(s * 0.36, s * 0.32));
        b.line_to(Point::new(s * 0.36, s * 0.20));
        b.line_to(Point::new(s * 0.64, s * 0.20));
        b.line_to(Point::new(s * 0.64, s * 0.32));
    });
    frame.stroke(&handle, stroke);
}

fn draw_personal(frame: &mut Frame<Renderer>, s: f32, stroke: Stroke<'_>) {
    let head = Path::circle(Point::new(s * 0.50, s * 0.33), s * 0.16);
    frame.stroke(&head, stroke);
    let shoulders = Path::new(|b| {
        b.move_to(Point::new(s * 0.20, s * 0.82));
        b.quadratic_curve_to(
            Point::new(s * 0.50, s * 0.56),
            Point::new(s * 0.80, s * 0.82),
        );
    });
    frame.stroke(&shoulders, stroke);
}

fn draw_notes(frame: &mut Frame<Renderer>, s: f32, stroke: Stroke<'_>) {
    let page = Path::rectangle(
        Point::new(s * 0.22, s * 0.15),
        Size::new(s * 0.56, s * 0.70),
    );
    frame.stroke(&page, stroke);
    let line1 = Path::line(
        Point::new(s * 0.34, s * 0.38),
        Point::new(s * 0.66, s * 0.38),
    );
    let line2 = Path::line(
        Point::new(s * 0.34, s * 0.54),
        Point::new(s * 0.66, s * 0.54),
    );
    let line3 = Path::line(
        Point::new(s * 0.34, s * 0.70),
        Point::new(s * 0.54, s * 0.70),
    );
    frame.stroke(&line1, stroke);
    frame.stroke(&line2, stroke);
    frame.stroke(&line3, stroke);
}

fn draw_key(frame: &mut Frame<Renderer>, s: f32, stroke: Stroke<'_>) {
    let ring = Path::circle(Point::new(s * 0.34, s * 0.44), s * 0.16);
    frame.stroke(&ring, stroke);
    let shaft = Path::new(|b| {
        b.move_to(Point::new(s * 0.48, s * 0.52));
        b.line_to(Point::new(s * 0.82, s * 0.78));
        b.move_to(Point::new(s * 0.66, s * 0.66));
        b.line_to(Point::new(s * 0.60, s * 0.76));
        b.move_to(Point::new(s * 0.76, s * 0.73));
        b.line_to(Point::new(s * 0.70, s * 0.83));
    });
    frame.stroke(&shaft, stroke);
}

fn draw_audit(frame: &mut Frame<Renderer>, s: f32, stroke: Stroke<'_>) {
    draw_shield(frame, s, stroke);
    let check = Path::new(|b| {
        b.move_to(Point::new(s * 0.36, s * 0.52));
        b.line_to(Point::new(s * 0.46, s * 0.62));
        b.line_to(Point::new(s * 0.66, s * 0.40));
    });
    frame.stroke(&check, stroke);
}

fn draw_settings(frame: &mut Frame<Renderer>, s: f32, stroke: Stroke<'_>) {
    let outer = Path::circle(Point::new(s * 0.50, s * 0.50), s * 0.28);
    let inner = Path::circle(Point::new(s * 0.50, s * 0.50), s * 0.11);
    frame.stroke(&outer, stroke);
    frame.stroke(&inner, stroke);
    let ticks = [
        (0.50, 0.12, 0.50, 0.22),
        (0.50, 0.78, 0.50, 0.88),
        (0.12, 0.50, 0.22, 0.50),
        (0.78, 0.50, 0.88, 0.50),
    ];
    for (x1, y1, x2, y2) in ticks {
        let tick = Path::line(Point::new(s * x1, s * y1), Point::new(s * x2, s * y2));
        frame.stroke(&tick, stroke);
    }
}

fn draw_search(frame: &mut Frame<Renderer>, s: f32, stroke: Stroke<'_>) {
    let lens = Path::circle(Point::new(s * 0.44, s * 0.44), s * 0.24);
    frame.stroke(&lens, stroke);
    let handle = Path::line(
        Point::new(s * 0.62, s * 0.62),
        Point::new(s * 0.82, s * 0.82),
    );
    frame.stroke(&handle, stroke);
}
