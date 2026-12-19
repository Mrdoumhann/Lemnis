//! The dock: the way to all apps, those kept in it and those open, and the
//! time. A band along the edge of the screen, or a panel above it.

use crate::{icon, symbol::{self, Symbol}, theme::{Num, Tone}, Image, Sheet, Theme};

const CLOCK: i32 = 46;
const SIGN: i32 = 22;
/// An app's picture among the signs.
const TRAY: i32 = 16;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Spot {
    /// Where all apps are opened from.
    All,
    App(usize),
    /// One of those beside the clock.
    Sign(usize),
    /// Of the dock, but nothing to press.
    None,
}

/// Where the dock is, in Lemnis pixels of the screen, and how many apps it has
/// room for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub apps: usize,
    pub signs: usize,
    /// Where the tiles begin, from its left.
    row: i32,
    top: i32,
    /// Of a tile, and of the row of them.
    tile: i32,
    high: i32,
}

/// How much of the bottom of the screen is the dock's.
pub fn taken(theme: &Theme) -> i32 {
    theme.n(Num::DockRow) + theme.n(Num::DockMargin)
}

impl Place {
    pub fn new(theme: &Theme, screen: (i32, i32), apps: usize, signs: usize) -> Self {
        let beside = signs as i32 * SIGN + CLOCK;
        let (tile, high) = (theme.n(Num::DockTile), theme.n(Num::DockRow));
        let room = (screen.0 - beside - 16) / tile - 1;
        let apps = apps.min(room.max(0) as usize);
        let row = (apps as i32 + 1) * tile + 8 + beside;
        let y = screen.1 - taken(theme);
        Self { x: (screen.0 - row) / 2, y, width: row, height: high, apps, signs, row: 0, top: 0, tile, high }
    }

    fn tile(&self, index: usize) -> i32 {
        self.row + 4 + index as i32 * self.tile
    }

    /// The middle of a tile, on the screen; the first is for all apps.
    pub fn middle(&self, index: usize) -> (i32, i32) {
        (self.x + self.tile(index) + self.tile / 2, self.y + self.top + self.high / 2)
    }

    fn sign(&self, index: usize) -> i32 {
        self.tile(self.apps + 1) + 3 + index as i32 * SIGN
    }

    /// The middle of a sign, on the screen.
    pub fn sign_middle(&self, index: usize) -> (i32, i32) {
        (self.x + self.sign(index) + SIGN / 2, self.y + self.top + self.high / 2)
    }

