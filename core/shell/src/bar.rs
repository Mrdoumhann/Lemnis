//! The title bar Lemnis gives a window whose app leaves it to the desktop
//! (Blender, mpv, most games). Others, GNOME's for one, draw their own.

use lemnis_canvas::{Point, Rect};
use lemnis_pixels::theme::{Num, ORDINARY, PIXEL};
use lemnis_pixels::{bar, bar::Button, font, Theme, UNIT};
use smithay::{backend::renderer::gles::GlesRenderer, input::pointer::CursorIcon};

use lemnis_words::Words;

use crate::{input::Edges, picture::Picture};

/// Of a bar, the line above it included.
pub fn height(theme: &Theme) -> i32 {
    bar::height(theme) * UNIT
}

/// Of the line around a window, outside of it.
pub fn edge(theme: &Theme) -> i32 {
    bar::edge(theme) * UNIT
}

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
pub fn part_at(theme: &Theme, frame: Rect, at: Point, zoom: f64) -> Option<Part> {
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
    if y >= height(theme) as f64 {
        return None;
    }
    // The bar is as much wider than the window as the line on each side.
    let line = edge(theme) as f64;
    let (along, width) = ((x + line) / UNIT as f64, (frame.width + 2.0 * line) / UNIT as f64);
    Some(match bar::button_at(theme, along, width) {
        Some(Button::Close) => Part::Close,
        Some(Button::Fill) => Part::Fill,
        None => Part::Title,
    })
}

/// All the picture of a bar depends on.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub theme: &'static Theme,
    pub title: String,
    /// Of the window.
    pub width: i32,
    pub scale: f64,
    /// The canvas's, for smooth themes, in steps; it is drawn as large.
    pub zoom: f64,
    pub in_use: bool,
    pub filled: bool,
    /// The button the pointer is on.
    pub hover: Option<Part>,
}

pub struct Bar {
    look: Look,
    pub picture: Picture,
    /// In the canvas's units, the line on both sides included.
    pub width: i32,
    /// A title that is not in pixels, and where it begins in the bar.
    pub title: Option<(Picture, i32)>,
}

/// The zoom a bar is drawn at: smooth ones at the canvas's, in eighths, so
/// that they stay sharp; those in pixels the card makes larger.
pub fn zoom_for(theme: &Theme, zoom: f64) -> f64 {
    if theme.smooth() { ((zoom * 8.0).round() / 8.0).clamp(0.125, 8.0) } else { 1.0 }
}

impl Bar {
    /// How much larger it is drawn than at no zoom.
    pub fn zoom(&self) -> f64 {
        self.look.zoom
    }

    /// The bar as it is, or drawn anew if it should look otherwise.
    pub fn keep(bar: &mut Option<Self>, look: Look, words: &mut Words, renderer: &mut GlesRenderer) {
        if bar.as_ref().is_some_and(|b| b.look == look) {
            return;
        }
        match Self::draw(look, words, renderer) {
            Ok(drawn) => *bar = Some(drawn),
            Err(e) => tracing::warn!("a title bar is not drawn: {e}"),
        }
    }

    fn draw(
        look: Look,
        words: &mut Words,
        renderer: &mut GlesRenderer,
    ) -> Result<Self, smithay::backend::renderer::gles::GlesError> {
        let width = pixels(look.theme, look.width);
        let room = bar::room(look.theme, width);
        // Also where the pixel font lacks a letter: all of it then, not half.
        let font = look.theme.title_font;
        let ordinary = (font != PIXEL || !font::has(&look.title)) && room > 12;
        let font = if font == PIXEL { ORDINARY } else { font };
        let size = 7.0 * look.theme.font_size as f64 / 100.0 * look.theme.n(Num::TitleSize) as f64 / 100.0;
        let scale = look.scale * look.zoom * UNIT as f64;
        let line = ordinary.then(|| words.line_in(font, &look.title, size * scale, room as f64 * scale));
        let (image, title) = lemnis_pixels::at_density(scale, || bar::draw(look.theme, &bar::Look {
            width,
            title: &look.title,
            ordinary: line.as_ref().map(|l| (l.width() as f64 / scale).ceil() as i32),
            in_use: look.in_use,
            filled: look.filled,
            hover: match look.hover {
                Some(Part::Close) => Some(Button::Close),
                Some(Part::Fill) => Some(Button::Fill),
                _ => None,
            },
        }));
        let title = match line.filter(|l| l.width() > 0) {
            Some(line) => {
                let (pixels, size) = line.draw(words, title.ink, (height(look.theme) as f64 * look.scale * look.zoom) as i32);
                Some((Picture::new(renderer, &pixels, size)?, title.x * UNIT))
            }
            None => None,
        };
        Ok(Self {
            picture: Picture::new(renderer, &image.bytes(), image.size())?,
            width: width * UNIT,
            title,
            look,
        })
    }
}

/// How many pixels the frame of a window so wide has.
fn pixels(theme: &Theme, width: i32) -> i32 {
    (width.max(1) + UNIT - 1) / UNIT + 2 * bar::edge(theme)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts() {
        let frame = Rect::new(100.0, 50.0, 400.0, 300.0);
        let theme = &lemnis_pixels::theme::THEMES[0];
        let at = |x, y, zoom| part_at(theme, frame, Point { x, y }, zoom);
        assert_eq!(at(300.0, 60.0, 1.0), Some(Part::Title));
        assert_eq!(at(479.0, 66.0, 1.0), Some(Part::Close));
        assert_eq!(at(455.0, 66.0, 1.0), Some(Part::Fill));
        assert_eq!(at(300.0, 200.0, 1.0), None);
        assert_eq!(at(80.0, 200.0, 1.0), None);
        // The grip is as wide on the screen at any zoom.
        assert!(matches!(at(80.0, 200.0, 0.25), Some(Part::Edge(e)) if e.left && !e.top && !e.bottom));
        assert!(matches!(at(98.0, 348.0, 1.0), Some(Part::Edge(e)) if e.left && e.bottom));
        assert!(matches!(at(300.0, 352.0, 1.0), Some(Part::Edge(e)) if e.bottom && !e.left && !e.right));
    }

    #[test]
    fn an_odd_width_is_covered() {
        for width in 1..9 {
            let theme = &lemnis_pixels::theme::THEMES[0];
            let over = pixels(theme, width) * UNIT - width - 2 * edge(theme);
            assert!((0..UNIT).contains(&over), "{width}");
        }
    }
}
