//! A list to choose from: a few rows on a card, as what to do with the
//! computer, or what was copied.

use crate::{dock, font, symbol::{self, Symbol}, theme::{Num, Tone}, Image, Sheet, Theme};

const HEAD: i32 = 20;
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
    /// Of a row.
    row: i32,
}

impl Place {
    /// Its size, for so many rows; where it is comes after.
    pub fn sized(theme: &Theme, width: i32, rows: usize) -> Self {
        let row = theme.n(Num::MenuRow);
        Self { x: 0, y: 0, width, height: HEAD + rows as i32 * row + 6 + FOOT, rows, row }
    }

    /// How many rows there is room for.
    pub fn most(theme: &Theme, height: i32) -> usize {
        ((height - HEAD - FOOT - 6) / theme.n(Num::MenuRow)).max(1) as usize
    }

    pub fn at(&self, x: f64, y: f64) -> Option<Spot> {
        let (x, y) = (x - self.x as f64, y - self.y as f64);
        if x < 0.0 || y < 0.0 || x >= self.width as f64 || y >= self.height as f64 {
            return None;
        }
        let row = ((y - (HEAD + 3) as f64) / self.row as f64).floor();
        Some(if row >= 0.0 && row < self.rows as f64 { Spot::Row(row as usize) } else { Spot::None })
    }

    pub fn middle(&self, row: usize) -> (i32, i32) {
        (self.x + self.width / 2, self.y + HEAD + 3 + row as i32 * self.row + self.row / 2)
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
    let (back, ink, dim) = (theme.tone(Tone::CardBack), theme.tone(Tone::CardText), theme.tone(Tone::CardDim));
    let head = theme.tone(Tone::CardHead);
    image.fill(0, 0, w, h, theme.tone(Tone::CardBorder));
    image.fill(1, 1, w - 2, h - 2, head);
    image.fill(1, HEAD, w - 2, h - HEAD - FOOT - 1, back);
    dock::strip(image, (1, h - FOOT - 1, w - 2, FOOT), w / 5, theme.tone(Tone::Band), head);
    let wide = font::width(title).clamp(30, w - 70);
    let tab = theme.tone(Tone::Tab);
    image.lean(10, 3, wide + 18, 14, tab);
    for i in 0..3 {
        image.lean(10 + wide + 22 + i * 6, 3, 4 - i, 14, tab);
    }
    sheet.write(title, 20, 7, wide + 2, false, theme.on);
    (ink, dim, back)
}

pub fn draw(theme: &Theme, place: &Place, look: &Look) -> Sheet {
    let (w, h) = (place.width, place.height);
    let mut sheet = Sheet::new(theme, w, h);
    let (ink, dim, _) = card(&mut sheet, theme, look.title);
    for (i, row) in look.rows.iter().enumerate().take(place.rows) {
        let y = HEAD + 3 + i as i32 * place.row;
        if look.chosen == Some(i) {
            sheet.image.fill(4, y, w - 8, place.row, theme.tone(Tone::Selected));
            sheet.image.fill(4, y, 3, place.row, theme.accent);
        }
        let mut x = 13;
        if let Some(symbol) = row.symbol {
            let (wide, high) = (symbol.first().map_or(0, |r| r.len()) as i32, symbol.len() as i32);
            symbol::draw(&mut sheet.image, symbol, x + (13 - wide) / 2, y + (place.row - high) / 2, ink);
            x += 20;
        }
        let note = if row.note.is_empty() { 0 } else { font::width(&row.note).min(80) + 8 };
        let at = y + (place.row - font::HEIGHT) / 2;
        sheet.write(&row.text, x, at, w - x - 10 - note, false, ink);
        sheet.write(&row.note, w - 8 - note + 2, at, note, false, dim);
    }
    sheet.write(look.about, 8, h - 12, w - 16, true, theme.tone(Tone::FootText));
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
        for theme in THEMES.iter() {
            let mut place = Place::sized(theme, 140, 5);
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
        let theme = &THEMES[0];
        assert_eq!(Place::most(theme, Place::sized(theme, 10, 7).height), 7);
    }
}
