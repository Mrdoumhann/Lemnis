//! Icons of 32 pixels: those for apps that have none, and how another's
//! picture becomes one of ours.

use crate::{Colour, Image};

pub const SIZE: i32 = 32;
/// Around all icons, so that they are told from any ground.
const OUTLINE: Colour = 0x17141f;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Terminal,
    Files,
    Browser,
    Editor,
    Images,
    Video,
    Settings,
    Any,
}

const K: Colour = OUTLINE;
const D: Colour = 0x3b3550;
const G: Colour = 0x7d7693;
const L: Colour = 0xbdb7cf;
const W: Colour = 0xf5f2fb;
const R: Colour = 0xe0475b;
const O: Colour = 0xf5822a;
const Y: Colour = 0xffd25e;
const N: Colour = 0x3fae6a;
const M: Colour = 0x9be08a;
const B: Colour = 0x2f6fd0;
const C: Colour = 0x67c6f2;
const V: Colour = 0x7b54c9;
const S: Colour = 0xe3b27a;

impl Image {
    /// A box without its corner pixels, or with round ones.
    fn tile(&mut self, x: i32, y: i32, w: i32, h: i32, c: Colour) {
        if self.smooth {
            self.round_box(x as f64, y as f64, w as f64, h as f64, 1.5, c);
            return;
        }
        self.fill(x + 1, y, w - 2, h, c);
        self.fill(x, y + 1, w, h - 2, c);
    }

    fn shape(&mut self, c: Colour, inside: impl Fn(f32, f32) -> bool) {
        if !self.smooth {
            for y in 0..self.height {
                for x in 0..self.width {
                    if inside(x as f32 + 0.5, y as f32 + 0.5) {
                        self.fill(x, y, 1, 1, c);
                    }
                }
            }
            return;
        }
        // Each of the screen's pixels as much as sixteen points in it are.
        let d = self.density() as f32;
        let (wide, high) = self.size();
        for py in 0..high {
            for px in 0..wide {
                let mut n = 0;
                for i in 0..16 {
                    let (sx, sy) = ((i % 4) as f32 + 0.5, (i / 4) as f32 + 0.5);
                    n += inside((px as f32 + sx / 4.0) / d, (py as f32 + sy / 4.0) / d) as u32;
                }
                if n > 0 {
                    self.blend(px, py, c, n as f32 / 16.0);
                }
            }
        }
    }

    fn disc(&mut self, cx: f32, cy: f32, r: f32, c: Colour) {
        self.shape(c, |x, y| (x - cx).hypot(y - cy) <= r);
    }

    fn poly(&mut self, points: &[(f32, f32)], c: Colour) {
        self.shape(c, |x, y| {
            let before = points.iter().cycle().skip(points.len() - 1);
            points.iter().zip(before).fold(false, |inside, (a, b)| {
                let crossed = (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0;
                inside != crossed
            })
        });
    }
}

/// Of the screen's pixels in one of the icons' when they are smooth: enough
/// for a screen at twice the usual size.
pub const DENSE: f64 = 4.0;

impl Kind {
    /// What the icon theme calls it.
    fn named(self) -> &'static str {
        match self {
            Kind::Terminal => "utilities-terminal",
            Kind::Files => "system-file-manager",
            Kind::Browser => "web-browser",
            Kind::Editor => "accessories-text-editor",
            Kind::Images => "multimedia-photo-manager",
            Kind::Video => "multimedia-video-player",
            Kind::Settings => "preferences-system",
            Kind::Any => "application-x-executable",
        }
    }
}

pub fn draw(kind: Kind) -> Image {
    if let Some((pixels, _)) = crate::finder::themed(kind.named()) {
        return pixels;
    }
    let mut p = Image::new(SIZE, SIZE);
    paint(&mut p, kind);
    p
}

/// Both: in Lemnis's pixels, and smooth.
pub fn both(kind: Kind) -> [Image; 2] {
    [draw(kind), draw_smooth(kind)]
}

/// The same, smooth and with many more pixels.
pub fn draw_smooth(kind: Kind) -> Image {
    if let Some((_, smooth)) = crate::finder::themed(kind.named()) {
        return smooth;
    }
    let mut p = Image::dense(SIZE, SIZE, DENSE);
    p.smooth = true;
    paint(&mut p, kind);
    p
}

