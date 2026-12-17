//! The looks to choose from: a few colours, and how frames are made of them.

use std::sync::Mutex;

use crate::{bright, mix, Colour};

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
}

/// Around what is chosen, in themes with `Mark::Handles`.
pub const CHOSEN: Colour = 0x189fe0;

struct Ink {
    light: bool,
    ground: Colour,
    dot: Colour,
    surface: Colour,
    line: Colour,
    text: Colour,
    dim: Colour,
    ink: Colour,
}

const NIGHT: Ink = Ink {
    light: false, ground: 0x14121c, dot: 0x3d3753, surface: 0x1f1b2b,
    line: 0x544c70, text: 0xece7f7, dim: 0xa097ba, ink: 0x100e17,
};
const MOSS: Ink = Ink {
    light: false, ground: 0x10160f, dot: 0x33422f, surface: 0x1a2318,
    line: 0x4b5f45, text: 0xe6f0e0, dim: 0x97ab8f, ink: 0x0b100a,
};
const MIDNIGHT: Ink = Ink {
    light: false, ground: 0x0c0c13, dot: 0x34344e, surface: 0x16161f,
    line: 0x4a4a66, text: 0xf4f3f8, dim: 0x9a98ad, ink: 0x08080c,
};
const SHEET: Ink = Ink {
    light: true, ground: 0xfbfafc, dot: 0xcfcad8, surface: 0xffffff,
    line: 0x1b1a24, text: 0x16151d, dim: 0x686477, ink: 0x101017,
};
const SHELL: Ink = Ink {
    light: true, ground: 0xc8c4bb, dot: 0xa39e93, surface: 0xe9e5dc,
    line: 0x4a4742, text: 0x1f1e1b, dim: 0x645f56, ink: 0x1b1a18,
};
const VIOLET: Ink = Ink {
    light: true, ground: 0xcdc9d8, dot: 0xa8a1bb, surface: 0xebe8f1,
    line: 0x5d5579, text: 0x262138, dim: 0x6a6384, ink: 0x262138,
};
const PAPER: Ink = Ink {
    light: true, ground: 0xd9d3c4, dot: 0xada591, surface: 0xf3efe4,
    line: 0x8d8571, text: 0x2b2720, dim: 0x6f6857, ink: 0x2b2720,
};
const OFFICE: Ink = Ink {
    light: true, ground: 0x2f6468, dot: 0x4c8286, surface: 0xc6c3bd,
    line: 0x55524d, text: 0x191816, dim: 0x57544e, ink: 0x191816,
};

