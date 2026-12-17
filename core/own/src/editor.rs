//! The theme editor, a page of the settings: each change is seen at once on
//! all of the desktop. Lemnis's own themes stay as they are: the first change
//! to one makes a copy that is the user's.

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use lemnis_pixels::{
    ask, bar, dock, font, icon, list, lock, mix, notice, shelf, symbol,
    theme::{self, Edges, Ground, Kind, Part, Prop, Style, What, ORDINARY, PARTS, PIXEL, PROPS},
    Colour, Sheet, Theme,
};
use lemnis_settings as chosen;

use crate::{
    page::{scrolled, Area, Page, Spot},
    window::{Held, Key},
};

// What can be pressed: after those of the rest of the settings.
pub const FIRST: u16 = 40;
/// One of a row's choices: the knob times sixteen, and which.
const ROW: u16 = 40;
const SWATCH: u16 = 41;
const HUE: u16 = 42;
const VIVID: u16 = 43;
const LIGHT: u16 = 44;
const NAME: u16 = 45;
const FORGET: u16 = 46;
const HEX: u16 = 47;
const PART: u16 = 48;
const FONT: u16 = 49;
const PICKED: u16 = 50;
const SLIDE: u16 = 51;
const SEARCH: u16 = 52;
const BACK: u16 = 53;
const PICTURE: u16 = 54;
const NO_PICTURE: u16 = 55;
/// A knob back to how Lemnis's theme has it; from FONTS, a font.
const RESET: u16 = 56;
const UNDO: u16 = 57;
const REDO: u16 = 58;
const COPY: u16 = 59;
const START: u16 = 60;
const PREVIEW: u16 = 61;
const SAMPLE: u16 = 62;

const FONTS: usize = 1000;
const ROLES: [&str; 3] = ["Window titles", "Menus and dock", "In apps"];
const LIST_ROW: i32 = 18;
const PICTURES: [&str; 8] = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "ico", "jxl"];
/// Of the rows' names.
const LABEL: i32 = 92;
const TOP: i32 = 62;
/// Of the swatches beside each other.
const BESIDE: usize = 5;
const SWATCH_HIGH: i32 = 34;
/// What can be looked at that cannot be called up to be changed by.
const SAMPLES: [&str; 6] = ["Window bars", "Dock", "Menu and level", "Notice", "Lock and password", "All apps"];
/// Of what is written on what, and how far apart they must be to be read.
const PAIRS: [(Part, &str, &str, f64); 14] = [
    (Part::Colours, "text", "surface", 4.5),
    (Part::Colours, "dim", "surface", 4.5),
    (Part::Colours, "on-accent", "accent", 4.5),
    (Part::Colours, "accent", "surface", 3.0),
    (Part::Window, "bar-text", "bar-face", 4.5),
    (Part::Window, "bar-text-idle", "bar-face-idle", 3.0),
    (Part::Window, "on-accent", "tab", 3.0),
    (Part::Dock, "dock-text", "dock-back", 4.5),
    (Part::Dock, "dock-dim", "dock-back", 4.5),
    (Part::Dock, "dock-accent", "dock-back", 3.0),
    (Part::Cards, "card-text", "card-back", 4.5),
    (Part::Cards, "card-dim", "card-back", 4.5),
    (Part::Cards, "foot-text", "band", 4.5),
    (Part::Cards, "box-text", "card-head", 4.5),
];

