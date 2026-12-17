//! The list of notes, and one note written on: each a window of its own.

use std::{
    collections::HashMap,
    ffi::OsString,
    path::PathBuf,
    process::{Child, Command},
    time::{Duration, Instant},
};

use lemnis_pixels::{font, mix, props::Tone, symbol, theme::{ORDINARY, PIXEL}, Colour, Theme};
use lemnis_settings as chosen;

use crate::{
    note_store::{self as store, Note, MOST, SIZES},
    page::{measure, scrolled, Area, Page, Spot},
    window::{App, Button, Held, Key, Press, Want, TEXT},
};

/// Of a note, as the theme has its six.
fn hue(theme: &Theme, note: &Note) -> Colour {
    use Tone::*;
    theme.tone([Note0, Note1, Note2, Note3, Note4, Note5][note.colour()])
}

fn theme() -> &'static Theme {
    chosen::theme(&chosen::Settings::read().get("theme"))
}

/// Of a note's ground in a theme.
fn ground(theme: &Theme, note: &Note) -> Colour {
    mix(theme.surface, hue(theme, note), 0.16)
}

fn words_font(theme: &Theme) -> &'static str {
    if theme.text_font == PIXEL { ORDINARY } else { theme.text_font }
}

// ---- the list ------------------------------------------------------------

const OPEN: u16 = 1;
const NEW: u16 = 2;
const BIN: u16 = 3;
const CARD: i32 = 44;

pub struct List {
    theme: &'static Theme,
    folder: PathBuf,
    all: Vec<Note>,
    searched: String,
    first: usize,
    shown: usize,
    /// Its bin was pressed once.
    doomed: Option<String>,
    /// Those in a window of their own: one each, so that none writes over
    /// the other.
    open: HashMap<String, Child>,
}

impl List {
    pub fn new() -> Self {
        let folder = store::folder();
        let all = store::all(&folder);
        Self { theme: theme(), folder, all, searched: String::new(), first: 0, shown: 1, doomed: None, open: HashMap::new() }
    }

    fn found(&self) -> Vec<&Note> {
        let wanted = self.searched.to_lowercase();
        self.all.iter().filter(|n| n.text().to_lowercase().contains(&wanted)).collect()
    }

    fn open(&mut self, id: &str) {
        if self.open.get_mut(id).is_some_and(|c| matches!(c.try_wait(), Ok(None))) {
            return;
        }
        let program = std::env::current_exe().unwrap_or_else(|_| "lemnis-own".into());
        match Command::new(program).args(["note", id]).spawn() {
            Ok(child) => drop(self.open.insert(id.into(), child)),
            Err(e) => eprintln!("lemnis-own: the note is not opened: {e}"),
        }
    }
}

