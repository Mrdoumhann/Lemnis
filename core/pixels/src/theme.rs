//! The looks to choose from: a few colours, and how frames are made of them.
//! Lemnis's own are in themes.txt, written as the user's are.

use std::sync::{LazyLock, Mutex};

pub use crate::props::{Kind, Num, Part, Prop, Tone, What, AUTO, PARTS, PROPS};
use crate::{bright, mix, props::{NUMS, NUM_DEFAULTS, TONES}, Colour};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Style {
    /// A plain bar with a line under it.
    Line,
    /// Raised and sunk edges, the light from the top left.
    Classic,
    /// The whole bar in a colour, outlines in ink.
    Console,
    /// The title on a leaning tab with lines of speed.
    Cartridge,
}

/// How the window in use is told from the others, beside its colour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mark {
    /// Lines beside the title.
    Lines,
    Filled,
    /// A line around it with a square on each corner.
    Handles,
    /// Only its colours.
    Nothing,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ground {
    Plain,
    Dots,
    Crosses,
    Lines,
    /// Squares of the two colours, as a board.
    Board,
    /// Lines leaning from the bottom left.
    Slants,
    /// Signs falling down the canvas, of the pattern's colour.
    Rain,
}

/// From the canvas colour to its second one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Blend {
    None,
    Down,
    Across,
    /// From the top left to the bottom right.
    Corner,
}

/// How the edges of things are drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Edges {
    /// In Lemnis's pixels, corners a step or two in.
    Pixel,
    /// Smooth, square corners.
    Sharp,
    /// Smooth, round corners.
    Round,
}

/// How a picture behind the canvas meets the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fit {
    /// All of the screen, some of the picture cut away.
    Fill,
    /// All of the picture, the canvas colour around it.
    Whole,
    /// As large as it is, in the middle.
    Middle,
}

/// Of the fonts: written in Lemnis's pixels.
pub const PIXEL: &str = "";
/// The computer's ordinary font, whichever it is.
pub const ORDINARY: &str = "Sans";

#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub name: &'static str,
    pub style: Style,
    pub mark: Mark,
    pub pattern: Ground,
    /// Of the canvas pattern: 1, 2 or 4 times as far apart as at first.
    pub spacing: i32,
    /// How thick its marks are, 1 to 3.
    pub weight: i32,
    pub blend: Blend,
    /// A picture behind the canvas, if any: where it is.
    pub picture: &'static str,
    pub fit: Fit,
    /// The pattern on the picture too.
    pub over: bool,
    /// Fonts by their family's name; PIXEL for Lemnis's own.
    pub title_font: &'static str,
    /// Of menus, the dock and the labels of apps.
    pub menu_font: &'static str,
    /// Of what is written in apps: names of files, fields.
    pub text_font: &'static str,
    /// Of ordinary fonts, in hundredths.
    pub font_size: i32,
    /// In the middle, or at the left.
    pub centred: bool,
    /// Pixels a bar's corners step in by.
    pub corner: i32,
    pub shadow: bool,
    pub edges: Edges,

    pub ground: Colour,
    /// The canvas's second colour, for `blend`.
    pub ground2: Colour,
    pub dot: Colour,
    pub surface: Colour,
    pub line: Colour,
    pub text: Colour,
    pub dim: Colour,
    pub ink: Colour,
    pub accent: Colour,
    /// On the accent.
    pub on: Colour,
    pub light: bool,
    /// The theme of Lemnis's it began as a copy of; empty: itself.
    pub base: &'static str,
    numbers: [i32; NUMS],
    tones: [Colour; TONES],
}