fn paint(p: &mut Image, kind: Kind) {
    match kind {
        Kind::Terminal => {
            p.tile(2, 4, 28, 24, K);
            p.tile(3, 5, 26, 22, D);
            p.fill(4, 6, 24, 1, G);
            p.fill(4, 10, 24, 16, K);
            for (x, c) in [(5, R), (8, Y), (11, N)] {
                p.fill(x, 8, 2, 1, c);
            }
            for (i, x) in [6, 7, 8, 9, 8, 7, 6].into_iter().enumerate() {
                p.fill(x, 13 + i as i32, 2, 1, M);
            }
            p.fill(14, 20, 8, 2, W);
        }
        Kind::Files => {
            p.tile(2, 6, 13, 6, K);
            p.tile(2, 8, 28, 20, K);
            p.tile(3, 7, 11, 6, O);
            p.fill(3, 9, 26, 18, O);
            p.fill(6, 11, 20, 8, W);
            p.fill(8, 13, 12, 1, L);
            p.tile(2, 14, 28, 14, K);
            p.tile(3, 15, 26, 12, Y);
            p.fill(4, 15, 24, 1, W);
            p.fill(3, 25, 26, 2, S);
            p.fill(12, 20, 8, 2, O);
        }
        Kind::Browser => {
            p.disc(16.0, 16.0, 14.0, K);
            p.disc(16.0, 16.0, 13.0, B);
            p.disc(15.0, 15.0, 11.0, C);
            p.poly(&[(6., 9.), (12., 5.), (16., 7.), (14., 11.), (10., 13.), (11., 17.), (7., 17.), (4., 14.)], N);
            p.poly(&[(18., 12.), (24., 9.), (28., 14.), (27., 21.), (22., 26.), (19., 21.), (16., 17.)], N);
            p.poly(&[(8., 20.), (13., 21.), (14., 26.), (10., 25.)], N);
            p.fill(9, 7, 3, 1, M);
            p.fill(20, 12, 4, 1, M);
        }
        Kind::Editor => {
            p.tile(5, 2, 21, 28, K);
            p.tile(6, 3, 19, 26, W);
            p.fill(6, 3, 19, 3, V);
            for (i, (x, w, c)) in [(9, 9, V), (11, 12, B), (11, 7, N), (9, 11, G), (9, 6, R)].into_iter().enumerate() {
                p.fill(x, 9 + i as i32 * 4, w, 2, c);
            }
            p.poly(&[(17., 25.), (27., 12.), (31., 15.), (21., 28.), (16., 30.)], K);
            p.poly(&[(19., 24.), (27., 14.), (29.5, 16.), (21., 27.)], Y);
        }
        Kind::Images => {
            p.tile(2, 4, 28, 24, K);
            p.fill(3, 5, 26, 22, W);
            p.fill(5, 7, 22, 18, C);
            p.fill(5, 7, 22, 5, B);
            p.disc(21.0, 12.0, 3.0, Y);
            p.poly(&[(5., 25.), (5., 20.), (12., 12.), (20., 25.)], V);
            p.poly(&[(13., 25.), (20., 17.), (27., 23.), (27., 25.)], N);
        }
        Kind::Video => {
            p.tile(2, 5, 28, 22, K);
            p.fill(3, 6, 26, 20, D);
            for x in (5..28).step_by(4) {
                p.fill(x, 7, 2, 2, W);
                p.fill(x, 23, 2, 2, W);
            }
            p.fill(3, 10, 26, 12, R);
            p.poly(&[(13., 11.), (21., 16.), (13., 21.)], W);
        }
        Kind::Settings => {
            let gear = |grow: f32| {
                move |x: f32, y: f32| {
                    let (dx, dy, q) = (x - 16.0, y - 16.0, std::f32::consts::FRAC_1_SQRT_2);
                    let tooth = |u: f32, v: f32| u.abs() < 2.6 + grow && v.abs() < 13.0 + grow;
                    let (a, b) = ((dx + dy) * q, (dx - dy) * q);
                    dx.hypot(dy) < 10.0 + grow || tooth(dx, dy) || tooth(dy, dx) || tooth(a, b) || tooth(b, a)
                }
            };
            p.shape(K, gear(1.0));
            p.shape(G, gear(0.0));
            p.disc(15.0, 15.0, 8.5, L);
            p.disc(16.0, 16.0, 5.2, K);
            p.disc(16.0, 16.0, 4.0, D);
        }
        Kind::Any => {
            p.tile(3, 4, 26, 24, K);
            p.fill(4, 5, 24, 22, L);
            p.fill(4, 5, 24, 4, V);
            p.fill(24, 6, 2, 2, W);
            p.fill(21, 6, 2, 2, W);
            for (x, y, c) in [(8, 12, C), (17, 12, Y), (8, 19, M), (17, 19, R)] {
                p.fill(x, y, 7, 5, c);
            }
        }
    }
}

