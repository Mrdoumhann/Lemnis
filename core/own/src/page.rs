//! What a window shows, in Lemnis pixels, and the parts all apps have: buttons,
//! switches, sliders, lists and places to write in.

use std::sync::Arc;

use lemnis_pixels::{font, mix, sheet, symbol::{self, Symbol}, theme::{Num, Tone}, Colour, Image, Sheet, Theme};
use lemnis_words::Words;

use crate::pictures::Picture;

thread_local! {
    /// Ordinary fonts, for the page and for knowing how wide words are.
    pub static WORDS: std::cell::RefCell<Words> = std::cell::RefCell::new(Words::default());
}

/// How wide words are in a font, in the page's pixels.
pub fn measure(font: &str, size: i32, text: &str) -> f64 {
    if text.is_empty() {
        return 0.0;
    }
    if font == lemnis_pixels::theme::PIXEL && font::has(text) {
        return font::width(text) as f64 + 1.0;
    }
    let font = if font == lemnis_pixels::theme::PIXEL { lemnis_pixels::theme::ORDINARY } else { font };
    // Large, for the fraction of a pixel.
    WORDS.with(|w| w.borrow_mut().line_in(font, text, 28.0 * size as f64 / 100.0, f64::MAX).width() as f64 / 4.0)
}

/// A part that can be pressed: which kind, and which of them. The app's own.
pub type Spot = (u16, usize);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }

    pub fn has(&self, (x, y): (i32, i32)) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.width && y < self.y + self.height
    }
}

/// Of a row in a list.
pub const ROW: i32 = 18;

pub struct Page {
    pub theme: &'static Theme,
    pub sheet: Sheet,
    pub width: i32,
    pub height: i32,
    /// Where the pointer is.
    pub at: Option<(i32, i32)>,
    pub spots: Vec<(Area, Spot)>,
    /// Of the screen's pixels in one of ours.
    pub unit: f64,
    pub photo: Option<Photo>,
    /// More of them, as the small pictures of files.
    pub photos: Vec<Photo>,
    /// Where headings were put, from the top: what a page is cut into.
    pub heads: Vec<i32>,
}

/// A picture that is not in Lemnis pixels, under the rest of the page.
pub struct Photo {
    pub area: Area,
    pub picture: Arc<Picture>,
    /// Where its corner is, and how large each of its pixels, in ours.
    pub at: (f64, f64),
    pub scale: f64,
}

impl Page {
    pub fn new(theme: &'static Theme, width: i32, height: i32, at: Option<(i32, i32)>) -> Self {
        let mut sheet = Sheet::new(theme, width, height);
        sheet.image.fill(0, 0, width, height, theme.surface);
        Self { theme, sheet, width, height, at, spots: Vec::new(), unit: 1.0, photo: None, photos: Vec::new(), heads: Vec::new() }
    }

    pub fn over(&self, area: Area) -> bool {
        self.at.is_some_and(|at| area.has(at))
    }

    pub fn fill(&mut self, area: Area, colour: Colour) {
        self.sheet.image.fill(area.x, area.y, area.width, area.height, colour);
    }

    /// A little darker, or lighter, than the page.
    pub fn shade(&self, t: f32) -> Colour {
        mix(self.theme.surface, self.theme.text, t)
    }

    pub fn text(&mut self, text: &str, x: i32, y: i32, room: i32) {
        self.sheet.write(text, x, y, room, false, self.theme.text);
    }

    pub fn dim(&mut self, text: &str, x: i32, y: i32, room: i32) {
        self.sheet.write(text, x, y, room, false, self.theme.dim);
    }

    /// Of a part of the page, with a line under it.
    pub fn heading(&mut self, text: &str, x: i32, y: i32, room: i32) {
        self.heads.push(y);
        self.sheet.write(text, x, y, room, false, self.theme.accent);
        let line = self.shade(0.18);
        self.fill(Area::new(x, y + 11, room, 1), line);
    }

    pub fn spot(&mut self, area: Area, spot: Spot) {
        self.spots.push((area, spot));
    }

