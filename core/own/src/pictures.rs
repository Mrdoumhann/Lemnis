//! Pictures: one at a time, large, and the others of its folder one key away.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    sync::{mpsc::{self, Receiver, Sender}, Arc},
};

use image::{DynamicImage, ImageDecoder, ImageReader};
use lemnis_pixels::symbol;

use crate::{
    page::{Area, Page, Photo, Spot},
    window::{App, Button, Given, Held, Key, Press, Wake, Want},
    work,
};

pub const KINDS: [&str; 8] = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "ico", "jfif"];

pub fn is_one(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| KINDS.iter().any(|k| k.eq_ignore_ascii_case(e)))
}

/// One size of a picture: 0xAARRGGBB, its colours made less by what is seen
/// through it.
struct Level {
    width: usize,
    height: usize,
    pixels: Vec<u32>,
}

/// A picture, and each half as large as the one before, so that a small one
/// is as calm as a large one and quick to draw.
pub struct Picture {
    levels: Vec<Level>,
}

impl Picture {
    pub fn size(&self) -> (f64, f64) {
        (self.levels[0].width as f64, self.levels[0].height as f64)
    }

    pub fn new(picture: DynamicImage) -> Self {
        let picture = picture.into_rgba8();
        let (width, height) = (picture.width() as usize, picture.height() as usize);
        let pixels = picture.pixels().map(|p| {
            let [r, g, b, a] = p.0.map(u32::from);
            let less = |v: u32| (v * a + 127) / 255;
            a << 24 | less(r) << 16 | less(g) << 8 | less(b)
        });
        let mut levels = vec![Level { width, height, pixels: pixels.collect() }];
        while let Some(half) = levels.last().filter(|l| l.width > 64 && l.height > 64).map(Level::half) {
            levels.push(half);
        }
        Self { levels }
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let say = |e: image::ImageError| match e {
            image::ImageError::IoError(e) => work::plain(&e),
            image::ImageError::Unsupported(_) => "a kind that is not known here".into(),
            _ => "it is not whole".into(),
        };
        let reader = ImageReader::open(path).and_then(|r| r.with_guessed_format()).map_err(|e| work::plain(&e))?;
        let mut decoder = reader.into_decoder().map_err(say)?;
        // As the camera was held.
        let turned = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
        let mut picture = DynamicImage::from_decoder(decoder).map_err(say)?;
        picture.apply_orientation(turned);
        Ok(Self::new(picture))
    }

    /// To the right by a quarter.
    fn turned(&self) -> Self {
        let Level { width, height, pixels } = &self.levels[0];
        let mut out = Vec::with_capacity(pixels.len());
        for x in 0..*width {
            out.extend((0..*height).rev().map(|y| pixels[y * width + x]));
        }
        let mut levels = vec![Level { width: *height, height: *width, pixels: out }];
        while let Some(half) = levels.last().filter(|l| l.width > 64 && l.height > 64).map(Level::half) {
            levels.push(half);
        }
        Self { levels }
    }

