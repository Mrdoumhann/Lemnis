//! A picture with words on it. Those the pixel font cannot write, and all of
//! them in themes without it, are left for an ordinary font, on top.

use crate::{font, Colour, Image, Theme};

#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    pub image: Image,
    /// To be written on it in an ordinary font.
    pub words: Vec<Words>,
    pixel: bool,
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
}

/// Of a line of words in an ordinary font, in pixels: three more than the
/// capitals of the pixel font above and below.
pub const LINE: i32 = font::HEIGHT + 6;

impl Sheet {
    pub fn new(theme: &Theme, width: i32, height: i32) -> Self {
        Self { image: Image::new(width, height), words: Vec::new(), pixel: theme.pixel_titles }
    }

    pub fn in_pixels(&self, text: &str) -> bool {
        self.pixel && font::has(text)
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
            self.words.push(Words { text: text.into(), x, y: y - 3, room, centred, ink });
        }
    }
}
