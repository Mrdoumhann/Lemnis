//! The title bar Lemnis gives a window whose app leaves it to the desktop
//! (Blender, mpv, most games). Others, GNOME's for one, draw their own.

use lemnis_canvas::{Point, Rect};
use pangocairo::{cairo, pango};
use smithay::{
    backend::{allocator::Fourcc, renderer::element::memory::MemoryRenderBuffer},
    input::pointer::CursorIcon,
    utils::Transform,
};

use crate::input::Edges;

pub const HEIGHT: i32 = 32;
/// It goes on under the window, so that no gap shows between them at any zoom.
const UNDER: i32 = 2;
const BUTTON: f64 = 24.0;
const SIDE: f64 = (HEIGHT as f64 - BUTTON) / 2.0;
const RADIUS: f64 = 12.0;
/// How far from its edge a window is still taken by it, on the screen.
const GRIP: f64 = 6.0;
/// And how far from a corner along the edge both sides are.
const CORNER: f64 = 18.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Part {
    Title,
    Fill,
    Close,
    Edge(Edges),
}

impl Part {
    pub fn cursor(self) -> CursorIcon {
        let Self::Edge(e) = self else { return CursorIcon::Default };
        match (e.left, e.right, e.top, e.bottom) {
            (true, _, true, _) | (_, true, _, true) => CursorIcon::NwseResize,
            (true, _, _, true) | (_, true, true, _) => CursorIcon::NeswResize,
            (true, ..) | (_, true, ..) => CursorIcon::EwResize,
            _ => CursorIcon::NsResize,
        }
    }
}

/// What of a window's frame, its bar the top of it, is at a point of the
/// canvas. The inside is the app's.
pub fn part_at(frame: Rect, at: Point, zoom: f64) -> Option<Part> {
    let (x, y) = (at.x - frame.x, at.y - frame.y);
    let grip = GRIP / zoom;
    if x < -grip || y < -grip || x >= frame.width + grip || y >= frame.height + grip {
        return None;
    }
    if x < 0.0 || y < 0.0 || x >= frame.width || y >= frame.height {
        let near = CORNER / zoom;
        let mut edges = Edges {
            left: x < 0.0,
            right: x >= frame.width,
            top: y < 0.0,
            bottom: y >= frame.height,
        };
        if edges.left || edges.right {
            edges.top |= y < near;
            edges.bottom |= !edges.top && y > frame.height - near;
        } else {
            edges.left |= x < near;
            edges.right |= !edges.left && x > frame.width - near;
        }
        return Some(Part::Edge(edges));
    }
    if y >= HEIGHT as f64 {
        return None;
    }
    let from_right = frame.width - x;
    Some(match from_right {
        r if r < SIDE + BUTTON => Part::Close,
        r if r < SIDE + 2.0 * BUTTON + 4.0 => Part::Fill,
        _ => Part::Title,
    })
}

/// All the picture of a bar depends on.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub title: String,
    pub width: i32,
    pub scale: f64,
    pub in_use: bool,
    pub filled: bool,
    /// The button the pointer is on.
    pub hover: Option<Part>,
}

pub struct Bar {
    look: Look,
    pub picture: MemoryRenderBuffer,
    /// In the canvas's units.
    pub size: (i32, i32),
}

impl Bar {
    /// The bar as it is, or drawn anew if it should look otherwise.
    pub fn keep(bar: &mut Option<Self>, look: Look) {
        if bar.as_ref().is_some_and(|b| b.look == look) {
            return;
        }
        let size = (look.width.max(1), HEIGHT + UNDER);
        match draw(&look, size) {
            Ok(picture) => *bar = Some(Self { look, picture, size }),
            Err(e) => tracing::warn!("a title bar is not drawn: {e}"),
        }
    }
}

