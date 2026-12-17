//! The settings: all of Lemnis's own, and of the computer what one needs every
//! day. Lemnis hears of a change as it is made.

use std::{
    ffi::OsString,
    fs,
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant},
};

use lemnis_apps::Places;
use lemnis_pixels::{symbol::{self, Symbol}, theme::{Ground, Tone}, Theme};
use lemnis_settings as chosen;

use crate::{
    editor::{self, Editor},
    page::{scrolled, Area, Page, Spot, ROW},
    system::{self, Network, Sound},
    window::{App, Button, Held, Key, Press, Wake, Want, TEXT},
};

const TABS: [(&str, &str); 10] = [
    ("look", "Look"), ("theme", "Theme"), ("screen", "Screen"), ("mouse", "Mouse"), ("keyboard", "Keyboard"),
    ("sound", "Sound"), ("network", "Network"), ("apps", "Apps"), ("keys", "Keys"),
    ("canvas", "Canvas"),
];
const SIDE: i32 = 92;

// What can be pressed.
const TAB: u16 = 0;
const THEME: u16 = 1;
const CLOCK: u16 = 2;
const SCALE: u16 = 3;
const SWITCH: u16 = 4;
const SPEED: u16 = 5;
const POINTER: u16 = 6;
const POINTER_SIZE: u16 = 7;
const LAYOUT: u16 = 8;
const SEARCH: u16 = 9;
const DELAY: u16 = 10;
const RATE: u16 = 11;
const WINDOW_KEY: u16 = 12;
const OUT: u16 = 13;
const INTO: u16 = 14;
const LOUD: u16 = 15;
const LISTEN: u16 = 16;
const MUTE: u16 = 17;
const WIRELESS: u16 = 18;
const WIFI: u16 = 19;
const PASSWORD: u16 = 20;
const JOIN: u16 = 21;
const KIND: u16 = 22;
const CHOICE: u16 = 23;
const LOOK_AGAIN: u16 = 24;
const HABIT: u16 = 25;
const CORNER: u16 = 26;
const OPENS: u16 = 27;
const OPENING: [(&str, &str); 2] = [("new-width", "Width"), ("new-height", "Height")];
const SHARES: [(&str, &str); 5] = [
    ("app", "As the app asks"), ("full", "All of it"), ("three-quarters", "Three quarters"), ("half", "Half"),
    ("quarter", "A quarter"),
];

/// How windows and the canvas go along with the mouse: the setting, what it is
/// called, and what it is when on.
const HABITS: [(&str, &str, &str); 6] = [
    ("canvas-drag", "A drag on the canvas draws a box round windows", "select"),
    ("edge-snap", "A window moved to an edge takes half the screen", "yes"),
    ("wheel-size", "The wheel sizes a window that is being moved", "yes"),
    ("grid-snap", "A moved window slides onto the grid", "yes"),
    ("guides", "Lines show what a moved window is in line with", "yes"),
    ("dock-perf", "The processor and the memory in the dock", "yes"),
];
const CORNERS: [(&str, &str); 4] = [
    ("corner-top-left", "Top left"), ("corner-top-right", "Top right"),
    ("corner-bottom-left", "Bottom left"), ("corner-bottom-right", "Bottom right"),
];
/// What a corner of the screen can do, and how it is said.
const DOES: [(&str, &str); 9] = [
    ("nothing", "Nothing"), ("windows", "Show all windows"), ("reveal", "Spread them out"), ("back", "Previous view"), ("home", "Go home"),
    ("centre", "Centre the window"), ("tidy", "Tidy up"), ("line-up", "Line up"), ("lock", "Lock"),
];

const SCALES: [f64; 6] = [1.0, 1.25, 1.5, 1.75, 2.0, 2.5];
const SIZES: [i32; 5] = [16, 24, 32, 48, 64];
const SWITCHES: [(&str, &str); 6] = [
    ("pointer-even", "The same speed, however fast the hand"),
    ("left-handed", "Left-handed: the buttons change places"),
    ("natural-wheel", "The wheel moves the page, not the view"),
    ("natural-touchpad", "The touchpad moves the page, not the view"),
    ("tap", "A tap on the touchpad is a click"),
    ("", ""),
];
const KINDS: [(&str, &str, &[&str]); 6] = [
    ("Terminal", "TerminalEmulator", &["x-scheme-handler/terminal"]),
    ("Web", "WebBrowser", &["x-scheme-handler/https", "x-scheme-handler/http", "text/html"]),
    ("Files", "FileManager", &["inode/directory"]),
    ("Texts", "TextEditor", &["text/plain"]),
    ("Pictures", "Graphics", &["image/png", "image/jpeg", "image/webp", "image/gif"]),
    ("Videos", "Video", &["video/mp4", "video/x-matroska", "video/webm"]),
];
const KEYS: [(&str, &str); 20] = [
    ("Super", "all apps; type to search"),
    ("Super + Enter", "a terminal"),
    ("Super + Q", "close the window"),
    ("Super + F", "fill the screen, and back"),
    ("Super + Tab", "the window longest unused"),
    ("Super + arrows", "the next window that way"),
    ("Super + 0", "show all windows"),
    ("Super + 1", "this window at its full size"),
    ("Super + V", "what was copied"),
    ("Super + T", "the next theme"),
    ("Super + L", "lock the screen"),
    ("Super + Esc", "sleep, log out, shut down"),
    ("Super + drag", "move a window from anywhere"),
    ("Super + right drag", "make it larger or smaller"),
    ("Super + wheel", "nearer and farther"),
    ("Drag the canvas", "move the view"),
    ("Wheel on the canvas", "nearer and farther"),
    ("Print", "a picture of the screen"),
    ("Shift + Print", "of a part of it"),
    ("Alt + Print", "of the window in use"),
];

