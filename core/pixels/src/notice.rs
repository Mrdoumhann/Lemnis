//! What an app has to say, on a card at the top right of the screen; and the
//! sign for a level, as that of the sound, above the dock.

use crate::{dock, font, icon, mix, symbol::{self, Symbol}, theme::Style, theme::CHOSEN, Colour, Image, Sheet, Theme};

pub const WIDTH: i32 = 220;
const HEAD: i32 = 16;
const LINE: i32 = 11;
const TEXT: i32 = 8 + icon::SIZE + 8;
const BUTTON: i32 = 15;
pub const LINES: usize = 4;
pub const BUTTONS: usize = 3;
const URGENT: Colour = 0xf5a83a;

/// Words in lines no wider than a card has room for.
pub fn lines(text: &str) -> Vec<String> {
    wrap(text, WIDTH - TEXT - 8, LINES)
}

/// What the pixel font cannot write is left to another: about as wide as this.
fn width(text: &str) -> i32 {
    text.chars().map(|c| {
        let c = c.to_string();
        if font::has(&c) { font::width(&c) + 1 } else { 9 }
    }).sum()
}

fn wrap(text: &str, room: i32, most: usize) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let mut now = String::new();
        for word in line.split_whitespace() {
            let longer = if now.is_empty() { word.to_string() } else { format!("{now} {word}") };
            if width(&longer) <= room {
                now = longer;
                continue;
            }
            if !now.is_empty() {
                all.push(std::mem::take(&mut now));
            }
            // A word too long for any line is cut where the line ends.
            for c in word.chars() {
                now.push(c);
                if width(&now) > room {
                    now.pop();
                    all.push(std::mem::take(&mut now));
                    now.push(c);
                }
            }
            if all.len() > most {
                break;
            }
        }
        all.push(now);
        if all.len() > most {
            break;
        }
    }
    if all.len() > most {
        all.truncate(most);
        if let Some(last) = all.last_mut() {
            while width(last) + width("…") > room && last.pop().is_some() {}
            last.push('…');
        }
    }
    all
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub height: i32,
    buttons: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Spot {
    Card,
    Close,
    Button(usize),
}

impl Place {
    pub fn new(x: i32, y: i32, lines: usize, buttons: usize) -> Self {
        let buttons = buttons.min(BUTTONS);
        let text = 12 + lines.min(LINES) as i32 * LINE;
        let below = if buttons > 0 { BUTTON + 6 } else { 0 };
        Self { x, y, height: HEAD + 6 + text.max(icon::SIZE) + 6 + below, buttons }
    }

    /// Left, top, width and height, from the corner of the card.
    fn button(&self, index: usize) -> (i32, i32, i32, i32) {
        let count = self.buttons.max(1) as i32;
        let wide = (WIDTH - 16 - (count - 1) * 6) / count;
        (8 + index as i32 * (wide + 6), self.height - BUTTON - 6, wide, BUTTON)
    }

    pub fn at(&self, x: f64, y: f64) -> Option<Spot> {
        let (x, y) = ((x - self.x as f64).floor() as i32, (y - self.y as f64).floor() as i32);
        if x < 0 || y < 0 || x >= WIDTH || y >= self.height {
            return None;
        }
        if y < HEAD && x >= WIDTH - 20 {
            return Some(Spot::Close);
        }
        let on = |i: &usize| {
            let (bx, by, w, h) = self.button(*i);
            x >= bx && y >= by && x < bx + w && y < by + h
        };
        Some((0..self.buttons).find(on).map_or(Spot::Card, Spot::Button))
    }

    /// The middle of a part, on the screen.
    pub fn middle(&self, spot: Spot) -> (i32, i32) {
        let (x, y) = match spot {
            Spot::Card => (WIDTH / 2, HEAD + 10),
            Spot::Close => (WIDTH - 10, HEAD / 2),
            Spot::Button(i) => {
                let (x, y, w, h) = self.button(i);
                (x + w / 2, y + h / 2)
            }
        };
        (self.x + x, self.y + y)
    }
}

pub struct Look<'a> {
    /// Who says it.
    pub app: &'a str,
    pub title: &'a str,
    pub lines: &'a [String],
    pub buttons: &'a [&'a str],
    pub icon: &'a Image,
    pub urgent: bool,
    pub hover: Option<Spot>,
}

const DARK: Colour = 0x16161f;

/// The ground of what is read on, its ink, and a fainter one.
fn paper(theme: &Theme) -> (Colour, Colour, Colour) {
    let dark = !theme.light || theme.style == Style::Classic;
    if dark { (DARK, 0xf2f0f7, 0xa9a6b8) } else { (0xfbfafc, 0x17141f, 0x5d5870) }
}

