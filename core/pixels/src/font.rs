//! The font of the desktop's own words: letters five wide and seven high, with
//! room for marks above and tails below.

use crate::{Colour, Image};

/// From the top of a capital to the line the letters stand on.
pub const HEIGHT: i32 = 7;

/// A column a number, the lowest bit its top row.
const COLUMNS: &[(char, &[u8])] = &[
    (' ', &[0x00, 0x00, 0x00]), ('!', &[0x5F]), ('"', &[0x03, 0x00, 0x03]),
    ('#', &[0x14, 0x7F, 0x14, 0x7F, 0x14]), ('$', &[0x24, 0x2A, 0x7F, 0x2A, 0x12]),
    ('%', &[0x23, 0x13, 0x08, 0x64, 0x62]), ('&', &[0x36, 0x49, 0x56, 0x20, 0x50]), ('\'', &[0x03]),
    ('(', &[0x1C, 0x22, 0x41]), (')', &[0x41, 0x22, 0x1C]), ('*', &[0x2A, 0x1C, 0x2A]),
    ('+', &[0x08, 0x08, 0x3E, 0x08, 0x08]), (',', &[0x80, 0x60]), ('-', &[0x08, 0x08, 0x08, 0x08]),
    ('.', &[0x60, 0x60]), ('/', &[0x60, 0x18, 0x06, 0x01]), ('0', &[0x3E, 0x51, 0x49, 0x45, 0x3E]),
    ('1', &[0x42, 0x7F, 0x40]), ('2', &[0x62, 0x51, 0x49, 0x49, 0x46]),
    ('3', &[0x22, 0x41, 0x49, 0x49, 0x36]), ('4', &[0x18, 0x14, 0x12, 0x7F, 0x10]),
    ('5', &[0x27, 0x45, 0x45, 0x45, 0x39]), ('6', &[0x3C, 0x4A, 0x49, 0x49, 0x30]),
    ('7', &[0x01, 0x71, 0x09, 0x05, 0x03]), ('8', &[0x36, 0x49, 0x49, 0x49, 0x36]),
    ('9', &[0x06, 0x49, 0x49, 0x29, 0x1E]), (':', &[0x36, 0x36]), (';', &[0x80, 0x76, 0x36]),
    ('<', &[0x08, 0x14, 0x22, 0x41]), ('=', &[0x14, 0x14, 0x14, 0x14]), ('>', &[0x41, 0x22, 0x14, 0x08]),
    ('?', &[0x02, 0x01, 0x51, 0x09, 0x06]), ('@', &[0x3E, 0x41, 0x5D, 0x55, 0x1E]),
    ('A', &[0x7E, 0x11, 0x11, 0x11, 0x7E]), ('B', &[0x7F, 0x49, 0x49, 0x49, 0x36]),
    ('C', &[0x3E, 0x41, 0x41, 0x41, 0x22]), ('D', &[0x7F, 0x41, 0x41, 0x41, 0x3E]),
    ('E', &[0x7F, 0x49, 0x49, 0x49, 0x41]), ('F', &[0x7F, 0x09, 0x09, 0x09, 0x01]),
    ('G', &[0x3E, 0x41, 0x49, 0x49, 0x7A]), ('H', &[0x7F, 0x08, 0x08, 0x08, 0x7F]),
    ('I', &[0x41, 0x7F, 0x41]), ('J', &[0x20, 0x40, 0x41, 0x3F, 0x01]),
    ('K', &[0x7F, 0x08, 0x14, 0x22, 0x41]), ('L', &[0x7F, 0x40, 0x40, 0x40, 0x40]),
    ('M', &[0x7F, 0x02, 0x0C, 0x02, 0x7F]), ('N', &[0x7F, 0x04, 0x08, 0x10, 0x7F]),
    ('O', &[0x3E, 0x41, 0x41, 0x41, 0x3E]), ('P', &[0x7F, 0x09, 0x09, 0x09, 0x06]),
    ('Q', &[0x3E, 0x41, 0x51, 0x21, 0x5E]), ('R', &[0x7F, 0x09, 0x19, 0x29, 0x46]),
    ('S', &[0x46, 0x49, 0x49, 0x49, 0x31]), ('T', &[0x01, 0x01, 0x7F, 0x01, 0x01]),
    ('U', &[0x3F, 0x40, 0x40, 0x40, 0x3F]), ('V', &[0x1F, 0x20, 0x40, 0x20, 0x1F]),
    ('W', &[0x3F, 0x40, 0x38, 0x40, 0x3F]), ('X', &[0x63, 0x14, 0x08, 0x14, 0x63]),
    ('Y', &[0x07, 0x08, 0x70, 0x08, 0x07]), ('Z', &[0x61, 0x51, 0x49, 0x45, 0x43]), ('[', &[0x7F, 0x41]),
    ('\\', &[0x01, 0x06, 0x18, 0x60]), (']', &[0x41, 0x7F]), ('^', &[0x02, 0x01, 0x02]),
    ('_', &[0x40, 0x40, 0x40, 0x40]), ('`', &[0x01, 0x02]), ('a', &[0x20, 0x54, 0x54, 0x54, 0x78]),
    ('b', &[0x7F, 0x44, 0x44, 0x44, 0x38]), ('c', &[0x38, 0x44, 0x44, 0x44, 0x28]),
    ('d', &[0x38, 0x44, 0x44, 0x44, 0x7F]), ('e', &[0x38, 0x54, 0x54, 0x54, 0x18]),
    ('f', &[0x04, 0x7E, 0x05, 0x01]), ('g', &[0x98, 0xA4, 0xA4, 0xA4, 0x78]),
    ('h', &[0x7F, 0x04, 0x04, 0x04, 0x78]), ('i', &[0x7D]), ('j', &[0x80, 0x7D]),
    ('k', &[0x7F, 0x10, 0x28, 0x44]), ('l', &[0x7F]), ('m', &[0x7C, 0x04, 0x78, 0x04, 0x78]),
    ('n', &[0x7C, 0x04, 0x04, 0x04, 0x78]), ('o', &[0x38, 0x44, 0x44, 0x44, 0x38]),
    ('p', &[0xFC, 0x24, 0x24, 0x24, 0x18]), ('q', &[0x18, 0x24, 0x24, 0x24, 0xFC]),
    ('r', &[0x7C, 0x08, 0x04, 0x04]), ('s', &[0x48, 0x54, 0x54, 0x54, 0x24]),
    ('t', &[0x04, 0x3F, 0x44, 0x40]), ('u', &[0x3C, 0x40, 0x40, 0x40, 0x7C]),
    ('v', &[0x1C, 0x20, 0x40, 0x20, 0x1C]), ('w', &[0x3C, 0x40, 0x38, 0x40, 0x3C]),
    ('x', &[0x44, 0x28, 0x10, 0x28, 0x44]), ('y', &[0x1C, 0xA0, 0xA0, 0xA0, 0x7C]),
    ('z', &[0x44, 0x64, 0x54, 0x4C, 0x44]), ('{', &[0x08, 0x08, 0x36, 0x41]), ('|', &[0x7F]),
    ('}', &[0x41, 0x36, 0x08, 0x08]), ('~', &[0x08, 0x04, 0x08, 0x04]), ('ı', &[0x7C]), ('·', &[0x08]),
    ('—', &[0x08, 0x08, 0x08, 0x08, 0x08]), ('…', &[0x40, 0x00, 0x40, 0x00, 0x40]),
    ('→', &[0x08, 0x08, 0x2A, 0x1C, 0x08]), ('↑', &[0x04, 0x02, 0x7F, 0x02, 0x04]),
    ('↓', &[0x10, 0x20, 0x7F, 0x20, 0x10]), ('×', &[0x22, 0x14, 0x08, 0x14, 0x22]),
    ('°', &[0x02, 0x05, 0x02]), ('█', &[0x7F, 0x7F, 0x7F, 0x7F]), ('░', &[0x55, 0x2A, 0x55, 0x2A]),
];