enum Found {
    Sound(Result<Sound, String>),
    Network(Result<Network, String>),
    Joined(String, Result<(), String>),
    Apps(Vec<Choice>),
}

struct Choice {
    id: String,
    name: String,
    /// Of KINDS.
    kind: usize,
    used: bool,
}

pub struct Settings {
    now: chosen::Settings,
    tab: usize,
    first: usize,
    /// Keyboards: how the system calls each, and how people do.
    layouts: Vec<(String, String)>,
    searched: String,
    pointers: Vec<String>,
    sound: Option<Result<Sound, String>>,
    network: Option<Result<Network, String>>,
    /// The network whose password is asked for, and what was typed.
    asked: Option<(String, String)>,
    joining: Option<String>,
    trouble: String,
    apps: Vec<Choice>,
    kind: usize,
    tell: Sender<Found>,
    found: Receiver<Found>,
    wake: Wake,
    /// Being dragged: not asked again at each step, nor written.
    last: Option<(Spot, Instant)>,
    asking: bool,
    asked_at: Option<Instant>,
    wants: Vec<Want>,
    editor: Editor,
    /// Of the page, as it was drawn last.
    height: i32,
    /// The theme in use, as it was read last.
    theme: &'static Theme,
}

impl Settings {
    pub fn new(wake: Wake, words: Vec<OsString>) -> Self {
        let (tell, found) = mpsc::channel();
        let tab = words.first().and_then(|w| TABS.iter().position(|(id, _)| *w == **id)).unwrap_or(0);
        let mut settings = Self {
            now: chosen::Settings::read(), tab: 0, first: 0, layouts: layouts(), searched: String::new(),
            pointers: pointers(), sound: None, network: None, asked: None, joining: None,
            trouble: String::new(), apps: Vec::new(), kind: 0, tell, found, wake, last: None,
            asking: false, asked_at: None, wants: Vec::new(), editor: Editor::default(), height: 0,
            theme: chosen::theme(&chosen::Settings::read().get("theme")),
        };
        settings.open(tab);
        settings
    }

    fn open(&mut self, tab: usize) {
        self.tab = tab;
        self.first = 0;
        self.searched.clear();
        self.asked = None;
        self.trouble.clear();
        match TABS[tab].0 {
            "keyboard" => self.first = self.layout_rows().iter().position(|i| self.is_layout(*i)).unwrap_or(0).saturating_sub(3),
            "apps" if self.apps.is_empty() => self.beside(|| Found::Apps(apps())),
            _ => self.look(false),
        }
    }

    /// Ask again how the sound or the network is.
    fn look(&mut self, anew: bool) {
        match TABS[self.tab].0 {
            _ if self.asking => {}
            "sound" => {
                self.asking = true;
                self.beside(|| Found::Sound(system::sound()));
            }
            "network" => {
                self.asking = true;
                self.beside(move || Found::Network(system::network(anew)));
            }
            _ => {}
        }
        self.asked_at = Some(Instant::now());
    }