impl App for List {
    fn id(&self) -> &'static str {
        "lemnis-notes"
    }

    fn title(&self) -> String {
        "Notes".into()
    }

    fn size(&self) -> ((i32, i32), (i32, i32)) {
        ((260, 340), (200, 160))
    }

    fn draw(&mut self, page: &mut Page) {
        page.theme = self.theme;
        page.fill(Area::new(0, 0, page.width, page.height), self.theme.surface);
        let width = page.width - 16;
        page.field(&self.searched, "Search", Area::new(8, 8, width - 52, 17), true, (0, 0));
        page.wide_button("New", Area::new(8 + width - 46, 9, 46, 16), false, (NEW, 0));
        self.shown = ((page.height - 34) / (CARD + 4)).max(1) as usize;
        let font = words_font(self.theme);
        let found = self.found();
        if found.is_empty() {
            page.dim("No notes here yet.", 10, 42, width);
        }
        for (row, note) in found.iter().enumerate().skip(self.first).take(self.shown) {
            let area = Area::new(8, 32 + (row - self.first) as i32 * (CARD + 4), width, CARD);
            let back = ground(self.theme, note);
            let over = page.over(area);
            page.fill(area, if over { mix(back, self.theme.text, 0.07) } else { back });
            page.fill(Area::new(area.x, area.y, 3, area.height), hue(self.theme, note));
            let mut lines = note.text().lines().filter(|l| !l.trim().is_empty());
            for (n, ink) in [self.theme.text, self.theme.dim, self.theme.dim].into_iter().enumerate() {
                if let Some(line) = lines.next() {
                    page.in_font(font, line, area.x + 9, area.y + 6 + n as i32 * 12, area.width - 32, ink);
                }
            }
            page.spot(area, (OPEN, row));
            let bin = Area::new(area.x + area.width - 20, area.y + 4, 16, 14);
            let doomed = self.doomed.as_deref() == Some(&note.id);
            if doomed {
                page.fill(bin, self.theme.accent);
            }
            if over || doomed {
                page.symbol(symbol::CLOSE, bin, if doomed { self.theme.on } else { self.theme.dim });
                page.spot(bin, (BIN, row));
            }
        }
        page.bar(Area::new(page.width - 5, 32, 3, self.shown as i32 * (CARD + 4)), self.first, self.shown, found.len());
    }

    fn press(&mut self, press: Press) {
        // The second of two is not another: not two new notes, nor a note
        // gone because it was pressed twice at once.
        if press.button != Button::Left || press.double {
            return;
        }
        let (what, row) = press.spot;
        let id = self.found().get(row).map(|n| n.id.clone());
        let doomed = self.doomed.take();
        match what {
            NEW => {
                let note = Note::new();
                match store::write(&self.folder, &note) {
                    Ok(()) => self.open(&note.id),
                    Err(e) => eprintln!("lemnis-own: no new note: {e}"),
                }
                self.all = store::all(&self.folder);
            }
            OPEN => drop(id.map(|id| self.open(&id))),
            // Pressed twice, so that none goes by a slip.
            BIN if doomed.is_some() && doomed == id => {
                if let Some(Err(e)) = id.and_then(|id| store::file(&self.folder, &id)).map(|f| crate::work::trash(&f)) {
                    eprintln!("lemnis-own: not deleted: {e}");
                }
                self.all = store::all(&self.folder);
            }
            BIN => self.doomed = id,
            _ => {}
        }
    }

    fn typed(&mut self, key: Key, held: Held) {
        match key {
            Key::Letter(c) if !held.ctrl => self.searched.push(c),
            Key::Back => drop(self.searched.pop()),
            Key::Escape => self.searched.clear(),
            _ => return,
        }
        self.first = 0;
    }

    fn wheel(&mut self, steps: f64, _: (i32, i32), _: Held) {
        self.first = scrolled(self.first, steps, self.shown, self.found().len());
    }

    fn heard(&mut self) -> bool {
        // Those closed are waited for.
        self.open.retain(|_, c| matches!(c.try_wait(), Ok(None)));
        let (theme, all) = (theme(), store::all(&self.folder));
        let new = !std::ptr::eq(theme, self.theme) || all != self.all;
        (self.theme, self.all) = (theme, all);
        new
    }

    fn every(&self) -> Option<Duration> {
        Some(Duration::from_secs(1))
    }
}

// ---- one note ------------------------------------------------------------

const PAGE: u16 = 1;
const COLOUR: u16 = 2;
const SMALLER: u16 = 3;
const LARGER: u16 = 4;
const PAD: i32 = 8;
const TOP: i32 = 24;

pub struct Sheet {
    theme: &'static Theme,
    folder: PathBuf,
    note: Note,
    /// Where the next letter goes, in bytes, and the other end of what is
    /// chosen.
    cursor: usize,
    anchor: Option<usize>,
    /// Lines as they were drawn: from and to, in bytes.
    lines: Vec<(usize, usize)>,
    first: usize,
    shown: usize,
    /// Keep where one writes in sight.
    follow: bool,
    undo: Vec<(Note, usize)>,
    redo: Vec<(Note, usize)>,
    /// Changed, and not yet written.
    since: Option<Instant>,
    wants: Vec<Want>,
}