    /// The box of what can be pressed, as the theme has it.
    fn raised(&mut self, area: Area, on: bool) {
        let (theme, over) = (self.theme, self.over(area));
        let Area { x, y, width: w, height: h } = area;
        let inside = match (on, over) {
            (true, _) => theme.accent,
            (_, true) => mix(theme.tone(Tone::Button), theme.text, 0.09),
            _ => theme.tone(Tone::Button),
        };
        let edge = if on { theme.accent } else { theme.tone(Tone::ButtonEdge) };
        let image = &mut self.sheet.image;
        let r = (h as f64 / 2.0).min(theme.radius(h) * 0.7).max(3.0);
        image.round_box(x as f64, y as f64, w as f64, h as f64, r, edge);
        image.round_box(x as f64 + 1.0, y as f64 + 1.0, w as f64 - 2.0, h as f64 - 2.0, r - 1.0, inside);
    }

    /// Words that were put where something is put over them are not seen: they
    /// would be, as words in ordinary fonts are drawn on top of all.
    pub fn cover(&mut self, area: Area) {
        let line = sheet::LINE;
        self.sheet.words.retain(|w| {
            let wide = w.room.max(1);
            w.x >= area.x + area.width || w.x + wide <= area.x || w.y >= area.y + area.height || w.y + line <= area.y
        });
    }

    /// What floats above the page: a menu or a list, with a soft shade under.
    pub fn popup(&mut self, area: Area) {
        self.cover(area);
        let (edge, ground) = (self.shade(0.4), self.theme.surface);
        let Area { x, y, width: w, height: h } = area;
        let image = &mut self.sheet.image;
        image.shade(x as f64, y as f64 + 2.0, w as f64, h as f64, 6.0, 8.0, 0.25);
        image.round_box(x as f64, y as f64, w as f64, h as f64, 6.0, edge);
        image.round_box(x as f64 + 1.0, y as f64 + 1.0, w as f64 - 2.0, h as f64 - 2.0, 5.0, ground);
    }

    /// As wide as its words need; says how wide that is.
    pub fn button(&mut self, text: &str, x: i32, y: i32, on: bool, spot: Spot) -> i32 {
        let width = font::width(text) + 14;
        self.wide_button(text, Area::new(x, y, width, 16), on, spot);
        width
    }

    pub fn wide_button(&mut self, text: &str, area: Area, on: bool, spot: Spot) {
        self.raised(area, on);
        let ink = if on { self.theme.on } else { self.theme.text };
        let y = area.y + (area.height - font::HEIGHT) / 2;
        self.sheet.write(text, area.x + 4, y, area.width - 8, true, ink);
        self.spot(area, spot);
    }

    pub fn symbol_button(&mut self, symbol: Symbol, x: i32, y: i32, spot: Spot) {
        let area = Area::new(x, y, 18, 16);
        self.raised(area, false);
        self.symbol(symbol, area, self.theme.text);
        self.spot(area, spot);
    }

    /// A button that stays pressed while what it shows is on.
    pub fn symbol_toggle(&mut self, symbol: Symbol, x: i32, y: i32, on: bool, spot: Spot) {
        let area = Area::new(x, y, 18, 16);
        self.raised(area, on);
        self.symbol(symbol, area, if on { self.theme.on } else { self.theme.text });
        self.spot(area, spot);
    }

    pub fn symbol(&mut self, symbol: Symbol, area: Area, ink: Colour) {
        let (w, h) = (symbol.first().map_or(0, |r| r.len()) as i32, symbol.len() as i32);
        let (x, y) = (area.x + (area.width - w) / 2, area.y + (area.height - h) / 2);
        symbol::draw(&mut self.sheet.image, symbol, x, y, ink);
    }

    /// One of a few, beside each other.
    pub fn choice(&mut self, all: &[(&str, bool)], x: i32, y: i32, kind: u16) {
        let mut x = x;
        for (i, (text, on)) in all.iter().enumerate() {
            x += self.button(text, x, y, *on, (kind, i)) + 4;
        }
    }