pub fn draw(theme: &Theme, place: &Place, look: &Look) -> Sheet {
    let mut sheet = Sheet::new(theme, WIDTH, place.height);
    let (back, ink, dim) = paper(theme);
    let image = &mut sheet.image;
    image.fill(0, 0, WIDTH, place.height, dock::BLACK);
    // On a dark ground, black is no edge.
    let dark = back == DARK;
    if dark {
        image.fill(0, 0, WIDTH, place.height, 0x4a4858);
        image.fill(1, 1, WIDTH - 2, HEAD - 1, dock::BLACK);
    }
    if look.hover.is_some() {
        image.fill(0, HEAD, WIDTH, place.height - HEAD, CHOSEN);
    }
    image.fill(1, HEAD, WIDTH - 2, place.height - HEAD - 1, back);

    let (tab, on) = if look.urgent { (URGENT, 0x17141f) } else { (theme.accent, theme.on) };
    let name = font::fit(look.app, 120);
    let wide = font::width(&name).max(30);
    image.lean(4, 2, wide + 16, 12, tab);
    for i in 0..3 {
        image.lean(wide + 24 + i * 6, 2, 4 - i, 12, tab);
    }
    if look.hover == Some(Spot::Close) {
        image.fill(WIDTH - 18, 1, 17, HEAD - 2, 0x4a4858);
    }
    symbol::draw(image, symbol::CLOSE, WIDTH - 13, 4, 0xffffff);
    image.put(look.icon, 8, HEAD + 6);
    sheet.write(look.app, 13, 5, wide + 2, false, on);
    sheet.write(look.title, TEXT, HEAD + 8, WIDTH - TEXT - 8, false, ink);
    for (y, line) in (0..).zip(look.lines.iter().take(LINES)) {
        sheet.write(line, TEXT, HEAD + 20 + y * LINE, WIDTH - TEXT - 4, false, dim);
    }
    for (i, words) in look.buttons.iter().enumerate().take(place.buttons) {
        let (x, y, w, h) = place.button(i);
        let over = look.hover == Some(Spot::Button(i));
        let (ground, ink) = if over { (theme.accent, theme.on) } else { (mix(back, ink, 0.12), ink) };
        sheet.image.fill(x, y, w, h, mix(back, ink, 0.45));
        sheet.image.fill(x + 1, y + 1, w - 2, h - 2, ground);
        sheet.write(words, x + 4, y + 4, w - 8, true, ink);
    }
    sheet.image.round_all(theme);
    sheet
}

pub const LEVEL: (i32, i32) = (176, 26);

/// How far something is turned up, from 0 to 1; None: it is only on or off.
pub fn level(theme: &Theme, sign: Symbol, value: Option<f32>, off: bool, words: &str) -> Sheet {
    let (w, h) = LEVEL;
    let mut sheet = Sheet::new(theme, w, h);
    let image = &mut sheet.image;
    image.fill(0, 0, w, h, dock::BLACK);
    for x in (16..w - 1).step_by(20) {
        image.fill(x, 1, 1, h - 2, 0x1f1f2b);
    }
    image.fill(0, h - 2, w, 2, theme.accent);
    symbol::draw_large(image, sign, 8, 6, 1, 0xffffff);
    let Some(value) = value else {
        sheet.write(words, 26, 9, w - 32, false, 0xffffff);
        return sheet;
    };
    const BLOCKS: i32 = 20;
    let on = (value.clamp(0.0, 1.0) * BLOCKS as f32).round() as i32;
    let lit = if off { 0x6b687a } else { mix(theme.accent, 0xffffff, 0.15) };
    for i in 0..BLOCKS {
        image.fill(26 + i * 6, 8, 4, 9, if i < on { lit } else { 0x2c2b3a });
    }
    sheet.write(words, 147, 9, 27, true, 0xffffff);
    sheet.image.round_all(theme);
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::THEMES;

    #[test]
    fn words_stay_in_their_lines() {
        let room = WIDTH - TEXT - 8;
        for text in ["", "one", "two\n\nlines", "Merhaba, toplantı on dakika sonra başlıyor, geliyor musun?",
            &"w".repeat(500), &"今日は夜".repeat(60), &"a b ".repeat(300)] {
            let all = lines(text);
            assert!(all.len() <= LINES);
            assert!(all.iter().all(|l| width(l) <= room && !l.is_empty()), "{all:?}");
        }
        assert_eq!(lines("two\n\nlines"), ["two", "lines"]);
        assert!(lines(&"a b ".repeat(300))[LINES - 1].ends_with('…'));
        assert_eq!(lines(&"w".repeat(30)).concat(), "w".repeat(30));
    }

    #[test]
    fn what_is_drawn_is_what_is_pressed() {
        let icon = icon::draw(icon::Kind::Any);
        for buttons in 0..=BUTTONS {
            let place = Place::new(300, 8, 2, buttons);
            let parts = [Spot::Card, Spot::Close].into_iter().chain((0..buttons).map(Spot::Button));
            for spot in parts {
                let (x, y) = place.middle(spot);
                assert_eq!(place.at(x as f64, y as f64), Some(spot));
            }
            assert_eq!(place.at(299.0, 20.0), None);
            for theme in &THEMES {
                let look = Look {
                    app: "Messages", title: "Title", lines: &["one".into(), "two".into()],
                    buttons: &["Yes", "No", "Later"], icon: &icon, urgent: false, hover: None,
                };
                let sheet = draw(theme, &place, &look);
                assert_eq!((sheet.image.width, sheet.image.height), (WIDTH, place.height));
                level(theme, symbol::SOUND, Some(0.5), false, "50%");
            }
        }
    }
}