/// How large the words are, in hundredths of the usual, and a line of them.
fn sized(theme: &Theme, note: &Note) -> (i32, i32) {
    let size = note.size() as i32 * 100 / store::SIZE as i32;
    (size, (11 * size * theme.font_size / 10_000).max(8))
}

/// The text broken into lines no wider than `room`, at spaces where it can be.
fn wrap(text: &str, room: f64, width: impl Fn(&str) -> f64) -> Vec<(usize, usize)> {
    let mut lines = Vec::new();
    let mut start = 0;
    for line in text.split('\n') {
        let end = start + line.len();
        let mut from = start;
        while width(&text[from..end]) > room {
            let mut fits = from;
            for (i, _) in text[from..end].char_indices().skip(1) {
                if width(&text[from..from + i]) > room {
                    break;
                }
                fits = from + i;
            }
            // At least one letter, however narrow.
            let fits = if fits == from { from + text[from..].chars().next().map_or(1, char::len_utf8) } else { fits };
            let at = text[from..fits].rfind(' ').map_or(fits, |i| from + i + 1);
            lines.push((from, at));
            from = at;
        }
        lines.push((from, end));
        start = end + 1;
    }
    lines
}

/// What a new line begins with, after one in a list.
fn goes_on(line: &str) -> (usize, String) {
    let indent = line.len() - line.trim_start_matches(' ').len();
    let rest = &line[indent..];
    let (mark, next) = ["• ", "☐ ", "☑ "].iter().find(|m| rest.starts_with(**m))
        .map(|m| (m.len(), if *m == "☑ " { "☐ ".to_string() } else { m.to_string() }))
        .or_else(|| {
            let (number, _) = rest.split_once(". ")?;
            let n: u32 = number.parse().ok().filter(|_| number.len() <= 3)?;
            Some((number.len() + 2, format!("{}. ", n + 1)))
        })
        .unwrap_or((0, String::new()));
    (indent + mark, " ".repeat(indent) + &next)
}

impl Sheet {
    pub fn new(args: Vec<OsString>) -> Self {
        let folder = store::folder();
        let note = args.first().and_then(|id| store::read(&folder, id.to_str()?)).unwrap_or_else(Note::new);
        let cursor = note.text().len();
        Self {
            theme: theme(), folder, note, cursor, anchor: None, lines: vec![(0, 0)], first: 0, shown: 1,
            follow: true, undo: Vec::new(), redo: Vec::new(), since: None, wants: Vec::new(),
        }
    }

    fn chosen(&self) -> (usize, usize) {
        let other = self.anchor.unwrap_or(self.cursor);
        (self.cursor.min(other), self.cursor.max(other))
    }

