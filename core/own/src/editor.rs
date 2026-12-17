//! The theme editor, a page of the settings: each change is seen at once on
//! all of the desktop. Lemnis's own themes stay as they are: the first change
//! to one makes a copy that is the user's.

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use lemnis_pixels::{
    font,
    theme::{self, ORDINARY, PIXEL},
    Colour, Theme,
};
use lemnis_settings as chosen;

use crate::{
    page::{scrolled, Area, Page, Spot},
    window::{Held, Key},
};

// What can be pressed: after those of the rest of the settings.
pub const FIRST: u16 = 40;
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
const SIZE: u16 = 51;
const SEARCH: u16 = 52;
const BACK: u16 = 53;
const PICTURE: u16 = 54;
const NO_PICTURE: u16 = 55;
const NUMBER: u16 = 56;

const PARTS: [&str; 4] = ["Frame", "Text", "Canvas", "Colours"];

/// Rows of choices, by the key of theme::CHOICES, on a part.
const FRAME: [(&str, &str, &[&str]); 5] = [
    ("Frame", "style", &["Line", "Classic", "Console", "Cartridge"]),
    ("Edges", "edges", &["Pixel", "Sharp", "Round"]),
    ("In use", "mark", &["Lines", "Filled", "Corners", "Nothing"]),
    ("Title", "centred", &["Left", "Centre"]),
    ("Shadow", "shadow", &["None", "Hard"]),
];
const CANVAS: [(&str, &str, &[&str]); 2] = [
    ("Pattern", "canvas", &["Plain", "Dots", "Crosses", "Lines", "Board", "Slants"]),
    ("Blend", "blend", &["None", "Down", "Across", "Corner"]),
];
const PICTURE_ROWS: [(&str, &str, &[&str]); 2] = [
    ("Fits", "fit", &["Fill", "Whole", "Middle"]),
    ("Pattern on it", "over", &["No", "Yes"]),
];
/// Rows of numbers: their name, what each is called, and the values.
const NUMBERS: [(&str, &[&str], &[i32]); 3] = [
    ("Corners", &["Square", "One step", "Two steps"], &[0, 1, 2]),
    ("Spacing", &["Near", "Far", "Farther"], &[1, 2, 4]),
    ("Marks", &["Usual", "Thin", "Middle", "Thick"], &[0, 1, 2, 3]),
];
const COLOURS: [(&str, &str); 9] = [
    ("accent", "Accent"), ("ground", "Canvas"), ("ground2", "Canvas 2"), ("dot", "Pattern"),
    ("surface", "Window"), ("line", "Lines"), ("text", "Text"), ("dim", "Dim"), ("ink", "Ink"),
];
const ROLES: [&str; 3] = ["Window titles", "Menus and dock", "In apps"];
const LIST_ROW: i32 = 18;
const PICTURES: [&str; 8] = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "ico", "jxl"];

/// A long list shown in place of the part's rows.
enum Picking {
    /// For one of ROLES; all the computer's fonts.
    Font(usize, Vec<String>),
    /// Pictures and folders in a folder.
    Picture(PathBuf, Vec<(String, bool)>),
}

#[derive(Default)]
pub struct Editor {
    part: usize,
    /// Of COLOURS.
    colour: usize,
    /// Changed, but not written yet: the sliders are quicker than the disk.
    pending: Option<Theme>,
    written: Option<Instant>,
    naming: Option<String>,
    hex: Option<String>,
    picking: Option<Picking>,
    searched: String,
    first: usize,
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

fn number(theme: &Theme, row: usize) -> i32 {
    match row {
        0 => theme.corner,
        1 => theme.spacing,
        _ => theme.weight,
    }
}

fn set_number(theme: &mut Theme, row: usize, value: i32) {
    match row {
        0 => theme.corner = value,
        1 => theme.spacing = value,
        _ => theme.weight = value,
    }
}

fn font_of(theme: &Theme, role: usize) -> &'static str {
    [theme.title_font, theme.menu_font, theme.text_font][role.min(2)]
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

