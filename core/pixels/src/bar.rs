//! The title bar of a window, and where on it is what. Counted in Lemnis
//! pixels from the top left of the frame, its line of one pixel included.

use crate::{font, mix, symbol, theme::{Mark, Style}, Colour, Image, Theme};

/// With the line at its top.
pub const HEIGHT: i32 = 16;
/// Of the line around the window.
pub const EDGE: i32 = 1;
const BUTTON: i32 = 11;
/// The buttons are in the bar's height below the line, as the title.
const TOP: i32 = 3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Button {
    Close,
    Fill,
}

/// Where the buttons begin, from the right end of the bar.
const BUTTONS: [(Button, i32); 2] = [(Button::Close, 15), (Button::Fill, 27)];

/// The button at so many pixels from the right end. Between them and up to the
/// edge there is no place that is neither.
pub fn button_at(from_right: f64) -> Option<Button> {
    let reach = |start: i32| (start + 1) as f64;
    BUTTONS.iter().find(|(_, start)| from_right <= reach(*start)).map(|(button, _)| *button)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Look<'a> {
    /// Of the whole frame.
    pub width: i32,
    pub title: &'a str,
    /// How wide the title is in an ordinary font; None: it is in pixels.
    pub ordinary: Option<i32>,
    pub in_use: bool,
    pub filled: bool,
    pub hover: Option<Button>,
}

/// Where a title begins, and its colour, for one that is written later.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Title {
    pub x: i32,
    pub ink: Colour,
}

/// How much a title may take of a bar.
pub fn room(theme: &Theme, width: i32) -> i32 {
    match (theme.centred, theme.style) {
        (true, _) => width - 64,
        // The tab goes on after the title, and lines after it.
        (_, Style::Cartridge) => width - 62,
        _ => width - 42,
    }
    .max(0)
}