    /// Words, and at the end of the line whether it is so.
    pub fn switch(&mut self, text: &str, x: i32, y: i32, width: i32, on: bool, spot: Spot) {
        let area = Area::new(x, y, width, 18);
        if self.over(area) {
            let shade = self.shade(0.06);
            self.fill(area, shade);
        }
        self.text(text, x + 4, y + 6, width - 40);
        let (sx, sy) = (x + width - 30, y + 3);
        let edge = if on { self.theme.accent } else { self.shade(0.4) };
        let inside = if on { self.theme.accent } else { self.shade(0.1) };
        let image = &mut self.sheet.image;
        image.round_box(sx as f64, sy as f64, 26.0, 12.0, 6.0, edge);
        image.round_box(sx as f64 + 1.0, sy as f64 + 1.0, 24.0, 10.0, 5.0, inside);
        let knob = if on { self.theme.on } else { self.theme.dim };
        image.round_box(if on { sx + 15 } else { sx + 2 } as f64, sy as f64 + 2.0, 8.0, 8.0, 4.0, knob);
        self.spot(area, spot);
    }

    /// From 0 to 1; pressed or dragged, `along` says where.
    pub fn slider(&mut self, area: Area, value: f64, spot: Spot) {
        let middle = area.y + area.height / 2;
        let at = area.x + ((area.width - 10) as f64 * value.clamp(0.0, 1.0)).round() as i32;
        let (rest, edge) = (self.shade(0.14), self.shade(0.35));
        let accent = self.theme.accent;
        let knob = if self.over(area) { mix(self.theme.surface, accent, 0.25) } else { self.theme.surface };
        let image = &mut self.sheet.image;
        image.round_box(area.x as f64, (middle - 2) as f64, area.width as f64, 4.0, 2.0, rest);
        image.round_box(area.x as f64, (middle - 2) as f64, (at - area.x + 5) as f64, 4.0, 2.0, accent);
        image.round_box(at as f64, (middle - 5) as f64, 10.0, 10.0, 5.0, edge);
        image.round_box(at as f64 + 1.0, (middle - 4) as f64, 8.0, 8.0, 4.0, knob);
        self.spot(area, spot);
    }

    /// Where one writes; in use, with a mark at the end.
    pub fn field(&mut self, text: &str, hint: &str, area: Area, used: bool, spot: Spot) {
        let edge = if used { self.theme.focus() } else { self.shade(0.4) };
        let inside = self.shade(0.03);
        let r = (area.height as f64 / 2.0).min(6.0);
        self.sheet.image.round_box(area.x as f64, area.y as f64, area.width as f64, area.height as f64, r, edge);
        self.sheet.image.round_box(area.x as f64 + 1.0, area.y as f64 + 1.0, area.width as f64 - 2.0, area.height as f64 - 2.0, r - 1.0, inside);
        let y = area.y + (area.height - font::HEIGHT) / 2;
        let room = area.width - 12;
        let was = std::mem::replace(&mut self.sheet.font, self.theme.text_font);
        self.field_text(text, hint, area, used, y, room);
        self.sheet.font = was;
        self.spot(area, spot);
    }

    fn field_text(&mut self, text: &str, hint: &str, area: Area, used: bool, y: i32, room: i32) {
        if text.is_empty() && !used {
            self.dim(hint, area.x + 5, y, room);
        } else {
            // The end of it, where one writes.
            let mut shown = text;
            while !shown.is_empty() && font::width(shown) > room - 4 {
                shown = &shown[shown.chars().next().map_or(0, char::len_utf8)..];
            }
            if self.sheet.in_pixels(shown) {
                self.text(shown, area.x + 5, y, room);
                if used {
                    let at = area.x + 6 + if shown.is_empty() { 0 } else { font::width(shown) };
                    self.fill(Area::new(at, y - 1, 1, 9), self.theme.text);
                }
            } else {
                let mark = if used { "|" } else { "" };
                self.text(&format!("{shown}{mark}"), area.x + 5, y, room);
            }
        }
    }

