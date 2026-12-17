//! A window being moved: where it goes at the screen's edges, the sizes the
//! wheel gives it, the grid it is let go onto, and what it lines up with.

use crate::camera::Rect;

/// An edge of the screen a window can be let go against.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    Left,
    Right,
    Top,
}

/// How near the edge the pointer is taken to be at it, on the screen.
const EDGE: f64 = 2.0;

/// The edge the pointer is at, on a screen so large.
pub fn side((x, y): (f64, f64), (width, height): (f64, f64)) -> Option<Side> {
    if x <= EDGE {
        Some(Side::Left)
    } else if x >= width - 1.0 - EDGE {
        Some(Side::Right)
    } else if y <= EDGE && y < height {
        Some(Side::Top)
    } else {
        None
    }
}

/// The widths and heights the wheel goes through, as shares of the room.
pub const WIDTHS: [f64; 4] = [0.25, 0.5, 0.75, 1.0];
pub const HEIGHTS: [f64; 3] = [0.5, 0.75, 1.0];

/// The next share up or down from a size in a room; itself at the ends.
pub fn step(shares: &[f64], now: f64, room: f64, up: bool) -> f64 {
    let share = now / room.max(1.0);
    let next = match up {
        true => shares.iter().find(|s| **s > share + 0.01),
        false => shares.iter().rev().find(|s| **s < share - 0.01),
    };
    next.map_or(now, |s| (s * room).round())
}

/// The nearest line of a grid.
pub fn on_grid(v: f64, spacing: f64) -> f64 {
    if spacing <= 0.0 { v } else { (v / spacing).round() * spacing }
}

/// A line to show across what is in line: upright at `at` or lying, from and
/// to along it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guide {
    pub upright: bool,
    pub at: f64,
    pub from: f64,
    pub to: f64,
}

/// Where the edges of a rect line up with those of others: the same side, or
/// one against the other.
pub fn guides(rect: Rect, others: &[Rect]) -> Vec<Guide> {
    let mut all: Vec<Guide> = Vec::new();
    for upright in [true, false] {
        // The edges across, and how far each reaches along.
        let ends = |r: Rect| match upright {
            true => ([r.x, r.x + r.width], r.y, r.y + r.height),
            false => ([r.y, r.y + r.height], r.x, r.x + r.width),
        };
        let (mine, mut from, mut to) = ends(rect);
        for at in mine {
            let mut met = false;
            for other in others {
                let (theirs, a, b) = ends(*other);
                if theirs.iter().any(|t| (t - at).abs() < 0.5) {
                    (from, to, met) = (from.min(a), to.max(b), true);
                }
            }
            if met {
                all.push(Guide { upright, at, from, to });
            }
        }
    }
    all
}

/// The share of the room a size is called, when it is one of them.
pub fn share(name: &str) -> Option<f64> {
    [("full", 1.0), ("three-quarters", 0.75), ("half", 0.5), ("quarter", 0.25)].iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
}

/// The width and height an app has been given, of rules written as
/// "app width height; app width height".
pub fn rule<'a>(rules: &'a str, app: &str) -> Option<(&'a str, &'a str)> {
    rules.split(';').find_map(|one| {
        let mut words = one.split_whitespace();
        (words.next()? == app).then_some(())?;
        Some((words.next()?, words.next()?))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_of_the_screen() {
        let screen = (1600.0, 900.0);
        assert_eq!(side((0.0, 400.0), screen), Some(Side::Left));
        assert_eq!(side((1599.0, 400.0), screen), Some(Side::Right));
        assert_eq!(side((800.0, 0.0), screen), Some(Side::Top));
        assert_eq!(side((800.0, 400.0), screen), None);
    }

    #[test]
    fn the_wheel_goes_through_the_sizes_and_stops() {
        assert_eq!(step(&WIDTHS, 700.0, 1600.0, true), 800.0);
        assert_eq!(step(&WIDTHS, 800.0, 1600.0, true), 1200.0);
        assert_eq!(step(&WIDTHS, 800.0, 1600.0, false), 400.0);
        assert_eq!(step(&WIDTHS, 1600.0, 1600.0, true), 1600.0);
        assert_eq!(step(&HEIGHTS, 450.0, 900.0, false), 450.0);
    }

    #[test]
    fn what_is_in_line_is_shown() {
        let other = Rect::new(100.0, 100.0, 300.0, 200.0);
        // Its left under the other's left, and nothing else in line.
        let found = guides(Rect::new(100.0, 500.0, 120.0, 90.0), &[other]);
        assert_eq!(found, [Guide { upright: true, at: 100.0, from: 100.0, to: 590.0 }]);
        assert!(guides(Rect::new(37.0, 517.0, 20.0, 9.0), &[other]).is_empty());
        assert_eq!(on_grid(47.0, 32.0), 32.0);
        assert_eq!(on_grid(49.0, 32.0), 64.0);
    }

    #[test]
    fn sizes_of_new_windows() {
        let rules = "org.a half full; foot quarter full";
        assert_eq!(rule(rules, "foot"), Some(("quarter", "full")));
        assert_eq!(rule(rules, "org"), None);
        assert_eq!((share("half"), share("app")), (Some(0.5), None));
    }
}