pub fn draw(theme: &Theme, look: &Look) -> (Image, Title) {
    let (w, used) = (look.width, look.in_use);
    let mut image = Image::dense(w, HEIGHT, if theme.smooth() { crate::density() } else { 1.0 });
    image.smooth = theme.smooth();
    let cartridge = theme.style == Style::Cartridge;
    let filled = theme.mark == Mark::Filled && used;
    let name = match look.ordinary {
        None => font::fit(look.title, room(theme, w)),
        Some(_) => String::new(),
    };
    let wide = look.ordinary.unwrap_or_else(|| font::width(&name));
    let (from, to) = (if cartridge { 11 } else { 7 }, w - 31);
    let x = if theme.centred { (w - wide) / 2 } else { from };
    let y = (HEIGHT - 1 - font::HEIGHT) / 2 + 1;

    // ---- the bar ----
    let quiet = mix(theme.line, theme.surface, if theme.light { 0.3 } else { 0.15 });
    let (face, ink) = match theme.style {
        Style::Line if filled => (theme.accent, theme.on),
        Style::Line => (theme.surface, if used { theme.text } else { theme.dim }),
        Style::Classic if used => (theme.accent, theme.on),
        Style::Classic => (mix(theme.line, theme.surface, 0.4), 0xf0ede6),
        Style::Console if used => (theme.accent, theme.on),
        Style::Console => (quiet, if theme.light { 0xffffff } else { theme.text }),
        Style::Cartridge => (0x101017, 0xffffff),
    };
    image.fill(0, 0, w, HEIGHT, theme.edge(used));
    match theme.style {
        Style::Cartridge => {
            image.fill(1, 1, w - 2, HEIGHT - 1, face);
            // Nothing of a tab where there is no room for a name.
            if wide > 0 {
                let tab = if used { theme.accent } else { 0x5a5866 };
                image.lean(x - 8, 1, wide + 10, HEIGHT - 1, tab);
                for i in 0..3 {
                    image.lean(x + wide + 6 + i * 5, 1, 3 - i, HEIGHT - 1, tab);
                }
            }
        }
        Style::Classic => {
            image.fill(1, 1, w - 2, HEIGHT - 1, theme.surface);
            image.fill(1, 1, w - 2, 1, mix(theme.surface, 0xffffff, 0.8));
            image.fill(1, 1, 1, HEIGHT - 1, mix(theme.surface, 0xffffff, 0.8));
            image.fill(3, 3, w - 6, HEIGHT - 4, face);
        }
        Style::Line | Style::Console => {
            image.fill(1, 1, w - 2, HEIGHT - 1, face);
            image.fill(1, HEIGHT - 1, w - 2, 1, theme.edge(used));
        }
    }
    if used && theme.mark == Mark::Lines {
        let tone = match theme.style {
            Style::Line => mix(face, theme.accent, 0.55),
            _ => mix(face, theme.on, 0.35),
        };
        let (left, right) = ((from - 2, x - 6), (x + wide + 6, to + 2));
        for (a, b) in [left, right] {
            for row in (y - 1..y + 8).step_by(2).filter(|_| b - a >= 4) {
                image.fill(a, row, b - a, 1, tone);
            }
        }
    }
    font::write(&mut image, &name, x, y, ink);

    // ---- the buttons ----
    for (button, start) in BUTTONS {
        let (x, over) = (w - start, look.hover == Some(button));
        let sign = match button {
            Button::Close => symbol::CLOSE,
            Button::Fill if look.filled => symbol::RESTORE,
            Button::Fill => symbol::FILL,
        };
        let ink = match theme.style {
            Style::Classic => {
                let (light, dark) = (mix(theme.surface, 0xffffff, 0.8), mix(theme.line, theme.surface, 0.2));
                let (a, b) = if over { (dark, light) } else { (light, dark) };
                image.fill(x, TOP, BUTTON, BUTTON, b);
                image.fill(x, TOP, BUTTON - 1, BUTTON - 1, a);
                image.fill(x + 1, TOP + 1, BUTTON - 2, BUTTON - 2, theme.surface);
                theme.text
            }
            _ if over => {
                let face = match button {
                    Button::Close => 0xd8475c,
                    Button::Fill if theme.style == Style::Line && !filled => theme.line,
                    Button::Fill if cartridge => 0x4a4858,
                    Button::Fill => theme.ink,
                };
                image.fill(x, TOP, BUTTON, BUTTON, face);
                0xffffff
            }
            _ => ink,
        };
        symbol::draw(&mut image, sign, x + 2, TOP + 2, ink);
    }

    // ---- the corners, a step or two in, or round ----
    if theme.smooth() {
        let line = theme.edge(used);
        image.round_off((0, 0, w, HEIGHT + 8), theme.radius(HEIGHT), Some(line), None, true, false);
    } else if theme.corner > 0 {
        let steps: &[(i32, i32)] = if theme.corner == 1 { &[(0, 0)] } else { &[(0, 0), (1, 0), (0, 1)] };
        for (x, y) in steps {
            image.clear(*x, *y, 1, 1);
            image.clear(w - 1 - x, *y, 1, 1);
        }
        if theme.corner > 1 {
            image.fill(1, 1, 1, 1, theme.edge(used));
            image.fill(w - 2, 1, 1, 1, theme.edge(used));
        }
    }
    (image, Title { x, ink })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::THEMES;

    #[test]
    fn of_any_width_in_any_theme() {
        for theme in &THEMES {
            for width in [1, 3, 20, 40, 63, 64, 65, 300, 2561] {
                for in_use in [true, false] {
                    let look = Look {
                        width, title: "Çığ — Blender, a name", ordinary: None, in_use, filled: in_use,
                        hover: Some(Button::Close),
                    };
                    let (image, _) = draw(theme, &look);
                    assert_eq!((image.width, image.height), (width, HEIGHT));
                }
            }
        }
    }

    /// What is drawn and what is pressed are at the same place.
    #[test]
    fn buttons_are_where_they_are_drawn() {
        for (button, start) in BUTTONS {
            for inside in 0..BUTTON {
                assert_eq!(button_at((start - inside) as f64), Some(button));
                assert_eq!(button_at((start - inside - 1) as f64 + 0.01), Some(button));
            }
        }
        assert_eq!(button_at(29.0), None);
        for theme in &THEMES {
            let look = |hover| Look { width: 200, title: "", ordinary: None, in_use: true, filled: false, hover };
            let (plain, _) = draw(theme, &look(None));
            for button in [Button::Close, Button::Fill] {
                let (over, _) = draw(theme, &look(Some(button)));
                let changed: Vec<i32> = (0..200)
                    .filter(|x| (0..HEIGHT).any(|y| over.at(*x, y) != plain.at(*x, y)))
                    .collect();
                assert!(!changed.is_empty(), "{}", theme.name);
                for x in changed {
                    assert_eq!(button_at(200.0 - x as f64 - 0.5), Some(button), "{} {x}", theme.name);
                }
            }
        }
    }
}