    /// What is at a point of the screen. None: it is not the dock's.
    pub fn at(&self, x: f64, y: f64) -> Option<Spot> {
        let (x, y) = (x - self.x as f64, y - self.y as f64);
        if x < 0.0 || y < 0.0 || x >= self.width as f64 || y >= self.height as f64 {
            return None;
        }
        let along = ((x - self.tile(0) as f64) / self.tile as f64).floor();
        let sign = ((x - self.sign(0) as f64) / SIGN as f64).floor();
        if y >= self.top as f64 && sign >= 0.0 && sign < self.signs as f64 {
            return Some(Spot::Sign(sign as usize));
        }
        if y < self.top as f64 || along < 0.0 || along > self.apps as f64 {
            return Some(Spot::None);
        }
        Some(if along == 0.0 { Spot::All } else { Spot::App(along as usize - 1) })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tile<'a> {
    pub icon: &'a Image,
    pub open: bool,
    pub in_use: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sign {
    pub symbol: Symbol,
    /// Something to look at.
    pub bright: bool,
    pub count: usize,
    /// An app's own, in place of the symbol.
    pub icon: Option<Image>,
    /// Two upright measures in place of it, in hundredths.
    pub bars: Option<(u8, u8)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Look<'a> {
    pub tiles: &'a [Tile<'a>],
    pub signs: &'a [Sign],
    pub hover: Option<Spot>,
    /// Of the window in use, or of the app the pointer is on.
    pub name: &'a str,
    pub time: &'a str,
    pub date: &'a str,
}

pub fn draw(theme: &Theme, place: &Place, look: &Look) -> Sheet {
    let mut sheet = Sheet::new(theme, place.width, place.height);
    let (tile, high) = (place.tile, place.high);
    let (ink, dim, accent, line) =
        (theme.tone(Tone::DockText), theme.tone(Tone::DockDim), theme.tone(Tone::DockAccent), theme.tone(Tone::DockLine));
    let hover = theme.tone(Tone::DockHover);
    let image = &mut sheet.image;
    panel(image, theme);

    for index in 0..=place.apps {
        let x = place.tile(index);
        let spot = if index == 0 { Spot::All } else { Spot::App(index - 1) };
        if look.hover == Some(spot) {
            image.round_box((x + 1) as f64, (place.top + 3) as f64, (tile - 2) as f64, (high - 6) as f64, 7.0, hover);
        }
        if index == 0 {
            symbol::draw_large(image, symbol::SEARCH, x + (tile - 20) / 2, place.top + (high - 20) / 2, 2, accent);
        } else if let Some(app) = look.tiles.get(index - 1) {
            image.put(app.icon, x + (tile - icon::SIZE) / 2, place.top + (high - icon::SIZE) / 2);
            if app.open {
                let wide = if app.in_use { 12 } else { 4 };
                image.round_box((x + (tile - wide) / 2) as f64, (place.top + high - 4) as f64, wide as f64, 2.0, 1.0, accent);
            }
        }
    }
    let x = place.tile(place.apps + 1) + 1;
    image.fill(x, place.top + (high - 32) / 2, 1, 32, line);
    let middle = place.top + high / 2;
    for (index, sign) in look.signs.iter().enumerate().take(place.signs) {
        let x = place.sign(index);
        if look.hover == Some(Spot::Sign(index)) {
            image.round_box((x + 1) as f64, (middle - 11) as f64, (SIGN - 2) as f64, 22.0, 6.0, hover);
        }
        let wide = sign.symbol.first().map_or(0, |r| r.len()) as i32;
        let tall = sign.symbol.len() as i32;
        let colour = if sign.bright { accent } else { ink };
        if let Some((one, other)) = sign.bars {
            for (at, full) in [(x + SIGN / 2 - 6, one), (x + SIGN / 2 + 1, other)] {
                let high = (16 * full.min(100) as i32 + 50) / 100;
                image.round_box(at as f64, (middle - 8) as f64, 5.0, 16.0, 2.0, line);
                image.round_box(at as f64, (middle + 8 - high) as f64, 5.0, high as f64, 2.0, if full >= 90 { accent } else { ink });
            }
            continue;
        }
        match &sign.icon {
            Some(icon) => image.put(&icon.drawn_at(TRAY), x + (SIGN - TRAY) / 2, middle - TRAY / 2),
            None => symbol::draw(image, sign.symbol, x + (SIGN - wide) / 2, middle - tall / 2, colour),
        }
        if sign.count > 0 {
            // A number would need more room than it is worth: one dot each.
            for i in 0..sign.count.min(4) as i32 {
                image.round_box((x + SIGN / 2 - sign.count.min(4) as i32 * 2 + i * 4) as f64, (middle + 8) as f64, 3.0, 3.0, 1.5, accent);
            }
        }
    }
    let x = place.tile(place.apps + 1) + 1 + place.signs as i32 * SIGN;
    sheet.write(look.time, x + 4, middle - 9, CLOCK - 6, true, ink);
    sheet.write(look.date, x + 4, middle + 4, CLOCK - 6, true, dim);
    sheet
}

/// What floats is made on.
fn panel(image: &mut Image, theme: &Theme) {
    let (w, h) = (image.width, image.height);
    let (back, edge) = (theme.tone(Tone::DockBack), theme.tone(Tone::DockLine));
    image.fill(0, 0, w, h, edge);
    image.fill(1, 1, w - 2, h - 2, back);
    let r = theme.radius(h.min(w));
    if r > 0.0 {
        image.round_off((0, 0, w, h), r, Some(edge), None, true, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::THEMES;

    #[test]
    fn what_is_drawn_is_what_is_pressed() {
        let icon = icon::draw(icon::Kind::Any);
        let tiles = vec![Tile { icon: &icon, open: true, in_use: false }; 30];
        let signs = [0, 1, 9].map(|count| Sign { symbol: symbol::SOUND, bright: false, count, icon: None, bars: None });
        for theme in THEMES.iter() {
            for (screen, count) in [((800, 450), 3), ((2560, 720), 8), ((320, 200), 30), ((90, 50), 2), ((800, 450), 0)] {
                let place = Place::new(theme, screen, count, 3);
                assert!(place.x >= 0 || screen.0 < 200, "{}", theme.name);
                assert!(place.y + place.height <= screen.1);
                let look = |hover| Look { tiles: &tiles[..count], signs: &signs, hover, name: "Name", time: "14:32", date: "16 Dec" };
                let plain = draw(theme, &place, &look(None));
                for index in 0..place.apps {
                    let over = draw(theme, &place, &look(Some(Spot::App(index))));
                    let middle = (place.x + place.tile(index + 1) + theme.n(Num::DockTile) / 2) as f64;
                    let y = (place.y + place.top + 20) as f64;
                    assert_eq!(place.at(middle, y), Some(Spot::App(index)));
                    let changed = (0..place.width).filter(|x| {
                        (place.top..place.height).any(|y| plain.image.at(*x, y) != over.image.at(*x, y))
                    });
                    for x in changed {
                        // The mark's corners stand out a pixel or two.
                        let near = [-2.0, 0.0, 2.0].map(|d| place.at((place.x + x) as f64 + 0.5 + d, y));
                        assert!(near.contains(&Some(Spot::App(index))), "{} {x}", theme.name);
                    }
                }
                for index in 0..place.signs {
                    let (x, y) = place.sign_middle(index);
                    assert_eq!(place.at(x as f64, y as f64), Some(Spot::Sign(index)));
                }
                assert_eq!(place.at(place.x as f64 - 1.0, place.y as f64 + 5.0), None);
                assert_eq!(place.at(screen.0 as f64 / 2.0, place.y as f64 - 1.0), None);
            }
        }
    }

    /// Smooth, at a density that is not whole, what lies side by side meets:
    /// no gap and nothing over. In Lemnis's pixels it is as it was.
    #[test]
    fn at_any_density_boxes_meet() {
        let mut image = crate::Image::dense(40, 10, 2.5);
        for x in 0..40 {
            image.fill(x, 0, 1, 10, if x % 2 == 0 { 0x111111 } else { 0x222222 });
        }
        let (wide, high) = image.size();
        assert_eq!((wide, high), (100, 25));
        for x in 0..wide {
            assert_ne!(image.pixel(x, 12) >> 24, 0, "a gap at {x}");
        }
        let widths: Vec<i32> = (0..40).map(|x| (0..wide).filter(|px| image.at(x, 5) == image.pixel(*px, 12) && (*px as f64 / 2.5) as i32 == x).count() as i32).collect();
        assert!(widths.iter().all(|w| (2..=3).contains(w)) && widths.iter().sum::<i32>() == 100, "{widths:?}");
    }
}