/// How far apart two colours are to be read, from 1 to 21.
fn contrast(a: Colour, b: Colour) -> f64 {
    let light = |c: Colour| {
        let part = |shift: u32| {
            let v = (c >> shift & 255) as f64 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0)
    };
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// A long list, or a sample, shown in place of the part's rows.
enum Picking {
    /// For one of ROLES; all the computer's fonts.
    Font(usize, Vec<String>),
    /// Pictures and folders in a folder.
    Picture(PathBuf, Vec<(String, bool)>),
    /// A theme to take everything from.
    Start(Vec<&'static Theme>),
    Preview(usize),
}

/// One line of a part.
#[derive(Debug, Clone, PartialEq)]
enum Item {
    Knob(usize),
    Font(usize),
    Picture,
    /// Colours beside each other.
    Swatches(Vec<usize>),
}

/// Whether a knob changes anything in a theme as it is.
fn applies(prop: &Prop, theme: &Theme) -> bool {
    match prop.key {
        "radius" => theme.edges == Edges::Round,
        "corner" => !theme.smooth(),
        "fit" | "over" => !theme.picture.is_empty(),
        "spacing" | "weight" => theme.pattern != Ground::Plain,
        "tab-stripes" => theme.style == Style::Cartridge,
        "shadow-offset" | "shadow-soft" | "shadow-colour" => theme.shadow,
        "dock-name" | "dock-stripe" => theme.band(),
        "dock-margin" => !theme.band(),
        // The pixel font comes in one size.
        "title-size" => theme.title_font != PIXEL,
        "font-size" => [theme.title_font, theme.menu_font, theme.text_font].iter().any(|f| *f != PIXEL),
        _ => true,
    }
}

/// The rows of a part; of a theme, those that change something in it.
fn items(part: Part, theme: Option<&Theme>) -> Vec<Item> {
    let mut all = Vec::new();
    if part == Part::Text {
        all.extend((0..ROLES.len()).map(Item::Font));
    }
    let of = |colour: bool| PROPS.iter().enumerate()
        .filter(move |(_, p)| p.part == part && (p.kind == Kind::Colour) == colour && theme.is_none_or(|t| applies(p, t)))
        .map(|(i, _)| i);
    all.extend(of(false).map(Item::Knob));
    if part == Part::Canvas {
        // Above what is only asked of a picture, so that it stays where it is.
        let at = all.iter().position(|i| matches!(i, Item::Knob(n) if PROPS[*n].key == "fit")).unwrap_or(all.len());
        all.insert(at, Item::Picture);
    }
    let colours: Vec<usize> = of(true).collect();
    all.extend(colours.chunks(BESIDE).map(|c| Item::Swatches(c.to_vec())));
    all
}

fn colour_of(theme: &Theme, key: &str) -> Colour {
    PROPS.iter().find(|p| p.key == key).map_or(0, |p| theme.get(p) as Colour)
}

/// Whether a row's buttons go on to a second line.
fn wraps(kind: Kind, width: i32) -> bool {
    let long = |names: &mut dyn Iterator<Item = &str>| names.map(|n| font::width(n) + 17).sum::<i32>();
    let all = match kind {
        Kind::Choice(all) => long(&mut all.iter().map(|(_, n)| *n)),
        Kind::Steps(all) => long(&mut all.iter().map(|(_, n)| *n)),
        _ => 0,
    };
    all > width - LABEL - 14
}

#[derive(Default)]
pub struct Editor {
    part: usize,
    /// Of PROPS, the colour the sliders change.
    colour: Option<usize>,
    /// Changed, but not written yet: the sliders are quicker than the disk.
    pending: Option<Theme>,
    written: Option<Instant>,
    naming: Option<String>,
    hex: Option<String>,
    picking: Option<Picking>,
    searched: String,
    first: usize,
    /// The theme as it was before each change, and after each taken back.
    undo: Vec<Theme>,
    redo: Vec<Theme>,
    /// The pointer is not let go: what it changes is one step.
    dragged: bool,
    pub trouble: String,
}

/// Hue, how much colour, and light: each from 0 to 1.
fn hsl(c: Colour) -> (f64, f64, f64) {
    let [r, g, b] = [c >> 16 & 255, c >> 8 & 255, c & 255].map(|v| v as f64 / 255.0);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let light = (most + least) / 2.0;
    let spread = most - least;
    if spread < 1e-6 {
        return (0.0, 0.0, light);
    }
    let vivid = spread / (1.0 - (2.0 * light - 1.0).abs());
    let hue = match most {
        _ if most == r => ((g - b) / spread).rem_euclid(6.0),
        _ if most == g => (b - r) / spread + 2.0,
        _ => (r - g) / spread + 4.0,
    } / 6.0;
    (hue, vivid.min(1.0), light)
}

fn from_hsl(hue: f64, vivid: f64, light: f64) -> Colour {
    let chroma = (1.0 - (2.0 * light - 1.0).abs()) * vivid;
    let h = hue.rem_euclid(1.0) * 6.0;
    let x = chroma * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = light - chroma / 2.0;
    let v = |c: f64| (((c + m) * 255.0).round().clamp(0.0, 255.0)) as u32;
    v(r) << 16 | v(g) << 8 | v(b)
}

fn font_of(theme: &Theme, role: usize) -> &'static str {
    [theme.title_font, theme.menu_font, theme.text_font][role.min(2)]
}

fn set_font(theme: &mut Theme, role: usize, font: &'static str) {
    match role {
        0 => theme.title_font = font,
        1 => theme.menu_font = font,
        _ => theme.text_font = font,
    }
}

fn font_name(font: &str) -> &str {
    match font {
        PIXEL => "Pixel",
        ORDINARY => "Ordinary",
        name => name,
    }
}

/// Folders and pictures in a folder, folders first; none that are hidden.
fn pictures_in(folder: &Path) -> Vec<(String, bool)> {
    let mut all: Vec<(String, bool)> = std::fs::read_dir(folder).into_iter().flatten().flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let folder = e.path().is_dir();
            let picture = Path::new(&name).extension()
                .is_some_and(|x| PICTURES.contains(&x.to_string_lossy().to_lowercase().as_str()));
            (!name.starts_with('.') && (folder || picture)).then_some((name, folder))
        })
        .collect();
    all.sort_by_key(|(name, folder)| (!folder, name.to_lowercase()));
    all
}

impl Editor {
    /// What is being changed: what is not written yet, else the theme in use.
    fn theme<'a>(&'a self, now: &'a Theme) -> &'a Theme {
        self.pending.as_ref().filter(|p| p.name == now.name || !now.is_own()).unwrap_or(now)
    }

    fn part(&self) -> Part {
        PARTS[self.part].0
    }

    /// The colour the sliders are for: the one chosen, if the part has it,
    /// else the part's first.
    fn colour(&self) -> Option<usize> {
        let part = self.part();
        let of = |i: &usize| PROPS[*i].part == part && PROPS[*i].kind == Kind::Colour;
        // Elsewhere the rows have the room until a colour is pressed.
        self.colour.filter(of).or_else(|| (0..PROPS.len()).find(of).filter(|_| part == Part::Colours))
    }

