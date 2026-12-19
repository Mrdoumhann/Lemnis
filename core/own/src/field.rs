//! Where one writes a line: a mark where the next letter goes, what is chosen
//! with the mouse or the keys, copying, cutting, pasting, undoing.

use std::ops::Range;

use crate::{
    page::{measure, Area, Page, Spot},
    window::{Held, Key},
};

/// What became of a key.
#[derive(Debug, PartialEq)]
pub enum Done {
    /// Nothing to do with the field.
    Not,
    /// Used: it may look otherwise now.
    Used,
    Enter,
    Escape,
    /// To the clipboard.
    Copy(String),
    /// From the clipboard: ask for it, then `paste`.
    Paste,
}

#[derive(Debug, Clone, Default)]
pub struct Field {
    pub text: String,
    /// Where the next letter goes, in bytes.
    cursor: usize,
    /// The other end of what is chosen.
    anchor: Option<usize>,
    undo: Vec<(String, usize)>,
    redo: Vec<(String, usize)>,
    /// The first letter shown, when it does not all fit.
    first: usize,
    /// Of the room for words, as it was drawn last.
    room: i32,
    font: &'static str,
    size: i32,
    /// A password: shown as stars, and not copied.
    pub secret: bool,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Field {
    /// With all of it chosen, as an address to write anew.
    /// For a password.
    pub fn secret() -> Self {
        Self { secret: true, ..Self::default() }
    }

    pub fn new(text: &str) -> Self {
        let mut field = Self { text: text.into(), ..Self::default() };
        field.choose(0..text.len());
        field
    }

    /// Something of it chosen: the name of a file without its ending.
    pub fn choose(&mut self, range: Range<usize>) {
        let (start, end) = (range.start.min(self.text.len()), range.end.min(self.text.len()));
        self.anchor = (start != end).then_some(start);
        self.cursor = end;
    }

    pub fn chosen(&self) -> Range<usize> {
        let other = self.anchor.unwrap_or(self.cursor);
        self.cursor.min(other)..self.cursor.max(other)
    }

    fn keep(&mut self) {
        if self.undo.last().is_none_or(|(t, _)| *t != self.text) {
            self.undo.push((self.text.clone(), self.cursor));
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
    }

    /// In place of what is chosen.
    pub fn put(&mut self, text: &str) {
        let text: String = text.lines().next().unwrap_or_default().chars().filter(|c| !c.is_control()).collect();
        self.keep();
        let chosen = self.chosen();
        self.text.replace_range(chosen.clone(), &text);
        self.cursor = chosen.start + text.len();
        self.anchor = None;
    }

    pub fn paste(&mut self, text: &str) {
        self.put(text);
    }

    fn before(&self, at: usize) -> usize {
        self.text[..at].char_indices().next_back().map_or(0, |(i, _)| i)
    }

    fn after(&self, at: usize) -> usize {
        self.text[at..].chars().next().map_or(at, |c| at + c.len_utf8())
    }

    /// The start of this word or the one before.
    fn word_before(&self, at: usize) -> usize {
        let chars: Vec<(usize, char)> = self.text[..at].char_indices().collect();
        let mut i = chars.len();
        while i > 0 && !is_word(chars[i - 1].1) {
            i -= 1;
        }
        while i > 0 && is_word(chars[i - 1].1) {
            i -= 1;
        }
        chars.get(i).map_or(at, |(b, _)| *b).min(at)
    }

    fn word_after(&self, at: usize) -> usize {
        let mut chars = self.text[at..].char_indices().peekable();
        while chars.next_if(|(_, c)| !is_word(*c)).is_some() {}
        while chars.next_if(|(_, c)| is_word(*c)).is_some() {}
        chars.peek().map_or(self.text.len(), |(i, _)| at + i)
    }

    fn go(&mut self, to: usize, choosing: bool) {
        if choosing {
            self.anchor.get_or_insert(self.cursor);
        } else {
            self.anchor = None;
        }
        self.cursor = to;
        if self.anchor == Some(self.cursor) {
            self.anchor = None;
        }
    }

    pub fn typed(&mut self, key: Key, held: Held) -> Done {
        let chosen = self.chosen();
        let some = !chosen.is_empty();
        match key {
            Key::Letter('c' | 'x' | 'C' | 'X') if held.ctrl && self.secret => return Done::Used,
            Key::Letter(c) if held.ctrl => match c.to_ascii_lowercase() {
                'a' => self.choose(0..self.text.len()),
                'c' if some => return Done::Copy(self.text[chosen].into()),
                'x' if some => {
                    let cut = self.text[chosen].to_string();
                    self.put("");
                    return Done::Copy(cut);
                }
                'v' => return Done::Paste,
                'z' if held.shift => self.again(),
                'z' => self.back(),
                'y' => self.again(),
                _ => return Done::Not,
            },
            Key::Letter(c) => self.put(&c.to_string()),
            Key::Back if some => self.put(""),
            Key::Delete if some => self.put(""),
            Key::Back => {
                let from = if held.ctrl { self.word_before(self.cursor) } else { self.before(self.cursor) };
                self.choose(from..self.cursor);
                self.put("");
            }
            Key::Delete => {
                let to = if held.ctrl { self.word_after(self.cursor) } else { self.after(self.cursor) };
                self.choose(self.cursor..to);
                self.put("");
            }
            Key::Left if some && !held.shift => self.go(chosen.start, false),
            Key::Right if some && !held.shift => self.go(chosen.end, false),
            Key::Left => {
                let to = if held.ctrl { self.word_before(self.cursor) } else { self.before(self.cursor) };
                self.go(to, held.shift);
            }
            Key::Right => {
                let to = if held.ctrl { self.word_after(self.cursor) } else { self.after(self.cursor) };
                self.go(to, held.shift);
            }
            Key::Home | Key::Up => self.go(0, held.shift),
            Key::End | Key::Down => self.go(self.text.len(), held.shift),
            Key::Enter => return Done::Enter,
            Key::Escape => return Done::Escape,
            _ => return Done::Not,
        }
        Done::Used
    }

    fn back(&mut self) {
        if let Some((text, cursor)) = self.undo.pop() {
            self.redo.push((std::mem::replace(&mut self.text, text), self.cursor));
            self.cursor = cursor.min(self.text.len());
            self.anchor = None;
        }
    }

    fn again(&mut self) {
        if let Some((text, cursor)) = self.redo.pop() {
            self.undo.push((std::mem::replace(&mut self.text, text), self.cursor));
            self.cursor = cursor.min(self.text.len());
            self.anchor = None;
        }
    }

    /// The letter nearest to a place, so far from the left of the words.
    fn at(&self, x: f64) -> usize {
        let shown = &self.text[self.first.min(self.text.len())..];
        let mut best = (self.first, f64::MAX);
        for (i, _) in shown.char_indices().chain([(shown.len(), ' ')]) {
            let far = (measure(self.font, self.size, &shown[..i]) - x).abs();
            if far < best.1 {
                best = (self.first + i, far);
            }
        }
        best.0
    }

    /// Pressed so far along it; twice, a word; with Shift, from where it was.
    pub fn press(&mut self, along: f64, double: bool, held: Held) {
        let at = self.at(along * (self.room + 10) as f64 - 5.0);
        if double {
            let start = if self.text[..at].chars().next_back().is_some_and(is_word) { self.word_before(at) } else { at };
            let end = self.word_after(start).max(at);
            let end = self.text[start..end].char_indices().find(|(_, c)| !is_word(*c)).map_or(end, |(i, _)| start + i);
            self.choose(start..end.max(start));
        } else {
            self.go(at, held.shift);
        }
    }

    /// Dragged to so far along it: chosen from where it was pressed.
    pub fn drag(&mut self, along: f64) {
        let at = self.at(along * (self.room + 10) as f64 - 5.0);
        self.go(at, true);
    }

    pub fn draw(&mut self, page: &mut Page, area: Area, used: bool, hint: &str, spot: Spot) {
        if self.secret {
            // As stars, one for each letter, the mark where it is.
            let stars = |at: usize| self.text[..at.min(self.text.len())].chars().count();
            let mut shown = Field {
                text: "*".repeat(stars(self.text.len())), cursor: stars(self.cursor), anchor: self.anchor.map(stars),
                ..Field::default()
            };
            shown.draw(page, area, used, hint, spot);
            self.room = shown.room;
            return;
        }
        let theme = page.theme;
        (self.font, self.size) = (theme.text_font, theme.font_size);
        let edge = if used { theme.focus() } else { page.shade(0.4) };
        let inside = page.shade(0.03);
        let r = (area.height as f64 / 2.0).min(6.0);
        let image = &mut page.sheet.image;
        image.round_box(area.x as f64, area.y as f64, area.width as f64, area.height as f64, r, edge);
        image.round_box(area.x as f64 + 1.0, area.y as f64 + 1.0, area.width as f64 - 2.0, area.height as f64 - 2.0, r - 1.0, inside);
        page.spot(area, spot);
        self.room = area.width - 10;
        let (x, y) = (area.x + 5, area.y + (area.height - lemnis_pixels::font::HEIGHT) / 2);
        if self.text.is_empty() && !used {
            page.dim(hint, x, y, self.room);
            return;
        }
        // So that the mark is in view: from it, back as far as there is room.
        self.first = self.first.min(self.cursor).min(self.text.len());
        while self.first < self.cursor && measure(self.font, self.size, &self.text[self.first..self.cursor]) > (self.room - 2) as f64 {
            self.first = self.after(self.first);
        }
        let shown = self.text[self.first..].to_string();
        let left = |at: usize| x + measure(self.font, self.size, &shown[..at.saturating_sub(self.first).min(shown.len())]).round() as i32;
        let chosen = self.chosen();
        if used && !chosen.is_empty() {
            let (from, to) = (left(chosen.start.max(self.first)), left(chosen.end).min(x + self.room));
            page.fill(Area::new(from, y - 2, (to - from).max(1), 11), lemnis_pixels::mix(theme.surface, theme.accent, 0.35));
        }
        page.written(&shown, x, y, self.room, theme.text);
        if used {
            page.fill(Area::new(left(self.cursor).min(x + self.room), y - 2, 1, 11), theme.text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Held = Held { ctrl: false, shift: false, alt: false };
    const CTRL: Held = Held { ctrl: true, shift: false, alt: false };
    const SHIFT: Held = Held { ctrl: false, shift: true, alt: false };

    fn keys(field: &mut Field, keys: &[(Key, Held)]) {
        for (key, held) in keys {
            field.typed(*key, *held);
        }
    }

    #[test]
    fn written_chosen_copied_undone() {
        let mut field = Field::new("/home/ö/Pictures");
        field.typed(Key::Letter('x'), NONE);
        assert_eq!(field.text, "x", "all of it was chosen");
        field.typed(Key::Letter('z'), CTRL);
        assert_eq!(field.text, "/home/ö/Pictures");
        field.typed(Key::Letter('z'), Held { shift: true, ..CTRL });
        assert_eq!(field.text, "x");
        field.typed(Key::Letter('z'), CTRL);

        field.choose(17..17);
        keys(&mut field, &[(Key::Left, CTRL), (Key::Left, SHIFT), (Key::Left, NONE), (Key::Left, CTRL)]);
        assert_eq!(field.cursor, 6, "word by word, past ö");
        keys(&mut field, &[(Key::Right, SHIFT), (Key::Right, SHIFT)]);
        assert_eq!(field.typed(Key::Letter('c'), CTRL), Done::Copy("ö/".into()));
        assert_eq!(field.typed(Key::Letter('x'), CTRL), Done::Copy("ö/".into()));
        assert_eq!(field.text, "/home/Pictures");
        field.paste("ü/\nignored");
        assert_eq!(field.text, "/home/ü/Pictures");
        keys(&mut field, &[(Key::End, NONE), (Key::Back, CTRL)]);
        assert_eq!(field.text, "/home/ü/");
        keys(&mut field, &[(Key::Home, NONE), (Key::Delete, NONE), (Key::Delete, CTRL)]);
        assert_eq!(field.text, "/ü/");
        assert_eq!(field.typed(Key::Letter('c'), CTRL), Done::Not, "nothing chosen to copy");
        assert_eq!(field.typed(Key::Letter('v'), CTRL), Done::Paste);
    }
}