    fn beside(&self, what: impl FnOnce() -> Found + Send + 'static) {
        let (tell, wake) = (self.tell.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let _ = tell.send(what());
            wake.wake();
        });
    }

    /// Change something, then see how it is.
    fn then_sound(&self, change: impl FnOnce() -> Result<(), String> + Send + 'static) {
        self.beside(move || Found::Sound(change().and_then(|_| system::sound())));
    }

    fn choose(&mut self, name: &str, value: &str) {
        if let Err(e) = chosen::keep(name, value) {
            self.trouble = format!("Not kept: {e}");
        }
        self.now = chosen::Settings::read();
    }

    fn layout_rows(&self) -> Vec<usize> {
        let searched = self.searched.to_lowercase();
        (0..self.layouts.len()).filter(|i| self.layouts[*i].1.to_lowercase().contains(&searched)).collect()
    }

    fn is_layout(&self, index: usize) -> bool {
        let now = self.now.get("keyboard");
        let now = if now.is_empty() { started_with() } else { now };
        self.layouts[index].0 == now
    }

    // ---- how it looks ---------------------------------------------------

    fn draw_look(&mut self, page: &mut Page, x: i32, width: i32) {
        page.heading("Theme", x, 12, width);
        let wide = (width - 18) / 4;
        let all = chosen::themes();
        for (i, theme) in all.iter().enumerate() {
            let area = Area::new(x + (i as i32 % 4) * (wide + 6), 30 + (i as i32 / 4) * 72, wide, 66);
            small(page, theme, area, theme.name == page.theme.name);
            page.spot(area, (THEME, i));
        }
        let y = 30 + all.len().div_ceil(4) as i32 * 72;
        page.button("Change this theme", x, y, false, (TAB, 1));
        page.heading("Clock", x, y + 26, width);
        let half = self.now.get("clock") == "12";
        page.choice(&[("14:32", !half), ("2:32", half)], x, y + 44, CLOCK);
    }

    fn draw_screen(&mut self, page: &mut Page, x: i32, width: i32) {
        page.heading("How large everything is", x, 12, width);
        let scale = self.now.number("scale", 0.5, 4.0);
        let names: Vec<(String, bool)> =
            SCALES.iter().map(|s| (format!("{:.0}%", s * 100.0), (s - scale).abs() < 0.01)).collect();
        let names: Vec<(&str, bool)> = names.iter().map(|(n, on)| (n.as_str(), *on)).collect();
        page.choice(&names, x, 30, SCALE);
        page.dim("Windows on the canvas can be made larger or smaller", x, 56, width);
        page.dim("with the wheel too; this is for the dock and texts.", x, 69, width);
    }

    fn draw_mouse(&mut self, page: &mut Page, x: i32, width: i32) {
        page.heading("Speed", x, 12, width);
        page.dim("Slow", x, 33, 30);
        page.slider(Area::new(x + 34, 28, width - 74, 18), (self.now.number("pointer-speed", -1.0, 1.0) + 1.0) / 2.0, (SPEED, 0));
        page.dim("Fast", x + width - 32, 33, 32);
        for (i, (name, text)) in SWITCHES.iter().enumerate().filter(|(_, s)| !s.0.is_empty()) {
            page.switch(text, x, 52 + i as i32 * 19, width, self.now.is_on(name), (SWITCH, i));
        }
        page.heading("Pointer", x, 156, width);
        let size = self.now.number("pointer-size", 8.0, 128.0) as i32;
        let names: Vec<(String, bool)> = SIZES.iter().map(|s| (s.to_string(), *s == size)).collect();
        let names: Vec<(&str, bool)> = names.iter().map(|(n, on)| (n.as_str(), *on)).collect();
        page.choice(&names, x, 173, POINTER_SIZE);
        let shown = self.room(page.height, 196);
        let now = self.now.get("pointer-theme");
        for (row, i) in (self.first..self.pointers.len()).take(shown).enumerate() {
            let area = Area::new(x, 196 + row as i32 * ROW, width - 8, ROW);
            page.row(area, self.pointers[i] == now, (POINTER, i));
            page.text(&self.pointers[i], area.x + 8, area.y + 6, area.width - 12);
        }
        page.bar(Area::new(x + width - 4, 196, 3, shown as i32 * ROW), self.first, shown, self.pointers.len());
    }

    fn draw_canvas(&mut self, page: &mut Page, x: i32, width: i32) {
        page.heading("Windows", x, 12, width);
        for (i, (name, text, on)) in HABITS.iter().enumerate() {
            page.switch(text, x, 28 + i as i32 * 19, width, self.now.get(name) == *on, (HABIT, i));
        }
        page.heading("The screen's corners", x, 153, width);
        for (i, (name, text)) in CORNERS.iter().enumerate() {
            let y = 169 + i as i32 * 21;
            let now = self.now.get(name);
            let does = DOES.iter().find(|(v, _)| *v == now).map_or("Nothing", |(_, t)| t);
            page.dim(text, x + 4, y + 5, 96);
            page.wide_button(does, Area::new(x + 104, y, width - 104, 17), false, (CORNER, i));
        }
        page.dim("A press goes on to the next one.", x + 4, 257, width);
        page.heading("A new window", x, 275, width);
        for (i, (name, text)) in OPENING.iter().enumerate() {
            let y = 291 + i as i32 * 21;
            let now = self.now.get(name);
            let share = SHARES.iter().find(|(v, _)| *v == now).map_or(SHARES[0].1, |(_, t)| t);
            page.dim(text, x + 4, y + 5, 96);
            page.wide_button(share, Area::new(x + 104, y, width - 104, 17), false, (OPENS, i));
        }
    }

    fn draw_keyboard(&mut self, page: &mut Page, x: i32, width: i32) {
        page.heading("Window key", x, 12, width);
        let alt = self.now.get("window-key") == "alt";
        page.choice(&[("Super", !alt), ("Alt", alt)], x, 29, WINDOW_KEY);
        page.heading("A key held down", x, 54, width);
        let (delay, rate) = (self.now.number("repeat-delay", 100.0, 2000.0), self.now.number("repeat-rate", 0.0, 100.0));
        page.dim("Waits", x, 74, 50);
        page.slider(Area::new(x + 50, 69, width - 100, 18), (delay - 150.0) / 850.0, (DELAY, 0));
        page.dim(&format!("{delay:.0} ms"), x + width - 44, 74, 44);
        page.dim("Repeats", x, 93, 50);
        page.slider(Area::new(x + 50, 88, width - 100, 18), (rate - 5.0) / 65.0, (RATE, 0));
        page.dim(&format!("{rate:.0}/s"), x + width - 44, 93, 44);
        page.heading("Letters", x, 114, width);
        page.field(&self.searched, "Type to search", Area::new(x, 130, width, 17), !self.searched.is_empty(), (SEARCH, 0));
        let rows = self.layout_rows();
        let shown = self.room(page.height, 152);
        for (row, i) in rows.iter().skip(self.first).take(shown).enumerate() {
            let area = Area::new(x, 152 + row as i32 * ROW, width - 8, ROW);
            page.row(area, self.is_layout(*i), (LAYOUT, *i));
            page.text(&self.layouts[*i].1, area.x + 8, area.y + 6, area.width - 12);
        }
        page.bar(Area::new(x + width - 4, 152, 3, shown as i32 * ROW), self.first, shown, rows.len());
    }

    fn draw_sound(&mut self, page: &mut Page, x: i32, width: i32) {
        let sound = match &self.sound {
            None => return page.dim("One moment…", x, 14, width),
            Some(Err(e)) => return page.dim(&format!("The sound cannot be asked: {e}"), x, 14, width),
            Some(Ok(sound)) => sound,
        };
        let mut y = 12;
        for (title, all, kind, level) in [("Heard from", &sound.out, OUT, LOUD), ("Spoken into", &sound.into, INTO, LISTEN)] {
            page.heading(title, x, y, width);
            y += 16;
            if all.is_empty() {
                page.dim("There is none", x + 4, y + 5, width);
                y += ROW;
            }
            for (i, device) in all.iter().enumerate().take(5) {
                let area = Area::new(x, y, width, ROW);
                page.row(area, device.used, (kind, i));
                page.text(&device.name, x + 8, y + 6, width - 12);
                y += ROW;
            }
            if let Some(i) = all.iter().position(|d| d.used) {
                let device = &all[i];
                let symbol: Symbol = match (kind, device.off) {
                    (OUT, false) => symbol::SOUND,
                    (OUT, true) => symbol::SILENT,
                    (_, false) => symbol::MICROPHONE,
                    _ => symbol::SILENT,
                };
                page.symbol_button(symbol, x, y + 5, (MUTE, (kind == INTO) as usize));
                page.slider(Area::new(x + 26, y + 4, width - 64, 18), if device.off { 0.0 } else { device.level }, (level, i));
                let words = if device.off { "off".into() } else { format!("{:.0}%", device.level * 100.0) };
                page.dim(&words, x + width - 30, y + 9, 30);
            }
            y += 34;
        }
    }

    fn draw_network(&mut self, page: &mut Page, x: i32, width: i32) {
        let network = match &self.network {
            None => return page.dim("One moment…", x, 14, width),
            Some(Err(e)) => return page.dim(&format!("The network cannot be asked: {e}"), x, 14, width),
            Some(Ok(network)) => network,
        };
        page.heading("By cable", x, 12, width);
        page.symbol(symbol::WIRED, Area::new(x, 28, 20, 14), page.theme.text);
        page.text(network.wired.as_deref().unwrap_or("Not connected"), x + 26, 32, width - 26);
        page.heading("Wi-Fi", x, 54, width);
        let Some(on) = network.wireless_on else {
            return page.dim("This computer has no Wi-Fi", x, 72, width);
        };
        page.switch("Wi-Fi is on", x, 68, width, on, (WIRELESS, 0));
        let mut top = 90;
        if let Some((name, typed)) = &self.asked {
            page.text(&format!("The password of {name}"), x, top + 3, width);
            let hidden = "*".repeat(typed.chars().count());
            page.field(&hidden, "", Area::new(x, top + 15, width - 60, 18), true, (PASSWORD, 0));
            page.wide_button("Join", Area::new(x + width - 54, top + 16, 54, 16), true, (JOIN, 0));
            top += 42;
        }
        if !self.trouble.is_empty() {
            page.sheet.write(&self.trouble, x, top + 3, width, false, page.theme.accent);
            top += 16;
        }
        if on && network.all.is_empty() {
            page.dim("Looking for networks…", x + 4, top + 6, width);
        }
        let shown = self.room(page.height - 24, top);
        for (row, (i, one)) in network.all.iter().enumerate().skip(self.first).take(shown).enumerate() {
            let area = Area::new(x, top + row as i32 * ROW, width - 8, ROW);
            page.row(area, one.used, (WIFI, i));
            for bar in 0..4 {
                let ink = if one.strength > bar * 25 { page.theme.text } else { page.shade(0.2) };
                let high = 3 + bar as i32 * 2;
                page.fill(Area::new(x + 6 + bar as i32 * 3, area.y + 13 - high, 2, high), ink);
            }
            page.text(&one.name, x + 24, area.y + 6, width - 110);
            let about = match () {
                _ if self.joining.as_ref() == Some(&one.name) => "joining…",
                _ if one.used => "connected",
                _ if one.known => "known",
                _ if !one.secret => "open",
                _ => "",
            };
            page.dim(about, x + width - 80, area.y + 6, 66);
        }
        page.bar(Area::new(x + width - 4, top, 3, shown as i32 * ROW), self.first, shown, network.all.len());
        page.button("Look again", x, page.height - 22, false, (LOOK_AGAIN, 0));
    }

    fn draw_apps(&mut self, page: &mut Page, x: i32, width: i32) {
        page.heading("What opens", x, 12, width);
        let kinds: Vec<(&str, bool)> = KINDS.iter().enumerate().map(|(i, k)| (k.0, i == self.kind)).collect();
        page.choice(&kinds, x, 30, KIND);
        let of_kind: Vec<usize> = (0..self.apps.len()).filter(|i| self.apps[*i].kind == self.kind).collect();
        if of_kind.is_empty() {
            page.dim(if self.apps.is_empty() { "One moment…" } else { "There is no such app" }, x, 60, width);
        }
        let shown = self.room(page.height, 54);
        for (row, i) in of_kind.iter().skip(self.first).take(shown).enumerate() {
            let area = Area::new(x, 54 + row as i32 * ROW, width - 8, ROW);
            page.row(area, self.apps[*i].used, (CHOICE, *i));
            page.text(&self.apps[*i].name, x + 8, area.y + 6, width - 20);
        }
        page.bar(Area::new(x + width - 4, 54, 3, shown as i32 * ROW), self.first, shown, of_kind.len());
    }

    fn draw_keys(&mut self, page: &mut Page, x: i32, width: i32) {
        page.heading("Keys", x, 12, width);
        let shown = ((page.height - 34) / 14).max(1) as usize;
        self.first = self.first.min(KEYS.len().saturating_sub(shown));
        let alt = self.now.get("window-key") == "alt";
        for (row, (keys, what)) in KEYS.iter().skip(self.first).take(shown).enumerate() {
            let y = 30 + row as i32 * 14;
            let keys = if alt { keys.replace("Super", "Alt") } else { keys.to_string() };
            page.text(&keys, x, y, 120);
            page.dim(what, x + 126, y, width - 134);
        }
        page.bar(Area::new(x + width - 4, 28, 3, shown as i32 * 14), self.first, shown, KEYS.len());
    }

    fn room(&self, height: i32, top: i32) -> usize {
        ((height - top - 6) / ROW).max(1) as usize
    }

    fn join(&mut self, name: String, password: Option<String>) {
        self.joining = Some(name.clone());
        self.asked = None;
        self.trouble.clear();
        self.beside(move || {
            let joined = system::join(&name, password.as_deref());
            Found::Joined(name, joined)
        });
    }

    fn press_network(&mut self, index: usize) {
        let Some(Ok(network)) = &self.network else { return };
        let Some(one) = network.all.get(index).cloned().filter(|_| self.joining.is_none()) else { return };
        match () {
            _ if one.used => {
                self.beside(move || Found::Network(system::leave(&one.name).and_then(|_| system::network(false))));
            }
            _ if one.known || !one.secret => self.join(one.name, None),
            _ => {
                self.trouble.clear();
                self.asked = Some((one.name, String::new()));
            }
        }
    }

    /// A slider, as it is moved: seen at once, and kept ten times a second.
    fn slide(&mut self, spot: Spot, along: f64) {
        let now = Instant::now();
        let soon = self.last.is_some_and(|(s, t)| s == spot && now - t < Duration::from_millis(100));
        if soon && along > 0.0 && along < 1.0 {
            return;
        }
        match spot.0 {
            SPEED => {
                // In the middle it is easily left at nothing.
                let speed = along * 2.0 - 1.0;
                let speed = if speed.abs() < 0.05 { 0.0 } else { speed };
                self.choose("pointer-speed", &format!("{speed:.2}"));
            }
            DELAY => self.choose("repeat-delay", &format!("{:.0}", ((150.0 + along * 850.0) / 10.0).round() * 10.0)),
            RATE => self.choose("repeat-rate", &format!("{:.0}", 5.0 + along * 65.0)),
            LOUD | LISTEN => {
                let Some(Ok(sound)) = &mut self.sound else { return };
                let all = if spot.0 == LOUD { &mut sound.out } else { &mut sound.into };
                let Some(device) = all.get_mut(spot.1) else { return };
                (device.level, device.off) = (along, false);
                let id = device.id.clone();
                self.then_sound(move || system::set_off(&id, false).and_then(|_| system::set_level(&id, along)));
            }
            _ => return,
        }
        self.last = Some((spot, now));
    }
}