    /// A name no theme has, after this one.
    fn free(name: &str) -> String {
        let taken = chosen::themes();
        let name = name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
        let name = if name.starts_with("My ") { name.to_string() } else { format!("My {name}") };
        (1..).map(|n| if n == 1 { name.clone() } else { format!("{name} {n}") })
            .find(|n| !taken.iter().any(|t| t.name.eq_ignore_ascii_case(n)))
            .expect("there is always another number")
    }

    /// The theme in use, or a copy of it if it is Lemnis's; and the copy's name.
    fn to_change(&self, now: &Theme) -> (Theme, Option<String>) {
        let base = self.theme(now);
        if base.is_own() {
            return (base.clone(), None);
        }
        let name = Self::free(base.name);
        let mut theme = base.clone();
        theme.name = theme::keep(&name);
        theme.base = base.name;
        (theme, Some(name))
    }

    /// Change the theme in use. Returns the setting to choose, for a copy.
    fn change(&mut self, now: &Theme, change: impl FnOnce(&mut Theme)) -> Option<String> {
        let (mut theme, copied) = self.to_change(now);
        let before = theme.clone();
        change(&mut theme);
        if copied.is_none() && theme == before {
            return None;
        }
        if !self.dragged {
            if self.undo.last().is_some_and(|t| t.name != theme.name) {
                self.undo.clear();
            }
            self.undo.push(before);
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.dragged = true;
        }
        self.pending = Some(theme);
        // A copy is written at once, so that it can be chosen.
        if copied.is_some() || self.written.is_none_or(|t| t.elapsed() > Duration::from_millis(100)) {
            self.write();
        }
        copied
    }

    /// Take back a change, or make one again that was taken back.
    fn step(&mut self, now: &Theme, back: bool) {
        let theme = self.theme(now).clone();
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if from.last().is_none_or(|t| t.name != theme.name) {
            return;
        }
        let Some(other) = from.pop() else { return };
        to.push(theme);
        self.pending = Some(other);
        self.write();
    }

    /// In place of the one of the same name, or as a new one.
    fn write(&mut self) {
        let Some(theme) = &self.pending else { return };
        if let Err(e) = chosen::keep_theme(theme.name, theme) {
            self.trouble = format!("Not kept: {e}");
        }
        self.written = Some(Instant::now());
    }

    /// The sliders are let go: what they say is written.
    pub fn released(&mut self) {
        self.dragged = false;
        if self.pending.is_some() {
            self.write();
        }
    }

    /// The theme in use was read again: what was written is no more pending.
    pub fn heard(&mut self, now: &Theme) {
        let late = self.written.is_none_or(|t| t.elapsed() > Duration::from_millis(400));
        if self.pending.as_ref().is_some_and(|p| *p == *now || late && p.name != now.name) {
            self.pending = None;
        }
    }

    /// Where the rows end: below them the colour's sliders, and the buttons.
    fn bottom(&self, height: i32) -> i32 {
        let picker = if self.colour().is_some() { 86 } else { 0 };
        height - 26 - picker
    }

    pub fn draw(&self, page: &mut Page, now: &Theme, x: i32, width: i32) {
        let theme = self.theme(now).clone();
        if theme.is_own() {
            let name = self.naming.as_deref().unwrap_or(theme.name);
            page.field(name, "", Area::new(x, 10, width - 62, 17), self.naming.is_some(), (NAME, 0));
            page.wide_button("Delete", Area::new(x + width - 56, 11, 56, 16), false, (FORGET, 0));
        } else {
            page.dim(&format!("{} is Lemnis's: a change makes a copy of it", theme.name), x, 15, width);
        }
        let mut at = x;
        for (i, (_, name)) in PARTS.iter().enumerate() {
            let wide = font::width(name) + 10;
            page.wide_button(name, Area::new(at, 34, wide, 16), i == self.part, (PART, i));
            at += wide + 2;
        }
        let line = page.shade(0.18);
        page.fill(Area::new(x, 55, width, 1), line);
        match &self.picking {
            Some(Picking::Preview(which)) => self.draw_sample(page, *which, &theme, x, width),
            Some(picking) => self.draw_list(page, picking, &theme, x, TOP, width),
            None => {
                self.draw_part(page, &theme, x, width);
                self.draw_picker(page, &theme, x, width);
            }
        }
        if !matches!(self.picking, Some(Picking::Font(..) | Picking::Picture(..))) {
            let mut at = x;
            let y = page.height - 21;
            let can = |all: &[Theme]| all.last().is_some_and(|t| t.name == theme.name);
            for (name, what, on) in [("Undo", UNDO, can(&self.undo)), ("Redo", REDO, can(&self.redo))] {
                let wide = font::width(name) + 14;
                page.wide_button("", Area::new(at, y, wide, 16), false, (what, 0));
                let ink = if on { page.theme.text } else { page.shade(0.35) };
                page.sheet.write(name, at + 4, y + 4, wide - 8, true, ink);
                at += wide + 3;
            }
            at += page.button("Save copy", at, y, false, (COPY, 0)) + 3;
            at += page.button("Start from", at, y, matches!(self.picking, Some(Picking::Start(_))), (START, 0)) + 3;
            page.button("Preview", at, y, matches!(self.picking, Some(Picking::Preview(_))), (PREVIEW, 0));
        }
        if !self.trouble.is_empty() {
            page.sheet.write(&self.trouble, x, 2, width, false, page.theme.accent);
        }
    }

