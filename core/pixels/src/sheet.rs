//! A picture with words on it. Those the pixel font cannot write, and all of
//! them in themes without it, are left for an ordinary font, on top.

use crate::{font, theme::{Num, ORDINARY, PIXEL}, Colour, Image, Theme};

#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    pub image: Image,
    /// To be written on it in an ordinary font.
    pub words: Vec<Words>,
    /// What is written with, from here on: PIXEL, or a font's name.
    pub font: &'static str,
    size: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Words {
    pub text: String,
    /// Where they may be; the height is that of a line.
    pub x: i32,
    pub y: i32,
    pub room: i32,
    pub centred: bool,
    pub ink: Colour,
    pub font: &'static str,
    /// In hundredths of the usual size.
    pub size: i32,
}

/// Of a line of words in an ordinary font, in pixels: three more than the
/// capitals of the pixel font above and below.
pub const LINE: i32 = font::HEIGHT + 6;

impl Sheet {
    pub fn new(theme: &Theme, width: i32, height: i32) -> Self {
        // In Lemnis's pixels, it is made larger after, each pixel a clean box.
        let mut image = Image::dense(width, height, if theme.smooth() { crate::density() } else { 1.0 });
        image.smooth = theme.smooth();
        image.slope = theme.n(Num::TabSlant) as f64 / 100.0;
        Self { image, words: Vec::new(), font: theme.menu_font, size: theme.font_size }
    }

    pub fn in_pixels(&self, text: &str) -> bool {
        self.font == PIXEL && font::has(text)
    }

    /// The same in an ordinary font, `size` in hundredths of the usual.
    pub fn write_sized(&mut self, text: &str, x: i32, y: i32, room: i32, centred: bool, ink: Colour, size: i32) {
        let font = if self.font == PIXEL { ORDINARY } else { self.font };
        self.words.push(Words { text: text.into(), x, y: y - 3, room, centred, ink, font, size: self.size * size / 100 });
    }

    /// Write from `x`, or in the middle of the room from there; the top of the
    /// capitals at `y`.
    pub fn write(&mut self, text: &str, x: i32, y: i32, room: i32, centred: bool, ink: Colour) {
        if text.is_empty() || room < 4 {
            return;
        }
        if self.in_pixels(text) {
            let text = font::fit(text, room);
            let x = if centred { x + (room - font::width(&text)) / 2 } else { x };
            font::write(&mut self.image, &text, x, y, ink);
        } else {
            let (font, size) = (if self.font == PIXEL { ORDINARY } else { self.font }, self.size);
            self.words.push(Words { text: text.into(), x, y: y - 3, room, centred, ink, font, size });
        }
    }
}