/// Letters with a mark: the letter itself, and the mark.
const MARKED: &[(&str, &str, Mark)] = &[
    ("ÇŞçş", "CScs", Mark::Tail),
    ("Ğğ", "Gg", Mark::Breve),
    ("İ", "I", Mark::Dot),
    ("ÄËÏÖÜäëöü", "AEIOUaeou", Mark::Dots),
    ("ÁÉÍÓÚÝáéóúý", "AEIOUYaeouy", Mark::Acute),
    ("ÀÈÌÒÙàèòù", "AEIOUaeou", Mark::Grave),
    ("ÂÊÎÔÛâêôû", "AEIOUaeou", Mark::Hat),
    ("ÃÑÕãñõ", "ANOano", Mark::Tilde),
];

#[derive(Clone, Copy)]
enum Mark {
    Tail,
    Breve,
    Dot,
    Dots,
    Acute,
    Grave,
    Hat,
    Tilde,
}

impl Mark {
    /// Where its dots are, from the middle of the letter and the row the mark
    /// begins at.
    fn dots(self) -> &'static [(i32, i32)] {
        match self {
            Self::Tail => &[(0, 0), (-1, 1), (0, 1)],
            Self::Breve => &[(-2, 0), (2, 0), (-1, 1), (0, 1), (1, 1)],
            Self::Dot => &[(0, 1)],
            Self::Dots => &[(-1, 1), (1, 1)],
            Self::Acute => &[(1, 0), (0, 1)],
            Self::Grave => &[(-1, 0), (0, 1)],
            Self::Hat => &[(0, 0), (-1, 1), (1, 1)],
            Self::Tilde => &[(-1, 0), (1, 0), (-2, 1), (0, 1)],
        }
    }
}