/// A picture of any size as a smooth icon, in all its colours and with many
/// more pixels: what is drawn in it fills the icon, less a pixel around.
pub fn smooth_from_picture(rgba: &[u8], width: usize, height: usize) -> Option<Image> {
    if width == 0 || height == 0 || rgba.len() != width * height * 4 {
        return None;
    }
    let solid = |x: usize, y: usize| rgba[(y * width + x) * 4 + 3] > 20;
    let columns: Vec<usize> = (0..width).filter(|x| (0..height).any(|y| solid(*x, y))).collect();
    let rows: Vec<usize> = (0..height).filter(|y| (0..width).any(|x| solid(x, *y))).collect();
    let (left, right) = (*columns.first()?, columns.last()? + 1);
    let (top, bottom) = (*rows.first()?, rows.last()? + 1);
    let mut out = Image::dense(SIZE, SIZE, DENSE);
    out.smooth = true;
    let (side, _) = out.size();
    let margin = DENSE as f32;
    let inside = side as f32 - 2.0 * margin;
    let (wide, high) = ((right - left) as f32, (bottom - top) as f32);
    let step = wide.max(high) / inside;
    let x0 = left as f32 - (inside * step - wide) / 2.0 - margin * step;
    let y0 = top as f32 - (inside * step - high) / 2.0 - margin * step;
    for y in 0..side {
        for x in 0..side {
            let [r, g, b, a] = average(rgba, width, height, x0 + x as f32 * step, y0 + y as f32 * step, step);
            if a > 0.004 {
                // The colours were times alpha.
                let c = |v: f32| ((v / a * 255.0).round().clamp(0.0, 255.0)) as u32;
                out.blend(x, y, c(r) << 16 | c(g) << 8 | c(b), a.min(1.0));
            }
        }
    }
    Some(out)
}

/// A picture of any size as an icon: what is drawn in it fills the icon, in
/// few colours, with the outline all icons have. None: there is nothing in it.
/// `rgba` is red, green, blue, alpha, the colours already times alpha.
pub fn from_picture(rgba: &[u8], width: usize, height: usize) -> Option<Image> {
    if width == 0 || height == 0 || rgba.len() != width * height * 4 {
        return None;
    }
    let solid = |x: usize, y: usize| rgba[(y * width + x) * 4 + 3] > 40;
    let columns: Vec<usize> = (0..width).filter(|x| (0..height).any(|y| solid(*x, y))).collect();
    let rows: Vec<usize> = (0..height).filter(|y| (0..width).any(|x| solid(x, *y))).collect();
    let (left, right) = (*columns.first()?, columns.last()? + 1);
    let (top, bottom) = (*rows.first()?, rows.last()? + 1);

    // The longer side takes all there is inside the outline.
    let inside = (SIZE - 2) as f32;
    let (wide, high) = ((right - left) as f32, (bottom - top) as f32);
    let step = wide.max(high) / inside;
    let x0 = left as f32 - (inside * step - wide) / 2.0;
    let y0 = top as f32 - (inside * step - high) / 2.0;
    let mut colours: Vec<Option<[f32; 3]>> = vec![None; (SIZE * SIZE) as usize];
    for y in 0..SIZE - 2 {
        for x in 0..SIZE - 2 {
            let sum = average(rgba, width, height, x0 + x as f32 * step, y0 + y as f32 * step, step);
            if sum[3] >= 0.5 {
                let at = ((y + 1) * SIZE + x + 1) as usize;
                colours[at] = Some([sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3]]);
            }
        }
    }
    few_colours(&mut colours, 14);

    let mut out = Image::new(SIZE, SIZE);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let on = |x: i32, y: i32| {
                let inside = x >= 0 && y >= 0 && x < SIZE && y < SIZE;
                inside.then(|| colours[(y * SIZE + x) as usize]).flatten()
            };
            if let Some(c) = on(x, y) {
                let [r, g, b] = c.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u32);
                out.fill(x, y, 1, 1, r << 16 | g << 8 | b);
            } else if [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| on(x + dx, y + dy).is_some()) {
                out.fill(x, y, 1, 1, OUTLINE);
            }
        }
    }
    Some(out)
}

/// Of a square of a picture, each pixel as much as it is in it.
fn average(rgba: &[u8], width: usize, height: usize, x: f32, y: f32, side: f32) -> [f32; 4] {
    let mut sum = [0.0; 4];
    let end = |v: f32, most: usize| (v.ceil().max(0.0) as usize).min(most);
    for py in (y.floor().max(0.0) as usize)..end(y + side, height) {
        let tall = (y + side).min(py as f32 + 1.0) - y.max(py as f32);
        for px in (x.floor().max(0.0) as usize)..end(x + side, width) {
            let part = tall * ((x + side).min(px as f32 + 1.0) - x.max(px as f32));
            for (s, v) in sum.iter_mut().zip(&rgba[(py * width + px) * 4..]) {
                *s += *v as f32 / 255.0 * part;
            }
        }
    }
    sum.map(|v| v / (side * side))
}