impl Theme {
    /// As a theme is before anything is said of it.
    fn plain() -> Self {
        Self {
            name: "",
            style: Style::Cartridge,
            mark: Mark::Handles,
            pattern: Ground::Lines,
            spacing: 1,
            weight: 0,
            blend: Blend::None,
            picture: "",
            fit: Fit::Fill,
            over: true,
            title_font: PIXEL,
            menu_font: PIXEL,
            text_font: PIXEL,
            font_size: 100,
            centred: false,
            corner: 0,
            shadow: false,
            edges: Edges::Pixel,
            ground: 0xfbfafc,
            ground2: 0xcfcad8,
            dot: 0xcfcad8,
            surface: 0xffffff,
            line: 0x1b1a24,
            text: 0x16151d,
            dim: 0x686477,
            ink: 0x101017,
            accent: 0xd8232e,
            on: 0xffffff,
            light: true,
            base: "",
            numbers: NUM_DEFAULTS,
            tones: [AUTO; TONES],
        }
    }

    /// By its name, however it is written.
    pub fn named(name: &str) -> Option<&'static Self> {
        let name = name.trim();
        THEMES.iter().find(|t| t.name.eq_ignore_ascii_case(name))
    }

    /// The one after it, round and round.
    pub fn next(&self) -> &'static Self {
        let at = THEMES.iter().position(|t| t.name == self.name).unwrap_or(0);
        &THEMES[(at + 1) % THEMES.len()]
    }

    /// Of Lemnis's, the one it is, or began as; what a knob set back is as.
    pub fn origin(&self) -> &'static Self {
        let guessed = || {
            // "My Night 2" began as Night.
            let name = self.name.strip_prefix("My ").unwrap_or(self.name);
            let name = name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
            Self::named(name).or_else(|| Self::named(self.name.strip_prefix("My ").unwrap_or(self.name)))
        };
        Self::named(self.base).or_else(guessed).unwrap_or(&THEMES[0])
    }

    pub fn n(&self, num: Num) -> i32 {
        self.numbers[num as usize]
    }

    pub fn set_n(&mut self, num: Num, value: i32) {
        self.numbers[num as usize] = value;
    }

    /// Set by hand, not following from others.
    pub fn is_set(&self, tone: Tone) -> bool {
        self.tones[tone as usize] != AUTO
    }

    pub fn set_tone(&mut self, tone: Tone, colour: Colour) {
        self.tones[tone as usize] = if colour == AUTO { AUTO } else { colour & 0xff_ffff };
        self.follow();
    }

    /// What is read on is dark.
    pub fn dark(&self) -> bool {
        !self.light || self.style == Style::Classic
    }

    /// A colour as set, or as it follows from the others.
    pub fn tone(&self, tone: Tone) -> Colour {
        let set = self.tones[tone as usize];
        if set != AUTO {
            return set;
        }
        use {Style as S, Tone as T};
        let (band, dark) = (self.band(), self.dark());
        let quiet = mix(self.line, self.surface, if self.light { 0.3 } else { 0.15 });
        let filled = self.mark == Mark::Filled;
        let by = |on_dark: Colour, on_light: Colour| if dark { on_dark } else { on_light };
        match tone {
            T::On => if bright(self.accent) > 135.0 { 0x17141f } else { 0xffffff },
            T::BarFace => match self.style {
                S::Line if filled => self.accent,
                S::Line => self.surface,
                S::Classic | S::Console => self.accent,
                S::Cartridge => 0x101017,
            },
            T::BarFaceIdle => match self.style {
                S::Line => self.surface,
                S::Classic => mix(self.line, self.surface, 0.4),
                S::Console => quiet,
                S::Cartridge => 0x101017,
            },
            T::BarText => match self.style {
                S::Line if filled => self.on,
                S::Line => self.text,
                S::Classic | S::Console => self.on,
                S::Cartridge => 0xffffff,
            },
            T::BarTextIdle => match self.style {
                S::Line => self.dim,
                S::Classic => 0xf0ede6,
                S::Console => if self.light { 0xffffff } else { self.text },
                S::Cartridge => 0xffffff,
            },
            T::Tab => self.accent,
            T::TabIdle => 0x5a5866,
            T::Frame => match self.style {
                S::Console => self.ink,
                S::Classic => self.line,
                _ => self.accent,
            },
            T::FrameIdle => match self.style {
                S::Console => self.ink,
                _ => self.line,
            },
            T::Close => 0xd8475c,
            T::ButtonHover => match self.style {
                S::Line if !filled => self.line,
                S::Cartridge => 0x4a4858,
                _ => self.ink,
            },
            T::Chosen => 0x189fe0,
            T::Shadow => mix(self.ground, 0x000000, if self.light { 0.45 } else { 0.75 }),
            T::Band => 0x7d0b3f,
            T::DockBack => if band { 0x101017 } else { self.surface },
            T::DockText => if band { 0xffffff } else { self.text },
            T::DockDim => if band { 0xa9a6b8 } else { self.dim },
            T::DockAccent => if band { mix(self.accent, 0xffffff, 0.25) } else { self.accent },
            T::DockLine => if band { 0x4a4858 } else { self.line },
            T::DockStripe => 0x1f1f2b,
            T::DockHover => if band { 0x2c2b3a } else { mix(self.surface, self.line, 0.35) },
            T::CardHead => 0x101017,
            T::CardBack | T::ShelfBack => by(0x16161f, 0xfbfafc),
            T::CardText => by(0xf2f0f7, 0x17141f),
            T::CardDim => by(0xa9a6b8, 0x5d5870),
            T::CardBorder => by(0x4a4858, 0x101017),
            T::FootText => 0xffffff,
            T::Urgent => 0xf5a83a,
            T::Selected => mix(self.tone(T::CardBack), self.tone(T::CardText), 0.1),
            T::ShelfGrid => by(0x24243a, 0xe2dee9),
            T::Search => 0x1c7a3c,
            T::SearchHint => 0xb9e0c5,
            T::BoxText => 0xf5f2fb,
            T::Arrow => by(0xc0568c, 0xf3a3cc),
            T::SideBack => mix(self.surface, self.text, 0.05),
            T::Button => mix(self.surface, self.text, 0.07),
            T::ButtonEdge => if self.style == S::Console { self.ink } else { mix(self.surface, self.text, 0.4) },
            T::Folder => 0xffd25e,
            T::Note0 => 0xd8475c,
            T::Note1 => 0xf5822a,
            T::Note2 => 0xe0b422,
            T::Note3 => 0x3fae6a,
            T::Note4 => 0x3f8fd8,
            T::Note5 => 0x8a5cd0,
        }
    }

    /// Whether edges are smooth, not in Lemnis's pixels.
    pub fn smooth(&self) -> bool {
        self.edges != Edges::Pixel
    }

    /// Of a corner of something so large, in Lemnis pixels; none for square
    /// ones and those in steps.
    pub fn radius(&self, size: i32) -> f64 {
        match self.edges {
            Edges::Round => (size as f64 / 2.0).min(self.n(Num::Radius) as f64),
            _ => 0.0,
        }
    }

    /// The line around the window in use.
    pub fn focus(&self) -> Colour {
        if self.mark == Mark::Handles { self.tone(Tone::Chosen) } else { self.accent }
    }

    /// Whether what floats on the screen is a band along all of its edge.
    pub fn band(&self) -> bool {
        match self.n(Num::DockKind) {
            1 => true,
            2 => false,
            _ => self.style == Style::Cartridge,
        }
    }

    /// The line around a window.
    pub fn edge(&self, in_use: bool) -> Colour {
        self.tone(if in_use { Tone::Frame } else { Tone::FrameIdle })
    }

    /// The nine colours, by name.
    pub fn colour(&self, name: &str) -> Colour {
        match name {
            "accent" => self.accent,
            "ground" => self.ground,
            "ground2" => self.ground2,
            "dot" => self.dot,
            "surface" => self.surface,
            "line" => self.line,
            "text" => self.text,
            "dim" => self.dim,
            _ => self.ink,
        }
    }

    /// Another colour; what follows from it follows.
    pub fn set_colour(&mut self, name: &str, colour: Colour) {
        let colour = colour & 0xff_ffff;
        match name {
            "accent" => self.accent = colour,
            "ground" => self.ground = colour,
            "ground2" => self.ground2 = colour,
            "dot" => self.dot = colour,
            "surface" => self.surface = colour,
            "line" => self.line = colour,
            "text" => self.text = colour,
            "dim" => self.dim = colour,
            _ => self.ink = colour,
        }
        self.follow();
    }

    /// What is kept beside the colours, after one of them changed.
    fn follow(&mut self) {
        self.light = bright(self.surface) > 128.0;
        self.on = self.tone(Tone::On);
    }

    pub fn is_own(&self) -> bool {
        !THEMES.iter().any(|t| t.name == self.name)
    }

    /// A knob's value: the place in its choices, the number, or the colour.
    pub fn get(&self, prop: &Prop) -> i64 {
        match prop.what {
            What::Style => self.style as i64,
            What::Mark => self.mark as i64,
            What::Canvas => self.pattern as i64,
            What::Blend => self.blend as i64,
            What::Fit => self.fit as i64,
            What::Over => self.over as i64,
            What::Centred => self.centred as i64,
            What::Shadow => self.shadow as i64,
            What::Edges => self.edges as i64,
            What::Corner => self.corner as i64,
            What::Spacing => self.spacing as i64,
            What::Weight => self.weight as i64,
            What::FontSize => self.font_size as i64,
            What::Num(n) => self.n(n) as i64,
            What::Tone(t) => self.tone(t) as i64,
            What::Base(name) => self.colour(name) as i64,
        }
    }

    /// Set a knob; what is out of its bounds is brought within. AUTO as a
    /// tone's colour: to follow from the others again.
    pub fn set(&mut self, prop: &Prop, value: i64) {
        use {Blend as B, Fit as F, Ground as G, Mark as M, Style as S};
        let value = match prop.kind {
            Kind::Choice(all) => value.clamp(0, all.len() as i64 - 1),
            Kind::Number(from, to, ..) => value.clamp(from as i64, to as i64),
            Kind::Steps(all) => all.iter().map(|(v, _)| *v as i64).min_by_key(|v| (v - value).abs()).unwrap_or(0),
            Kind::Colour => value,
        };
        let i = value.max(0) as usize;
        let number = value as i32;
        match prop.what {
            What::Style => self.style = [S::Line, S::Classic, S::Console, S::Cartridge][i.min(3)],
            What::Mark => self.mark = [M::Lines, M::Filled, M::Handles, M::Nothing][i.min(3)],
            What::Canvas => self.pattern = [G::Plain, G::Dots, G::Crosses, G::Lines, G::Board, G::Slants, G::Rain][i.min(6)],
            What::Blend => self.blend = [B::None, B::Down, B::Across, B::Corner][i.min(3)],
            What::Fit => self.fit = [F::Fill, F::Whole, F::Middle][i.min(2)],
            What::Over => self.over = i == 1,
            What::Centred => self.centred = i == 1,
            What::Shadow => self.shadow = i == 1,
            What::Edges => self.edges = [Edges::Pixel, Edges::Sharp, Edges::Round][i.min(2)],
            What::Corner => self.corner = number,
            What::Spacing => self.spacing = number,
            What::Weight => self.weight = number,
            What::FontSize => self.font_size = number,
            What::Num(n) => self.set_n(n, number),
            What::Tone(t) => self.set_tone(t, value as Colour),
            What::Base(name) => self.set_colour(name, value as Colour),
        }
        self.follow();
    }

    /// As another has it.
    pub fn take(&mut self, prop: &Prop, from: &Self) {
        match prop.what {
            // Not the colour it shows, but whether it follows.
            What::Tone(t) => self.set_tone(t, from.tones[t as usize]),
            _ => self.set(prop, from.get(prop)),
        }
    }

    /// Whether a knob is as in another.
    pub fn same(&self, prop: &Prop, other: &Self) -> bool {
        match prop.what {
            What::Tone(t) => self.tones[t as usize] == other.tones[t as usize],
            _ => self.get(prop) == other.get(prop),
        }
    }

    /// As it is kept in the file of the user's own.
    pub fn to_text(&self) -> String {
        let mut text = format!("[{}]\n", self.name);
        if !self.base.is_empty() {
            text += &format!("base = {}\n", self.base);
        }
        for prop in PROPS {
            let value = match prop.kind {
                Kind::Choice(all) => all[self.get(prop) as usize].0.to_string(),
                Kind::Colour => match prop.what {
                    What::Tone(t) if !self.is_set(t) => continue,
                    _ => format!("#{:06x}", self.get(prop)),
                },
                Kind::Number(..) | Kind::Steps(..) => self.get(prop).to_string(),
            };
            text += &format!("{} = {value}\n", prop.key);
        }
        let font = |f: &str| if f == PIXEL { "pixel".to_string() } else { f.to_string() };
        text += &format!(
            "title-font = {}\nmenu-font = {}\ntext-font = {}\npicture = {}\n",
            font(self.title_font), font(self.menu_font), font(self.text_font), self.picture,
        );
        text
    }

    /// One of the user's own, or of Lemnis's, from its part of a file. What it
    /// does not say is as usual.
    pub fn from_text(name: &str, text: &str) -> Self {
        let mut theme = Self::plain();
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())) {
            let font = || if value == "pixel" || value.is_empty() { PIXEL } else { keep(value) };
            match key {
                "base" => theme.base = keep(value),
                "title-font" => theme.title_font = font(),
                "menu-font" => theme.menu_font = font(),
                "text-font" => theme.text_font = font(),
                "picture" => theme.picture = keep(value),
                // As it was written before there were fonts to choose.
                "pixel-titles" if value == "no" => {
                    (theme.title_font, theme.menu_font, theme.text_font) = (ORDINARY, ORDINARY, ORDINARY);
                }
                key => {
                    let Some(prop) = PROPS.iter().find(|p| p.key == key) else { continue };
                    let value = match prop.kind {
                        Kind::Choice(all) => all.iter().position(|(v, _)| *v == value).map(|i| i as i64),
                        Kind::Colour => u32::from_str_radix(value.trim_start_matches('#'), 16).ok().map(i64::from),
                        Kind::Number(..) | Kind::Steps(..) => value.parse().ok(),
                    };
                    if let Some(value) = value {
                        theme.set(prop, value);
                    }
                }
            }
        }
        theme.follow();
        theme.name = keep(name);
        theme
    }

    /// The same, at a place that lasts: each look is made only once.
    pub fn kept(self) -> &'static Self {
        static ALL: Mutex<Vec<&'static Theme>> = Mutex::new(Vec::new());
        let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(same) = all.iter().find(|t| ***t == self) {
            return same;
        }
        let theme = Box::leak(Box::new(self));
        all.push(theme);
        theme
    }
}