/// Signs that are drawn as a plainer one.
fn plain(c: char) -> char {
    match c {
        '‘' | '’' | '‚' | 'ʼ' => '\'',
        '“' | '”' | '„' => '"',
        '–' | '‐' | '‑' | '−' => '-',
        '―' => '—',
        '•' => '·',
        '\u{a0}' | '\u{202f}' | '\u{2009}' => ' ',
        c => c,
    }
}

fn columns(c: char) -> Option<&'static [u8]> {
    COLUMNS.iter().find(|(k, _)| *k == c).map(|(_, columns)| *columns)
}

/// A letter: its columns, and its mark. None: the font does not have it.
fn glyph(c: char) -> Option<(&'static [u8], Option<Mark>)> {
    let c = plain(c);
    if let Some(columns) = columns(c) {
        return Some((columns, None));
    }
    MARKED.iter().find_map(|(marked, letters, mark)| {
        let at = marked.chars().position(|m| m == c)?;
        Some((columns(letters.chars().nth(at)?)?, Some(*mark)))
    })
}

/// Whether all of a text can be written. What cannot, as Japanese or an emoji,
/// is left to an ordinary font.
pub fn has(text: &str) -> bool {
    text.chars().all(|c| glyph(c).is_some())
}

/// How wide a text is, in pixels.
pub fn width(text: &str) -> i32 {
    let wide = |c| glyph(c).or_else(|| glyph('?')).map_or(0, |(columns, _)| columns.len() as i32 + 1);
    (text.chars().map(wide).sum::<i32>() - 1).max(0)
}

/// A text cut to a width, with three dots where it ends early.
pub fn fit(text: &str, room: i32) -> String {
    if width(text) <= room {
        return text.into();
    }
    let mut cut = text.to_string();
    while cut.pop().is_some() {
        let dotted = format!("{}…", cut.trim_end());
        if width(&dotted) <= room {
            return dotted;
        }
    }
    String::new()
}

/// Write a text, its capitals' top row at `y`. What the font lacks is a `?`.
pub fn write(image: &mut Image, text: &str, mut x: i32, y: i32, colour: Colour) {
    for c in text.chars() {
        let Some((columns, mark)) = glyph(c).or_else(|| glyph('?')) else { continue };
        let wide = columns.len() as i32;
        for (dx, bits) in (0..).zip(columns) {
            for dy in (0..8).filter(|dy| bits >> dy & 1 == 1) {
                image.fill(x + dx, y + dy, 1, 1, colour);
            }
        }
        if let Some(mark) = mark {
            let capital = plain(c).is_uppercase();
            let top = match mark {
                Mark::Tail => HEIGHT,
                _ if capital => -3,
                _ => -1,
            };
            for (dx, dy) in mark.dots() {
                image.fill(x + wide / 2 + dx, y + top + dy, 1, 1, colour);
            }
        }
        x += wide + 1;
    }
}

/// Each of its pixels a few wide.
pub fn write_large(image: &mut Image, text: &str, x: i32, y: i32, size: i32, colour: Colour) {
    let mut small = Image::new(width(text) + 2, HEIGHT + 5);
    write(&mut small, text, 0, 3, colour);
    for sy in 0..small.height {
        for sx in (0..small.width).filter(|sx| small.at(*sx, sy) != 0) {
            image.fill(x + sx * size, y + (sy - 3) * size, size, size, colour);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters() {
        assert!(has("Çığ — Blender · İĞÖŞÜ ğöşüı … ×"));
        assert!(has("Crème brûlée, “señor”, Äpfel"));
        assert!(!has("Видео"));
        assert!(!has("夜"));
        for (marked, letters, _) in MARKED {
            assert_eq!(marked.chars().count(), letters.chars().count(), "{marked}");
        }
    }

    #[test]
    fn cut() {
        assert_eq!(fit("grid.rs", 100), "grid.rs");
        let cut = fit("a long name of a window", 60);
        assert!(cut.ends_with('…') && width(&cut) <= 60 && width(&cut) > 45, "{cut}");
        assert_eq!(fit("word", 2), "");
    }

    #[test]
    fn written() {
        let mut image = Image::new(20, 12);
        write(&mut image, "İ", 2, 3, 0xffffff);
        let on = |x, y| image.at(x, y) != 0;
        assert!(on(3, 1) && !on(3, 2) && on(3, 3) && on(3, 9) && !on(3, 10));
    }
}
