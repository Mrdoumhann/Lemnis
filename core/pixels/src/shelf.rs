//! The shelf of all apps, and what is searched for.

use crate::{font, icon, mix, symbol, theme::Tone, Colour, Image, Sheet, Theme};

const CARD: (i32, i32) = (62, 58);
const STEP: (i32, i32) = (71, 68);
const TOP: i32 = 20;
const BOTTOM: i32 = 17;
const SIDE: i32 = 14;
/// At the right, for the arrows that say there is more.
const ARROWS: i32 = 20;
const COLUMNS: i32 = 10;
const ROWS: i32 = 5;

/// Where the shelf is, in Lemnis pixels of the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub columns: usize,
    pub rows: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Spot {
    /// The card so many from the first that is shown.
    Card(usize),
    Up,
    Down,
    None,
}

impl Place {
    /// In the middle of what the dock leaves of the screen.
    pub fn new(room: (i32, i32)) -> Self {
        let columns = ((room.0 - 2 * SIDE - ARROWS - 8) / STEP.0).clamp(1, COLUMNS);
        let rows = ((room.1 - TOP - BOTTOM - 18) / STEP.1).clamp(1, ROWS);
        let width = 2 * SIDE + columns * STEP.0 - (STEP.0 - CARD.0) + ARROWS;
        let height = TOP + BOTTOM + rows * STEP.1 + 8;
        Self {
            x: (room.0 - width) / 2,
            y: ((room.1 - height) / 2).max(0),
            width,
            height,
            columns: columns as usize,
            rows: rows as usize,
        }
    }

    fn card(&self, index: usize) -> (i32, i32) {
        let (column, row) = ((index % self.columns) as i32, (index / self.columns) as i32);
        (SIDE + column * STEP.0, TOP + 9 + row * STEP.1)
    }

    /// The middle of a box, on the screen.
    pub fn middle(&self, index: usize) -> (i32, i32) {
        let (x, y) = self.card(index);
        (self.x + x + CARD.0 / 2, self.y + y + CARD.1 / 2)
    }

    pub fn at(&self, x: f64, y: f64) -> Option<Spot> {
        let (x, y) = (x - self.x as f64, y - self.y as f64);
        if x < 0.0 || y < 0.0 || x >= self.width as f64 || y >= self.height as f64 {
            return None;
        }
        if x >= (self.width - ARROWS - 4) as f64 {
            return Some(match y {
                y if y >= TOP as f64 && y < (TOP + 28) as f64 => Spot::Up,
                y if y >= (self.height - BOTTOM - 28) as f64 && y < (self.height - BOTTOM) as f64 => Spot::Down,
                _ => Spot::None,
            });
        }
        let on = |index: &usize| {
            let (cx, cy) = self.card(*index);
            x >= cx as f64 && y >= cy as f64 && x < (cx + CARD.0) as f64 && y < (cy + CARD.1) as f64
        };
        Some((0..self.columns * self.rows).find(on).map_or(Spot::None, Spot::Card))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Card<'a> {
    pub name: &'a str,
    pub icon: &'a Image,
    pub colour: Colour,
    /// Kept in the dock.
    pub kept: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Look<'a> {
    /// Those shown, from the first row in view.
    pub cards: &'a [Card<'a>],
    pub chosen: Option<usize>,
    pub searched: &'a str,
    /// How many there are in all.
    pub count: usize,
    /// About the one that is chosen, or why there is none.
    pub about: &'a str,
    pub above: bool,
    pub below: bool,
}

/// A colour for an app's box: the app's own every time, and one its icon is
/// told from.
pub fn colour(id: &str, icon: &Image) -> Colour {
    const BOXES: [Colour; 9] = [
        0xf5a83a, 0x3f8fd8, 0x8f6ad0, 0xe4e0ec, 0x49b58a, 0xd8435a, 0x3a394a, 0x7fb4c9, 0xd98bb0,
    ];
    let apart = |a: Colour, b: Colour| {
        let part = |shift: u32| ((a >> shift & 255) as i32 - (b >> shift & 255) as i32).pow(2);
        part(16) + part(8) + part(0)
    };
    let main = icon::main_colour(icon).unwrap_or(0x808080);
    let clear: Vec<Colour> = BOXES.into_iter().filter(|c| apart(*c, main) > 100 * 100).collect();
    let sum = id.bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32);
    clear[sum as usize % clear.len()]
}

