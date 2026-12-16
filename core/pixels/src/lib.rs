//! What Lemnis is drawn with. All of it is in Lemnis pixels, each a few of the
//! screen's, and made by rules and small tables: there are no picture files.

pub mod ask;
pub mod bar;
pub mod dock;
pub mod font;
pub mod icon;
pub mod list;
pub mod lock;
pub mod notice;
pub mod shelf;
pub mod sheet;
pub mod symbol;
pub mod theme;

pub use {sheet::Sheet, theme::Theme};

/// A Lemnis pixel, in the canvas's units.
pub const UNIT: i32 = 2;

/// 0xRRGGBB
pub type Colour = u32;

/// Between two colours: `t` of the way from the first.
pub const fn mix(a: Colour, b: Colour, t: f32) -> Colour {
    let mut out = 0;
    let mut shift = 0;
    while shift < 24 {
        let (x, y) = ((a >> shift & 255) as f32, (b >> shift & 255) as f32);
        out |= ((x + (y - x) * t + 0.5) as u32) << shift;
        shift += 8;
    }
    out
}

/// How bright a colour is to the eye, to 255.
pub const fn bright(c: Colour) -> f32 {
    (c >> 16 & 255) as f32 * 0.3 + (c >> 8 & 255) as f32 * 0.59 + (c & 255) as f32 * 0.11
}

/// A picture: empty, or whole in a colour, at each pixel.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub width: i32,
    pub height: i32,
    /// 0xAARRGGBB, row by row.
    pixels: Vec<u32>,
}

impl Image {
    pub fn new(width: i32, height: i32) -> Self {
        let (width, height) = (width.max(1), height.max(1));
        Self { width, height, pixels: vec![0; (width * height) as usize] }
    }

    /// From 0xAARRGGBB, row by row.
    pub fn from_pixels(width: i32, height: i32, pixels: Vec<u32>) -> Option<Self> {
        let right = width > 0 && height > 0 && pixels.len() == (width * height) as usize;
        right.then_some(Self { width, height, pixels })
    }

    /// 0xAARRGGBB; nothing outside.
    pub fn at(&self, x: i32, y: i32) -> u32 {
        let inside = x >= 0 && y >= 0 && x < self.width && y < self.height;
        if inside { self.pixels[(y * self.width + x) as usize] } else { 0 }
    }

    fn paint(&mut self, x: i32, y: i32, width: i32, height: i32, value: u32) {
        let (from, to) = (x.clamp(0, self.width), (x + width).clamp(0, self.width));
        if to <= from {
            return;
        }
        for y in y.max(0)..(y + height).min(self.height) {
            let row = (y * self.width) as usize;
            self.pixels[row + from as usize..row + to as usize].fill(value);
        }
    }

    pub fn fill(&mut self, x: i32, y: i32, width: i32, height: i32, colour: Colour) {
        self.paint(x, y, width, height, colour | 0xff00_0000);
    }

    pub fn clear(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.paint(x, y, width, height, 0);
    }

    /// Another picture on it, but for where that is empty.
    pub fn put(&mut self, other: &Self, x: i32, y: i32) {
        for dy in 0..other.height {
            for dx in 0..other.width {
                let p = other.at(dx, dy);
                if p >> 24 != 0 {
                    self.fill(x + dx, y + dy, 1, 1, p & 0xff_ffff);
                }
            }
        }
    }

    /// Dots that grow fewer along a length, for shades there are no colours
    /// for: `t` is how many, from 0 to 1.
    pub fn dotted(x: i32, y: i32, t: f32) -> bool {
        const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
        (BAYER[(y & 3) as usize][(x & 3) as usize] as f32) / 16.0 < t
    }

    /// The mark of what is chosen: a line around, a square on each corner.
    pub fn handles(&mut self, x: i32, y: i32, width: i32, height: i32, colour: Colour) {
        self.fill(x, y, width, 1, colour);
        self.fill(x, y + height - 1, width, 1, colour);
        self.fill(x, y, 1, height, colour);
        self.fill(x + width - 1, y, 1, height, colour);
        for px in [x - 2, x + width - 3] {
            for py in [y - 2, y + height - 3] {
                self.fill(px, py, 5, 5, colour);
            }
        }
    }

    /// A box that leans to the right, as fast things do.
    pub fn lean(&mut self, x: i32, y: i32, width: i32, height: i32, colour: Colour) {
        for i in 0..height {
            self.fill(x + (height - 1 - i) / 2, y + i, width, 1, colour);
        }
    }

    /// The pixels as they lie in memory: blue, green, red, alpha.
    pub fn bytes(&self) -> Vec<u8> {
        self.pixels.iter().flat_map(|p| p.to_le_bytes()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawing_outside_does_no_harm() {
        let mut image = Image::new(4, 3);
        image.fill(-5, -5, 7, 7, 0x112233);
        image.fill(3, 2, 100, 100, 0x445566);
        image.fill(9, 9, 2, 2, 0xffffff);
        image.fill(2, 0, -3, 1, 0xffffff);
        assert_eq!(image.at(1, 1), 0xff11_2233);
        assert_eq!(image.at(2, 1), 0);
        assert_eq!(image.at(3, 2), 0xff44_5566);
        assert_eq!(image.bytes()[..4], [0x33, 0x22, 0x11, 0xff]);
    }

    #[test]
    fn mixed() {
        assert_eq!(mix(0x000000, 0xffffff, 0.0), 0x000000);
        assert_eq!(mix(0x000000, 0xff8000, 1.0), 0xff8000);
        assert_eq!(mix(0x000000, 0xffffff, 0.5), 0x808080);
    }
}