    /// Change the theme in use. Returns the setting to choose, for a copy.
    fn change(&mut self, now: &Theme, change: impl FnOnce(&mut Theme)) -> Option<String> {
        let base = self.theme(now).clone();
        let mut theme = base.clone();
        let mut copied = None;
        if !base.is_own() {
            let taken = chosen::themes();
            let free = (1..).map(|n| if n == 1 { format!("My {}", base.name) } else { format!("My {} {n}", base.name) })
                .find(|n| !taken.iter().any(|t| t.name.eq_ignore_ascii_case(n)))
                .expect("there is always another number");
            theme = Theme::from_text(&free, &base.to_text());
            copied = Some(free);
        }
        change(&mut theme);
        self.pending = Some(theme);
        // A copy is written at once, so that it can be chosen.
        if copied.is_some() || self.written.is_none_or(|t| t.elapsed() > Duration::from_millis(100)) {
            self.write();
        }
        copied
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

    fn rows(&self, page: &mut Page, theme: &Theme, rows: &[(&str, &str, &[&str])], x: i32, y: i32) -> i32 {
        for (row, (name, key, values)) in rows.iter().enumerate() {
            let y = y + row as i32 * 20;
            page.dim(name, x, y + 5, 66);
            let mut at = x + 70;
            let index = theme::CHOICES.iter().position(|(k, _)| k == key).unwrap_or(0);
            for (i, value) in values.iter().enumerate() {
                at += page.button(value, at, y, theme.choice(key) == i, (ROW, index * 8 + i)) + 3;
            }
        }
        y + rows.len() as i32 * 20
    }

    fn numbers(&self, page: &mut Page, theme: &Theme, rows: &[usize], x: i32, y: i32) -> i32 {
        for (n, row) in rows.iter().enumerate() {
            let (name, names, values) = NUMBERS[*row];
            let y = y + n as i32 * 20;
            page.dim(name, x, y + 5, 66);
            let mut at = x + 70;
            for (i, (label, value)) in names.iter().zip(values).enumerate() {
                at += page.button(label, at, y, number(theme, *row) == *value, (NUMBER, row * 8 + i)) + 3;
            }
        }
        y + rows.len() as i32 * 20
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
        let parts: Vec<(&str, bool)> = PARTS.iter().enumerate().map(|(i, p)| (*p, i == self.part)).collect();
        page.choice(&parts, x, 34, PART);
        let line = page.shade(0.18);
        page.fill(Area::new(x, 55, width, 1), line);
        let top = 62;
        if let Some(picking) = &self.picking {
            self.draw_list(page, picking, &theme, x, top, width);
        } else {
            match self.part {
                0 => {
                    let y = self.rows(page, &theme, &FRAME, x, top);
                    // Steps in at the corners are only for edges in pixels.
                    if !theme.smooth() {
                        self.numbers(page, &theme, &[0], x, y);
                    }
                }
                1 => self.draw_text(page, &theme, x, top, width),
                2 => self.draw_canvas(page, &theme, x, top, width),
                _ => self.draw_colours(page, &theme, x, top, width),
            }
        }
        if !self.trouble.is_empty() {
            page.sheet.write(&self.trouble, x, page.height - 14, width, false, page.theme.accent);
        }
    }

    fn draw_text(&self, page: &mut Page, theme: &Theme, x: i32, y: i32, width: i32) {
        for role in 0..ROLES.len() {
            let y = y + role as i32 * 24;
            page.dim(ROLES[role], x, y + 5, 96);
            let font = font_of(theme, role);
            let area = Area::new(x + 100, y, width - 100, 18);
            page.wide_button("", area, false, (FONT, role));
            page.in_font(font, font_name(font), area.x + 6, area.y + 5, area.width - 12, page.theme.text);
        }
        let y = y + 3 * 24 + 6;
        page.dim("Size", x, y + 6, 96);
        let size = (theme.font_size - 70) as f64 / 80.0;
        page.slider(Area::new(x + 100, y, width - 150, 18), size, (SIZE, 0));
        page.dim(&format!("{}%", theme.font_size), x + width - 40, y + 6, 40);
        page.dim("The size is that of ordinary fonts; Pixel is", x, y + 30, width);
        page.dim("always as large as Lemnis's pixels.", x, y + 43, width);
    }

    fn draw_canvas(&self, page: &mut Page, theme: &Theme, x: i32, y: i32, width: i32) {
        let y = self.rows(page, theme, &CANVAS[..1], x, y);
        let y = self.numbers(page, theme, &[1, 2], x, y);
        let y = self.rows(page, theme, &CANVAS[1..], x, y);
        page.dim("Its colours are on Colours: Canvas, Canvas 2, Pattern.", x, y + 4, width);
        let y = y + 22;
        page.dim("Picture", x, y + 5, 66);
        let name = Path::new(theme.picture).file_name().map(|n| n.to_string_lossy().into_owned());
        let shown = name.as_deref().unwrap_or("None");
        let room = width - 70 - 60;
        page.wide_button("", Area::new(x + 70, y, room, 16), false, (PICTURE, 0));
        page.written(shown, x + 76, y + 4, room - 12, page.theme.text);
        page.wide_button("None", Area::new(x + width - 56, y, 56, 16), false, (NO_PICTURE, 0));
        if !theme.picture.is_empty() {
            self.rows(page, theme, &PICTURE_ROWS, x, y + 20);
        }
    }

    fn draw_colours(&self, page: &mut Page, theme: &Theme, x: i32, y: i32, width: i32) {
        let wide = (width - 4 * 4) / 5;
        for (i, (key, name)) in COLOURS.iter().enumerate() {
            let area = Area::new(x + (i as i32 % 5) * (wide + 4), y + (i as i32 / 5) * 34, wide, 14);
            let edge = if i == self.colour { page.theme.focus() } else { page.shade(0.5) };
            page.fill(Area::new(area.x - 1, area.y - 1, area.width + 2, area.height + 2), edge);
            if i == self.colour {
                page.fill(Area::new(area.x - 2, area.y - 2, area.width + 4, area.height + 4), edge);
            }
            page.fill(area, theme.colour(key));
            let ink = if i == self.colour { page.theme.text } else { page.theme.dim };
            let room = wide + 4;
            let beside = (room - font::width(&font::fit(name, room))).max(0) / 2;
            page.sheet.write(name, area.x - 2 + beside, area.y + 19, room, false, ink);
            page.spot(Area::new(area.x, area.y, area.width, 30), (SWATCH, i));
        }
        let y = y + 74;
        let colour = theme.colour(COLOURS[self.colour].0);
        let (hue, vivid, light) = hsl(colour);
        for (i, (name, value, what)) in [("Hue", hue, HUE), ("Colour", vivid, VIVID), ("Light", light, LIGHT)].into_iter().enumerate() {
            let y = y + i as i32 * 20;
            page.dim(name, x, y + 6, 44);
            page.slider(Area::new(x + 46, y, width - 112, 18), value, (what, 0));
        }
        let hex = self.hex.clone().unwrap_or_else(|| format!("#{colour:06x}"));
        page.field(&hex, "", Area::new(x + width - 58, y + 1, 58, 17), self.hex.is_some(), (HEX, 0));
    }

    fn list_rows(&self, height: i32) -> usize {
        ((height - 62 - 24 - 18) / LIST_ROW).max(1) as usize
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
        }
    }