impl Theme {
    const fn new(name: &'static str, style: Style, ink: Ink, accent: Colour) -> Self {
        // A pale accent is lost on a light ground.
        let accent = if ink.light && bright(accent) > 120.0 { mix(accent, 0x2b1f40, 0.45) } else { accent };
        Self {
            name,
            style,
            mark: Mark::Lines,
            pattern: Ground::Dots,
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
            centred: true,
            corner: 2,
            shadow: false,
            edges: Edges::Pixel,
            ground: ink.ground,
            ground2: ink.dot,
            dot: ink.dot,
            surface: ink.surface,
            line: ink.line,
            text: ink.text,
            dim: ink.dim,
            ink: ink.ink,
            accent,
            on: if bright(accent) > 135.0 { 0x17141f } else { 0xffffff },
            light: ink.light,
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

    /// Whether edges are smooth, not in Lemnis's pixels.
    pub fn smooth(&self) -> bool {
        self.edges != Edges::Pixel
    }

    /// Of a corner of something so large, in Lemnis pixels; none for square
    /// ones and those in steps.
    pub fn radius(&self, size: i32) -> f64 {
        match self.edges {
            Edges::Round => (size as f64 / 2.0).min(5.0),
            _ => 0.0,
        }
    }

    /// The line around the window in use.
    pub fn focus(&self) -> Colour {
        if self.mark == Mark::Handles { CHOSEN } else { self.accent }
    }

    /// Whether what floats on the screen is a band along all of its edge.
    pub fn band(&self) -> bool {
        self.style == Style::Cartridge
    }

    /// The line around a window.
    pub fn edge(&self, in_use: bool) -> Colour {
        match self.style {
            Style::Console => self.ink,
            Style::Classic => self.line,
            _ if in_use => self.accent,
            _ => self.line,
        }
    }
}

/// The colours one can change, as they are called in a theme's text.
pub const COLOURS: [&str; 9] = ["accent", "ground", "ground2", "dot", "surface", "line", "text", "dim", "ink"];

impl Theme {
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
        self.on = if bright(self.accent) > 135.0 { 0x17141f } else { 0xffffff };
        self.light = bright(self.surface) > 128.0;
    }

    pub fn is_own(&self) -> bool {
        !THEMES.iter().any(|t| t.name == self.name)
    }

    /// As it is kept in the file of the user's own.
    pub fn to_text(&self) -> String {
        let mut text = format!("[{}]\n", self.name);
        for (key, choices) in CHOICES {
            text += &format!("{key} = {}\n", choices[self.choice(key)]);
        }
        let font = |f: &str| if f == PIXEL { "pixel".to_string() } else { f.to_string() };
        text += &format!(
            "corner = {}\nspacing = {}\nweight = {}\nfont-size = {}\ntitle-font = {}\nmenu-font = {}\ntext-font = {}\npicture = {}\n",
            self.corner, self.spacing, self.weight, self.font_size,
            font(self.title_font), font(self.menu_font), font(self.text_font), self.picture,
        );
        for name in COLOURS {
            text += &format!("{name} = #{:06x}\n", self.colour(name));
        }
        text
    }

    /// Which of its CHOICES it is.
    pub fn choice(&self, key: &str) -> usize {
        match key {
            "style" => self.style as usize,
            "mark" => self.mark as usize,
            "canvas" => self.pattern as usize,
            "blend" => self.blend as usize,
            "fit" => self.fit as usize,
            "over" => self.over as usize,
            "centred" => self.centred as usize,
            "edges" => self.edges as usize,
            _ => self.shadow as usize,
        }
    }

    pub fn choose(&mut self, key: &str, i: usize) {
        use {Blend as B, Fit as F, Ground as G, Mark as M, Style as S};
        match key {
            "style" => self.style = [S::Line, S::Classic, S::Console, S::Cartridge][i.min(3)],
            "mark" => self.mark = [M::Lines, M::Filled, M::Handles, M::Nothing][i.min(3)],
            "canvas" => self.pattern = [G::Plain, G::Dots, G::Crosses, G::Lines, G::Board, G::Slants][i.min(5)],
            "blend" => self.blend = [B::None, B::Down, B::Across, B::Corner][i.min(3)],
            "fit" => self.fit = [F::Fill, F::Whole, F::Middle][i.min(2)],
            "over" => self.over = i == 1,
            "centred" => self.centred = i == 1,
            "edges" => self.edges = [Edges::Pixel, Edges::Sharp, Edges::Round][i.min(2)],
            _ => self.shadow = i == 1,
        }
    }

    /// One of the user's own, from its part of the file. What it does not say
    /// is as in the first theme.
    pub fn from_text(name: &str, text: &str) -> Self {
        // Written before there were smooth edges, it was in pixels.
        let mut theme = Self {
            name: "", edges: Edges::Pixel, title_font: PIXEL, menu_font: PIXEL, text_font: PIXEL,
            ..THEMES[0].clone()
        };
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())) {
            let number = |low: i32, high: i32| value.parse::<i32>().ok().map(|n| n.clamp(low, high));
            let font = || if value == "pixel" || value.is_empty() { PIXEL } else { keep(value) };
            match key {
                "corner" => theme.corner = number(0, 2).unwrap_or(0),
                "spacing" => theme.spacing = number(1, 4).unwrap_or(1),
                "weight" => theme.weight = number(0, 3).unwrap_or(0),
                "font-size" => theme.font_size = number(70, 150).unwrap_or(100),
                "title-font" => theme.title_font = font(),
                "menu-font" => theme.menu_font = font(),
                "text-font" => theme.text_font = font(),
                "picture" => theme.picture = keep(value),
                // As it was written before there were fonts to choose.
                "pixel-titles" if value == "no" => {
                    (theme.title_font, theme.menu_font, theme.text_font) = (ORDINARY, ORDINARY, ORDINARY);
                }
                key if COLOURS.contains(&key) => {
                    if let Ok(colour) = u32::from_str_radix(value.trim_start_matches('#'), 16) {
                        theme.set_colour(key, colour);
                    }
                }
                key => {
                    let found = CHOICES.iter().find(|(k, _)| *k == key);
                    if let Some(i) = found.and_then(|(_, c)| c.iter().position(|v| *v == value)) {
                        theme.choose(key, i);
                    }
                }
            }
        }
        theme.set_colour("accent", theme.accent);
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

/// What is chosen among a few, as written in a theme's text, in order.
pub const CHOICES: [(&str, &[&str]); 9] = [
    ("style", &["line", "classic", "console", "cartridge"]),
    ("mark", &["lines", "filled", "handles", "nothing"]),
    ("canvas", &["plain", "dots", "crosses", "lines", "board", "slants"]),
    ("blend", &["none", "down", "across", "corner"]),
    ("fit", &["fill", "whole", "middle"]),
    ("over", &["no", "yes"]),
    ("centred", &["no", "yes"]),
    ("shadow", &["no", "yes"]),
    ("edges", &["pixel", "sharp", "round"]),
];

/// The user's own, from the text of their file: "[Name]" and its lines.
pub fn own(text: &str) -> Vec<&'static Theme> {
    let mut all: Vec<&'static Theme> = Vec::new();
    let mut parts = text.split("\n[").map(|p| p.trim_start_matches('['));
    while let Some(part) = parts.next() {
        let Some((name, rest)) = part.split_once(']') else { continue };
        let name = name.trim();
        let taken = THEMES.iter().chain(all.iter().copied()).any(|t| t.name.eq_ignore_ascii_case(name));
        if !name.is_empty() && !taken {
            all.push(Theme::from_text(name, rest).kept());
        }
    }
    all
}

