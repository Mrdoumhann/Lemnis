//! Words in an ordinary font, for themes that have them and for what the pixel
//! font cannot write. The computer's fonts are looked up the first time.

use cosmic_text::{
    fontdb, Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache, Weight, Wrap,
};
use lemnis_pixels::Colour;

/// The first of these there is.
const FONTS: [&str; 4] = ["Noto Sans", "Open Sans", "DejaVu Sans", "Liberation Sans"];

#[derive(Default)]
pub struct Words(Option<(FontSystem, SwashCache)>);

pub struct Line {
    buffer: Buffer,
    width: i32,
}

impl Words {
    fn fonts(&mut self) -> &mut (FontSystem, SwashCache) {
        self.0.get_or_insert_with(|| {
            let mut fonts = FontSystem::new();
            let has = |name: &&str| {
                let family = &[fontdb::Family::Name(name)];
                fonts.db().query(&fontdb::Query { families: family, ..Default::default() }).is_some()
            };
            if let Some(name) = FONTS.iter().copied().find(has) {
                fonts.db_mut().set_sans_serif_family(name);
            }
            (fonts, SwashCache::new())
        })
    }

    /// One line of words so high, cut with three dots at a width; all of it in
    /// screen pixels.
    pub fn line(&mut self, text: &str, size: f64, room: f64) -> Line {
        self.line_in("Sans", text, size, room)
    }

    /// The same in a font, by its family's name.
    pub fn line_in(&mut self, font: &str, text: &str, size: f64, room: f64) -> Line {
        let (fonts, _) = self.fonts();
        let text: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).take(300).collect();
        let whole = shape(fonts, font, &text, size as f32);
        if whole.width as f64 <= room {
            return whole;
        }
        // Where the width is reached, then back until the dots fit too.
        let mut end = whole.buffer.layout_runs().next().map_or(0, |run| {
            let last = run.glyphs.iter().filter(|g| (g.x + g.w) as f64 <= room).map(|g| g.end);
            last.max().unwrap_or(0)
        });
        while end > 0 {
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            let cut = shape(fonts, font, &format!("{}…", text[..end].trim_end()), size as f32);
            if cut.width as f64 <= room {
                return cut;
            }
            end = end.saturating_sub(1);
        }
        shape(fonts, font, "", size as f32)
    }
}

fn shape(fonts: &mut FontSystem, font: &str, text: &str, size: f32) -> Line {
    let mut buffer = Buffer::new(fonts, Metrics::new(size, size * 1.3));
    buffer.set_wrap(Wrap::None);
    let family = match font {
        "" | "Sans" => Family::SansSerif,
        "Serif" => Family::Serif,
        "Monospace" => Family::Monospace,
        name => Family::Name(name),
    };
    let attrs = Attrs::new().family(family).weight(Weight::SEMIBOLD);
    buffer.set_text(text, &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(fonts, false);
    let width = buffer.layout_runs().map(|run| run.line_w).fold(0.0, f32::max).ceil() as i32;
    Line { buffer, width }
}

/// The families of the computer's fonts, by name, each once. Looked up anew,
/// and let go after.
pub fn families() -> Vec<String> {
    let mut fonts = fontdb::Database::new();
    fonts.load_system_fonts();
    let mut all: Vec<String> = fonts.faces().filter_map(|f| f.families.first().map(|(n, _)| n.clone())).collect();
    all.sort_by_key(|n| n.to_lowercase());
    all.dedup();
    all
}

impl Line {
    pub fn width(&self) -> i32 {
        self.width
    }

    /// In the middle of a height: blue, green, red, alpha, and the size.
    pub fn draw(mut self, words: &mut Words, ink: Colour, height: i32) -> (Vec<u8>, (i32, i32)) {
        let (width, height) = (self.width.max(1) + 2, height.max(1));
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        let (fonts, cache) = words.fonts();
        let top = (height - self.buffer.metrics().line_height.round() as i32) / 2;
        let ink = Color::rgb((ink >> 16) as u8, (ink >> 8) as u8, ink as u8);
        self.buffer.draw(fonts, cache, ink, |x, y, w, h, colour| {
            let [r, g, b, a] = colour.as_rgba();
            for (x, y) in (y..y + h as i32).flat_map(|y| (x..x + w as i32).map(move |x| (x, y + top))) {
                if x < 0 || y < 0 || x >= width || y >= height {
                    continue;
                }
                let at = ((y * width + x) * 4) as usize;
                for (place, v) in pixels[at..at + 4].iter_mut().zip([b, g, r, 255]) {
                    // Over what is there, where letters touch.
                    let new = v as u32 * a as u32 + *place as u32 * (255 - a as u32);
                    *place = ((new + 127) / 255) as u8;
                }
            }
        });
        (pixels, (width, height))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_cut_to_its_room() {
        let mut words = Words::default();
        // On a computer without fonts there is nothing to try.
        if words.line("word", 14.0, 1000.0).width() == 0 {
            return;
        }
        let long = "Видео о путешествии — a long title ".repeat(30);
        for room in [0.0, 3.0, 40.0, 200.0, 500.0] {
            let line = words.line(&long, 14.0, room);
            assert!(line.width() as f64 <= room, "{room}: {}", line.width());
            assert!(room < 40.0 || line.width() as f64 > room * 0.7, "{room}: {}", line.width());
            let (pixels, (w, h)) = line.draw(&mut words, 0xffffff, 32);
            assert_eq!(pixels.len() as i32, w * h * 4);
            assert!(room < 40.0 || pixels.iter().any(|v| *v > 200));
        }
        words.line("two\nlines", 14.0, 500.0).draw(&mut words, 0, 1);
    }
}
