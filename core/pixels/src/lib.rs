//! What Lemnis is drawn with. All of it is in Lemnis pixels, each a few of the
//! screen's, and made by rules and small tables: there are no picture files.

pub mod ask;
pub mod bar;
pub mod dock;
pub mod font;
pub mod icon;
#[cfg(test)]
mod knobs;
pub mod list;
pub mod lock;
pub mod notice;
pub mod props;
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

thread_local! {
    static DENSITY: std::cell::Cell<f64> = const { std::cell::Cell::new(1.0) };
}

/// Draw what `draw` makes with this many screen pixels in each of ours.
pub fn at_density<T>(density: f64, draw: impl FnOnce() -> T) -> T {
    let before = DENSITY.with(|d| d.replace(density.clamp(0.25, 16.0)));
    let made = draw();
    DENSITY.with(|d| d.set(before));
    made
}

/// Of the screen's pixels in one of ours, for what is drawn now.
pub fn density() -> f64 {
    DENSITY.with(|d| d.get())
}

/// A picture: empty, or whole in a colour, at each pixel. Its size and all
/// that is drawn on it are in Lemnis pixels; what it holds is in the screen's,
/// `density` of them to one of ours.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub width: i32,
    pub height: i32,
    density: f64,
    /// In the screen's pixels.
    wide: i32,
    high: i32,
    /// Edges drawn smooth, not in steps.
    pub smooth: bool,
    /// How far across a leaning side goes for each one down.
    pub slope: f64,
    /// 0xAARRGGBB, row by row.
    pixels: Vec<u32>,
}

impl Image {
    pub fn new(width: i32, height: i32) -> Self {
        Self::dense(width, height, 1.0)
    }

    /// With so many screen pixels in each of ours.
    pub fn dense(width: i32, height: i32, density: f64) -> Self {
        let (width, height) = (width.max(1), height.max(1));
        let density = density.clamp(0.25, 16.0);
        let side = |v: i32| ((v as f64 * density).round() as i32).max(1);
        let (wide, high) = (side(width), side(height));
        Self { width, height, density, wide, high, smooth: false, slope: 0.5, pixels: vec![0; (wide * high) as usize] }
    }

    /// From 0xAARRGGBB, row by row.
    pub fn from_pixels(width: i32, height: i32, pixels: Vec<u32>) -> Option<Self> {
        let right = width > 0 && height > 0 && pixels.len() == (width * height) as usize;
        let (wide, high, density, smooth) = (width, height, 1.0, false);
        right.then_some(Self { width, height, density, wide, high, smooth, slope: 0.5, pixels })
    }

    pub fn density(&self) -> f64 {
        self.density
    }

    /// The same picture, to be drawn so wide and high.
    pub fn drawn_at(&self, side: i32) -> Self {
        let side = side.max(1);
        let density = self.wide as f64 / side as f64;
        Self { width: side, height: (self.high as f64 / density).round() as i32, density, ..self.clone() }
    }

    /// In the screen's pixels.
    pub fn size(&self) -> (i32, i32) {
        (self.wide, self.high)
    }

    /// Where one of ours begins, in the screen's: all edges are rounded alike,
    /// so that what is side by side meets with no gap.
    fn edge(&self, v: i32) -> i32 {
        (v as f64 * self.density).round() as i32
    }