    /// What the user wrote or named, as names of files: in the font for it.
    pub fn written(&mut self, text: &str, x: i32, y: i32, room: i32, ink: Colour) {
        let was = std::mem::replace(&mut self.sheet.font, self.theme.text_font);
        self.sheet.write(text, x, y, room, false, ink);
        self.sheet.font = was;
    }

    /// In a font by its name, as it is shown when one is chosen.
    pub fn in_font(&mut self, font: &'static str, text: &str, x: i32, y: i32, room: i32, ink: Colour) {
        let was = std::mem::replace(&mut self.sheet.font, font);
        self.sheet.write(text, x, y, room, false, ink);
        self.sheet.font = was;
    }

    /// The ground of one row, for what is written on it after.
    pub fn row(&mut self, area: Area, chosen: bool, spot: Spot) {
        if chosen {
            let (x, y, w, h) = (area.x as f64, area.y as f64, area.width as f64, area.height as f64);
            match self.theme.n(Num::Select) {
                // An outline: the accent round the row, the ground as it was.
                2 => {
                    self.sheet.image.round_box(x, y, w, h, 4.0, self.theme.accent);
                    self.sheet.image.round_box(x + 1.5, y + 1.5, w - 3.0, h - 3.0, 3.0, self.theme.surface);
                }
                // Filled: the accent itself, and what is written on it in its own colour.
                3 => self.sheet.image.round_box(x, y, w, h, 4.0, self.theme.accent),
                n => {
                    let colour = mix(self.theme.surface, self.theme.accent, if n == 1 { 0.36 } else { 0.2 });
                    self.sheet.image.round_box(x, y, w, h, 4.0, colour);
                }
            }
        } else if self.over(area) {
            let shade = self.shade(0.07);
            self.fill(area, shade);
        }
        self.spot(area, spot);
    }

    /// What is written on a row: the text's colour, or the accent's if the row is filled.
    pub fn ink(&self, chosen: bool) -> Colour {
        if chosen && self.theme.n(Num::Select) == 3 { self.theme.on } else { self.theme.text }
    }

    /// Every second row a little darker, as the theme says (none: stripes 0).
    pub fn stripe(&mut self, area: Area, index: usize) {
        let part = self.theme.n(Num::Stripes);
        if index % 2 == 1 && part > 0 {
            let colour = mix(self.theme.surface, self.theme.text, part as f32 / 100.0);
            self.sheet.image.round_box(area.x as f64, area.y as f64, area.width as f64, area.height as f64, 4.0, colour);
        }
    }

    /// Where in a longer list one is, at its right side: thin, round, quiet.
    pub fn bar(&mut self, area: Area, first: usize, shown: usize, all: usize) {
        if all <= shown {
            return;
        }
        let long = (area.height as usize * shown / all).max(10) as i32;
        let at = (area.height - long) as usize * first.min(all - shown) / (all - shown);
        let knob = mix(self.theme.surface, self.theme.dim, 0.55);
        self.sheet.image.round_box(area.x as f64, (area.y + at as i32) as f64, 3.0, long as f64, 1.5, knob);
    }