    fn keep(&mut self) {
        // Letters of one word are taken back together.
        let worded = self.note.text()[..self.cursor].ends_with(|c: char| c.is_alphanumeric()) && self.since.is_some();
        if !worded || self.undo.is_empty() {
            self.undo.push((self.note.clone(), self.cursor));
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
    }

    fn replace(&mut self, from: usize, to: usize, with: &str) {
        if self.note.text().len() - (to - from) + with.len() > MOST {
            return;
        }
        self.note.replace(from, to, with);
        self.cursor = from + with.len();
        self.anchor = None;
        self.changed();
    }

    fn put(&mut self, text: &str) {
        let (from, to) = self.chosen();
        self.keep();
        self.replace(from, to, text);
    }

    fn changed(&mut self) {
        self.since.get_or_insert_with(Instant::now);
        self.follow = true;
    }

    fn save(&mut self) {
        if self.since.take().is_some() {
            if let Err(e) = store::write(&self.folder, &self.note) {
                eprintln!("lemnis-own: the note is not written: {e}");
                self.since = Some(Instant::now());
            }
        }
    }

    fn go(&mut self, to: usize, choosing: bool) {
        self.anchor = choosing.then_some(self.anchor.unwrap_or(self.cursor)).filter(|a| *a != to);
        self.cursor = to;
        self.follow = true;
    }

    fn line(&self) -> usize {
        self.lines.iter().rposition(|(from, _)| *from <= self.cursor).unwrap_or(0)
    }

    fn width(&self, text: &str) -> f64 {
        measure(words_font(self.theme), sized(self.theme, &self.note).0 * self.theme.font_size / 100, text)
    }

    /// The place in a line nearest to so far along it.
    fn nearest(&self, line: usize, x: f64) -> usize {
        let (from, to) = self.lines[line.min(self.lines.len() - 1)];
        let text = &self.note.text()[from..to];
        let places = text.char_indices().map(|(i, _)| i).chain([text.len()]);
        let best = places.map(|i| (i, (self.width(&text[..i]) - x).abs())).min_by(|a, b| a.1.total_cmp(&b.1));
        from + best.map_or(0, |(i, _)| i)
    }

    fn point(&self, (x, y): (i32, i32)) -> usize {
        let high = sized(self.theme, &self.note).1;
        let line = self.first as i32 + (y - TOP).div_euclid(high);
        self.nearest(line.max(0) as usize, (x - PAD) as f64)
    }

    fn step(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if let Some((note, cursor)) = from.pop() {
            to.push((std::mem::replace(&mut self.note, note), self.cursor));
            self.cursor = cursor.min(self.note.text().len());
            self.anchor = None;
            self.changed();
        }
    }

    /// A box at the start of the line pressed is ticked, or not.
    fn tick(&mut self, at: usize) -> bool {
        let text = self.note.text();
        let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
        let boxed = start + text[start..].len() - text[start..].trim_start_matches(' ').len();
        let Some(mark) = text[boxed..].chars().next().filter(|c| matches!(c, '☐' | '☑')) else { return false };
        if at > boxed + mark.len_utf8() {
            return false;
        }
        let (to, cursor) = (if mark == '☐' { "☑" } else { "☐" }, self.cursor);
        self.keep();
        self.replace(boxed, boxed + mark.len_utf8(), to);
        self.cursor = cursor;
        true
    }
}

impl Drop for Sheet {
    fn drop(&mut self) {
        self.save();
    }
}

impl App for Sheet {
    fn id(&self) -> &'static str {
        "lemnis-notes"
    }

    fn title(&self) -> String {
        let first = self.note.text().lines().find(|l| !l.trim().is_empty()).unwrap_or("Note");
        first.chars().take(32).collect()
    }

    fn size(&self) -> ((i32, i32), (i32, i32)) {
        ((220, 200), (140, 90))
    }