    /// How high a row is.
    fn high(item: &Item, width: i32) -> i32 {
        match item {
            Item::Swatches(_) => SWATCH_HIGH,
            Item::Knob(i) if wraps(PROPS[*i].kind, width) => 40,
            _ => 20,
        }
    }

    fn draw_part(&self, page: &mut Page, theme: &Theme, x: i32, width: i32) {
        let all = items(self.part(), Some(theme));
        let end = self.bottom(page.height);
        let origin = theme.origin();
        let first = self.first.min(all.len().saturating_sub(1));
        let mut y = TOP;
        let mut shown = 0;
        for item in &all[first..] {
            let high = Self::high(item, width);
            if y + high > end {
                break;
            }
            shown += 1;
            let room = width - 8;
            match item {
                Item::Knob(i) => self.draw_knob(page, theme, *i, x, y, room),
                Item::Font(role) => {
                    page.dim(ROLES[*role], x, y + 5, LABEL);
                    let font = font_of(theme, *role);
                    let area = Area::new(x + LABEL, y, room - LABEL - 18, 18);
                    page.wide_button("", area, false, (FONT, *role));
                    page.in_font(font, font_name(font), area.x + 6, area.y + 5, area.width - 12, page.theme.text);
                    if font != font_of(origin, *role) {
                        page.symbol_button(symbol::CLOSE, x + room - 15, y + 1, (RESET, FONTS + role));
                    }
                }
                Item::Picture => {
                    page.dim("Picture", x, y + 5, LABEL);
                    let name = Path::new(theme.picture).file_name().map(|n| n.to_string_lossy().into_owned());
                    let shown = name.as_deref().unwrap_or("None");
                    let wide = room - LABEL - 52;
                    page.wide_button("", Area::new(x + LABEL, y, wide, 16), false, (PICTURE, 0));
                    page.written(shown, x + LABEL + 6, y + 4, wide - 12, page.theme.text);
                    page.wide_button("None", Area::new(x + room - 48, y, 48, 16), false, (NO_PICTURE, 0));
                }
                Item::Swatches(colours) => {
                    let wide = (room - 4 * (BESIDE as i32 - 1)) / BESIDE as i32;
                    for (n, i) in colours.iter().enumerate() {
                        self.draw_swatch(page, theme, *i, x + n as i32 * (wide + 4), y + 1, wide);
                    }
                }
            }
            y += high;
        }
        page.bar(Area::new(x + width - 3, TOP, 3, end - TOP), first, shown, all.len());
    }

    fn draw_knob(&self, page: &mut Page, theme: &Theme, i: usize, x: i32, y: i32, room: i32) {
        let prop = &PROPS[i];
        let value = theme.get(prop);
        page.dim(prop.label, x, y + 5, LABEL);
        let end = x + room - 18;
        match prop.kind {
            Kind::Choice(_) | Kind::Steps(_) => {
                let all: Vec<(&str, i64)> = match prop.kind {
                    Kind::Choice(all) => all.iter().enumerate().map(|(n, (_, name))| (*name, n as i64)).collect(),
                    Kind::Steps(all) => all.iter().map(|(v, name)| (*name, *v as i64)).collect(),
                    _ => Vec::new(),
                };
                let (mut at, mut y) = (x + LABEL, y);
                for (n, (name, is)) in all.iter().enumerate() {
                    if at + font::width(name) + 14 > end {
                        (at, y) = (x + LABEL, y + 20);
                    }
                    at += page.button(name, at, y, value == *is, (ROW, i * 16 + n)) + 3;
                }
            }
            Kind::Number(from, to, _, unit) => {
                let area = Area::new(x + LABEL, y, end - x - LABEL - 40, 18);
                page.slider(area, (value - from as i64) as f64 / (to - from).max(1) as f64, (SLIDE, i));
                page.dim(&format!("{value}{unit}"), area.x + area.width + 6, y + 5, 34);
            }
            Kind::Colour => {}
        }
        if !theme.same(prop, theme.origin()) {
            page.symbol_button(symbol::CLOSE, x + room - 15, y + 1, (RESET, i));
        }
    }

    fn draw_swatch(&self, page: &mut Page, theme: &Theme, i: usize, x: i32, y: i32, wide: i32) {
        let prop = &PROPS[i];
        let chosen = self.colour() == Some(i);
        let area = Area::new(x + 2, y + 2, wide - 4, 14);
        let edge = if chosen { page.theme.focus() } else { page.shade(0.5) };
        let out = if chosen { 2 } else { 1 };
        page.fill(Area::new(area.x - out, area.y - out, area.width + 2 * out, area.height + 2 * out), edge);
        page.fill(area, theme.get(prop) as Colour);
        // One that was set by hand is written in the plain ink.
        let set = !theme.same(prop, theme.origin());
        let ink = if chosen || set { page.theme.text } else { page.theme.dim };
        let beside = (wide - font::width(&font::fit(prop.label, wide))).max(0) / 2;
        page.sheet.write(prop.label, x + beside, y + 21, wide, false, ink);
        page.spot(Area::new(area.x, area.y, area.width, 30), (SWATCH, i));
    }