    /// Within left, top, right, bottom of a window's pixels, with its corner
    /// at a place and each of its pixels so large.
    pub fn put_on(&self, canvas: &mut [u8], stride: i32, within: (i32, i32, i32, i32), at: (f64, f64), scale: f64) {
        let (full, _) = self.size();
        // The smallest that is still no smaller than what is seen.
        let level = self.levels.iter().rev().find(|l| l.width as f64 >= full * scale * 0.99).unwrap_or(&self.levels[0]);
        let (sx, sy) = (full * scale / level.width as f64, self.size().1 * scale / level.height as f64);
        // Large enough to be counted, pixels stay boxes.
        let boxes = scale >= 4.0;
        let exact = (sx - 1.0).abs() < 1e-6 && (sy - 1.0).abs() < 1e-6;
        let at = if exact { (at.0.round(), at.1.round()) } else { at };
        let (left, top) = (within.0.max(at.0.round() as i32), within.1.max(at.1.round() as i32));
        let right = within.2.min((at.0 + level.width as f64 * sx).round() as i32);
        let bottom = within.3.min((at.1 + level.height as f64 * sy).round() as i32);
        if left >= right {
            return;
        }
        // For each: the pixel, the one after it, and how much of that of 256.
        let place = |v: i32, at: f64, s: f64, most: usize| {
            let v = (v as f64 + 0.5 - at) / s - if boxes || exact { 0.0 } else { 0.5 };
            let v = v.clamp(0.0, most as f64 - 1.0);
            let one = v as usize;
            (one, (one + 1).min(most - 1), if boxes || exact { 0 } else { ((v - one as f64) * 256.0) as u32 })
        };
        let columns: Vec<_> = (left..right).map(|x| place(x, at.0, sx, level.width)).collect();
        for y in top..bottom {
            let (a, b, down) = place(y, at.1, sy, level.height);
            let (above, below) = (&level.pixels[a * level.width..][..level.width], &level.pixels[b * level.width..][..level.width]);
            let start = ((y * stride + left) * 4) as usize;
            let row = &mut canvas[start..start + columns.len() * 4];
            for (out, &(a, b, across)) in row.chunks_exact_mut(4).zip(&columns) {
                let p = if across | down == 0 {
                    above[a]
                } else {
                    between(between(above[a], above[b], across), between(below[a], below[b], across), down)
                };
                let alpha = p >> 24;
                if alpha == 255 {
                    out.copy_from_slice(&p.to_le_bytes());
                } else if alpha > 0 {
                    for (i, v) in p.to_le_bytes().into_iter().enumerate().take(3) {
                        out[i] = (v as u32 + out[i] as u32 * (255 - alpha) / 255).min(255) as u8;
                    }
                }
            }
        }
    }
}

/// `t` of 256 of the way from one to the other, in all four parts at once.
fn between(a: u32, b: u32, t: u32) -> u32 {
    const HALF: u32 = 0x00ff_00ff;
    let low = ((a & HALF) * (256 - t) + (b & HALF) * t) >> 8 & HALF;
    let high = ((a >> 8 & HALF) * (256 - t) + (b >> 8 & HALF) * t) & !HALF;
    low | high
}

impl Level {
    fn half(&self) -> Self {
        let (width, height) = (self.width / 2, self.height / 2);
        let mut pixels = Vec::with_capacity(width * height);
        for y in 0..height {
            let (a, b) = (&self.pixels[y * 2 * self.width..], &self.pixels[(y * 2 + 1) * self.width..]);
            for x in 0..width {
                let four = [a[x * 2], a[x * 2 + 1], b[x * 2], b[x * 2 + 1]];
                let part = |shift: u32| (four.iter().map(|p| p >> shift & 255).sum::<u32>() + 2) / 4 << shift;
                pixels.push(part(24) | part(16) | part(8) | part(0));
            }
        }
        Self { width, height, pixels }
    }
}

const PHOTO: u16 = 0;
const BEFORE: u16 = 1;
const AFTER: u16 = 2;
const FIT: u16 = 3;
const FULL: u16 = 4;
const TURN: u16 = 5;
const THROW: u16 = 6;
const COPY: u16 = 7;
const BAR: i32 = 24;

type Read = (PathBuf, Result<Picture, String>);

pub struct Pictures {
    all: Vec<PathBuf>,
    at: usize,
    shown: Option<(PathBuf, Arc<Picture>)>,
    trouble: String,
    /// None: all of it is seen.
    zoom: Option<f64>,
    /// What of it is in the middle, in its own pixels.
    middle: (f64, f64),
    /// Of the last time it was drawn: the place for it, its scale, the unit.
    area: Area,
    scale: f64,
    unit: f64,
    /// To the one thread that reads them.
    ask: Sender<PathBuf>,
    found: Receiver<Read>,
    wants: Vec<Want>,
}