    fn draw(&mut self, page: &mut Page) {
        page.theme = self.theme;
        let back = ground(self.theme, &self.note);
        page.fill(Area::new(0, 0, page.width, page.height), back);
        let swatch = Area::new(PAD, 6, 14, 12);
        page.fill(swatch, hue(self.theme, &self.note));
        page.spot(swatch, (COLOUR, 0));
        page.button("A-", page.width - 52, 4, false, (SMALLER, 0));
        page.button("A+", page.width - 26, 4, false, (LARGER, 0));
        page.fill(Area::new(0, TOP - 3, page.width, 1), mix(back, hue(self.theme, &self.note), 0.4));

        let (size, high) = sized(self.theme, &self.note);
        let room = page.width - 2 * PAD;
        let lines = wrap(self.note.text(), room as f64, |t| self.width(t));
        self.lines = lines;
        self.shown = ((page.height - TOP) / high).max(1) as usize;
        let here = self.line();
        if std::mem::take(&mut self.follow) {
            self.first = self.first.min(here).max((here + 1).saturating_sub(self.shown));
        }
        self.first = self.first.min(self.lines.len().saturating_sub(1));
        let (from, to) = self.chosen();
        let font = words_font(self.theme);
        for (row, (a, b)) in self.lines.clone().into_iter().enumerate().skip(self.first).take(self.shown) {
            let y = TOP + (row - self.first) as i32 * high;
            if from < to && from <= b && to > a {
                let left = self.width(&self.note.text()[a..from.clamp(a, b)]) as i32;
                let right = self.width(&self.note.text()[a..to.clamp(a, b)]) as i32 + if to > b { 4 } else { 0 };
                page.fill(Area::new(PAD + left, y, right - left, high), mix(back, self.theme.accent, 0.3));
            }
            let was = std::mem::replace(&mut page.sheet.font, font);
            let text = self.note.text()[a..b].to_string();
            page.sheet.write_sized(&text, PAD, y + (high - font::HEIGHT) / 2, room + PAD, false, self.theme.text, size);
            page.sheet.font = was;
            if row == here {
                let x = PAD + self.width(&self.note.text()[a..self.cursor.clamp(a, b)]) as i32;
                page.fill(Area::new(x, y + 1, 1, high - 2), self.theme.text);
            }
        }
        page.spot(Area::new(0, TOP, page.width, page.height - TOP), (PAGE, 0));
        page.bar(Area::new(page.width - 4, TOP, 3, self.shown as i32 * high), self.first, self.shown, self.lines.len());
    }

    fn press(&mut self, press: Press) {
        if press.button != Button::Left {
            return;
        }
        match press.spot.0 {
            COLOUR => {
                self.note.set_colour(self.note.colour() + 1);
                self.changed();
            }
            SMALLER | LARGER => {
                let at = SIZES.iter().position(|s| *s == self.note.size()).unwrap_or(3);
                let to = if press.spot.0 == LARGER { at + 1 } else { at.saturating_sub(1) };
                self.note.set_size(SIZES[to.min(SIZES.len() - 1)]);
                self.changed();
            }
            PAGE => {
                let at = self.point(press.at);
                if !press.held.shift && self.tick(at) {
                    return;
                }
                if press.double {
                    let text = self.note.text();
                    let word = |c: char| c.is_alphanumeric();
                    let start = text[..at].rfind(|c| !word(c)).map_or(0, |i| i + text[i..].chars().next().map_or(1, char::len_utf8));
                    let end = text[at..].find(|c| !word(c)).map_or(text.len(), |i| at + i);
                    (self.anchor, self.cursor) = (Some(start), end);
                } else {
                    self.go(at, press.held.shift);
                }
            }
            _ => {}
        }
    }

    fn drag(&mut self, spot: Spot, along: f64, by: (f64, f64)) {
        // Sideways from where it was pressed; a line for each line's height.
        if spot.0 != PAGE || self.anchor.is_none() && by.0.abs() + by.1.abs() < 4.0 {
            return;
        }
        let high = sized(self.theme, &self.note).1;
        let start = self.anchor.unwrap_or(self.cursor);
        let from_line = self.lines.iter().rposition(|(a, _)| *a <= start).unwrap_or(0) as i32;
        let line = from_line + (by.1 / high as f64).round() as i32;
        let room = self.lines.len() as i32 - 1;
        let x = self.width(&self.note.text()[self.lines[from_line as usize].0..start]) + by.0;
        let _ = along;
        let to = self.nearest(line.clamp(0, room) as usize, x);
        self.anchor = Some(start);
        self.cursor = to;
    }