    fn draw_picker(&self, page: &mut Page, theme: &Theme, x: i32, width: i32) {
        let y = self.bottom(page.height);
        let Some(i) = self.colour() else { return };
        let prop = &PROPS[i];
        let colour = theme.get(prop) as Colour;
        let line = page.shade(0.18);
        page.fill(Area::new(x, y + 2, width, 1), line);
        let (hue, vivid, light) = hsl(colour);
        for (n, (name, value, what)) in [("Hue", hue, HUE), ("Colour", vivid, VIVID), ("Light", light, LIGHT)].into_iter().enumerate() {
            let y = y + 7 + n as i32 * 19;
            page.dim(name, x, y + 6, 44);
            page.slider(Area::new(x + 46, y, width - 118, 18), value, (what, 0));
        }
        let hex = self.hex.clone().unwrap_or_else(|| format!("#{colour:06x}"));
        page.field(&hex, "", Area::new(x + width - 62, y + 8, 62, 17), self.hex.is_some(), (HEX, 0));
        if !theme.same(prop, theme.origin()) {
            page.wide_button("Reset", Area::new(x + width - 62, y + 28, 62, 16), false, (RESET, i));
        } else if matches!(prop.what, What::Tone(_)) {
            page.dim("follows", x + width - 58, y + 32, 58);
        }
        page.dim(prop.label, x + width - 62, y + 49, 62);
        // What is hard to read with it, or how well it is read.
        let part = self.part();
        let pair = PAIRS.iter()
            .filter(|(p, ..)| *p == part)
            .map(|(_, a, b, least)| (*a, *b, contrast(colour_of(theme, a), colour_of(theme, b)), *least))
            .filter(|(a, b, ratio, least)| ratio < least || *a == prop.key || *b == prop.key)
            .min_by(|a, b| (a.2 / a.3).total_cmp(&(b.2 / b.3)));
        if let Some((a, b, ratio, least)) = pair {
            let name = |key| PROPS.iter().find(|p| p.key == key).map_or(key, |p| p.label);
            let low = ratio < least;
            let words = format!("{} on {}: {ratio:.1} : 1{}", name(a), name(b), if low { " - hard to read" } else { "" });
            let ink = if low { page.theme.accent } else { page.theme.dim };
            page.sheet.write(&words, x, y + 68, width, false, ink);
        }
    }

    /// A surface drawn as the theme being made has it.
    fn draw_sample(&self, page: &mut Page, which: usize, theme: &Theme, x: i32, width: i32) {
        page.wide_button("Back", Area::new(x, TOP, 46, 18), false, (BACK, 0));
        page.wide_button("<", Area::new(x + 52, TOP, 22, 18), false, (SAMPLE, 0));
        page.wide_button(">", Area::new(x + width - 22, TOP, 22, 18), false, (SAMPLE, 1));
        page.sheet.write(SAMPLES[which], x + 80, TOP + 6, width - 108, true, page.theme.text);
        let (top, high) = (TOP + 26, page.height - TOP - 26 - 26);
        let (dark, light) = (theme.ground, mix(theme.ground, theme.ground2, 0.5));
        page.fill(Area::new(x, top, width, high), dark);
        page.fill(Area::new(x, top + high / 2, width, high - high / 2), light);
        let theme = theme.clone().kept();
        let icon = icon::draw(icon::Kind::Any);
        // Each sheet in the middle across, one below the other.
        let mut y = top + 8;
        let mut place = |page: &mut Page, sheet: Sheet| {
            let (w, h) = (sheet.image.width, sheet.image.height);
            if y + h > top + high || w > width {
                return;
            }
            let at = x + (width - w) / 2;
            page.sheet.image.put(&sheet.image, at, y);
            page.sheet.words.extend(sheet.words.into_iter().map(|mut word| {
                (word.x, word.y) = (word.x + at, word.y + y);
                word
            }));
            y += h + 8;
        };
        match which {
            0 => {
                for (title, used) in [("The window in use", true), ("Another window", false)] {
                    let (image, _) = bar::draw(theme, &bar::Look {
                        width: width - 40, title, ordinary: None, in_use: used, filled: false, hover: None,
                    });
                    let mut sheet = Sheet::new(theme, image.width, image.height);
                    sheet.image = image;
                    place(page, sheet);
                }
            }
            1 => {
                let tiles = vec![dock::Tile { icon: &icon, open: true, in_use: true }; 3];
                let signs = [dock::Sign { symbol: symbol::SOUND, bright: false, count: 2, icon: None, bars: None }];
                let at = dock::Place::new(theme, (width, high), 3, 1);
                place(page, dock::draw(theme, &at, &dock::Look {
                    tiles: &tiles, signs: &signs, hover: Some(dock::Spot::App(0)), name: "The window in use",
                    time: "14:32", date: "16 Dec",
                }));
            }
            2 => {
                let rows: Vec<list::Row> = ["Sleep", "Restart", "Shut down"].iter()
                    .map(|t| list::Row { symbol: Some(symbol::POWER), text: (*t).into(), note: String::new() })
                    .collect();
                let at = list::Place::sized(theme, 160, rows.len());
                place(page, list::draw(theme, &at, &list::Look { title: "Computer", rows: &rows, chosen: Some(1), about: "Enter: choose" }));
                place(page, notice::level(theme, symbol::SOUND, Some(0.6), false, "60%"));
            }
            3 => {
                for urgent in [false, true] {
                    let at = notice::Place::new(theme, 0, 0, 2, 2);
                    place(page, notice::draw(theme, &at, &notice::Look {
                        app: "Mail", title: "A letter came", lines: &["Its first line, and".into(), "the one after it.".into()],
                        buttons: &["Open", "Later"], icon: &icon, urgent, hover: None,
                    }));
                }
            }
            4 => {
                place(page, lock::draw(theme, &lock::Look { time: "14:32", date: "Wed 16 Dec", user: "someone", typed: 4, checking: false, about: "" }));
                place(page, ask::draw(theme, &ask::Look { wanted: &["Change the time of the computer".into()], user: "someone", typed: 3, checking: false, wrong: "" }));
            }
            _ => {
                let at = shelf::Place::new((width, high + 20));
                let cards = vec![shelf::Card { name: "App", icon: &icon, colour: 0x3f8fd8, kept: false }; 7];
                place(page, shelf::draw(theme, &at, &shelf::Look {
                    cards: &cards, chosen: Some(2), searched: "", count: 7, about: "Enter: open", above: false, below: true,
                }));
            }
        }
    }

