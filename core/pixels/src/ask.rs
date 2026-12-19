//! Something on the computer wants the password: what for, and a place for it.

use crate::{list, mix, theme::Tone, Sheet, Theme};

pub const SIZE: (i32, i32) = (260, 122);

pub struct Look<'a> {
    /// What is wanted, in at most two lines.
    pub wanted: &'a [String],
    /// Whose password.
    pub user: &'a str,
    pub typed: usize,
    pub checking: bool,
    pub wrong: &'a str,
}

/// How long a line of what is wanted may be.
pub const LINE: i32 = SIZE.0 - 24;

pub fn draw(theme: &Theme, look: &Look) -> Sheet {
    let (w, h) = SIZE;
    let mut sheet = Sheet::new(theme, w, h);
    let (ink, dim, back) = list::card(&mut sheet, theme, "Password needed");
    for (i, line) in look.wanted.iter().take(2).enumerate() {
        sheet.write(line, 12, 28 + i as i32 * 13, LINE, true, ink);
    }
    let (x, y, fw, fh) = (40, 60, w - 80, 18);
    sheet.image.round_box(x as f64, y as f64, fw as f64, fh as f64, 7.0, if look.checking { dim } else { theme.tone(Tone::Chosen) });
    sheet.image.round_box(x as f64 + 1.0, y as f64 + 1.0, fw as f64 - 2.0, fh as f64 - 2.0, 6.0, mix(back, ink, 0.06));
    let dots = look.typed.min(18) as i32;
    for i in 0..dots {
        let colour = if look.checking { dim } else { ink };
        sheet.image.round_box((x + fw / 2 - dots * 9 / 2 + i * 9 + 2) as f64, (y + 7) as f64, 5.0, 5.0, 2.5, colour);
    }
    if look.typed == 0 {
        sheet.write(&format!("Password of {}", look.user), x + 4, y + 6, fw - 8, true, dim);
    }
    let about = if look.checking { "One moment…" } else { look.wrong };
    sheet.write(about, 12, 86, w - 24, true, ink);
    sheet.write("Enter: allow it   Esc: do not", 12, h - 12, w - 24, true, dim);
    sheet.image.round_all(theme);
    sheet
}
