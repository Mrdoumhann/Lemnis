//! The looks to choose from: a few colours, and how frames are made of them.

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
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ground {
    Plain,
    Dots,
    Crosses,
    Lines,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub name: &'static str,
    pub style: Style,
    pub mark: Mark,
    pub pattern: Ground,
    /// Titles in pixels, or in an ordinary font.
    pub pixel_titles: bool,
    /// In the middle, or at the left.
    pub centred: bool,
    /// Pixels a bar's corners step in by.
    pub corner: i32,
    pub shadow: bool,

    pub ground: Colour,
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
            pixel_titles: true,
            centred: true,
            corner: 2,
            shadow: false,
            ground: ink.ground,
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

/// The first is the one Lemnis starts with.
pub static THEMES: [Theme; 8] = [
    Theme {
        mark: Mark::Handles, pattern: Ground::Lines, centred: false, corner: 0,
        ..Theme::new("16-bit", Style::Cartridge, SHEET, 0xd8232e)
    },
    Theme {
        mark: Mark::Handles, pattern: Ground::Lines, centred: false, corner: 0,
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
        mark: Mark::Filled, pattern: Ground::Plain, centred: false, corner: 0, pixel_titles: false,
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
    fn titles_are_read() {
        for t in &THEMES {
            assert!((bright(t.on) - bright(t.accent)).abs() > 80.0, "{}", t.name);
            assert!((bright(t.text) - bright(t.surface)).abs() > 100.0, "{}", t.name);
        }
    }
}
