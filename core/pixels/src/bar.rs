//! The title bar of a window, and where on it is what. Counted in Lemnis
//! pixels from the top left of the frame, its line of one pixel included.

use crate::{font, symbol, theme::{Num, Tone}, Colour, Image, Theme};

/// With the line at its top.
pub fn height(theme: &Theme) -> i32 {
    theme.n(Num::BarHeight)
}

/// Of the line around the window.
pub fn edge(theme: &Theme) -> i32 {
    theme.n(Num::FrameWidth)
}

/// Of a button, never more than the bar has room for.
fn button(theme: &Theme) -> i32 {
    theme.n(Num::ButtonSize).min(height(theme) - edge(theme) - 2).max(7)
}

fn left(theme: &Theme) -> bool {
    theme.n(Num::ButtonsSide) == 1
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Button {
    Close,
    Fill,
}

const BUTTONS: [Button; 2] = [Button::Close, Button::Fill];

/// How far from its end of the bar a button begins: the close one, then the
/// next.
fn starts(theme: &Theme, which: Button) -> i32 {
    let b = button(theme);
    let first = 3 + edge(theme);
    first + if which == Button::Close { 0 } else { b + 1 }
}

/// The button at so many pixels from the left of a bar so wide. Between them
/// and up to the edge there is no place that is neither.
pub fn button_at(theme: &Theme, x: f64, width: f64) -> Option<Button> {
    let from_end = if left(theme) { x } else { width - x };
    let reach = |which| (starts(theme, which) + button(theme) + 1) as f64;
    BUTTONS.into_iter().find(|which| from_end <= reach(*which))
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
    let larger = 2 * (button(theme) - 11);
    match theme.centred {
        true => width - 64 - 2 * larger,
        false => width - 42 - larger,
    }
    .max(0)
}

pub fn draw(theme: &Theme, look: &Look) -> (Image, Title) {
    let (w, used) = (look.width, look.in_use);
    let (high, line, size) = (height(theme), edge(theme), button(theme));
    let mut image = Image::dense(w, high, crate::density());
    image.smooth = true;
    let name = match look.ordinary {
        None => font::fit(look.title, room(theme, w)),
        Some(_) => String::new(),
    };
    let wide = look.ordinary.unwrap_or_else(|| font::width(&name));
    // Room for the buttons at the end they are at.
    let buttons = 2 * size + 9;
    let (from, _) = if left(theme) { (7 + buttons - 5, w - 7) } else { (7, w - buttons) };
    let x = if theme.centred { (w - wide) / 2 } else { from };
    let y = (high - line - font::HEIGHT) / 2 + line;

    // ---- the bar ----
    let (face, ink) = match used {
        true => (theme.tone(Tone::BarFace), theme.tone(Tone::BarText)),
        false => (theme.tone(Tone::BarFaceIdle), theme.tone(Tone::BarTextIdle)),
    };
    image.fill(0, 0, w, high, theme.edge(used));
    image.fill(line, line, w - 2 * line, high - line, face);
    image.fill(line, high - 1, w - 2 * line, 1, theme.edge(used));
    font::write(&mut image, &name, x, y, ink);

    // ---- the buttons ----
    let top = line + (high - line - size) / 2;
    for which in BUTTONS {
        let start = starts(theme, which);
        let at = if left(theme) { start } else { w - start - size };
        let over = look.hover == Some(which);
        let sign = match which {
            Button::Close => symbol::CLOSE,
            Button::Fill if look.filled => symbol::RESTORE,
            Button::Fill => symbol::FILL,
        };
        let ink = if over {
            let (face, ink) = match which {
                Button::Close => (theme.tone(Tone::Close), 0xffffff),
                Button::Fill => (theme.tone(Tone::ButtonHover), ink),
            };
            let size = size as f64;
            image.round_box(at as f64, top as f64, size, size, size / 2.0, face);
            ink
        } else {
            ink
        };
        symbol::draw(&mut image, sign, at + (size - 7) / 2, top + (size - 7) / 2, ink);
    }

    // ---- the corners ----
    let colour = theme.edge(used);
    image.round_off((0, 0, w, high + 16), theme.radius(high), Some(colour), None, true, false);
    (image, Title { x, ink })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::THEMES;

    #[test]
    fn of_any_width_in_any_theme() {
        for theme in THEMES.iter() {
            for width in [1, 3, 20, 40, 63, 64, 65, 300, 2561] {
                for in_use in [true, false] {
                    let look = Look {
                        width, title: "Çığ — Blender, a name", ordinary: None, in_use, filled: in_use,
                        hover: Some(Button::Close),
                    };
                    let (image, _) = draw(theme, &look);
                    assert_eq!((image.width, image.height), (width, height(theme)));
                }
            }
        }
    }

    /// What is drawn and what is pressed are at the same place, whatever
    /// size and side the buttons are.
    #[test]
    fn buttons_are_where_they_are_drawn() {
        for theme in THEMES.iter() {
            for (high, size, side, line) in [(16, 11, 0, 1), (14, 9, 1, 1), (32, 18, 1, 4), (24, 14, 0, 2)] {
                let mut theme = theme.clone();
                for (num, value) in [(Num::BarHeight, high), (Num::ButtonSize, size), (Num::ButtonsSide, side), (Num::FrameWidth, line)] {
                    theme.set_n(num, value);
                }
                let look = |hover| Look { width: 200, title: "", ordinary: None, in_use: true, filled: false, hover };
                let (plain, _) = draw(&theme, &look(None));
                for button in [Button::Close, Button::Fill] {
                    let (over, _) = draw(&theme, &look(Some(button)));
                    let changed: Vec<i32> = (0..200)
                        .filter(|x| (0..high).any(|y| over.at(*x, y) != plain.at(*x, y)))
                        .collect();
                    assert!(!changed.is_empty(), "{}", theme.name);
                    for x in changed {
                        assert_eq!(button_at(&theme, x as f64 + 0.5, 200.0), Some(button), "{} {x}", theme.name);
                    }
                }
                assert_eq!(button_at(&theme, 100.0, 200.0), None);
            }
        }
    }
}