/// A theme's own window on its own ground.
fn small(page: &mut Page, theme: &Theme, area: Area, used: bool) {
    let Area { x, y, width: w, height: h } = area;
    let edge = if used { page.theme.focus() } else if page.over(area) { page.shade(0.6) } else { page.shade(0.3) };
    page.fill(area, edge);
    let thick = if used { 2 } else { 1 };
    page.fill(Area::new(x + thick, y + thick, w - 2 * thick, h - 2 * thick), theme.ground);
    let (left, top, right, bottom) = (x + 2, y + 2, x + w - 2, y + h - 16);
    if theme.blend != lemnis_pixels::theme::Blend::None {
        for py in top..bottom {
            let t = (py - top) as f32 / (bottom - top).max(1) as f32;
            page.fill(Area::new(left, py, right - left, 1), lemnis_pixels::mix(theme.ground, theme.ground2, t));
        }
    }
    let step = 8 * theme.spacing.clamp(1, 4);
    for px in (left + step / 2..right).step_by(step as usize) {
        match theme.pattern {
            Ground::Plain => {}
            // Some signs of it, where they have got to.
            Ground::Rain => (0..5).for_each(|i| {
                let py = top + (px * 7 % 40 + i * 9) % (bottom - top - 6).max(1);
                page.fill(Area::new(px, py, 3, 5), lemnis_pixels::mix(theme.ground, theme.dot, 0.2 + 0.2 * i as f32));
            }),
            Ground::Lines => page.fill(Area::new(px, top, 1, bottom - top), theme.dot),
            Ground::Slants | Ground::Board => (top + step / 2..bottom).step_by(step as usize)
                .for_each(|py| page.fill(Area::new(px - 1, py - 1, 3, 3), theme.dot)),
            _ => (top + step / 2..bottom).step_by(step as usize).for_each(|py| page.fill(Area::new(px, py, 1, 1), theme.dot)),
        }
    }
    let (wx, wy, ww, wh) = (x + 10, y + 9, w - 20, h - 34);
    page.fill(Area::new(wx - 1, wy - 1, ww + 2, wh + 2), theme.edge(true));
    page.fill(Area::new(wx, wy, ww, wh), theme.surface);
    let set = theme.is_set(Tone::BarFace);
    let bar = if theme.band() || set { theme.tone(Tone::BarFace) } else { lemnis_pixels::mix(theme.surface, theme.accent, 0.3) };
    page.fill(Area::new(wx, wy, ww, 7), bar);
    if theme.band() {
        page.sheet.image.lean(wx + 2, wy + 1, ww / 2, 5, theme.accent);
    } else {
        page.fill(Area::new(wx + 2, wy + 3, ww / 2, 1), theme.accent);
    }
    for i in 0..((wh - 10) / 4).max(0) {
        page.fill(Area::new(wx + 3, wy + 10 + i * 4, ww - 8 - i * 7, 1), theme.dim);
    }
    page.fill(Area::new(x + thick, y + h - 14, w - 2 * thick, 14 - thick), page.theme.surface);
    page.sheet.write(theme.name, x + 3, y + h - 11, w - 6, true, page.theme.text);
}