pub fn draw(theme: &Theme, place: &Place, look: &Look) -> Sheet {
    let mut sheet = Sheet::new(theme, place.width, place.height);
    let (w, h) = (place.width, place.height);
    let (back, line) = (theme.tone(Tone::ShelfBack), theme.tone(Tone::CardBorder));
    let (text, dim) = (theme.tone(Tone::CardText), theme.tone(Tone::CardDim));

    // ---- the panel ----
    let image = &mut sheet.image;
    image.fill(0, 0, w, h, line);
    image.fill(1, 1, w - 2, h - 2, back);
    image.fill(SIDE, h - BOTTOM, w - 2 * SIDE, 1, mix(back, line, 0.6));

    // ---- what it is, and the field to search in ----
    let many = if look.searched.is_empty() { "All apps".into() } else { format!("{} found", look.count) };
    let field = 150.min(w / 2 - 30);
    let x = w - SIDE - field;
    image.round_box(x as f64, 3.0, field as f64, 14.0, 6.0, line);
    image.round_box(x as f64 + 1.0, 4.0, field as f64 - 2.0, 12.0, 5.0, theme.tone(Tone::Search));
    symbol::draw(image, symbol::SEARCH, x + 5, 6, dim);
    sheet.write(&many, SIDE, 7, w - field - 2 * SIDE - 6, false, dim);
    if look.searched.is_empty() {
        sheet.write("Type to search", x + 20, 7, field - 26, false, theme.tone(Tone::SearchHint));
    } else {
        // The end of it, where one writes.
        let mut shown = look.searched;
        while !shown.is_empty() && font::width(shown) > field - 34 {
            shown = &shown[shown.chars().next().map_or(0, char::len_utf8)..];
        }
        if sheet.in_pixels(shown) {
            sheet.write(shown, x + 20, 7, field - 26, false, text);
            sheet.image.fill(x + 21 + font::width(shown), 6, 1, 9, text);
        } else {
            sheet.write(&format!("{shown}|"), x + 20, 7, field - 26, false, text);
        }
    }

    // ---- the apps ----
    for (index, card) in look.cards.iter().take(place.columns * place.rows).enumerate() {
        let ((x, y), (cw, ch)) = (place.card(index), CARD);
        let image = &mut sheet.image;
        if look.chosen == Some(index) {
            let (xf, yf, wf, hf) = (x as f64, y as f64, cw as f64, ch as f64);
            image.round_box(xf - 2.0, yf - 2.0, wf + 4.0, hf + 4.0, 7.0, theme.accent);
            image.round_box(xf - 1.0, yf - 1.0, wf + 2.0, hf + 2.0, 6.0, mix(back, theme.accent, 0.14));
        }
        image.put(card.icon, x + (cw - icon::SIZE) / 2, y + 4);
        if card.kept {
            symbol::draw(image, symbol::PIN, x + 2, y + 2, dim);
        }
        sheet.write(card.name, x + 1, y + ch - 13, cw - 2, true, text);
    }
    if look.above {
        symbol::draw_large(&mut sheet.image, symbol::UP, w - 20, TOP + 8, 2, dim);
    }
    if look.below {
        symbol::draw_large(&mut sheet.image, symbol::DOWN, w - 20, h - BOTTOM - 20, 2, dim);
    }
    sheet.write(look.about, SIDE, h - BOTTOM + 5, w - 2 * SIDE, true, dim);
    sheet.image.round_all(theme);
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::THEMES;

    #[test]
    fn at_any_size() {
        let icon = icon::draw(icon::Kind::Any);
        let cards = vec![Card { name: "İş — 夜", icon: &icon, colour: 0x3f8fd8, kept: true }; 40];
        for theme in THEMES.iter() {
            for room in [(800, 400), (2560, 663), (200, 120), (60, 40)] {
                let place = Place::new(room);
                let look = Look {
                    cards: &cards, chosen: Some(0), searched: "a very long word that does not fit at all",
                    count: 40, about: "About", above: true, below: true,
                };
                let sheet = draw(theme, &place, &look);
                assert_eq!(sheet.image.width, place.width);
                let shown = place.columns * place.rows;
                for index in 0..shown {
                    let (x, y) = place.card(index);
                    let middle = ((place.x + x + CARD.0 / 2) as f64, (place.y + y + CARD.1 / 2) as f64);
                    assert_eq!(place.at(middle.0, middle.1), Some(Spot::Card(index)));
                }
            }
        }
        let place = Place::new((800, 393));
        assert_eq!((place.columns, place.rows), (10, 4));
        assert_eq!(place.at(0.0, 0.0), None);
    }

    #[test]
    fn a_box_is_told_from_its_icon() {
        let icon = icon::draw(icon::Kind::Video);
        assert_eq!(colour("a.b", &icon), colour("a.b", &icon));
        assert_ne!(colour("a.b", &icon), 0xd8435a);
    }
}
