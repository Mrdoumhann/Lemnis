//! The dock: the way to all apps, those kept in it and those open, and the
//! time. A band along the edge of the screen, or a panel above it.

use crate::{icon, mix, symbol::{self, Symbol}, theme::Style, theme::CHOSEN, Image, Sheet, Theme};

const TILE: i32 = 38;
const CLOCK: i32 = 46;
const SIGN: i32 = 22;
const ROW: i32 = 42;
/// Above the row of the band: the name of the window in use.
const NAME: i32 = 15;
/// Below a panel.
const MARGIN: i32 = 6;
pub const BAND: u32 = 0x7d0b3f;
pub const BLACK: u32 = 0x101017;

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
}

/// How much of the bottom of the screen is the dock's.
pub fn taken(theme: &Theme) -> i32 {
    if theme.band() { NAME + ROW } else { ROW + MARGIN }
}

impl Place {
    pub fn new(theme: &Theme, screen: (i32, i32), apps: usize, signs: usize) -> Self {
        let beside = signs as i32 * SIGN + CLOCK;
        let room = (screen.0 - beside - 16) / TILE - 1;
        let apps = apps.min(room.max(0) as usize);
        let row = (apps as i32 + 1) * TILE + 8 + beside;
        let y = screen.1 - taken(theme);
        match theme.band() {
            true => {
                let side = (screen.0 - row) / 2;
                Self { x: 0, y, width: screen.0, height: NAME + ROW, apps, signs, row: side, top: NAME }
            }
            false => Self { x: (screen.0 - row) / 2, y, width: row, height: ROW, apps, signs, row: 0, top: 0 },
        }
    }

    fn tile(&self, index: usize) -> i32 {
        self.row + 4 + index as i32 * TILE
    }

    /// The middle of a tile, on the screen; the first is for all apps.
    pub fn middle(&self, index: usize) -> (i32, i32) {
        (self.x + self.tile(index) + TILE / 2, self.y + self.top + ROW / 2)
    }

    fn sign(&self, index: usize) -> i32 {
        self.tile(self.apps + 1) + 3 + index as i32 * SIGN
    }

    /// The middle of a sign, on the screen.
    pub fn sign_middle(&self, index: usize) -> (i32, i32) {
        (self.x + self.sign(index) + SIGN / 2, self.y + self.top + ROW / 2)
    }