impl App for Settings {
    fn id(&self) -> &'static str {
        "lemnis-settings"
    }

    fn title(&self) -> String {
        format!("Settings — {}", TABS[self.tab].1)
    }

    fn size(&self) -> ((i32, i32), (i32, i32)) {
        ((520, 380), (440, 340))
    }

    fn draw(&mut self, page: &mut Page) {
        self.height = page.height;
        let side = self.theme.tone(Tone::SideBack);
        page.fill(Area::new(0, 0, SIDE, page.height), side);
        let line = page.shade(0.2);
        page.fill(Area::new(SIDE, 0, 1, page.height), line);
        for (i, (_, name)) in TABS.iter().enumerate() {
            let area = Area::new(0, 8 + i as i32 * 22, SIDE, 20);
            page.row(area, i == self.tab, (TAB, i));
            page.text(name, 12, area.y + 7, SIDE - 16);
        }
        let (x, width) = (SIDE + 14, page.width - SIDE - 28);
        match TABS[self.tab].0 {
            "look" => self.draw_look(page, x, width),
            "theme" => self.editor.draw(page, self.theme, x, width),
            "screen" => self.draw_screen(page, x, width),
            "mouse" => self.draw_mouse(page, x, width),
            "canvas" => self.draw_canvas(page, x, width),
            "keyboard" => self.draw_keyboard(page, x, width),
            "sound" => self.draw_sound(page, x, width),
            "network" => self.draw_network(page, x, width),
            "apps" => self.draw_apps(page, x, width),
            _ => self.draw_keys(page, x, width),
        }
    }

    fn press(&mut self, press: Press) {
        if press.button != Button::Left {
            return;
        }
        let i = press.spot.1;
        match press.spot.0 {
            TAB => self.open(i),
            HABIT => {
                let (name, _, on) = HABITS[i.min(HABITS.len() - 1)];
                let off = if on == "select" { "pan" } else { "no" };
                let to = if self.now.get(name) == on { off } else { on };
                self.choose(name, to);
            }
            OPENS => {
                let (name, _) = OPENING[i.min(1)];
                let now = self.now.get(name);
                let next = SHARES.iter().position(|(v, _)| *v == now).map_or(1, |at| (at + 1) % SHARES.len());
                self.choose(name, SHARES[next].0);
            }
            CORNER => {
                let (name, _) = CORNERS[i.min(CORNERS.len() - 1)];
                let now = self.now.get(name);
                let next = DOES.iter().position(|(v, _)| *v == now).map_or(1, |at| (at + 1) % DOES.len());
                self.choose(name, DOES[next].0);
            }
            THEME => {
                if let Some(theme) = chosen::themes().get(i) {
                    self.choose("theme", theme.name);
                }
            }
            what if what >= editor::FIRST => {
                let along = press.along;
                if let Some(name) = self.editor.press(self.theme, press.spot, along) {
                    self.choose("theme", &name);
                }
            }
            CLOCK => self.choose("clock", ["24", "12"][i]),
            SCALE => self.choose("scale", &SCALES[i].to_string()),
            SWITCH => {
                let name = SWITCHES[i].0;
                self.choose(name, if self.now.is_on(name) { "no" } else { "yes" });
            }
            POINTER => {
                let name = self.pointers[i].clone();
                self.choose("pointer-theme", &name);
            }
            POINTER_SIZE => self.choose("pointer-size", &SIZES[i].to_string()),
            WINDOW_KEY => self.choose("window-key", ["super", "alt"][i]),
            LAYOUT => {
                let name = self.layouts[i].0.clone();
                self.choose("keyboard", &name);
            }
            SPEED | DELAY | RATE | LOUD | LISTEN => {
                self.last = None;
                self.slide(press.spot, press.along);
            }
            OUT | INTO => {
                let Some(Ok(sound)) = &self.sound else { return };
                let all = if press.spot.0 == OUT { &sound.out } else { &sound.into };
                if let Some(id) = all.get(i).map(|d| d.id.clone()) {
                    self.then_sound(move || system::use_device(&id));
                }
            }
            MUTE => {
                let Some(Ok(sound)) = &self.sound else { return };
                let all = if i == 0 { &sound.out } else { &sound.into };
                if let Some((id, off)) = all.iter().find(|d| d.used).map(|d| (d.id.clone(), d.off)) {
                    self.then_sound(move || system::set_off(&id, !off));
                }
            }
            WIRELESS => {
                let on = matches!(&self.network, Some(Ok(n)) if n.wireless_on == Some(true));
                self.beside(move || Found::Network(system::set_wireless(!on).and_then(|_| system::network(false))));
            }
            WIFI => self.press_network(i),
            JOIN => self.typed(Key::Enter, Held::default()),
            LOOK_AGAIN => self.look(true),
            KIND => {
                self.kind = i;
                self.first = 0;
            }
            CHOICE => {
                let (id, kind) = (self.apps[i].id.clone(), self.apps[i].kind);
                self.apps.iter_mut().filter(|a| a.kind == kind).for_each(|a| a.used = a.id == id);
                if kind == 0 {
                    self.choose("terminal", &id);
                }
                self.beside(move || {
                    if let Err(e) = lemnis_apps::choose(&Places::from_env(), &id, KINDS[kind].2) {
                        eprintln!("not kept: {e}");
                    }
                    Found::Apps(apps())
                });
            }
            _ => {}
        }
    }

    fn released(&mut self, spot: Spot) {
        if spot.0 >= editor::FIRST {
            self.editor.released();
        }
    }

    fn drag(&mut self, spot: Spot, along: f64, _: (f64, f64)) {
        if spot.0 >= editor::FIRST {
            if let Some(name) = self.editor.press(self.theme, spot, along) {
                self.choose("theme", &name);
            }
            return;
        }
        self.slide(spot, along);
    }

    fn typed(&mut self, key: Key, held: Held) {
        if held.ctrl && (TABS[self.tab].0 != "theme" || key == Key::Letter('v')) {
            if key == Key::Letter('v') {
                self.wants.push(Want::Paste);
            }
            return;
        }
        if let Some((name, typed)) = &mut self.asked {
            match key {
                Key::Letter(c) => typed.push(c),
                Key::Back => drop(typed.pop()),
                Key::Escape => self.asked = None,
                Key::Enter if !typed.is_empty() => {
                    let (name, typed) = (name.clone(), typed.clone());
                    self.join(name, Some(typed));
                }
                _ => {}
            }
            return;
        }
        let themes = TABS[self.tab].0 == "theme";
        if self.editor.is_writing() || themes && (held.ctrl || key == Key::Escape) {
            if let Some(name) = self.editor.typed(self.theme, key, held) {
                self.choose("theme", &name);
            }
            return;
        }
        let keyboard = TABS[self.tab].0 == "keyboard";
        match key {
            Key::Letter(c) if keyboard => self.searched.push(c),
            Key::Back if keyboard => drop(self.searched.pop()),
            Key::Escape if keyboard => self.searched.clear(),
            Key::Up => return self.open(self.tab.saturating_sub(1)),
            Key::Down | Key::Tab => return self.open((self.tab + 1) % TABS.len()),
            _ => return,
        }
        self.first = 0;
    }

    fn wheel(&mut self, steps: f64, at: (i32, i32), _: Held) {
        let count = match TABS[self.tab].0 {
            _ if at.0 < SIDE => return,
            "theme" => return self.editor.wheel(self.theme, steps, self.height),
            "mouse" => self.pointers.len(),
            "keyboard" => self.layout_rows().len(),
            "apps" => self.apps.iter().filter(|a| a.kind == self.kind).count(),
            "network" => self.network.iter().flatten().map(|n| n.all.len()).sum(),
            "keys" => KEYS.len(),
            _ => return,
        };
        self.first = scrolled(self.first, steps, 5, count);
    }

    fn heard(&mut self) -> bool {
        self.now = chosen::Settings::read();
        self.theme = chosen::theme(&self.now.get("theme"));
        self.editor.heard(self.theme);
        while let Ok(found) = self.found.try_recv() {
            match found {
                Found::Sound(sound) => {
                    self.asking = false;
                    // Not under the hand that moves it.
                    if !self.last.is_some_and(|(_, t)| t.elapsed() < Duration::from_millis(400)) {
                        self.sound = Some(sound);
                    }
                }
                Found::Network(network) => {
                    self.asking = false;
                    self.network = Some(network);
                }
                Found::Joined(name, joined) => {
                    self.joining = None;
                    if let Err(e) = joined {
                        // What was kept is not right any more, or never was.
                        self.trouble = e.lines().next_back().unwrap_or("It did not work").into();
                        self.asked = Some((name, String::new()));
                    }
                    self.look(false);
                }
                Found::Apps(apps) => self.apps = apps,
            }
        }
        // It has just been turned on, perhaps: they are found one after another.
        let none = matches!(&self.network, Some(Ok(n)) if n.wireless_on == Some(true) && n.all.is_empty());
        if self.asked_at.is_some_and(|t| t.elapsed() > Duration::from_secs(if none { 2 } else { 8 })) {
            self.look(false);
        }
        true
    }

    /// A password, most of all.
    fn wants(&mut self) -> Vec<Want> {
        std::mem::take(&mut self.wants)
    }

    fn takes(&self) -> (&'static [&'static str], bool) {
        (TEXT, false)
    }

    fn given(&mut self, _: &'static str, data: Vec<u8>, _: Option<(i32, i32)>) {
        let text = String::from_utf8_lossy(&data);
        if TABS[self.tab].0 == "theme" && self.editor.is_writing() {
            return self.editor.pasted(&text);
        }
        text.trim().chars().filter(|c| !c.is_control()).for_each(|c| self.typed(Key::Letter(c), Held::default()));
    }

    fn every(&self) -> Option<Duration> {
        Some(Duration::from_secs(3))
    }
}