/// Split the colours by their widest channel until there are so many groups;
/// each then is its group's mean.
fn few_colours(colours: &mut [Option<[f32; 3]>], most: usize) {
    let mut groups = vec![(0..colours.len()).filter(|i| colours[*i].is_some()).collect::<Vec<_>>()];
    let spread = |group: &[usize]| {
        (0..3)
            .map(|c| {
                let all = group.iter().filter_map(|i| colours[*i]).map(|v| v[c]);
                let (low, high) = all.fold((1.0f32, 0.0f32), |(l, h), v| (l.min(v), h.max(v)));
                (high - low, c)
            })
            .fold((0.0, 0), |a, b| if b.0 > a.0 { b } else { a })
    };
    while groups.len() < most {
        let widest = groups.iter().map(|g| spread(g)).enumerate().fold((0, (0.0, 0)), |a, b| if b.1 .0 > a.1 .0 { b } else { a });
        let (at, (wide, channel)) = widest;
        // Nearer than this they are one colour already.
        if wide < 0.06 {
            break;
        }
        let mut group = groups.swap_remove(at);
        let value = |i: &usize| colours[*i].map_or(0.0, |v| v[channel]);
        let (low, high) = group.iter().map(value).fold((1.0f32, 0.0f32), |(l, h), v| (l.min(v), h.max(v)));
        let middle = (low + high) / 2.0;
        let other: Vec<usize> = group.iter().copied().filter(|i| value(i) > middle).collect();
        group.retain(|i| value(i) <= middle);
        groups.extend([group, other].into_iter().filter(|g| !g.is_empty()));
    }
    for group in groups.iter().filter(|g| !g.is_empty()) {
        let mut mean = [0.0; 3];
        for v in group.iter().filter_map(|i| colours[*i]) {
            for (m, v) in mean.iter_mut().zip(v) {
                *m += v / group.len() as f32;
            }
        }
        for i in group {
            colours[*i] = Some(mean);
        }
    }
}

/// The colour there is most of that is not a grey; None if there is none.
pub fn main_colour(icon: &Image) -> Option<Colour> {
    let mut found: Vec<(Colour, f32)> = Vec::new();
    for y in 0..icon.height {
        for x in 0..icon.width {
            let p = icon.at(x, y);
            let c = [p >> 16 & 255, p >> 8 & 255, p & 255];
            let (low, high) = (c.iter().min()?, c.iter().max()?);
            if p >> 24 == 0 || high - low < 40 {
                continue;
            }
            let weight = (high - low) as f32;
            match found.iter_mut().find(|(c, _)| *c == p & 0xff_ffff) {
                Some((_, n)) => *n += weight,
                None => found.push((p & 0xff_ffff, weight)),
            }
        }
    }
    found.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|(c, _)| c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_are_drawn() {
        use Kind::*;
        for kind in [Terminal, Files, Browser, Editor, Images, Video, Settings, Any] {
            let icon = draw(kind);
            assert_eq!(icon.width, SIZE);
            let solid = (0..SIZE * SIZE).filter(|i| icon.at(i % SIZE, i / SIZE) != 0).count();
            assert!(solid > 400, "{kind:?}");
        }
    }

    #[test]
    fn a_picture_fills_the_icon() {
        // A red box with room around it, half of it see-through.
        let (w, h) = (100, 80);
        let mut rgba = vec![0u8; w * h * 4];
        for y in 20..60 {
            for x in 30..70 {
                rgba[(y * w + x) * 4..][..4].copy_from_slice(&[200, 10, 20, 255]);
            }
        }
        let icon = from_picture(&rgba, w, h).unwrap();
        assert_eq!(icon.at(0, 0), 0);
        assert_eq!(icon.at(0, 5), 0xff00_0000 | OUTLINE);
        assert_eq!(icon.at(1, 1), 0xffc8_0a14);
        assert_eq!(icon.at(30, 30), 0xffc8_0a14);
        assert_eq!(main_colour(&icon), Some(0xc80a14));
        assert!(from_picture(&vec![0; w * h * 4], w, h).is_none());
        assert!(from_picture(&rgba, w, h + 1).is_none());
    }

    #[test]
    fn colours_are_few() {
        let rgba: Vec<u8> = (0..64 * 64).flat_map(|i| [(i % 64 * 4) as u8, (i / 64 * 4) as u8, 90, 255]).collect();
        let icon = from_picture(&rgba, 64, 64).unwrap();
        let mut seen: Vec<u32> = (0..SIZE * SIZE).map(|i| icon.at(i % SIZE, i / SIZE)).filter(|p| *p != 0).collect();
        seen.sort();
        seen.dedup();
        assert!((8..=15).contains(&seen.len()), "{}", seen.len());
    }
}