    /// What is at a point of the screen. None: it is not the dock's.
    pub fn at(&self, x: f64, y: f64) -> Option<Spot> {
        let (x, y) = (x - self.x as f64, y - self.y as f64);
        if x < 0.0 || y < 0.0 || x >= self.width as f64 || y >= self.height as f64 {
            return None;
        }
        let along = ((x - self.tile(0) as f64) / TILE as f64).floor();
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
    let (w, band) = (place.width, theme.band());
    let light = mix(theme.surface, 0xffffff, 0.8);
    let (ink, dim, accent, line) = match band {
        true => (0xffffff, 0xa9a6b8, mix(theme.accent, 0xffffff, 0.25), 0x4a4858),
        false => (theme.text, theme.dim, theme.accent, theme.line),
    };
    let image = &mut sheet.image;
    if band {
        image.fill(0, NAME, w, ROW, BLACK);
        for x in ((w / 2) % 20..w).step_by(20) {
            image.fill(x, NAME, 1, ROW, 0x1f1f2b);
        }
        strip(image, 0, 0, w, NAME, 120.min(w / 4));
    } else {
        panel(image, theme);
    }

    let y = place.top + 4;
    for index in 0..=place.apps {
        let x = place.tile(index);
        let spot = if index == 0 { Spot::All } else { Spot::App(index - 1) };
        if look.hover == Some(spot) {
            match (band, theme.style) {
                (true, _) => image.handles(x + 1, y, 36, 34, CHOSEN),
                (_, Style::Classic) => image.fill(x + 1, y - 1, 36, 36, light),
                _ => image.fill(x + 1, y - 1, 36, 36, mix(theme.surface, theme.line, 0.35)),
            }
        }
        if index == 0 {
            symbol::draw_large(image, symbol::SEARCH, x + 9, y + 7, 2, accent);
        } else if let Some(tile) = look.tiles.get(index - 1) {
            image.put(tile.icon, x + (TILE - icon::SIZE) / 2, y + 1);
            if tile.open {
                let wide = if tile.in_use { 12 } else { 4 };
                image.fill(x + (TILE - wide) / 2, y + 34, wide, 2, accent);
            }
        }
    }
    let x = place.tile(place.apps + 1) + 1;
    image.fill(x, y + 1, 1, 32, line);
    for (index, sign) in look.signs.iter().enumerate().take(place.signs) {
        let x = place.sign(index);
        if look.hover == Some(Spot::Sign(index)) {
            image.fill(x + 1, y + 6, SIGN - 2, 22, if band { 0x2c2b3a } else { mix(theme.surface, theme.line, 0.35) });
        }
        let wide = sign.symbol.first().map_or(0, |r| r.len()) as i32;
        let high = sign.symbol.len() as i32;
        let colour = if sign.bright { accent } else { ink };
        symbol::draw(image, sign.symbol, x + (SIGN - wide) / 2, y + 17 - high / 2, colour);
        if sign.count > 0 {
            // A number would need more room than it is worth: one dot each.
            for i in 0..sign.count.min(4) as i32 {
                image.fill(x + SIGN / 2 - sign.count.min(4) as i32 * 2 + i * 4, y + 25, 3, 2, accent);
            }
        }
    }
    let x = x + place.signs as i32 * SIGN;
    sheet.write(look.time, x + 4, y + 8, CLOCK - 6, true, ink);
    sheet.write(look.date, x + 4, y + 21, CLOCK - 6, true, dim);
    if band {
        sheet.write(look.name, w / 4, 4, w / 2, true, 0xffffff);
    }
    sheet
}

/// A band of wine that goes out in dots at both ends.
pub fn strip(image: &mut Image, x: i32, y: i32, width: i32, height: i32, fade: i32) {
    image.fill(x, y, width, height, BAND);
    if image.smooth {
        image.gradient((x, y, fade, height), BLACK, 1.0, 0.0, true);
        image.gradient((x + width - fade, y, fade, height), BLACK, 0.0, 1.0, true);
        return;
    }
    for dx in 0..fade {
        for dy in 0..height {
            if !Image::dotted(dx, dy, dx as f32 / fade as f32) {
                image.fill(x + dx, y + dy, 1, 1, BLACK);
                image.fill(x + width - 1 - dx, y + dy, 1, 1, BLACK);
            }
        }
    }
}

/// What floats is made on.
fn panel(image: &mut Image, theme: &Theme) {
    let (w, h) = (image.width, image.height);
    let edge = if theme.style == Style::Console { theme.ink } else { theme.line };
    image.fill(0, 0, w, h, edge);
    image.fill(1, 1, w - 2, h - 2, theme.surface);
    match theme.style {
        Style::Console => {
            image.fill(1, 1, w - 2, h - 2, theme.line);
            image.fill(2, 2, w - 4, h - 4, theme.surface);
        }
        Style::Classic => {
            image.fill(1, 1, w - 2, 1, mix(theme.surface, 0xffffff, 0.8));
            image.fill(1, 1, 1, h - 2, mix(theme.surface, 0xffffff, 0.8));
            image.fill(1, h - 2, w - 2, 1, mix(theme.line, theme.surface, 0.4));
            image.fill(w - 2, 1, 1, h - 2, mix(theme.line, theme.surface, 0.4));
        }
        _ => {}
    }
    let steps: &[(i32, i32)] = match theme.corner {
        0 => &[],
        1 => &[(0, 0)],
        _ => &[(0, 0), (1, 0), (0, 1)],
    };
    for (x, y) in steps {
        for (x, y) in [(*x, *y), (w - 1 - x, *y), (*x, h - 1 - y), (w - 1 - x, h - 1 - y)] {
            image.clear(x, y, 1, 1);
        }
    }
    if theme.corner > 1 {
        for (x, y) in [(1, 1), (w - 2, 1), (1, h - 2), (w - 2, h - 2)] {
            image.fill(x, y, 1, 1, edge);
        }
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
        let signs = [0, 1, 9].map(|count| Sign { symbol: symbol::SOUND, bright: false, count });
        for theme in &THEMES {
            for (screen, count) in [((800, 450), 3), ((2560, 720), 8), ((320, 200), 30), ((90, 50), 2), ((800, 450), 0)] {
                let place = Place::new(theme, screen, count, 3);
                assert!(place.x >= 0 || screen.0 < 200, "{}", theme.name);
                assert!(place.y + place.height <= screen.1);
                let look = |hover| Look { tiles: &tiles[..count], signs: &signs, hover, name: "Name", time: "14:32", date: "16 Dec" };
                let plain = draw(theme, &place, &look(None));
                for index in 0..place.apps {
                    let over = draw(theme, &place, &look(Some(Spot::App(index))));
                    let middle = (place.x + place.tile(index + 1) + TILE / 2) as f64;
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
        for theme in THEMES.iter().filter(|t| !t.smooth()) {
            let place = Place::new(theme, (800, 450), 0, 0);
            let look = Look { tiles: &[], signs: &[], hover: None, name: "Name", time: "14:32", date: "16 Dec" };
            let sheet = crate::at_density(2.5, || draw(theme, &place, &look));
            assert_eq!(sheet.image.density(), 1.0, "{}", theme.name);
        }
    }
}