    fn typed(&mut self, key: Key, held: Held) {
        let (from, to) = self.chosen();
        let text = self.note.text();
        let before = text[..self.cursor].chars().next_back().map_or(0, char::len_utf8);
        let after = text[self.cursor..].chars().next().map_or(0, char::len_utf8);
        let here = self.line();
        match key {
            Key::Letter(c) if held.ctrl => match c.to_ascii_lowercase() {
                'a' => (self.anchor, self.cursor) = (Some(0), text.len()),
                'c' | 'x' if from < to => {
                    let chosen = text[from..to].to_string();
                    self.wants.push(Want::Copy(TEXT.iter().map(|k| (*k, chosen.clone().into_bytes())).collect()));
                    if c.to_ascii_lowercase() == 'x' {
                        self.put("");
                    }
                }
                'v' => self.wants.push(Want::Paste),
                'z' => self.step(!held.shift),
                'y' => self.step(false),
                _ => {}
            },
            Key::Letter(c) => self.put(c.encode_utf8(&mut [0; 4])),
            Key::Enter => {
                let start = text[..from].rfind('\n').map_or(0, |i| i + 1);
                let line = &text[start..from];
                let (mark, next) = goes_on(line);
                // A list ends at an item with nothing in it.
                if mark > 0 && line.len() == mark && !line.trim().is_empty() {
                    self.keep();
                    self.replace(start, to, "");
                } else {
                    self.put(&format!("\n{next}"));
                }
            }
            Key::Tab => self.put("    "),
            Key::Back if from < to => self.put(""),
            Key::Delete if from < to => self.put(""),
            Key::Back if before > 0 => {
                self.keep();
                self.replace(self.cursor - before, self.cursor, "");
            }
            Key::Delete if after > 0 => {
                self.keep();
                self.replace(self.cursor, self.cursor + after, "");
            }
            Key::Left => self.go(self.cursor - before, held.shift),
            Key::Right => self.go(self.cursor + after, held.shift),
            Key::Up | Key::Down | Key::PageUp | Key::PageDown => {
                let far = match key {
                    Key::Up => -1,
                    Key::Down => 1,
                    Key::PageUp => -(self.shown as i32),
                    _ => self.shown as i32,
                };
                let x = self.width(&text[self.lines[here].0..self.cursor]);
                let line = (here as i32 + far).clamp(0, self.lines.len() as i32 - 1) as usize;
                self.go(self.nearest(line, x), held.shift);
            }
            Key::Home => self.go(if held.ctrl { 0 } else { self.lines[here].0 }, held.shift),
            Key::End => self.go(if held.ctrl { text.len() } else { self.lines[here].1 }, held.shift),
            _ => {}
        }
    }

    fn wheel(&mut self, steps: f64, _: (i32, i32), _: Held) {
        self.first = scrolled(self.first, steps, self.shown, self.lines.len());
    }

    fn takes(&self) -> (&'static [&'static str], bool) {
        (TEXT, false)
    }

    fn given(&mut self, _: &'static str, data: Vec<u8>, _: Option<(i32, i32)>) {
        let text = String::from_utf8_lossy(&data).replace("\r\n", "\n");
        self.put(&text);
    }

    fn wants(&mut self) -> Vec<Want> {
        std::mem::take(&mut self.wants)
    }

    fn heard(&mut self) -> bool {
        let mut new = false;
        if self.since.is_some_and(|t| t.elapsed() > Duration::from_millis(500)) {
            self.save();
        }
        let theme = theme();
        if !std::ptr::eq(theme, self.theme) {
            (self.theme, new) = (theme, true);
        }
        new
    }

    fn every(&self) -> Option<Duration> {
        Some(Duration::from_millis(500))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_break_at_spaces_and_lists_go_on() {
        let width = |t: &str| t.chars().count() as f64;
        let text = "one two three\n\nfourfivesix";
        let lines: Vec<&str> = wrap(text, 8.0, width).into_iter().map(|(a, b)| &text[a..b]).collect();
        assert_eq!(lines, ["one two ", "three", "", "fourfive", "six"]);
        assert_eq!(goes_on("  • milk"), (6, "  • ".into()));
        assert_eq!(goes_on("☑ done"), (4, "☐ ".into()));
        assert_eq!(goes_on("9. nine"), (3, "10. ".into()));
        assert_eq!(goes_on("plain"), (0, "".into()));
    }
}