impl Pictures {
    pub fn new(wake: Wake, words: Vec<OsString>) -> Self {
        let (tell, found) = mpsc::channel();
        let (ask, asked) = mpsc::channel::<PathBuf>();
        std::thread::spawn(move || {
            while let Ok(mut path) = asked.recv() {
                // Those one went past are not read: they are large.
                while let Ok(later) = asked.try_recv() {
                    path = later;
                }
                let read = Picture::read(&path);
                if tell.send((path, read)).is_err() {
                    break;
                }
                wake.wake();
            }
        });
        let given = words.first().map(|w| work::from_link(&w.to_string_lossy()).unwrap_or_else(|| w.into()));
        let given = given.map(|p| std::path::absolute(&p).unwrap_or(p));
        let folder = match &given {
            Some(p) if p.is_dir() => Some(p.clone()),
            Some(p) => p.parent().map(Path::to_path_buf),
            None => crate::places::own("XDG_PICTURES_DIR"),
        };
        let mut all: Vec<PathBuf> = folder.and_then(|f| fs::read_dir(f).ok()).into_iter().flatten().flatten()
            .map(|e| e.path()).filter(|p| is_one(p) || Some(p) == given.as_ref() && p.is_file()).collect();
        all.sort_by_cached_key(|p| crate::places::order(&p.file_name().unwrap_or_default().to_string_lossy()));
        let at = all.iter().position(|p| Some(p) == given.as_ref()).unwrap_or(0);
        let mut pictures = Self {
            all, at, shown: None, trouble: String::new(), zoom: None, middle: (0.0, 0.0),
            area: Area::new(0, 0, 1, 1), scale: 1.0, unit: 1.0, ask, found, wants: Vec::new(),
        };
        pictures.open();
        pictures
    }

    fn open(&mut self) {
        self.trouble.clear();
        self.zoom = None;
        let Some(path) = self.all.get(self.at).cloned() else {
            self.shown = None;
            self.trouble = "There are no pictures here".into();
            return;
        };
        let _ = self.ask.send(path);
    }

    fn go(&mut self, by: isize) {
        if !self.all.is_empty() {
            self.at = (self.at as isize + by).rem_euclid(self.all.len() as isize) as usize;
            self.open();
        }
    }

    /// Closer or farther; what is under the point stays there.
    fn zoom_to(&mut self, scale: f64, at: Option<(i32, i32)>) {
        let Some((_, picture)) = &self.shown else { return };
        let (w, h) = picture.size();
        if self.zoom.is_none() {
            self.middle = (w / 2.0, h / 2.0);
        }
        let scale = scale.clamp(0.02 / self.unit, 32.0 / self.unit);
        let centre = (self.area.width as f64 / 2.0, self.area.height as f64 / 2.0);
        let from = at.map_or((0.0, 0.0), |(x, y)| ((x - self.area.x) as f64 - centre.0, (y - self.area.y) as f64 - centre.1));
        self.middle.0 += from.0 / self.scale - from.0 / scale;
        self.middle.1 += from.1 / self.scale - from.1 / scale;
        self.scale = scale;
        self.zoom = Some(scale);
    }

    fn full(&mut self) {
        self.zoom_to(1.0 / self.unit, None);
    }

    fn throw(&mut self) {
        let Some(path) = self.all.get(self.at).cloned() else { return };
        let done = work::run(&work::Task::Trash(vec![path]), &Arc::default());
        if let Some(trouble) = done.trouble {
            self.trouble = trouble;
            return;
        }
        self.all.remove(self.at);
        self.at = self.at.min(self.all.len().saturating_sub(1));
        self.shown = None;
        self.open();
    }