fn draw(look: &Look, size: (i32, i32)) -> Result<MemoryRenderBuffer, Box<dyn std::error::Error>> {
    let pixels = |v: i32| (v as f64 * look.scale).round().max(1.0) as i32;
    let (width, height) = (pixels(size.0), pixels(size.1));
    let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, width, height)?;
    {
        let c = cairo::Context::new(&surface)?;
        c.scale(width as f64 / size.0 as f64, height as f64 / size.1 as f64);
        let (w, middle) = (size.0 as f64, HEIGHT as f64 / 2.0);
        let quarter = std::f64::consts::FRAC_PI_2;
        c.arc(RADIUS, RADIUS, RADIUS, -2.0 * quarter, -quarter);
        c.arc(w - RADIUS, RADIUS, RADIUS, -quarter, 0.0);
        c.line_to(w, size.1 as f64);
        c.line_to(0.0, size.1 as f64);
        c.close_path();
        match look.in_use {
            true => c.set_source_rgb(0.165, 0.157, 0.204),
            false => c.set_source_rgb(0.133, 0.125, 0.165),
        }
        c.fill()?;

        let ink = if look.in_use { 0.93 } else { 0.62 };
        let buttons = SIDE + 2.0 * BUTTON + 4.0;
        // ---- the title, in the middle while there is room ----
        let room = w - 2.0 * (buttons + 8.0);
        if room > 24.0 {
            let layout = pangocairo::functions::create_layout(&c);
            let mut font = pango::FontDescription::from_string("Adwaita Sans, Sans");
            font.set_weight(pango::Weight::Semibold);
            font.set_absolute_size(13.0 * pango::SCALE as f64);
            layout.set_font_description(Some(&font));
            layout.set_single_paragraph_mode(true);
            layout.set_ellipsize(pango::EllipsizeMode::End);
            layout.set_alignment(pango::Alignment::Center);
            layout.set_width((room * pango::SCALE as f64) as i32);
            layout.set_text(&look.title);
            let (_, high) = layout.pixel_size();
            c.set_source_rgb(ink, ink, ink);
            c.move_to(buttons + 8.0, ((HEIGHT - high) as f64 / 2.0).round());
            pangocairo::functions::show_layout(&c, &layout);
        }

        // ---- the buttons ----
        let close = w - SIDE - BUTTON / 2.0;
        let fill = close - BUTTON - 4.0;
        for (x, part) in [(close, Part::Close), (fill, Part::Fill)] {
            if look.hover == Some(part) {
                c.arc(x, middle, BUTTON / 2.0, 0.0, 4.0 * quarter);
                match part {
                    Part::Close => c.set_source_rgb(0.75, 0.22, 0.27),
                    _ => c.set_source_rgba(1.0, 1.0, 1.0, 0.14),
                }
                c.fill()?;
            }
        }
        c.set_source_rgb(ink, ink, ink);
        c.set_line_width(1.5);
        c.set_line_cap(cairo::LineCap::Round);
        c.set_line_join(cairo::LineJoin::Round);
        let r = 4.0;
        for d in [-r, r] {
            c.move_to(close - r, middle + d);
            c.line_to(close + r, middle - d);
        }
        let r = if look.filled { 3.0 } else { 4.5 };
        c.rectangle(fill - r, middle - r, 2.0 * r, 2.0 * r);
        c.stroke()?;
    }
    surface.flush();
    let stride = surface.stride();
    debug_assert_eq!(stride, width * 4);
    let data = surface.data()?;
    // The place it takes is given when it is drawn, so its own scale is 1.
    Ok(MemoryRenderBuffer::from_slice(
        &data, Fourcc::Argb8888, (width, height), 1, Transform::Normal, None,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts() {
        let frame = Rect::new(100.0, 50.0, 400.0, 300.0);
        let at = |x, y, zoom| part_at(frame, Point { x, y }, zoom);
        assert_eq!(at(300.0, 60.0, 1.0), Some(Part::Title));
        assert_eq!(at(485.0, 66.0, 1.0), Some(Part::Close));
        assert_eq!(at(455.0, 66.0, 1.0), Some(Part::Fill));
        assert_eq!(at(300.0, 200.0, 1.0), None);
        assert_eq!(at(80.0, 200.0, 1.0), None);
        // The grip is as wide on the screen at any zoom.
        assert!(matches!(at(80.0, 200.0, 0.25), Some(Part::Edge(e)) if e.left && !e.top && !e.bottom));
        assert!(matches!(at(98.0, 348.0, 1.0), Some(Part::Edge(e)) if e.left && e.bottom));
        assert!(matches!(at(300.0, 352.0, 1.0), Some(Part::Edge(e)) if e.bottom && !e.left && !e.right));
    }

    #[test]
    fn a_picture() {
        let mut bar = None;
        for width in [1, 40, 800, 5120] {
            let look = Look {
                title: "Çığ — Blender".into(), width, scale: 1.25, in_use: true, filled: false, hover: None,
            };
            Bar::keep(&mut bar, look);
            assert_eq!(bar.as_ref().map(|b| b.size), Some((width, HEIGHT + UNDER)));
        }
    }
}
