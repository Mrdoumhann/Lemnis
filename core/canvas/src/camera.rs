//! screen = (world - camera) * zoom. A camera at 0, 0 and 100% is a plain desktop.

use crate::round;

pub const MIN_ZOOM: f64 = 0.1;
pub const MAX_ZOOM: f64 = 1.0;
const GRID: f64 = 40.0;
const MIN_GRID_PX: f64 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }

    pub fn centre(&self) -> Point {
        Point { x: self.x + self.width / 2.0, y: self.y + self.height / 2.0 }
    }

    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.y >= self.y && p.x < self.x + self.width && p.y < self.y + self.height
    }

    /// The smallest rect around them all; none without any.
    pub fn around(rects: &[Rect]) -> Option<Rect> {
        let first = *rects.first()?;
        Some(rects[1..].iter().fold(first, |a, r| {
            let (x, y) = (a.x.min(r.x), a.y.min(r.y));
            Rect {
                x,
                y,
                width: (a.x + a.width).max(r.x + r.width) - x,
                height: (a.y + a.height).max(r.y + r.height) - y,
            }
        }))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Self { x: 0.0, y: 0.0, zoom: 1.0 }
    }
}

impl Camera {
    pub fn to_screen(&self, p: Point) -> Point {
        Point { x: (p.x - self.x) * self.zoom, y: (p.y - self.y) * self.zoom }
    }

    pub fn to_world(&self, p: Point) -> Point {
        Point { x: p.x / self.zoom + self.x, y: p.y / self.zoom + self.y }
    }

    pub fn rect_to_screen(&self, r: Rect) -> Rect {
        let p = self.to_screen(Point { x: r.x, y: r.y });
        Rect::new(p.x, p.y, r.width * self.zoom, r.height * self.zoom)
    }

    pub fn rect_to_world(&self, r: Rect) -> Rect {
        let p = self.to_world(Point { x: r.x, y: r.y });
        Rect::new(p.x, p.y, r.width / self.zoom, r.height / self.zoom)
    }

    /// Close to 100%, on whole pixels, which keeps text sharp.
    pub fn snapped(self) -> Self {
        if (self.zoom - 1.0).abs() > 0.002 {
            return self;
        }
        Self { x: round(self.x), y: round(self.y), zoom: 1.0 }
    }

    /// Zoomed, with what is under the screen point staying there.
    pub fn zoomed_at(&self, at: Point, zoom: f64) -> Self {
        let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let w = self.to_world(at);
        Self { x: w.x - at.x / zoom, y: w.y - at.y / zoom, zoom }
    }

    pub fn panned(&self, dx: f64, dy: f64) -> Self {
        Self { x: self.x + dx / self.zoom, y: self.y + dy / self.zoom, zoom: self.zoom }
    }

    /// The world point in the middle of the screen area.
    pub fn at(world: Point, zoom: f64, area: Rect) -> Self {
        let a = area.centre();
        Self { x: world.x - a.x / zoom, y: world.y - a.y / zoom, zoom }
    }

    /// A window in the middle; one larger than the area keeps its top left
    /// corner, and so its title bar, in view.
    pub fn for_window(rect: Rect, area: Rect, zoom: f64) -> Self {
        let axis = |pos: f64, size: f64, start: f64, length: f64| {
            pos - (start + ((length - size * zoom) / 2.0).max(0.0)) / zoom
        };
        Self {
            x: axis(rect.x, rect.width, area.x, area.width),
            y: axis(rect.y, rect.height, area.y, area.height),
            zoom,
        }
    }

    /// Everything in `rect` in view.
    pub fn fitting(rect: Rect, area: Rect, margin: f64) -> Self {
        let zoom = ((area.width - 2.0 * margin) / rect.width)
            .min((area.height - 2.0 * margin) / rect.height)
            .clamp(MIN_ZOOM, MAX_ZOOM);
        Self::at(rect.centre(), zoom, area)
    }

    /// A step of a flight: what is in the middle moves in a straight line, and
    /// the zoom changes by a constant ratio.
    pub fn mix(from: Self, to: Self, t: f64, area: Rect) -> Self {
        let (a, b) = (from.to_world(area.centre()), to.to_world(area.centre()));
        let zoom = from.zoom * (to.zoom / from.zoom).powf(t);
        Self::at(Point { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t }, zoom, area)
    }
}

/// Share of a screen rect in the area, of the most that could be.
pub fn visible_share(rect: Rect, area: Rect) -> f64 {
    let w = (rect.x + rect.width).min(area.x + area.width) - rect.x.max(area.x);
    let h = (rect.y + rect.height).min(area.y + area.height) - rect.y.max(area.y);
    if w <= 0.0 || h <= 0.0 {
        return 0.0;
    }
    w * h / (rect.width.min(area.width) * rect.height.min(area.height))
}

/// World distance between grid marks; doubles as the canvas gets smaller.
pub fn grid_spacing(zoom: f64) -> f64 {
    let mut spacing = GRID;
    while spacing * zoom < MIN_GRID_PX {
        spacing *= 2.0;
    }
    spacing
}