    fn copy(&mut self) {
        let Some(path) = self.all.get(self.at) else { return };
        let mut given: Given = Vec::new();
        // The picture itself, where it is of the kind all apps can take.
        let is_png = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"));
        if let Some(data) = fs::read(path).ok().filter(|_| is_png) {
            given.push(("image/png", data));
        }
        given.push(("text/uri-list", format!("{}\r\n", work::link(path)).into_bytes()));
        given.push(("x-special/gnome-copied-files", format!("copy\n{}", work::link(path)).into_bytes()));
        self.wants.push(Want::Copy(given));
    }
}

impl App for Pictures {
    fn id(&self) -> &'static str {
        "lemnis-pictures"
    }

    fn title(&self) -> String {
        let name = self.all.get(self.at).and_then(|p| p.file_name());
        name.map_or("Pictures".into(), |n| n.to_string_lossy().into())
    }

    fn size(&self) -> ((i32, i32), (i32, i32)) {
        ((480, 340), (300, 160))
    }

    fn draw(&mut self, page: &mut Page) {
        let area = Area::new(0, 0, page.width, page.height - BAR);
        (self.area, self.unit) = (area, page.unit);
        let ground = page.shade(0.1);
        page.fill(area, ground);
        page.spot(area, (PHOTO, 0));
        if let Some((_, picture)) = &self.shown {
            let (w, h) = picture.size();
            // No larger than it is.
            let fit = (area.width as f64 / w).min(area.height as f64 / h).min(1.0 / page.unit);
            self.scale = self.zoom.unwrap_or(fit);
            if self.zoom.is_none() {
                self.middle = (w / 2.0, h / 2.0);
            }
            // Not farther than its edge, where it is larger than the window.
            for (middle, size, room) in [(&mut self.middle.0, w, area.width), (&mut self.middle.1, h, area.height)] {
                let half = room as f64 / 2.0 / self.scale;
                *middle = if half * 2.0 >= size { size / 2.0 } else { middle.clamp(half, size - half) };
            }
            let at = (area.width as f64 / 2.0 - self.middle.0 * self.scale, area.height as f64 / 2.0 - self.middle.1 * self.scale);
            page.photo = Some(Photo { area, picture: picture.clone(), at, scale: self.scale });
        } else {
            let text = if self.trouble.is_empty() { "One moment…" } else { &self.trouble };
            page.sheet.write(text, 10, area.height / 2, page.width - 20, true, page.theme.dim);
        }
        let y = page.height - BAR;
        let line = page.shade(0.2);
        page.fill(Area::new(0, y, page.width, 1), line);
        page.symbol_button(symbol::LEFT, 6, y + 5, (BEFORE, 0));
        page.symbol_button(symbol::RIGHT, 27, y + 5, (AFTER, 0));
        let mut x = page.width - 6;
        for (text, on, what) in [
            ("Trash", false, THROW), ("Copy", false, COPY), ("Turn", false, TURN),
            ("100%", self.zoom.is_some_and(|z| (z * self.unit - 1.0).abs() < 0.001), FULL), ("Fit", self.zoom.is_none(), FIT),
        ] {
            x -= lemnis_pixels::font::width(text) + 14;
            page.button(text, x, y + 5, on, (what, 0));
            x -= 4;
        }
        let about = match &self.shown {
            _ if !self.trouble.is_empty() && self.shown.is_some() => self.trouble.clone(),
            Some((_, picture)) => {
                let (w, h) = picture.size();
                format!("{} of {}   {w} × {h}   {:.0}%", self.at + 1, self.all.len(), self.scale * self.unit * 100.0)
            }
            None => String::new(),
        };
        page.dim(&about, 52, y + 10, x - 56);
    }

    fn press(&mut self, press: Press) {
        match (press.spot.0, press.button) {
            (PHOTO, Button::Left) if press.double && self.zoom.is_some() => self.zoom = None,
            (PHOTO, Button::Left) if press.double => self.zoom_to(1.0 / self.unit, Some(press.at)),
            (BEFORE, Button::Left) => self.go(-1),
            (AFTER, Button::Left) => self.go(1),
            (FIT, Button::Left) => self.zoom = None,
            (FULL, Button::Left) => self.full(),
            (TURN, Button::Left) => self.typed(Key::Letter('r'), Held::default()),
            (COPY, Button::Left) => self.copy(),
            (THROW, Button::Left) => self.throw(),
            _ => {}
        }
    }

    fn drag(&mut self, spot: Spot, _: f64, by: (f64, f64)) {
        if spot.0 == PHOTO && self.zoom.is_some() {
            let unit = lemnis_pixels::UNIT as f64 * self.scale;
            self.middle.0 -= by.0 / unit;
            self.middle.1 -= by.1 / unit;
        }
    }

    fn typed(&mut self, key: Key, held: Held) {
        match key {
            Key::Letter('c') if held.ctrl => self.copy(),
            Key::Left | Key::PageUp | Key::Back | Key::Up => self.go(-1),
            Key::Right | Key::PageDown | Key::Letter(' ') | Key::Down => self.go(1),
            Key::Letter('+' | '=') => self.zoom_to(self.scale * 1.25, None),
            Key::Letter('-') => self.zoom_to(self.scale / 1.25, None),
            Key::Letter('0') | Key::Escape => self.zoom = None,
            Key::Letter('1') => self.full(),
            Key::Letter('r') if !held.ctrl => {
                if let Some((_, picture)) = &mut self.shown {
                    *picture = Arc::new(picture.turned());
                    self.zoom = None;
                }
            }
            Key::Delete => self.throw(),
            _ => {}
        }
    }

    fn wheel(&mut self, steps: f64, at: (i32, i32), _: Held) {
        self.zoom_to(self.scale * 1.2f64.powf(-steps), Some(at));
    }

    fn heard(&mut self) -> bool {
        while let Ok((path, read)) = self.found.try_recv() {
            // One may have gone on since.
            if self.all.get(self.at) != Some(&path) {
                continue;
            }
            match read {
                Ok(picture) => self.shown = Some((path, Arc::new(picture))),
                Err(e) => {
                    self.shown = None;
                    self.trouble = format!("It cannot be shown: {e}");
                }
            }
        }
        true
    }

    fn wants(&mut self) -> Vec<Want> {
        std::mem::take(&mut self.wants)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(width: u32, height: u32) -> Picture {
        Picture::new(DynamicImage::ImageRgba8(image::RgbaImage::from_fn(width, height, |x, y| {
            image::Rgba([x as u8, y as u8, 200, 255])
        })))
    }

    #[test]
    fn drawn_anywhere_and_at_any_size() {
        let picture = plain(300, 200);
        assert_eq!(picture.levels.len(), 3);
        let (w, h) = (64, 48);
        for scale in [0.01, 0.1, 0.33, 1.0, 1.7, 4.0, 30.0] {
            for at in [(-500.0, -300.5), (0.0, 0.0), (10.3, 7.7), (63.0, 47.0), (500.0, 5.0)] {
                let mut canvas = vec![0; (w * h * 4) as usize];
                picture.put_on(&mut canvas, w, (0, 0, w, h), at, scale);
            }
        }
        let mut canvas = vec![0; (w * h * 4) as usize];
        picture.put_on(&mut canvas, w, (0, 0, w, h), (2.0, 1.0), 1.0);
        let at = ((5 * w + 9) * 4) as usize;
        assert_eq!(canvas[at..at + 4], [200, 4, 7, 255]);
        assert_eq!(canvas[..4], [0; 4]);
    }

    #[test]
    fn turned_around() {
        let mut picture = plain(5, 3);
        let first = picture.levels[0].pixels.clone();
        picture = picture.turned();
        assert_eq!((picture.size(), picture.levels[0].pixels[0]), ((3.0, 5.0), first[10]));
        for _ in 0..3 {
            picture = picture.turned();
        }
        assert_eq!(picture.levels[0].pixels, first);
        assert_eq!(between(0xff00_ff00, 0xff00_ff00, 77), 0xff00_ff00);
    }
}
