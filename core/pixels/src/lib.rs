//! What Lemnis is drawn with. All of it is in Lemnis pixels, each a few of the
//! screen's, and made by rules and small tables: there are no picture files.

pub mod bar;
pub mod font;
pub mod symbol;
pub mod theme;

pub use theme::Theme;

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