    /// Onto the window's own pixels: blue, green, red, and one of no meaning.
    pub fn put_on(&self, canvas: &mut [u8], size: (i32, i32), words: &mut Words) {
        let unit = self.unit;
        let image: &Image = &self.sheet.image;
        let (width, height) = (size.0 as usize, size.1 as usize);
        // Drawn at the screen's pixels already, but for a size that changed.
        let per = image.density() / unit;
        let columns: Vec<i32> = (0..width).map(|x| ((x as f64 + 0.5) * per) as i32).collect();
        let mut last = None;
        for y in 0..height {
            let from = ((y as f64 + 0.5) * per) as i32;
            let start = y * width * 4;
            if last == Some(from) {
                canvas.copy_within(start - width * 4..start, start);
                continue;
            }
            last = Some(from);
            for (out, x) in canvas[start..start + width * 4].chunks_exact_mut(4).zip(&columns) {
                out.copy_from_slice(&image.pixel(*x, from).to_le_bytes());
            }
        }
        let px = |v: i32| (v as f64 * unit).round() as i32;
        for Photo { area, picture, at, scale } in self.photo.iter().chain(&self.photos) {
            let within = (px(area.x), px(area.y), px(area.x + area.width).min(size.0), px(area.y + area.height).min(size.1));
            picture.put_on(canvas, size.0, within, (at.0 * unit, at.1 * unit), scale * unit);
        }
        for line in &self.sheet.words {
            let drawn = words.line_in(line.font, &line.text, 7.0 * unit * line.size as f64 / 100.0, line.room as f64 * unit);
            if drawn.width() == 0 {
                continue;
            }
            let beside = if line.centred { (px(line.room) - drawn.width()) / 2 } else { 0 };
            let (pixels, (w, h)) = drawn.draw(words, line.ink, px(sheet::LINE * line.size.max(100) / 100));
            over(canvas, size, &pixels, (px(line.x) + beside, px(line.y), w, h));
        }
    }
}

/// A picture with see-through parts, its colours already made less by them.
fn over(canvas: &mut [u8], size: (i32, i32), pixels: &[u8], (x, y, w, h): (i32, i32, i32, i32)) {
    for dy in 0..h {
        for dx in 0..w {
            let (px, py) = (x + dx, y + dy);
            if px < 0 || py < 0 || px >= size.0 || py >= size.1 {
                continue;
            }
            let from = ((dy * w + dx) * 4) as usize;
            let alpha = pixels[from + 3] as u32;
            if alpha == 0 {
                continue;
            }
            let to = ((py * size.0 + px) * 4) as usize;
            for i in 0..3 {
                let under = canvas[to + i] as u32 * (255 - alpha) / 255;
                canvas[to + i] = (pixels[from + i] as u32 + under).min(255) as u8;
            }
        }
    }
}

/// The first row in view, so that the chosen one is.
pub fn follow(first: usize, chosen: usize, shown: usize) -> usize {
    first.clamp((chosen + 1).saturating_sub(shown.max(1)), chosen)
}

/// By the wheel, three rows a notch.
pub fn scrolled(first: usize, steps: f64, shown: usize, all: usize) -> usize {
    let most = all.saturating_sub(shown);
    (first as f64 + (steps * 3.0).round()).clamp(0.0, most as f64) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use lemnis_pixels::theme::THEMES;

    /// A stripe, a chosen row and the bar, as a theme changed by `change` draws them.
    fn drawn(change: impl Fn(&mut Theme)) -> Image {
        let mut theme = THEMES[0].clone();
        change(&mut theme);
        let mut page = Page::new(Box::leak(Box::new(theme)), 60, 80, None);
        page.stripe(Area::new(4, 24, 50, 16), 1);
        page.row(Area::new(4, 4, 50, 16), true, (0, 0));
        page.bar(Area::new(56, 0, 3, 80), 2, 5, 20);
        page.sheet.image.clone()
    }

    #[test]
    fn what_a_theme_says_of_rows_and_bars_is_drawn() {
        let usual = drawn(|_| {});
        assert!(usual != drawn(|t| t.set_n(Num::Stripes, 0)), "stripes");
        assert!(usual != drawn(|t| t.set_n(Num::Stripes, 12)), "stripes, more");
        assert!(usual != drawn(|t| t.set_n(Num::Select, 1)), "a strong choice");
        assert!(usual != drawn(|t| t.set_n(Num::Select, 2)), "an outline");
        // Stripes are for every second row only.
        let mut theme = THEMES[0].clone();
        theme.set_n(Num::Stripes, 12);
        let mut page = Page::new(Box::leak(Box::new(theme)), 60, 40, None);
        let before = page.sheet.image.clone();
        page.stripe(Area::new(4, 4, 50, 16), 0);
        assert!(page.sheet.image == before, "an even row stays as it is");
    }
}
