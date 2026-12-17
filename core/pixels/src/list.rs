//! A list to choose from: a few rows on a card, as what to do with the
//! computer, or what was copied.

use crate::{dock, font, mix, symbol::{self, Symbol}, theme::Style, Image, Sheet, Theme};

const HEAD: i32 = 20;
const ROW: i32 = 20;
const FOOT: i32 = 16;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Spot {
    /// Of those in view.
    Row(usize),
    None,
}

/// In Lemnis pixels of the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub rows: usize,
}

impl Place {
    /// Its size, for so many rows; where it is comes after.
    pub fn sized(width: i32, rows: usize) -> Self {
        Self { x: 0, y: 0, width, height: HEAD + rows as i32 * ROW + 6 + FOOT, rows }
    }

    /// How many rows there is room for.
    pub fn most(height: i32) -> usize {
        ((height - HEAD - FOOT - 6) / ROW).max(1) as usize
    }

    pub fn at(&self, x: f64, y: f64) -> Option<Spot> {
        let (x, y) = (x - self.x as f64, y - self.y as f64);
        if x < 0.0 || y < 0.0 || x >= self.width as f64 || y >= self.height as f64 {
            return None;
        }
        let row = ((y - (HEAD + 3) as f64) / ROW as f64).floor();
        Some(if row >= 0.0 && row < self.rows as f64 { Spot::Row(row as usize) } else { Spot::None })
    }

    pub fn middle(&self, row: usize) -> (i32, i32) {
        (self.x + self.width / 2, self.y + HEAD + 3 + row as i32 * ROW + ROW / 2)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub symbol: Option<Symbol>,
    pub text: String,
    /// Beside it, at the end.
    pub note: String,
}

pub struct Look<'a> {
    pub title: &'a str,
    pub rows: &'a [Row],
    pub chosen: Option<usize>,
    pub about: &'a str,
}

/// The card all of these are on; what is written on it, dim, and behind it.
pub(crate) fn card(sheet: &mut Sheet, theme: &Theme, title: &str) -> (u32, u32, u32) {
    let image: &mut Image = &mut sheet.image;
    let (w, h) = (image.width, image.height);
    let dark = !theme.light || theme.style == Style::Classic;
    let (back, ink, dim) =
        if dark { (0x16161f, 0xf2f0f7, 0xa9a6b8) } else { (0xfbfafc, 0x17141f, 0x5d5870) };
    image.fill(0, 0, w, h, if dark { 0x4a4858 } else { dock::BLACK });
    image.fill(1, 1, w - 2, h - 2, dock::BLACK);
    image.fill(1, HEAD, w - 2, h - HEAD - FOOT - 1, back);
    dock::strip(image, 1, h - FOOT - 1, w - 2, FOOT, w / 5);
    let wide = font::width(title).clamp(30, w - 70);
    image.lean(10, 3, wide + 18, 14, theme.accent);
    for i in 0..3 {
        image.lean(10 + wide + 22 + i * 6, 3, 4 - i, 14, theme.accent);
    }
    sheet.write(title, 20, 7, wide + 2, false, theme.on);
    (ink, dim, back)
}

pub fn draw(theme: &Theme, place: &Place, look: &Look) -> Sheet {
    let (w, h) = (place.width, place.height);
    let mut sheet = Sheet::new(theme, w, h);
    let (ink, dim, back) = card(&mut sheet, theme, look.title);
    for (i, row) in look.rows.iter().enumerate().take(place.rows) {
        let y = HEAD + 3 + i as i32 * ROW;
        let chosen = look.chosen == Some(i);
        if chosen {
            sheet.image.fill(4, y, w - 8, ROW, mix(back, ink, 0.1));
            sheet.image.fill(4, y, 3, ROW, theme.accent);
        }
        let mut x = 13;
        if let Some(symbol) = row.symbol {
            let (wide, high) = (symbol.first().map_or(0, |r| r.len()) as i32, symbol.len() as i32);
            symbol::draw(&mut sheet.image, symbol, x + (13 - wide) / 2, y + (ROW - high) / 2, ink);
            x += 20;
        }
        let note = if row.note.is_empty() { 0 } else { font::width(&row.note).min(80) + 8 };
        let at = y + (ROW - font::HEIGHT) / 2;
        sheet.write(&row.text, x, at, w - x - 10 - note, false, ink);
        sheet.write(&row.note, w - 8 - note + 2, at, note, false, dim);
    }
    sheet.write(look.about, 8, h - 12, w - 16, true, 0xffffff);
    sheet.image.round_all(theme);
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::THEMES;

    #[test]
    fn what_is_drawn_is_what_is_pressed() {
        let rows = vec![Row { symbol: Some(symbol::POWER), text: "Shut down".into(), note: "now".into() }; 5];
        for theme in &THEMES {
            let mut place = Place::sized(140, 5);
            (place.x, place.y) = (30, 40);
            let look = |chosen| Look { title: "Computer", rows: &rows, chosen, about: "" };
            for i in 0..5 {
                let (x, y) = place.middle(i);
                assert_eq!(place.at(x as f64, y as f64), Some(Spot::Row(i)));
                assert_ne!(draw(theme, &place, &look(None)), draw(theme, &place, &look(Some(i))));
            }
            assert_eq!(place.at(31.0, 41.0), Some(Spot::None));
            assert_eq!(place.at(29.0, 41.0), None);
        }
        assert_eq!(Place::most(Place::sized(10, 7).height), 7);
    }
}