    fn list_rows(&self, height: i32) -> usize {
        ((height - 62 - 24 - 26) / LIST_ROW).max(1) as usize
    }

    fn shown_fonts<'a>(&self, all: &'a [String]) -> Vec<&'a str> {
        let searched = self.searched.to_lowercase();
        let named = all.iter().map(String::as_str).filter(|f| f.to_lowercase().contains(&searched));
        let first: &[&str] = if searched.is_empty() { &[PIXEL, ORDINARY] } else { &[] };
        first.iter().copied().chain(named).collect()
    }

    fn draw_list(&self, page: &mut Page, picking: &Picking, theme: &Theme, x: i32, y: i32, width: i32) {
        page.wide_button("Back", Area::new(x, y, 50, 18), false, (BACK, 0));
        let shown = self.list_rows(page.height);
        let top = y + 24;
        match picking {
            Picking::Font(role, all) => {
                page.field(&self.searched, "Search fonts", Area::new(x + 56, y, width - 56, 18), true, (SEARCH, 0));
                let fonts = self.shown_fonts(all);
                let now = font_of(theme, *role);
                for (row, font) in fonts.iter().enumerate().skip(self.first).take(shown) {
                    let area = Area::new(x, top + (row - self.first) as i32 * LIST_ROW, width - 8, LIST_ROW);
                    page.row(area, *font == now, (PICKED, row));
                    let font = theme::keep(font);
                    page.in_font(font, font_name(font), x + 8, area.y + 5, width - 20, page.theme.text);
                }
                page.bar(Area::new(x + width - 4, top, 3, shown as i32 * LIST_ROW), self.first, shown, fonts.len());
            }
            Picking::Picture(folder, all) => {
                page.written(&folder.to_string_lossy(), x + 58, y + 5, width - 58, page.theme.dim);
                let up = folder.parent().is_some();
                let rows = up as usize + all.len();
                for row in (self.first..rows).take(shown) {
                    let area = Area::new(x, top + (row - self.first) as i32 * LIST_ROW, width - 8, LIST_ROW);
                    page.row(area, false, (PICKED, row));
                    let (name, folder) = if up && row == 0 { ("..".into(), true) } else { all[row - up as usize].clone() };
                    let name = if folder { format!("{name}/") } else { name };
                    let ink = if folder { page.theme.dim } else { page.theme.text };
                    page.written(&name, x + 8, area.y + 5, width - 20, ink);
                }
                page.bar(Area::new(x + width - 4, top, 3, shown as i32 * LIST_ROW), self.first, shown, rows);
            }
            Picking::Start(all) => {
                page.dim("Take everything from:", x + 58, y + 5, width - 58);
                for (row, from) in all.iter().enumerate().skip(self.first).take(shown) {
                    let area = Area::new(x, top + (row - self.first) as i32 * LIST_ROW, width - 8, LIST_ROW);
                    page.row(area, false, (PICKED, row));
                    for (n, colour) in [from.ground, from.surface, from.accent, from.text].into_iter().enumerate() {
                        page.fill(Area::new(x + 8 + n as i32 * 9, area.y + 5, 8, 8), colour);
                    }
                    page.written(from.name, x + 50, area.y + 5, width - 60, page.theme.text);
                }
                page.bar(Area::new(x + width - 4, top, 3, shown as i32 * LIST_ROW), self.first, shown, all.len());
            }
            Picking::Preview(_) => {}
        }
    }

    pub fn wheel(&mut self, now: &Theme, steps: f64, height: i32) {
        match &self.picking {
            Some(Picking::Preview(_)) => {}
            Some(picking) => {
                let all = match picking {
                    Picking::Font(_, all) => self.shown_fonts(all).len(),
                    Picking::Picture(folder, all) => all.len() + folder.parent().is_some() as usize,
                    Picking::Start(all) => all.len(),
                    Picking::Preview(_) => 0,
                };
                self.first = scrolled(self.first, steps, self.list_rows(height), all);
            }
            None => {
                // As far as that the last of them is in sight.
                let all = items(self.part(), Some(self.theme(now)));
                let mut room = self.bottom(height) - TOP;
                let shown = all.iter().rev().take_while(|item| {
                    room -= Self::high(item, 400);
                    room >= 0
                }).count();
                self.first = scrolled(self.first, steps, shown.max(1), all.len());
            }
        }
    }

    /// Pressed or dragged. Returns the theme to choose, if there is a new one.
    pub fn press(&mut self, now: &Theme, spot: Spot, along: f64) -> Option<String> {
        self.trouble.clear();
        let (what, i) = spot;
        if what != NAME {
            self.name_done(now);
        }
        if what != HEX {
            self.hex = None;
        }
        let at = self.colour();
        let colour = at.map_or(0, |at| self.theme(now).get(&PROPS[at]) as Colour);
        let (hue, vivid, light) = hsl(colour);
        let paint = |editor: &mut Self, to: Colour| {
            let prop = &PROPS[at?];
            editor.change(now, |t| t.set(prop, to as i64))
        };
        match what {
            PART => {
                self.part = i.min(PARTS.len() - 1);
                self.picking = None;
                self.first = 0;
                None
            }
            ROW => {
                let prop = PROPS.get(i / 16)?;
                let value = match prop.kind {
                    Kind::Steps(all) => all.get(i % 16)?.0 as i64,
                    _ => (i % 16) as i64,
                };
                self.change(now, |t| t.set(prop, value))
            }
            SLIDE => {
                let prop = PROPS.get(i)?;
                let Kind::Number(from, to, step, _) = prop.kind else { return None };
                let value = from + (along * (to - from) as f64 / step as f64).round() as i32 * step;
                self.change(now, |t| t.set(prop, value as i64))
            }
            RESET if i >= FONTS => {
                let role = i - FONTS;
                let font = font_of(self.theme(now).origin(), role);
                self.change(now, |t| set_font(t, role, font))
            }
            RESET => {
                let prop = PROPS.get(i)?;
                let origin = self.theme(now).origin();
                self.change(now, |t| t.take(prop, origin))
            }
            SWATCH => {
                self.colour = Some(i);
                None
            }
            HUE => paint(self, from_hsl(along, vivid, light)),
            VIVID => paint(self, from_hsl(hue, along, light)),
            LIGHT => paint(self, from_hsl(hue, vivid, along)),
            UNDO | REDO => {
                self.step(now, what == UNDO);
                None
            }
            COPY => {
                let theme = self.theme(now);
                let name = Self::free(theme.name);
                let mut copy = theme.clone();
                copy.name = theme::keep(&name);
                if !theme.is_own() {
                    copy.base = theme.name;
                }
                self.pending = Some(copy);
                self.write();
                Some(name)
            }
            START => {
                self.picking = Some(Picking::Start(chosen::themes()));
                self.first = 0;
                None
            }
            PREVIEW => {
                self.picking = match self.picking {
                    Some(Picking::Preview(_)) => None,
                    _ => Some(Picking::Preview(0)),
                };
                None
            }
            SAMPLE => {
                if let Some(Picking::Preview(which)) = &mut self.picking {
                    *which = (*which + if i == 0 { SAMPLES.len() - 1 } else { 1 }) % SAMPLES.len();
                }
                None
            }
            FONT => {
                self.picking = Some(Picking::Font(i, lemnis_words::families()));
                self.searched.clear();
                self.first = 0;
                None
            }
            PICTURE => {
                let now_in = Path::new(self.theme(now).picture).parent().filter(|p| p.is_dir()).map(Path::to_path_buf);
                let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/".into());
                let pictures = [home.join("Pictures"), home.join("Resimler")].into_iter().find(|p| p.is_dir());
                self.open_folder(now_in.or(pictures).unwrap_or(home));
                None
            }
            NO_PICTURE => self.change(now, |t| t.picture = ""),
            BACK => {
                self.picking = None;
                self.first = 0;
                None
            }
            PICKED => self.picked(now, i),
            NAME => {
                self.naming.get_or_insert_with(|| now.name.to_string());
                None
            }
            HEX => {
                self.hex.get_or_insert_with(|| format!("#{colour:06x}"));
                None
            }
            FORGET => {
                if let Err(e) = chosen::forget_theme(now.name) {
                    self.trouble = format!("Not deleted: {e}");
                }
                self.pending = None;
                Some(self.theme(now).origin().name.into())
            }
            _ => None,
        }
    }

    fn open_folder(&mut self, folder: PathBuf) {
        let all = pictures_in(&folder);
        self.picking = Some(Picking::Picture(folder, all));
        self.first = 0;
    }

    fn picked(&mut self, now: &Theme, row: usize) -> Option<String> {
        match self.picking.as_ref()? {
            Picking::Font(role, all) => {
                let (role, font) = (*role, theme::keep(self.shown_fonts(all).get(row)?));
                self.picking = None;
                self.first = 0;
                self.change(now, |t| set_font(t, role, font))
            }
            Picking::Picture(folder, all) => {
                let up = folder.parent().map(Path::to_path_buf);
                let (path, is_folder) = match &up {
                    Some(up) if row == 0 => (up.clone(), true),
                    _ => {
                        let (name, is_folder) = all.get(row - up.is_some() as usize)?;
                        (folder.join(name), *is_folder)
                    }
                };
                if is_folder {
                    self.open_folder(path);
                    return None;
                }
                self.picking = None;
                self.first = 0;
                let path = theme::keep(&path.to_string_lossy());
                self.change(now, |t| t.picture = path)
            }
            Picking::Start(all) => {
                let from = *all.get(row)?;
                self.picking = None;
                self.first = 0;
                self.change(now, |t| {
                    let (name, base) = (t.name, from.origin().name);
                    *t = from.clone();
                    (t.name, t.base) = (name, base);
                })
            }
            Picking::Preview(_) => None,
        }
    }

    /// Text that was pasted, into what is being written.
    pub fn pasted(&mut self, text: &str) {
        let text = text.trim().lines().next().unwrap_or_default();
        if let Some(name) = &mut self.naming {
            let room = 40 - name.chars().count().min(40);
            name.extend(text.chars().filter(|c| !c.is_control()).take(room));
        } else if let Some(hex) = &mut self.hex {
            let digits: String = text.chars().filter(char::is_ascii_hexdigit).take(6).collect();
            *hex = format!("#{}", digits.to_ascii_lowercase());
        } else if matches!(self.picking, Some(Picking::Font(..))) {
            self.searched.extend(text.chars().filter(|c| !c.is_control()).take(40));
            self.first = 0;
        }
    }

    pub fn is_writing(&self) -> bool {
        self.naming.is_some() || self.hex.is_some() || matches!(self.picking, Some(Picking::Font(..)))
    }

    fn name_done(&mut self, now: &Theme) -> Option<String> {
        let name = self.naming.take()?;
        let name = name.trim();
        if name == now.name {
            return None;
        }
        let taken = chosen::themes().iter().any(|t| t.name.eq_ignore_ascii_case(name));
        if name.is_empty() || name.contains([']', '[']) || taken {
            self.trouble = "That name cannot be, or is taken".into();
            return None;
        }
        let mut theme = self.theme(now).clone();
        if theme.base.is_empty() {
            theme.base = theme.origin().name;
        }
        theme.name = theme::keep(name);
        if let Err(e) = chosen::keep_theme(now.name, &theme) {
            self.trouble = format!("Not kept: {e}");
            return None;
        }
        self.pending = None;
        self.undo.clear();
        self.redo.clear();
        Some(name.into())
    }

    /// Returns the theme to choose, if there is a new one.
    pub fn typed(&mut self, now: &Theme, key: Key, held: Held) -> Option<String> {
        // Keys held with Ctrl are not letters of what is written.
        if held.ctrl && self.is_writing() {
            return None;
        }
        if let Some(name) = &mut self.naming {
            match key {
                Key::Letter(c) if name.chars().count() < 40 => name.push(c),
                Key::Back => drop(name.pop()),
                Key::Escape => self.naming = None,
                Key::Enter => return self.name_done(now),
                _ => {}
            }
            return None;
        }
        if let Some(hex) = self.hex.as_mut() {
            match key {
                Key::Letter(c) if c.is_ascii_hexdigit() && hex.len() < 7 => hex.push(c.to_ascii_lowercase()),
                Key::Back if hex.len() > 1 => drop(hex.pop()),
                Key::Escape => self.hex = None,
                Key::Enter => {
                    let value = u32::from_str_radix(hex.trim_start_matches('#'), 16).ok().filter(|_| hex.len() == 7);
                    self.hex = None;
                    match (value, self.colour()) {
                        (Some(value), Some(at)) => {
                            let copied = self.change(now, |t| t.set(&PROPS[at], value as i64));
                            self.released();
                            return copied;
                        }
                        _ => self.trouble = "Six letters of 0-9 and a-f, as #3f8fd8".into(),
                    }
                }
                _ => {}
            }
            return None;
        }
        if let Some(Picking::Font(..)) = &self.picking {
            match key {
                Key::Letter(c) if self.searched.chars().count() < 40 => self.searched.push(c),
                Key::Back => drop(self.searched.pop()),
                Key::Escape => self.picking = None,
                Key::Enter => return self.picked(now, 0),
                _ => {}
            }
            self.first = 0;
            return None;
        }
        match key {
            Key::Letter('z' | 'Z') if held.ctrl => self.step(now, !held.shift),
            Key::Letter('y') if held.ctrl => self.step(now, false),
            Key::Escape => self.picking = None,
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_there_and_back() {
        for c in [0x000000, 0xffffff, 0xd8232e, 0x3f8fd8, 0x6fdcae, 0x808080, 0x14121c] {
            let (h, s, l) = hsl(c);
            let back = from_hsl(h, s, l);
            for shift in [0, 8, 16] {
                assert!(((c >> shift & 255) as i32 - (back >> shift & 255) as i32).abs() <= 1, "{c:06x} {back:06x}");
            }
        }
    }

    #[test]
    fn every_knob_has_a_row() {
        let mut shown = Vec::new();
        for (part, _) in PARTS {
            for item in items(part, None) {
                match item {
                    Item::Knob(i) => shown.push(i),
                    Item::Swatches(all) => shown.extend(all),
                    _ => {}
                }
            }
        }
        shown.sort_unstable();
        assert_eq!(shown, (0..PROPS.len()).collect::<Vec<_>>());
        assert!(PROPS.iter().all(|p| !matches!(p.kind, Kind::Choice(all) if all.len() > 16)));
        for (_, a, b, _) in PAIRS {
            assert!(PROPS.iter().any(|p| p.key == a) && PROPS.iter().any(|p| p.key == b), "{a} {b}");
        }
    }

    #[test]
    fn black_on_white_is_the_furthest_apart() {
        assert!((contrast(0x000000, 0xffffff) - 21.0).abs() < 0.01);
        assert!((contrast(0x777777, 0x777777) - 1.0).abs() < 0.01);
    }
}