    pub fn wheel(&mut self, steps: f64, height: i32) {
        let all = match &self.picking {
            Some(Picking::Font(_, all)) => self.shown_fonts(all).len(),
            Some(Picking::Picture(folder, all)) => all.len() + folder.parent().is_some() as usize,
            None => return,
        };
        self.first = scrolled(self.first, steps, self.list_rows(height), all);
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
        let colour = COLOURS[self.colour].0;
        let (hue, vivid, light) = hsl(self.theme(now).colour(colour));
        match what {
            PART => {
                self.part = i;
                self.picking = None;
                None
            }
            ROW => {
                let key = theme::CHOICES.get(i / 8)?.0;
                self.change(now, |t| t.choose(key, i % 8))
            }
            NUMBER => {
                let value = *NUMBERS.get(i / 8)?.2.get(i % 8)?;
                self.change(now, |t| set_number(t, i / 8, value))
            }
            SWATCH => {
                self.colour = i;
                None
            }
            HUE => self.change(now, |t| t.set_colour(colour, from_hsl(along, vivid, light))),
            VIVID => self.change(now, |t| t.set_colour(colour, from_hsl(hue, along, light))),
            LIGHT => self.change(now, |t| t.set_colour(colour, from_hsl(hue, vivid, along))),
            SIZE => {
                let size = 70 + (along * 80.0 / 5.0).round() as i32 * 5;
                self.change(now, |t| t.font_size = size.clamp(70, 150))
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
                None
            }
            PICKED => self.picked(now, i),
            NAME => {
                self.naming.get_or_insert_with(|| now.name.to_string());
                None
            }
            HEX => {
                self.hex.get_or_insert_with(|| format!("#{:06x}", now.colour(colour)));
                None
            }
            FORGET => {
                if let Err(e) = chosen::forget_theme(now.name) {
                    self.trouble = format!("Not deleted: {e}");
                }
                self.pending = None;
                Some(theme::THEMES[0].name.into())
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
                self.change(now, |t| match role {
                    0 => t.title_font = font,
                    1 => t.menu_font = font,
                    _ => t.text_font = font,
                })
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
                let path = theme::keep(&path.to_string_lossy());
                self.change(now, |t| t.picture = path)
            }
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
        let theme = Theme::from_text(name, &self.theme(now).to_text());
        if let Err(e) = chosen::keep_theme(now.name, &theme) {
            self.trouble = format!("Not kept: {e}");
            return None;
        }
        self.pending = None;
        Some(name.into())
    }

    /// Returns the theme to choose, if there is a new one.
    pub fn typed(&mut self, now: &Theme, key: Key, _: Held) -> Option<String> {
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
                    match value {
                        Some(value) => {
                            let colour = COLOURS[self.colour].0;
                            return self.change(now, |t| t.set_colour(colour, value));
                        }
                        None => self.trouble = "Six letters of 0-9 and a-f, as #3f8fd8".into(),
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
    fn rows_say_what_is_set() {
        let mut theme = theme::THEMES[3].clone();
        for (key, values) in theme::CHOICES {
            for i in 0..values.len() {
                theme.choose(key, i);
                assert_eq!(theme.choice(key), i, "{key}");
            }
        }
        for (row, (_, _, values)) in NUMBERS.iter().enumerate() {
            for value in *values {
                set_number(&mut theme, row, *value);
                assert_eq!(number(&theme, row), *value);
            }
        }
        for (_, key, values) in FRAME.iter().chain(&CANVAS).chain(&PICTURE_ROWS) {
            let all = theme::CHOICES.iter().find(|(k, _)| k == key).unwrap().1;
            assert_eq!(all.len(), values.len(), "{key}");
        }
    }
}