/// A name, at a place that lasts, once.
pub fn keep(name: &str) -> &'static str {
    static ALL: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(same) = all.iter().find(|n| **n == name) {
        return same;
    }
    let name: &'static str = Box::leak(name.into());
    all.push(name);
    name
}

/// The blocks of a file of themes: each name and its lines.
fn blocks(text: &str) -> impl Iterator<Item = (&str, &str)> {
    let parts = text.split("\n[").map(|p| p.trim_start_matches('['));
    parts.filter_map(|p| p.split_once(']')).map(|(name, rest)| (name.trim(), rest)).filter(|(name, _)| !name.is_empty() && !name.starts_with('#'))
}

/// The user's own, from the text of their file: "[Name]" and its lines.
pub fn own(text: &str) -> Vec<&'static Theme> {
    let mut all: Vec<&'static Theme> = Vec::new();
    for (name, rest) in blocks(text) {
        let taken = THEMES.iter().chain(all.iter().copied()).any(|t| t.name.eq_ignore_ascii_case(name));
        if !taken {
            all.push(Theme::from_text(name, rest).kept());
        }
    }
    all
}

/// The first is the one Lemnis starts with.
pub static THEMES: LazyLock<Vec<Theme>> = LazyLock::new(|| {
    blocks(include_str!("../themes.txt")).map(|(name, rest)| Theme::from_text(name, rest)).collect()
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_and_round() {
        let mut theme = &THEMES[0];
        for _ in 0..THEMES.len() {
            assert_eq!(Theme::named(&theme.name.to_uppercase()), Some(theme));
            theme = theme.next();
        }
        assert_eq!(theme.name, "16-bit");
        assert_eq!(Theme::named("none such"), None);
    }

    #[test]
    fn those_from_before_smooth_edges_stay_in_pixels() {
        let old = Theme::from_text("Old", "style = cartridge\naccent = #d8232e\n");
        assert_eq!((old.edges, old.title_font, old.menu_font, old.text_font), (Edges::Pixel, PIXEL, PIXEL, PIXEL));
        let round = Theme { name: "Round", ..THEMES[0].clone() };
        assert_eq!(Theme::from_text("Round", &round.to_text()).edges, Edges::Round);
    }

    #[test]
    fn own_ones_are_kept_as_they_are() {
        let mut mine = Theme { name: "Mine", ..THEMES[6].clone() };
        mine.set_colour("accent", 0x123456);
        mine.set_colour("surface", 0x101010);
        mine.style = Style::Console;
        mine.corner = 1;
        mine.set_n(Num::BarHeight, 24);
        mine.set_tone(Tone::Band, 0x334455);
        mine.base = "Paper";
        mine.pattern = Ground::Slants;
        mine.blend = Blend::Corner;
        mine.fit = Fit::Middle;
        mine.over = false;
        mine.mark = Mark::Nothing;
        mine.spacing = 4;
        mine.weight = 3;
        mine.title_font = "Noto Serif";
        mine.text_font = ORDINARY;
        mine.font_size = 120;
        mine.picture = "/a picture/with = in it.png";
        mine.set_colour("ground2", 0xabcdef);
        let text = mine.to_text() + &Theme { name: "Paper", ..THEMES[0].clone() }.to_text();
        let all = own(&text);
        assert_eq!(all.len(), 1, "one of Lemnis's own names is not taken");
        assert_eq!(*all[0], mine);
        assert!(std::ptr::eq(all[0], own(&text)[0]), "the same look once");
        assert!(!all[0].light && all[0].on == 0xffffff && all[0].is_own());
    }

    #[test]
    fn every_knob_is_written_and_read_again() {
        for prop in PROPS {
            let mut theme = Theme { name: "Mine", ..THEMES[0].clone() };
            let other = match prop.kind {
                Kind::Choice(all) => (theme.get(prop) + 1) % all.len() as i64,
                Kind::Number(from, to, ..) => if theme.get(prop) == from as i64 { to as i64 } else { from as i64 },
                Kind::Steps(all) => all.iter().map(|(v, _)| *v as i64).find(|v| *v != theme.get(prop)).unwrap(),
                Kind::Colour => 0x123456,
            };
            theme.set(prop, other);
            assert_eq!(theme.get(prop), other, "{}", prop.key);
            let again = Theme::from_text("Mine", &theme.to_text());
            assert_eq!(again, theme, "{}", prop.key);
            theme.take(prop, &THEMES[0]);
            assert!(theme.same(prop, &THEMES[0]), "{}", prop.key);
        }
        let mut keys: Vec<&str> = PROPS.iter().map(|p| p.key).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), PROPS.len(), "a key twice");
    }

    #[test]
    fn a_copy_knows_what_it_began_as() {
        assert_eq!(Theme::from_text("My 16-bit night", "").origin().name, "16-bit night");
        assert_eq!(Theme::from_text("My Night 2", "").origin().name, "Night");
        assert_eq!(Theme::from_text("Mine", "base = Paper").origin().name, "Paper");
        assert_eq!(THEMES[2].origin().name, "8-bit");
    }

    #[test]
    fn titles_are_read() {
        for t in THEMES.iter() {
            assert!((bright(t.on) - bright(t.accent)).abs() > 80.0, "{}", t.name);
            assert!((bright(t.text) - bright(t.surface)).abs() > 100.0, "{}", t.name);
        }
    }
}
