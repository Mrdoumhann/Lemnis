//! What is on the screen while it is locked: the time, whose it is, and a place
//! for the password.

use crate::{dock, font, mix, symbol, theme::Tone, Image, Sheet, Theme};

pub const SIZE: (i32, i32) = (230, 142);
const FIELD: (i32, i32, i32, i32) = (25, 86, 180, 18);

pub struct Look<'a> {
    pub time: &'a str,
    pub date: &'a str,
    pub user: &'a str,
    /// How many letters were typed.
    pub typed: usize,
    pub checking: bool,
    /// What went wrong, or is to be known.
    pub about: &'a str,
}

pub fn draw(theme: &Theme, look: &Look) -> Sheet {
    let (w, h) = SIZE;
    let mut sheet = Sheet::new(theme, w, h);
    let (back, ink, dim) = (theme.tone(Tone::CardBack), theme.tone(Tone::CardText), theme.tone(Tone::CardDim));
    let head = theme.tone(Tone::CardHead);
    let image: &mut Image = &mut sheet.image;
    image.fill(0, 0, w, h, theme.tone(Tone::CardBorder));
    image.fill(1, 1, w - 2, h - 2, head);
    image.fill(1, 20, w - 2, h - 37, back);
    dock::strip(image, (1, h - 17, w - 2, 16), 50, theme.tone(Tone::Band), head);
    let tab = theme.tone(Tone::Tab);
    let wide = font::width(look.user).clamp(30, 120);
    image.lean(12, 3, wide + 30, 14, tab);
    for i in 0..3 {
        image.lean(12 + wide + 34 + i * 6, 3, 4 - i, 14, tab);
    }
    symbol::draw(image, symbol::PADLOCK, 22, 5, theme.on);
    let time = font::width(look.time) * 4;
    if sheet.font == crate::theme::PIXEL {
        font::write_large(&mut sheet.image, look.time, (w - time) / 2 + 2, 32, 4, ink);
    } else {
        sheet.write_sized(look.time, 0, 26, w, true, ink, 400);
    }
    let image: &mut Image = &mut sheet.image;
    let (x, y, fw, fh) = FIELD;
    image.fill(x, y, fw, fh, if look.checking { dim } else { theme.tone(Tone::Chosen) });
    image.fill(x + 1, y + 1, fw - 2, fh - 2, mix(back, ink, 0.06));
    // Not how many there are beyond these.
    let dots = look.typed.min(18) as i32;
    let colour = if look.checking { dim } else { ink };
    for i in 0..dots {
        image.fill(x + fw / 2 - dots * 9 / 2 + i * 9 + 2, y + 7, 5, 5, colour);
    }
    sheet.write(look.user, 35, 7, wide + 2, false, theme.on);
    sheet.write(look.date, 20, 68, w - 40, true, dim);
    if look.typed == 0 {
        sheet.write("Password", x + 4, y + 6, fw - 8, true, dim);
    }
    let about = if look.checking { "One moment…" } else { look.about };
    sheet.write(about, 12, 110, w - 24, true, ink);
    sheet.write("Type the password, then Enter", 30, h - 13, w - 60, true, theme.tone(Tone::FootText));
    sheet.image.round_all(theme);
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::THEMES;

    #[test]
    fn the_password_is_not_told_by_its_length() {
        let look = |typed| Look { time: "14:32", date: "16 Dec", user: "someone", typed, checking: false, about: "" };
        for theme in THEMES.iter() {
            assert_ne!(draw(theme, &look(0)), draw(theme, &look(1)));
            assert_eq!(draw(theme, &look(18)), draw(theme, &look(500)));
        }
    }
}