    /// 0xAARRGGBB at one of our pixels, its middle; nothing outside.
    pub fn at(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return 0;
        }
        let side = |v: i32| ((v as f64 + 0.5) * self.density) as i32;
        self.pixel(side(x), side(y))
    }

    /// 0xAARRGGBB at one of the screen's pixels.
    pub fn pixel(&self, x: i32, y: i32) -> u32 {
        let inside = x >= 0 && y >= 0 && x < self.wide && y < self.high;
        if inside { self.pixels[(y * self.wide + x) as usize] } else { 0 }
    }

    fn paint(&mut self, x: i32, y: i32, width: i32, height: i32, value: u32) {
        if width <= 0 || height <= 0 {
            return;
        }
        let (from, to) = (self.edge(x).clamp(0, self.wide), self.edge(x + width).clamp(0, self.wide));
        if to <= from {
            return;
        }
        for y in self.edge(y).max(0)..self.edge(y + height).min(self.high) {
            let row = (y * self.wide) as usize;
            self.pixels[row + from as usize..row + to as usize].fill(value);
        }
    }

    pub fn fill(&mut self, x: i32, y: i32, width: i32, height: i32, colour: Colour) {
        self.paint(x, y, width, height, colour | 0xff00_0000);
    }

    pub fn clear(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.paint(x, y, width, height, 0);
    }

    /// A colour over one of the screen's pixels, `alpha` of it, 0 to 1.
    pub fn blend(&mut self, x: i32, y: i32, colour: Colour, alpha: f32) {
        if x < 0 || y < 0 || x >= self.wide || y >= self.high || alpha <= 0.0 {
            return;
        }
        let at = (y * self.wide + x) as usize;
        let under = self.pixels[at];
        let a = alpha.min(1.0);
        let below = (under >> 24) as f32 / 255.0;
        let out = a + below * (1.0 - a);
        if out <= 0.0 {
            return;
        }
        // Mixed as the colours stand, by how much of each shows.
        let t = a / out;
        let colour = mix(under & 0xff_ffff, colour & 0xff_ffff, if below == 0.0 { 1.0 } else { t });
        self.pixels[at] = colour | (((out * 255.0).round() as u32) << 24);
    }

    /// Another picture on it, but for where that is empty; half seen where it
    /// is half seen.
    pub fn put(&mut self, other: &Self, x: i32, y: i32) {
        let (left, top) = (self.edge(x), self.edge(y));
        let (right, bottom) = (self.edge(x + other.width), self.edge(y + other.height));
        let per = other.density / self.density;
        for py in top.max(0)..bottom.min(self.high) {
            let sy = ((py - top) as f64 * per + per / 2.0) as i32;
            for px in left.max(0)..right.min(self.wide) {
                let sx = ((px - left) as f64 * per + per / 2.0) as i32;
                // Made smaller, each pixel is all of those it stands for.
                let p = if per > 1.01 {
                    other.average((px - left) as f64 * per, (py - top) as f64 * per, per)
                } else {
                    other.pixel(sx.min(other.wide - 1), sy.min(other.high - 1))
                };
                match p >> 24 {
                    0 => {}
                    255 => self.pixels[(py * self.wide + px) as usize] = p,
                    a => self.blend(px, py, p, a as f32 / 255.0),
                }
            }
        }
    }

    /// Of a square of its own pixels, from a corner and so wide: each as much
    /// as it is in it, colours by how much they are seen.
    fn average(&self, x: f64, y: f64, side: f64) -> u32 {
        let mut sum = [0.0f64; 4];
        let (x0, y0) = (x.floor() as i32, y.floor() as i32);
        let (x1, y1) = ((x + side).ceil() as i32, (y + side).ceil() as i32);
        for py in y0..y1 {
            let tall = (y + side).min(py as f64 + 1.0) - y.max(py as f64);
            for px in x0..x1 {
                let part = tall * ((x + side).min(px as f64 + 1.0) - x.max(px as f64));
                let p = self.pixel(px, py);
                let a = (p >> 24) as f64 / 255.0 * part;
                sum[0] += (p >> 16 & 255) as f64 * a;
                sum[1] += (p >> 8 & 255) as f64 * a;
                sum[2] += (p & 255) as f64 * a;
                sum[3] += a;
            }
        }
        let alpha = sum[3] / (side * side);
        if sum[3] <= 0.0 || alpha < 1.0 / 255.0 {
            return 0;
        }
        let c = |v: f64| ((v / sum[3]).round() as u32).min(255);
        let a = ((alpha * 255.0).round() as u32).min(255);
        a << 24 | c(sum[0]) << 16 | c(sum[1]) << 8 | c(sum[2])
    }

    /// A shape in screen pixels by how far each is outside it, less than
    /// nothing inside: its edge half covers a pixel. Only within the box.
    pub fn fill_shape(&mut self, (x0, y0, x1, y1): (f64, f64, f64, f64), colour: Colour, out: impl Fn(f64, f64) -> f64) {
        let d = self.density;
        let (left, top) = (((x0 * d).floor() as i32).max(0), ((y0 * d).floor() as i32).max(0));
        let (right, bottom) = (((x1 * d).ceil() as i32).min(self.wide), ((y1 * d).ceil() as i32).min(self.high));
        for py in top..bottom {
            for px in left..right {
                let cover = (0.5 - out(px as f64 + 0.5, py as f64 + 0.5)).clamp(0.0, 1.0);
                if cover >= 1.0 {
                    self.pixels[(py * self.wide + px) as usize] = colour | 0xff00_0000;
                } else if cover > 0.0 {
                    self.blend(px, py, colour, cover as f32);
                }
            }
        }
    }

    /// A box with round corners, `radius` of ours; at any place, in ours.
    pub fn round_box(&mut self, x: f64, y: f64, width: f64, height: f64, radius: f64, colour: Colour) {
        let d = self.density;
        let (hw, hh) = (width * d / 2.0, height * d / 2.0);
        let (cx, cy) = (x * d + hw, y * d + hh);
        let r = (radius * d).min(hw).min(hh).max(0.0);
        self.fill_shape((x, y, x + width, y + height), colour, |px, py| {
            let (qx, qy) = ((px - cx).abs() - hw + r, (py - cy).abs() - hh + r);
            let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
            outside + qx.max(qy).min(0.0) - r
        });
    }

    /// Round the corners of a box already drawn, `radius` of ours: its line,
    /// if it has one of a pixel of ours, goes round them too. What is cut away
    /// is `under`, or empty.
    pub fn round_off(&mut self, (x, y, width, height): (i32, i32, i32, i32), radius: f64, line: Option<Colour>, under: Option<Colour>, top: bool, bottom: bool) {
        let d = self.density;
        let r = (radius * d).min(width as f64 * d / 2.0).min(height as f64 * d / 2.0);
        if r < 1.0 {
            return;
        }
        let thick = d;
        let (left, right) = (x as f64 * d, (x + width) as f64 * d);
        let (upper, lower) = (y as f64 * d, (y + height) as f64 * d);
        let mut corners = Vec::new();
        if top {
            corners.extend([(left + r, upper + r, left, upper), (right - r, upper + r, right - r, upper)]);
        }
        if bottom {
            corners.extend([(left + r, lower - r, left, lower - r), (right - r, lower - r, right - r, lower - r)]);
        }
        let side = r.ceil() as i32;
        for (cx, cy, bx, by) in corners {
            let (bx, by) = (bx.floor() as i32, by.floor() as i32);
            for py in by.max(0)..(by + side).min(self.high) {
                for px in bx.max(0)..(bx + side).min(self.wide) {
                    let (dx, dy) = (px as f64 + 0.5 - cx, py as f64 + 0.5 - cy);
                    let far = (dx * dx + dy * dy).sqrt();
                    let outer = (r - far + 0.5).clamp(0.0, 1.0) as f32;
                    let inner = (r - thick - far + 0.5).clamp(0.0, 1.0) as f32;
                    let at = (py * self.wide + px) as usize;
                    let mut p = self.pixels[at];
                    if let Some(line) = line.filter(|_| inner < 1.0) {
                        p = mix(line, p & 0xff_ffff, inner) | (p & 0xff00_0000);
                    }
                    self.pixels[at] = match under {
                        Some(under) => mix(under, p & 0xff_ffff, outer) | 0xff00_0000,
                        None => (p & 0xff_ffff) | ((((p >> 24) as f32 * outer).round() as u32) << 24),
                    };
                }
            }
        }
    }

    /// The whole of it round at the corners, in a theme with round ones: what
    /// floats on the screen. Its line is the colour at the middle of its left.
    pub fn round_all(&mut self, theme: &Theme) {
        let r = theme.radius(self.width.min(self.height));
        if r > 0.0 {
            let line = self.at(0, self.height / 2) & 0xff_ffff;
            self.round_off((0, 0, self.width, self.height), r, Some(line), None, true, true);
        }
    }

    /// A soft shade under a box, `reach` of ours wide, `strength` dark at most.
    pub fn shade(&mut self, x: f64, y: f64, width: f64, height: f64, radius: f64, reach: f64, strength: f32) {
        let d = self.density;
        let (hw, hh) = (width * d / 2.0, height * d / 2.0);
        let (cx, cy) = (x * d + hw, y * d + hh);
        let r = (radius * d).min(hw).min(hh).max(0.0);
        let reach = (reach * d).max(1.0);
        let (left, top) = ((((x * d) - reach).floor() as i32).max(0), (((y * d) - reach).floor() as i32).max(0));
        let right = (((x + width) * d + reach).ceil() as i32).min(self.wide);
        let bottom = (((y + height) * d + reach).ceil() as i32).min(self.high);
        for py in top..bottom {
            for px in left..right {
                let (qx, qy) = ((px as f64 + 0.5 - cx).abs() - hw + r, (py as f64 + 0.5 - cy).abs() - hh + r);
                let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r;
                let t = (1.0 - out / reach).clamp(0.0, 1.0);
                if out > 0.0 && t > 0.0 {
                    self.blend(px, py, 0, strength * (t * t) as f32);
                }
            }
        }
    }

    /// A colour over a box, seen `from` at its left or top to `to` at the other
    /// side, evenly between.
    pub fn gradient(&mut self, (x, y, width, height): (i32, i32, i32, i32), colour: Colour, from: f32, to: f32, across: bool) {
        let (left, top) = (self.edge(x).max(0), self.edge(y).max(0));
        let (right, bottom) = (self.edge(x + width).min(self.wide), self.edge(y + height).min(self.high));
        let (start, length) = if across { (self.edge(x), self.edge(x + width) - self.edge(x)) } else { (self.edge(y), self.edge(y + height) - self.edge(y)) };
        for py in top..bottom {
            for px in left..right {
                let t = ((if across { px } else { py }) - start) as f32 + 0.5;
                self.blend(px, py, colour, from + (to - from) * t / length.max(1) as f32);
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

    /// A box that leans to the right, as fast things do: in steps, or smooth.
    pub fn lean(&mut self, x: i32, y: i32, width: i32, height: i32, colour: Colour) {
        if !self.smooth {
            for i in 0..height {
                self.fill(x + ((height - 1 - i) as f64 * self.slope) as i32, y + i, width, 1, colour);
            }
            return;
        }
        // Its sides go across as far for each one down as the steps do.
        let (d, slope) = (self.density, self.slope);
        let (top, bottom) = (y as f64 * d, (y + height) as f64 * d);
        let left = |py: f64| (x as f64 + (height as f64 - (py / d - y as f64)) * slope) * d;
        let w = width as f64 * d;
        // How far a pixel is from a side, across it rather than along the row.
        let slant = (1.0f64 + slope * slope).sqrt();
        let (x0, x1) = (x as f64, (x + width) as f64 + height as f64 * slope);
        self.fill_shape((x0, y as f64, x1, (y + height) as f64), colour, |px, py| {
            let l = left(py);
            let across = ((l - px).max(px - l - w)) / slant;
            across.max(top - py).max(py - bottom)
        });
    }

    /// The pixels as they lie in memory: blue, green, red, alpha; the colours
    /// made less by how little they are seen, as screens take them.
    pub fn bytes(&self) -> Vec<u8> {
        let less = |p: u32| match p >> 24 {
            255 => p,
            a => {
                let by = |shift: u32| ((p >> shift & 255) * a + 127) / 255 << shift;
                by(16) | by(8) | by(0) | a << 24
            }
        };
        self.pixels.iter().flat_map(|p| less(*p).to_le_bytes()).collect()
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