/// The first is the one Lemnis starts with.
pub static THEMES: [Theme; 8] = [
    Theme {
        mark: Mark::Handles, pattern: Ground::Lines, centred: false, corner: 0, edges: Edges::Round,
        title_font: ORDINARY, menu_font: ORDINARY, text_font: ORDINARY,
        ..Theme::new("16-bit", Style::Cartridge, SHEET, 0xd8232e)
    },
    Theme {
        mark: Mark::Handles, pattern: Ground::Lines, centred: false, corner: 0, edges: Edges::Round,
        title_font: ORDINARY, menu_font: ORDINARY, text_font: ORDINARY,
        ..Theme::new("16-bit night", Style::Cartridge, MIDNIGHT, 0xd8232e)
    },
    Theme {
        pattern: Ground::Plain, centred: false, corner: 1, shadow: true,
        ..Theme::new("8-bit", Style::Console, SHELL, 0xd8232e)
    },
    Theme { mark: Mark::Filled, ..Theme::new("Super", Style::Line, VIOLET, 0x5b4aa6) },
    Theme {
        mark: Mark::Filled, pattern: Ground::Crosses, centred: false, shadow: true,
        ..Theme::new("Handheld", Style::Console, MOSS, 0x6fdcae)
    },
    Theme::new("Night", Style::Line, NIGHT, 0xbaa8e6),
    Theme { pattern: Ground::Lines, ..Theme::new("Paper", Style::Line, PAPER, 0xf0667a) },
    Theme {
        mark: Mark::Filled, pattern: Ground::Plain, centred: false, corner: 0,
        title_font: ORDINARY, menu_font: ORDINARY, text_font: ORDINARY,
        ..Theme::new("Nineties", Style::Classic, OFFICE, 0x4a3d8f)
    },
];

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
    fn titles_are_read() {
        for t in &THEMES {
            assert!((bright(t.on) - bright(t.accent)).abs() > 80.0, "{}", t.name);
            assert!((bright(t.text) - bright(t.surface)).abs() > 100.0, "{}", t.name);
        }
    }
}
