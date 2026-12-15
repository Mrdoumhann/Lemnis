//! Where new windows go: together, around the first one ("home").

use crate::camera::{Point, Rect};
use crate::round;

/// How much nearer the window last used counts than home.
const NEAR: f64 = 0.25;

fn overlaps(a: Rect, b: Rect, gap: f64) -> bool {
    a.x < b.x + b.width + gap
        && b.x < a.x + a.width + gap
        && a.y < b.y + b.height + gap
        && b.y < a.y + a.height + gap
}

fn distance(a: Point, b: Point) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// A free spot for a window of this size: beside what is there, as near home
/// as it can be, and near what was used last; side by side before above or
/// below. On an empty canvas, home itself.
pub fn cluster_spot(
    occupied: &[Rect],
    (width, height): (f64, f64),
    home: Point,
    near: Option<Rect>,
    gap: f64,
) -> Point {
    let at_home = Point { x: round(home.x - width / 2.0), y: round(home.y - height / 2.0) };
    if occupied.is_empty() {
        return at_home;
    }
    let toward = near.map_or(home, |r| r.centre());
    let rect = |p: Point| Rect::new(p.x, p.y, width, height);
    let mut best: Option<(f64, Point)> = None;
    let mut consider = |x: f64, y: f64, weight: f64| {
        let p = Point { x, y };
        let c = rect(p).centre();
        let score = weight * (distance(c, home) + NEAR * distance(c, toward));
        if best.is_none_or(|(s, _)| score < s)
            && !occupied.iter().any(|o| overlaps(rect(p), *o, gap - 1.0))
        {
            best = Some((score, p));
        }
    };
    consider(at_home.x, at_home.y, 1.0);
    for o in occupied {
        let (right, left) = (o.x + o.width + gap, o.x - width - gap);
        let (below, above) = (o.y + o.height + gap, o.y - height - gap);
        let (end_x, end_y) = (o.x + o.width - width, o.y + o.height - height);
        // Beside first: screens are wider than they are tall.
        consider(right, o.y, 1.0);
        consider(left, o.y, 1.05);
        consider(right, end_y, 1.02);
        consider(left, end_y, 1.07);
        consider(o.x, below, 1.5);
        consider(o.x, above, 1.55);
        consider(end_x, below, 1.52);
        consider(end_x, above, 1.57);
    }
    if let Some((_, p)) = best {
        return Point { x: round(p.x), y: round(p.y) };
    }
    // Nowhere beside anything: right of everything.
    let right = occupied.iter().map(|o| o.x + o.width).fold(f64::MIN, f64::max);
    let top = occupied.iter().map(|o| o.y).fold(f64::MAX, f64::min);
    Point { x: round(right + gap), y: round(top) }
}

/// The nearest rect whose middle lies in a direction (dx, dy of -1, 0 or 1)
/// from `from`'s; what is off to the side counts double.
pub fn toward(from: Rect, others: &[Rect], (dx, dy): (f64, f64)) -> Option<usize> {
    let c = from.centre();
    others
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let o = r.centre();
            let along = (o.x - c.x) * dx + (o.y - c.y) * dy;
            let aside = ((o.x - c.x) * dy).abs() + ((o.y - c.y) * dx).abs();
            (along > 1.0 && aside <= along * 2.0).then_some((i, along + 2.0 * aside))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}