/// What Lemnis was started with, when nothing was chosen.
fn started_with() -> String {
    let get = |name| std::env::var(name).unwrap_or_default();
    let (layout, variant) = (get("XKB_DEFAULT_LAYOUT"), get("XKB_DEFAULT_VARIANT"));
    let layout = if layout.is_empty() { "us".into() } else { layout };
    if variant.is_empty() { layout } else { format!("{layout}+{variant}") }
}

/// As the keyboards' own list has them: "tr" is "Turkish", "tr+f" "Turkish (F)".
fn layouts() -> Vec<(String, String)> {
    let text = fs::read_to_string("/usr/share/X11/xkb/rules/evdev.lst").unwrap_or_default();
    let mut part = "";
    let mut all = Vec::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix('!') {
            part = name.trim();
            continue;
        }
        let Some((id, name)) = line.trim().split_once(char::is_whitespace) else { continue };
        let name = name.trim();
        match part {
            "layout" if id != "custom" => all.push((id.to_string(), name.to_string())),
            "variant" => {
                if let Some((layout, name)) = name.split_once(": ") {
                    all.push((format!("{layout}+{id}"), name.to_string()));
                }
            }
            _ => {}
        }
    }
    all.sort_by(|a, b| a.1.cmp(&b.1));
    all
}

/// The themes of the pointer there are.
fn pointers() -> Vec<String> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let folders = [home.join(".local/share/icons"), home.join(".icons"), "/usr/share/icons".into()];
    let mut all: Vec<String> = folders
        .iter()
        .filter_map(|f| fs::read_dir(f).ok())
        .flatten()
        .flatten()
        .filter(|e| e.path().join("cursors").is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    all.sort();
    all.dedup();
    all
}

fn apps() -> Vec<Choice> {
    let places = Places::from_env();
    let all = lemnis_apps::all(&places);
    let terminal = chosen::Settings::read().get("terminal");
    let mut choices = Vec::new();
    for (kind, (_, category, kinds)) in KINDS.iter().enumerate() {
        let used = lemnis_apps::usual(&all, &places, kinds[0], category);
        let used = all.iter().position(|a| kind == 0 && a.entry.id == terminal).or(used);
        for (i, app) in all.iter().enumerate() {
            let is = app.entry.categories.iter().any(|c| c == category) && !app.entry.terminal;
            if is || used == Some(i) {
                choices.push(Choice { id: app.entry.id.clone(), name: app.entry.name.clone(), kind, used: used == Some(i) });
            }
        }
    }
    choices
}
