//! What an app has to say, on a card at the top right of the screen; and the
//! sign for a level, as that of the sound, above the dock.

use crate::{font, icon, mix, symbol::{self, Symbol}, theme::{Num, Tone}, Colour, Image, Sheet, Theme};

const HEAD: i32 = 16;
const LINE: i32 = 11;
const TEXT: i32 = 8 + icon::SIZE + 8;
const BUTTON: i32 = 15;
pub const LINES: usize = 4;
pub const BUTTONS: usize = 3;

/// Words in lines no wider than a card has room for.
pub fn lines(theme: &Theme, text: &str) -> Vec<String> {
    wrap(text, theme.n(Num::NoticeWidth) - TEXT - 8, LINES)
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
    pub width: i32,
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
    pub fn new(theme: &Theme, x: i32, y: i32, lines: usize, buttons: usize) -> Self {
        let width = theme.n(Num::NoticeWidth);
        let buttons = buttons.min(BUTTONS);
        let text = 12 + lines.min(LINES) as i32 * LINE;
        let below = if buttons > 0 { BUTTON + 6 } else { 0 };
        Self { x, y, width, height: HEAD + 6 + text.max(icon::SIZE) + 6 + below, buttons }
    }

    /// Left, top, width and height, from the corner of the card.
    fn button(&self, index: usize) -> (i32, i32, i32, i32) {
        let count = self.buttons.max(1) as i32;
        let wide = (self.width - 16 - (count - 1) * 6) / count;
        (8 + index as i32 * (wide + 6), self.height - BUTTON - 6, wide, BUTTON)
    }

    pub fn at(&self, x: f64, y: f64) -> Option<Spot> {
        let (x, y) = ((x - self.x as f64).floor() as i32, (y - self.y as f64).floor() as i32);
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        if y < HEAD && x >= self.width - 20 {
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
            Spot::Card => (self.width / 2, HEAD + 10),
            Spot::Close => (self.width - 10, HEAD / 2),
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

pub fn draw(theme: &Theme, place: &Place, look: &Look) -> Sheet {
    let width = place.width;
    let mut sheet = Sheet::new(theme, width, place.height);
    let (back, ink, dim) = (theme.tone(Tone::CardBack), theme.tone(Tone::CardText), theme.tone(Tone::CardDim));
    let head = theme.tone(Tone::CardHead);
    let image = &mut sheet.image;
    image.fill(0, 0, width, place.height, theme.tone(Tone::CardBorder));
    image.fill(1, 1, width - 2, HEAD - 1, head);
    if look.hover.is_some() {
        image.fill(0, HEAD, width, place.height - HEAD, theme.tone(Tone::Chosen));
    }
    image.fill(1, HEAD, width - 2, place.height - HEAD - 1, back);

    let (tab, on) = if look.urgent { (theme.tone(Tone::Urgent), 0x17141f) } else { (theme.tone(Tone::Tab), theme.on) };
    let name = font::fit(look.app, 120);
    let wide = font::width(&name).max(30);
    image.lean(4, 2, wide + 16, 12, tab);
    for i in 0..3 {
        image.lean(wide + 24 + i * 6, 2, 4 - i, 12, tab);
    }
    let over = on_head(head);
    if look.hover == Some(Spot::Close) {
        image.fill(width - 18, 1, 17, HEAD - 2, mix(head, over, 0.25));
    }
    symbol::draw(image, symbol::CLOSE, width - 13, 4, over);
    image.put(look.icon, 8, HEAD + 6);
    sheet.write(look.app, 13, 5, wide + 2, false, on);
    sheet.write(look.title, TEXT, HEAD + 8, width - TEXT - 8, false, ink);
    for (y, line) in (0..).zip(look.lines.iter().take(LINES)) {
        sheet.write(line, TEXT, HEAD + 20 + y * LINE, width - TEXT - 4, false, dim);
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

/// What can be seen on a card's head, whatever its colour.
fn on_head(head: Colour) -> Colour {
    if crate::bright(head) > 128.0 { 0x17141f } else { 0xffffff }
}

pub const LEVEL: (i32, i32) = (176, 26);

/// How far something is turned up, from 0 to 1; None: it is only on or off.
pub fn level(theme: &Theme, sign: Symbol, value: Option<f32>, off: bool, words: &str) -> Sheet {
    let (w, h) = LEVEL;
    let mut sheet = Sheet::new(theme, w, h);
    let image = &mut sheet.image;
    let head = theme.tone(Tone::CardHead);
    let ink = on_head(head);
    image.fill(0, 0, w, h, head);
    for x in (16..w - 1).step_by(20) {
        image.fill(x, 1, 1, h - 2, theme.tone(Tone::DockStripe));
    }
    image.fill(0, h - 2, w, 2, theme.accent);
    symbol::draw_large(image, sign, 8, 6, 1, ink);
    let Some(value) = value else {
        sheet.write(words, 26, 9, w - 32, false, ink);
        return sheet;
    };
    const BLOCKS: i32 = 20;
    let on = (value.clamp(0.0, 1.0) * BLOCKS as f32).round() as i32;
    let lit = if off { mix(head, ink, 0.4) } else { mix(theme.accent, ink, 0.15) };
    for i in 0..BLOCKS {
        image.fill(26 + i * 6, 8, 4, 9, if i < on { lit } else { mix(head, ink, 0.13) });
    }
    sheet.write(words, 147, 9, 27, true, ink);
    sheet.image.round_all(theme);
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::THEMES;

    #[test]
    fn words_stay_in_their_lines() {
        let theme = &crate::theme::THEMES[0];
        let room = theme.n(Num::NoticeWidth) - TEXT - 8;
        for text in ["", "one", "two\n\nlines", "Merhaba, toplantı on dakika sonra başlıyor, geliyor musun?",
            &"w".repeat(500), &"今日は夜".repeat(60), &"a b ".repeat(300)] {
            let all = lines(theme, text);
            assert!(all.len() <= LINES);
            assert!(all.iter().all(|l| width(l) <= room && !l.is_empty()), "{all:?}");
        }
        assert_eq!(lines(theme, "two\n\nlines"), ["two", "lines"]);
        assert!(lines(theme, &"a b ".repeat(300))[LINES - 1].ends_with('…'));
        assert_eq!(lines(theme, &"w".repeat(30)).concat(), "w".repeat(30));
    }

    #[test]
    fn what_is_drawn_is_what_is_pressed() {
        let icon = icon::draw(icon::Kind::Any);
        for buttons in 0..=BUTTONS {
            let place = Place::new(&crate::theme::THEMES[0], 300, 8, 2, buttons);
            let parts = [Spot::Card, Spot::Close].into_iter().chain((0..buttons).map(Spot::Button));
            for spot in parts {
                let (x, y) = place.middle(spot);
                assert_eq!(place.at(x as f64, y as f64), Some(spot));
            }
            assert_eq!(place.at(299.0, 20.0), None);
            for theme in THEMES.iter() {
                let look = Look {
                    app: "Messages", title: "Title", lines: &["one".into(), "two".into()],
                    buttons: &["Yes", "No", "Later"], icon: &icon, urgent: false, hover: None,
                };
                let sheet = draw(theme, &place, &look);
                assert_eq!((sheet.image.width, sheet.image.height), (place.width, place.height));
                level(theme, symbol::SOUND, Some(0.5), false, "50%");
            }
        }
    }
}
