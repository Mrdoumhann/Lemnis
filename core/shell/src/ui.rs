//! What stays on the screen while the canvas moves: the dock and the shelf of
//! all apps. How they look and where what is on them, `lemnis_pixels` knows;
//! here is what they do.

use std::{path::Path, time::{Instant, SystemTime}};

use lemnis_apps::{App, Places};
use lemnis_pixels::{dock, icon, list, notice, shelf, sheet, symbol, Image, Sheet, UNIT};
use lemnis_words::Words;
use serde_json::{json, Value};
use smithay::{
    backend::renderer::gles::{GlesError, GlesRenderer, GlesTexProgram},
    desktop::Window,
    input::keyboard::{keysyms as key, Keysym},
    reexports::calloop::{
        channel::{self, Sender},
        timer::{TimeoutAction, Timer},
    },
    utils::{Physical, Rectangle},
    wayland::{compositor::with_states, shell::xdg::XdgToplevelSurfaceData},
};

use crate::{
    clock,
    menu::{self, Menu},
    picture::{Crisp, Picture},
    settings,
    sound::{Ask, Level},
    state::{Lemnis, Placed},

};

pub(crate) const LEFT: u32 = 0x110;
const RIGHT: u32 = 0x111;
pub(crate) const MIDDLE: u32 = 0x112;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Over {
    Dock(dock::Spot),
    Shelf(shelf::Spot),
    /// By its id.
    Notice(u32, notice::Spot),
    Menu(list::Spot),
    /// Anywhere, while a password is asked for.
    Asked,
    /// Anywhere else while the shelf is open.
    Beside,
}

/// A key while the shelf is open.
#[derive(Debug, Clone, Copy)]
pub enum Typed {
    Letter(char),
    Back,
    Clear,
    Open,
    Leave,
    Go(i32, i32),
    /// To the first or the last.
    End(bool),
}

impl Typed {
    pub fn from(sym: Keysym, ctrl: bool) -> Option<Self> {
        Some(match sym.raw() {
            key::KEY_Escape => Self::Leave,
            key::KEY_Return | key::KEY_KP_Enter => Self::Open,
            key::KEY_BackSpace if ctrl => Self::Clear,
            key::KEY_BackSpace => Self::Back,
            key::KEY_Left => Self::Go(-1, 0),
            key::KEY_Right | key::KEY_Tab => Self::Go(1, 0),
            key::KEY_ISO_Left_Tab => Self::Go(-1, 0),
            key::KEY_Up => Self::Go(0, -1),
            key::KEY_Down => Self::Go(0, 1),
            key::KEY_Page_Up => Self::Go(0, -3),
            key::KEY_Page_Down => Self::Go(0, 3),
            key::KEY_Home => Self::End(false),
            key::KEY_End => Self::End(true),
            _ if ctrl => return None,
            _ => Self::Letter(sym.key_char().filter(|c| !c.is_control())?),
        })
    }
}

#[derive(Default)]
struct Shelf {
    searched: String,
    /// Of all apps, in order; from as many as there are apps on, a folder.
    found: Vec<usize>,
    /// Those in folders: each its name and its apps.
    folders: Vec<(String, Vec<usize>)>,
    /// The one that is open.
    folder: Option<usize>,
    /// Of those found.
    chosen: usize,
    /// The first row in view.
    row: usize,
    /// Of the wheel, less than a row.
    rest: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Sign {
    Perf,
    /// An app's own, by its place among them.
    #[cfg(feature = "screen")]
    Tray(usize),
    Missed,
    #[cfg(feature = "screen")]
    Network,
    Sound,
    #[cfg(feature = "screen")]
    Computer,
}

/// One place in the dock: an app, or a window no app is known for.
struct Item {
    /// The app's id, or what the window calls itself.
    id: String,
    app: Option<usize>,
    /// The one used last at the end.
    windows: Vec<Window>,
}

/// All the pictures depend on, to know when they are to be drawn again.
#[derive(PartialEq)]
struct DockIs {
    theme: &'static lemnis_pixels::Theme,
    scale: f64,
    place: dock::Place,
    tiles: Vec<(String, bool, bool)>,
    hover: Option<dock::Spot>,
    name: String,
    time: (String, String),
    signs: Vec<dock::Sign>,
    scan: usize,
}

#[derive(PartialEq)]
struct ShelfIs {
    folder: Option<usize>,
    theme: &'static lemnis_pixels::Theme,
    scale: f64,
    place: shelf::Place,
    searched: String,
    shown: Vec<(usize, bool)>,
    chosen: usize,
    row: usize,
    scan: usize,
}

#[derive(Default)]
pub struct Ui {
    apps: Vec<App>,
    stamp: Vec<Option<SystemTime>>,
    /// How many times the apps were read.
    pub scan: usize,
    reading: bool,
    found: Option<Sender<Option<(Vec<App>, Vec<Option<SystemTime>>)>>>,
    /// The ids of those kept in the dock.
    kept: Vec<String>,
    /// The ids of the others that are open, as they came.
    open: Vec<String>,
    /// How many places the dock has for these.
    places: usize,
    shelf: Option<Shelf>,
    pub hover: Option<Over>,
    pub sound: Option<Level>,
    #[cfg(feature = "screen")]
    pub network: Option<crate::system::Network>,
    /// Of the wheel on the sign for the sound, less than a notch.
    rest: f64,
    armed: Option<(Over, u32)>,
    unknown: Option<[Image; 2]>,
    dock_drawn: Option<(DockIs, Drawn)>,
    shelf_drawn: Option<(ShelfIs, Drawn)>,
    pub menu: Option<Menu>,
    pub menu_drawn: Option<(menu::Is, Drawn)>,
}

impl Ui {
    pub fn is_open(&self) -> bool {
        self.shelf.is_some() || self.menu.is_some()
    }

    /// The first there is of those names.
    pub fn app_named(&self, names: &[String]) -> Option<&App> {
        let found = names.iter().find_map(|name| lemnis_apps::of_window(&self.apps, name))?;
        self.apps.get(found)
    }

    /// The topmost first.
    pub fn elements(&self, program: &GlesTexProgram) -> Vec<Crisp> {
        let mut all = Vec::new();
        for drawn in [self.menu_drawn.as_ref().map(|d| &d.1), self.shelf_drawn.as_ref().map(|d| &d.1), self.dock_drawn.as_ref().map(|d| &d.1)] {
            all.extend(drawn.into_iter().flat_map(|d| d.elements(program)));
        }
        all
    }
}

/// A sheet on the card, the words on it first, and where each is on the screen.
pub struct Drawn(Vec<(Picture, Rectangle<i32, Physical>)>);

impl Drawn {
    pub fn elements<'a>(&'a self, program: &'a GlesTexProgram) -> impl Iterator<Item = Crisp> + 'a {
        self.0.iter().map(|(p, area)| p.at(*area, program))
    }

    pub fn new(
        sheet: &Sheet,
        at: (i32, i32),
        scale: f64,
        fonts: &mut Words,
        renderer: &mut GlesRenderer,
    ) -> Result<Self, GlesError> {
        let unit = UNIT as f64 * scale;
        let px = |v: i32| (v as f64 * unit).round() as i32;
        let mut all = Vec::new();
        for words in &sheet.words {
            let line = fonts.line_in(words.font, &words.text, 7.0 * unit * words.size as f64 / 100.0, words.room as f64 * unit);
            if line.width() == 0 {
                continue;
            }
            let beside = if words.centred { (px(words.room) - line.width()) / 2 } else { 0 };
            let (pixels, size) = line.draw(fonts, words.ink, px(sheet::LINE * words.size.max(100) / 100));
            let place = (px(at.0 + words.x) + beside, px(at.1 + words.y));
            let area = Rectangle::new(place.into(), size.into());
            all.push((Picture::new(renderer, &pixels, size)?, area));
        }
        let image = &sheet.image;
        let (left, top) = (px(at.0), px(at.1));
        // Drawn at the screen's pixels, unless it was not; then made as large.
        let size = match image.density() == unit {
            true => image.size(),
            false => (px(at.0 + image.width) - left, px(at.1 + image.height) - top),
        };
        let picture = Picture::new(renderer, &image.bytes(), image.size())?;
        all.push((picture, Rectangle::new((left, top).into(), size.into())));
        Ok(Self(all))
    }
}

/// Read the apps, and keep the time.
pub fn listen(state: &mut Lemnis) -> Result<(), Box<dyn std::error::Error>> {
    let (sender, receiver) = channel::channel();
    state.handle.insert_source(receiver, |event, _, state| {
        if let channel::Event::Msg(found) = event {
            state.ui.reading = false;
            if let Some((apps, stamp)) = found {
                state.know(apps, stamp);
            }
        }
    })?;
    state.ui.found = Some(sender);
    state.read_apps();
    state.handle.insert_source(Timer::from_duration(clock::until_next()), |_, _, state| {
        state.dirty = true;
        state.ask_sound(Ask::Look);
        TimeoutAction::ToDuration(clock::until_next())
    })?;
    Ok(())
}

impl Lemnis {
    /// Look for apps beside the desktop's own work, if their folders changed.
    fn read_apps(&mut self) {
        let Some(sender) = self.ui.found.clone().filter(|_| !self.ui.reading) else { return };
        self.ui.reading = true;
        let before = self.ui.stamp.clone();
        std::thread::spawn(move || {
            let start = Instant::now();
            let read = std::panic::catch_unwind(|| {
                let places = Places::from_env();
                let stamp = places.stamp();
                (stamp != before).then(|| (lemnis_apps::all(&places), stamp))
            });
            if let Ok(Some((apps, _))) = &read {
                tracing::info!(apps = apps.len(), took = ?start.elapsed(), "the apps are read");
            }
            let _ = sender.send(read.ok().flatten());
        });
    }

    fn know(&mut self, apps: Vec<App>, stamp: Vec<Option<SystemTime>>) {
        self.ui.apps = apps;
        self.ui.stamp = stamp;
        self.ui.scan += 1;
        if self.ui.scan == 1 {
            self.read_dock();
        }
        if let Some(shelf) = &self.ui.shelf {
            let searched = shelf.searched.clone();
            self.search(searched);
        }
        self.dirty = true;
    }

    pub fn read_dock(&mut self) {
        self.ui.kept = self.settings.list("dock").unwrap_or_else(|| self.usual_apps());
        self.dirty = true;
    }

    /// How a terminal is opened, and how it is told to run something.
    pub fn terminal(&self) -> (Vec<String>, Vec<String>) {
        lemnis_apps::terminal(&self.ui.apps, &self.settings.get("terminal"))
    }

    /// For the dock, until the user chooses.
    fn usual_apps(&self) -> Vec<String> {
        let (apps, places) = (&self.ui.apps, Places::from_env());
        let program = self.terminal().0.swap_remove(0);
        let program = program.rsplit('/').next().unwrap_or(&program);
        let terminal = apps.iter().position(|a| a.entry.program() == program);
        let usual = |kind, category| lemnis_apps::usual(apps, &places, kind, category);
        let all = [
            terminal,
            usual("inode/directory", "FileManager"),
            usual("x-scheme-handler/https", "WebBrowser"),
            usual("text/plain", "TextEditor"),
        ];
        let mut ids: Vec<String> = Vec::new();
        for app in all.into_iter().flatten() {
            let id = &apps[app].entry.id;
            if !ids.contains(id) {
                ids.push(id.clone());
            }
        }
        ids
    }

    // ---- the dock -------------------------------------------------------

    /// Not over a window that has the whole screen.
    pub fn dock_shown(&self) -> bool {
        let all = self.focused.as_ref().and_then(|w| self.placed(w)).is_some_and(|p| p.fullscreen);
        self.ui.is_open() || !all
    }

    fn screen_pixels(&self) -> (i32, i32) {
        let area = self.area();
        ((area.width / UNIT as f64).ceil() as i32, (area.height / UNIT as f64).floor() as i32)
    }

    fn dock_place(&self) -> dock::Place {
        dock::Place::new(self.theme, self.screen_pixels(), self.ui.places, self.signs().len())
    }

    /// Those kept, then the others that are open, in the order they came.
    fn items(&mut self) -> Vec<Item> {
        let mut items: Vec<Item> = Vec::new();
        for id in &self.ui.kept {
            // One taken off the computer has no place, until it is back.
            if let Some(app) = self.ui.apps.iter().position(|a| a.entry.id == *id) {
                items.push(Item { id: id.clone(), app: Some(app), windows: Vec::new() });
            }
        }
        let kept = items.len();
        for p in self.windows.iter().filter(|p| p.at.is_some()) {
            let name = calls_itself(p);
            let app = lemnis_apps::of_window(&self.ui.apps, &name);
            let id = app.map_or(name, |a| self.ui.apps[a].entry.id.clone());
            match items.iter_mut().find(|i| i.id == id) {
                Some(item) => item.windows.push(p.window.clone()),
                None => items.push(Item { id, app, windows: vec![p.window.clone()] }),
            }
        }
        // The windows change places as they are used; the dock does not.
        self.ui.open.retain(|id| items[kept..].iter().any(|i| i.id == *id));
        for item in &items[kept..] {
            if !self.ui.open.contains(&item.id) {
                self.ui.open.push(item.id.clone());
            }
        }
        let order = &self.ui.open;
        items[kept..].sort_by_key(|i| order.iter().position(|id| *id == i.id));
        self.ui.places = items.len();
        items
    }

    /// Those beside the clock: what is known, and what there is to see.
    fn signs(&self) -> Vec<Sign> {
        let mut all = Vec::new();
        #[cfg(feature = "screen")]
        all.extend(self.tray_shown().into_iter().map(Sign::Tray));
        if self.perf.now.is_some() {
            all.push(Sign::Perf);
        }
        if self.notices.missed() > 0 {
            all.push(Sign::Missed);
        }
        #[cfg(feature = "screen")]
        if self.ui.network.is_some() {
            all.push(Sign::Network);
        }
        if self.ui.sound.is_some() {
            all.push(Sign::Sound);
        }
        #[cfg(feature = "screen")]
        if !self.backend.windowed() {
            all.push(Sign::Computer);
        }
        all
    }

    /// How one looks, and what the dock says of it.
    fn sign_look(&self, sign: Sign) -> (dock::Sign, String) {
        #[cfg_attr(not(feature = "screen"), allow(unused_mut))]
        let mut picture = None;
        let (symbol, count, words) = match sign {
            #[cfg(feature = "screen")]
            Sign::Tray(i) => {
                let item = self.tray_item(i);
                picture = item.and_then(|i| i.icon.clone());
                (symbol::BELL, 0, item.map_or_else(String::new, |i| i.title.clone()))
            }
            Sign::Perf => {
                let (processor, memory) = self.perf.now.unwrap_or_default();
                (symbol::BELL, 0, format!("Processor {processor}%, memory {memory}%"))
            }
            Sign::Missed => match self.notices.missed() {
                1 => (symbol::BELL, 1, "One notification missed".into()),
                n => (symbol::BELL, n, format!("{n} notifications missed")),
            },
            #[cfg(feature = "screen")]
            Sign::Network => {
                use crate::system::Kind;
                let network = self.ui.network.clone().unwrap_or_default();
                let (symbol, words) = match network.kind {
                    Kind::None => (symbol::NO_NETWORK, "No network".into()),
                    Kind::Wireless => (symbol::WIRELESS, format!("Wi-Fi: {}", network.name)),
                    Kind::Wired => (symbol::WIRED, network.name),
                };
                (symbol, 0, words)
            }
            Sign::Sound => match self.ui.sound {
                Some(l) if !l.off => (symbol::SOUND, 0, format!("Sound: {:.0}%", l.value * 100.0)),
                _ => (symbol::SILENT, 0, "Sound: off".into()),
            },
            #[cfg(feature = "screen")]
            Sign::Computer => (symbol::POWER, 0, "Lock, sleep, log out, shut down".into()),
        };
        (dock::Sign { symbol, bright: sign == Sign::Missed, count, icon: picture, bars: self.perf.now.filter(|_| sign == Sign::Perf) }, words)
    }

    fn press_sign(&mut self, sign: Sign, button: u32) {
        match (sign, button) {
            #[cfg(feature = "screen")]
            (Sign::Tray(i), _) => self.press_tray(i, button),
            (Sign::Missed, LEFT) => self.toggle_missed(),
            (Sign::Missed, RIGHT) => self.forget_missed(),
            #[cfg(feature = "screen")]
            (Sign::Computer, LEFT) => self.toggle_menu(menu::Kind::Computer),
            (Sign::Sound, LEFT) => self.ask_sound(Ask::Mute),
            (Sign::Sound, RIGHT) => {
                let mixers = ["org.pulseaudio.pavucontrol", "pavucontrol"];
                if let Some(app) = mixers.iter().find_map(|m| lemnis_apps::of_window(&self.ui.apps, m)) {
                    self.open_app(app);
                }
            }
            // Until Lemnis has a list of its own.
            #[cfg(feature = "screen")]
            (Sign::Network, LEFT) => self.spawn(&["lemnis-own", "settings", "network"], None),
            _ => {}
        }
    }

    fn ask_sound(&self, ask: Ask) {
        if let Some(sound) = &self.sound {
            let _ = sound.send(ask);
        }
    }

    /// As if nobody had ever touched these.
    #[cfg(feature = "screen")]
    pub fn close_ui(&mut self) {
        self.ui.shelf = None;
        self.ui.menu = None;
        self.ui.armed = None;
        self.ui.hover = None;
    }

    fn press_item(&mut self, index: usize, button: u32) {
        let mut items = self.items();
        if index >= items.len() {
            return;
        }
        let item = items.swap_remove(index);
        match (button, item.app) {
            (RIGHT, Some(_)) => self.toggle_kept(&item.id),
            (MIDDLE, Some(app)) => self.open_app(app),
            (LEFT, app) => {
                let used = item.windows.iter().any(|w| self.focused.as_ref() == Some(w));
                // Again and again, round all of its windows.
                let next = if used { item.windows.first() } else { item.windows.last() };
                match (next, app) {
                    (Some(window), _) => self.go_to(window.clone()),
                    (None, Some(app)) => self.open_app(app),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// To its window used last, if it has any.
    pub fn go_to_app(&mut self, names: &[String]) {
        let Some(id) = self.ui.app_named(names).map(|a| a.entry.id.clone()) else { return };
        let window = self.items().iter().find(|i| i.id == id).and_then(|i| i.windows.last().cloned());
        if let Some(window) = window {
            self.go_to(window);
        }
    }

    fn toggle_kept(&mut self, id: &str) {
        let before = self.ui.kept.len();
        self.ui.kept.retain(|k| k != id);
        if self.ui.kept.len() == before {
            self.ui.kept.push(id.into());
        }
        if let Err(e) = settings::keep("dock", &self.ui.kept.join(", ")) {
            tracing::warn!("the dock is not kept: {e}");
        }
        self.dirty = true;
    }

    fn open_app(&mut self, app: usize) {
        let Some(entry) = self.ui.apps.get(app).map(|a| a.entry.clone()) else { return };
        let folder = entry.folder.as_deref().filter(|f| Path::is_dir(f));
        match entry.terminal {
            true => self.spawn_in_terminal(entry.command, folder),
            false => self.spawn(&entry.command, folder),
        }
    }

    fn spawn_in_terminal(&mut self, command: Vec<String>, folder: Option<&Path>) {
        let mut whole = self.terminal().1;
        whole.extend(command);
        self.spawn(&whole, folder);
    }

    // ---- the shelf ------------------------------------------------------

    fn shelf_place(&self) -> shelf::Place {
        let room = self.room();
        shelf::Place::new(((room.width / UNIT as f64) as i32, (room.height / UNIT as f64) as i32))
    }

    pub fn toggle_shelf(&mut self) {
        self.dirty = true;
        if self.ui.menu.take().is_some() {
            self.refresh_pointer();
            return;
        }
        if self.ui.shelf.take().is_none() {
            self.motion.stop();
            self.ui.shelf = Some(Shelf::default());
            self.search(String::new());
            self.read_apps();
        }
        self.refresh_pointer();
    }

    /// The folders of apps as they were chosen, "name: id, id | name: id",
    /// with those of them that are here.
    fn folders(&self) -> Vec<(String, Vec<usize>)> {
        self.settings.get("app-folders").split('|')
            .filter_map(|folder| {
                let (name, ids) = folder.rsplit_once(':')?;
                let apps: Vec<usize> = ids.split(',')
                    .filter_map(|id| self.ui.apps.iter().position(|a| a.entry.id == id.trim()))
                    .collect();
                (!apps.is_empty()).then(|| (name.trim().to_string(), apps))
            })
            .collect()
    }

    fn search(&mut self, searched: String) {
        let folders = self.folders();
        let mut found = lemnis_apps::search(&self.ui.apps, &searched);
        // All of them: the folders first, and what is in none.
        if searched.is_empty() {
            found.retain(|app| !folders.iter().any(|(_, inside)| inside.contains(app)));
            let count = self.ui.apps.len();
            found.splice(0..0, count..count + folders.len());
        }
        self.ui.shelf = Some(Shelf { searched, found, folders, ..Default::default() });
        self.dirty = true;
    }

    /// Open the one that is so many from the first found.
    fn open_found(&mut self, index: usize) {
        let app = self.ui.shelf.as_ref().and_then(|s| s.found.get(index).copied());
        let count = self.ui.apps.len();
        if let Some(folder) = app.and_then(|a| a.checked_sub(count)) {
            let Some(shelf) = &mut self.ui.shelf else { return };
            let Some((_, inside)) = shelf.folders.get(folder) else { return };
            (shelf.found, shelf.folder) = (inside.clone(), Some(folder));
            (shelf.chosen, shelf.row) = (0, 0);
            self.dirty = true;
            return;
        }
        if let Some(app) = app {
            self.toggle_shelf();
            self.open_app(app);
        }
    }

    /// Where the list of what to do with the computer comes from.
    pub fn power_sign(&self) -> Option<(i32, i32)> {
        #[cfg(feature = "screen")]
        if let Some(i) = self.signs().iter().position(|s| *s == Sign::Computer) {
            let place = self.dock_place();
            return Some((place.sign_middle(i).0, place.y));
        }
        None
    }

    pub fn type_in_shelf(&mut self, typed: Typed) {
        if self.ui.menu.is_some() {
            return self.type_in_menu(typed);
        }
        let columns = self.shelf_place().columns as i32;
        let Some(shelf) = &mut self.ui.shelf else { return };
        let mut searched = shelf.searched.clone();
        let last = shelf.found.len().saturating_sub(1);
        match typed {
            // One does not begin with a space.
            Typed::Letter(' ') if searched.is_empty() => {}
            Typed::Letter(c) if searched.chars().count() < 60 => {
                searched.push(c);
                self.search(searched);
            }
            Typed::Letter(_) => {}
            Typed::Back => {
                searched.pop();
                self.search(searched);
            }
            Typed::Clear => self.search(String::new()),
            Typed::Leave if !searched.is_empty() || shelf.folder.is_some() => self.search(String::new()),
            Typed::Leave => self.toggle_shelf(),
            Typed::Open => {
                let chosen = shelf.chosen;
                self.open_found(chosen);
            }
            Typed::Go(x, y) => {
                let to = shelf.chosen as i32 + x + y * columns;
                // Down from a full row to a shorter one, its last.
                let more = y > 0 && last as i32 / columns > shelf.chosen as i32 / columns;
                if (0..=last as i32).contains(&to) {
                    self.choose(to as usize);
                } else if more {
                    self.choose(last);
                } else if y < -1 {
                    let first = shelf.chosen % columns as usize;
                    self.choose(first);
                }
            }
            Typed::End(end) => self.choose(if end { last } else { 0 }),
        }
    }

    /// And bring it into view.
    fn choose(&mut self, index: usize) {
        let place = self.shelf_place();
        let Some(shelf) = &mut self.ui.shelf else { return };
        shelf.chosen = index;
        let row = index / place.columns;
        shelf.row = shelf.row.clamp((row + 1).saturating_sub(place.rows), row);
        self.dirty = true;
    }

    fn scroll(&mut self, rows: f64) {
        let place = self.shelf_place();
        let Some(shelf) = &mut self.ui.shelf else { return };
        shelf.rest += rows;
        let whole = shelf.rest.trunc();
        shelf.rest -= whole;
        let most = shelf.found.len().div_ceil(place.columns).saturating_sub(place.rows);
        let row = (shelf.row as f64 + whole).clamp(0.0, most as f64) as usize;
        if row != shelf.row {
            shelf.row = row;
            self.dirty = true;
            self.choose_under_pointer();
        }
    }

    // ---- the pointer ----------------------------------------------------

    /// What of these is under the pointer; None: the canvas.
    pub fn ui_over(&self) -> Option<Over> {
        let p = self.input.pointer;
        let (x, y) = (p.x / UNIT as f64, p.y / UNIT as f64);
        if self.asking() {
            return Some(Over::Asked);
        }
        if let Some(spot) = self.menu_place().and_then(|p| p.at(x, y)) {
            return Some(Over::Menu(spot));
        }
        if let Some(over) = self.notice_at(x, y) {
            return Some(over);
        }
        if self.ui.shelf.is_some() {
            if let Some(spot) = self.shelf_place().at(x, y) {
                return Some(Over::Shelf(spot));
            }
        }
        let dock = self.dock_shown().then(|| self.dock_place().at(x, y)).flatten();
        dock.map(Over::Dock).or(self.ui.is_open().then_some(Over::Beside))
    }

    /// The box the pointer came to is the one chosen.
    pub fn choose_under_pointer(&mut self) {
        if !self.ui.is_open() {
            return;
        }
        if let Some(Over::Menu(list::Spot::Row(row))) = self.ui_over() {
            self.choose_menu_row(row);
        }
        if let Some(Over::Shelf(shelf::Spot::Card(index))) = self.ui_over() {
            let first = self.shelf_first();
            let Some(shelf) = &mut self.ui.shelf else { return };
            if first + index < shelf.found.len() && shelf.chosen != first + index {
                shelf.chosen = first + index;
                self.dirty = true;
            }
        }
    }

    fn shelf_first(&self) -> usize {
        self.ui.shelf.as_ref().map_or(0, |s| s.row) * self.shelf_place().columns
    }

    /// Whether the press was on these, and so is not for the canvas.
    pub fn ui_press(&mut self, button: u32) -> bool {
        let Some(over) = self.ui_over() else { return false };
        self.ui.armed = Some((over, button));
        if over == Over::Beside {
            self.toggle_shelf();
        }
        true
    }

    /// Let go where it was pressed, it counts.
    pub fn ui_release(&mut self, button: u32) -> bool {
        let Some((armed, _)) = self.ui.armed.take_if(|(_, with)| *with == button) else { return false };
        if self.ui_over() != Some(armed) {
            return true;
        }
        match armed {
            Over::Dock(dock::Spot::All) if button == LEFT => self.toggle_shelf(),
            Over::Dock(dock::Spot::Sign(index)) => {
                if let Some(sign) = self.signs().get(index) {
                    self.press_sign(*sign, button);
                }
            }
            Over::Dock(dock::Spot::App(index)) => {
                if self.ui.is_open() && button != RIGHT {
                    self.toggle_shelf();
                }
                self.press_item(index, button);
            }
            Over::Shelf(shelf::Spot::Card(index)) => {
                let index = self.shelf_first() + index;
                if button == LEFT {
                    self.open_found(index);
                } else if button == RIGHT {
                    let found = self.ui.shelf.as_ref().and_then(|s| s.found.get(index).copied());
                    if let Some(app) = found.filter(|a| *a < self.ui.apps.len()) {
                        let id = self.ui.apps[app].entry.id.clone();
                        self.toggle_kept(&id);
                    }
                }
            }
            Over::Menu(list::Spot::Row(row)) if button != MIDDLE => self.press_menu(row, button == RIGHT),
            Over::Notice(id, spot) => self.press_notice(id, spot, button == LEFT),
            Over::Shelf(shelf::Spot::Up) if button == LEFT => self.scroll(-1.0),
            Over::Shelf(shelf::Spot::Down) if button == LEFT => self.scroll(1.0),
            _ => {}
        }
        self.refresh_pointer();
        true
    }

    pub fn ui_wheel(&mut self, steps: f64) {
        match self.ui_over() {
            Some(Over::Shelf(_)) => self.scroll(steps),
            Some(Over::Menu(_)) => self.scroll_menu(steps),
            Some(Over::Notice(..)) if steps != 0.0 => self.scroll_notices(steps > 0.0),
            Some(Over::Dock(dock::Spot::Sign(index))) if self.signs().get(index) == Some(&Sign::Sound) => {
                self.ui.rest += steps;
                let whole = self.ui.rest.trunc();
                self.ui.rest -= whole;
                for _ in 0..(whole.abs() as i32).min(5) {
                    self.ask_sound(if whole < 0.0 { Ask::Up } else { Ask::Down });
                }
            }
            _ => {}
        }
    }

    // ---- drawing --------------------------------------------------------

    /// Draw anew what should look otherwise.
    pub fn update_ui(&mut self) {
        if let Err(e) = self.update_dock().and_then(|_| self.update_shelf()).and_then(|_| self.update_menu()).and_then(|_| self.update_notices()) {
            tracing::warn!("the dock is not drawn: {e}");
        }
    }

    fn update_dock(&mut self) -> Result<(), GlesError> {
        let items = self.items();
        if !self.dock_shown() {
            self.ui.dock_drawn = None;
            return Ok(());
        }
        let place = self.dock_place();
        let hover = match self.ui.hover {
            Some(Over::Dock(spot)) => Some(spot),
            _ => None,
        };
        let name = match hover {
            Some(dock::Spot::All) => "All apps".into(),
            Some(dock::Spot::Sign(i)) => self.signs().get(i).map(|s| self.sign_look(*s).1).unwrap_or_default(),
            Some(dock::Spot::App(i)) if i < items.len() => match items[i].app {
                Some(app) => self.ui.apps[app].entry.name.clone(),
                None => items[i].id.clone(),
            },
            _ => self.focused.as_ref().and_then(|w| self.placed(w)).map(title).unwrap_or_default(),
        };
        let used = |item: &Item| item.windows.iter().any(|w| self.focused.as_ref() == Some(w));
        let is = DockIs {
            theme: self.theme,
            scale: self.scale(),
            place,
            tiles: items.iter().map(|i| (i.id.clone(), !i.windows.is_empty(), used(i))).collect(),
            hover,
            name,
            time: clock::now(self.settings.get("clock") == "12"),
            signs: self.signs().into_iter().map(|s| self.sign_look(s).0).collect(),
            scan: self.ui.scan,
        };
        if self.ui.dock_drawn.as_ref().is_some_and(|(was, _)| *was == is) {
            return Ok(());
        }
        let smooth = self.theme.smooth();
        let unknown = &self.ui.unknown.get_or_insert_with(|| icon::both(icon::Kind::Any))[smooth as usize];
        let tiles: Vec<dock::Tile> = items
            .iter()
            .zip(&is.tiles)
            .map(|(item, (_, open, in_use))| dock::Tile {
                icon: item.app.map_or(unknown, |a| self.ui.apps[a].icon_for(smooth)),
                open: *open,
                in_use: *in_use,
            })
            .collect();
        let look = dock::Look {
            tiles: &tiles, signs: &is.signs, hover, name: &is.name, time: &is.time.0, date: &is.time.1,
        };
        let sheet = lemnis_pixels::at_density(UNIT as f64 * is.scale, || dock::draw(self.theme, &place, &look));
        let drawn = Drawn::new(
            &sheet, (place.x, place.y), is.scale, &mut self.scene.words, self.backend.renderer(),
        )?;
        self.ui.dock_drawn = Some((is, drawn));
        Ok(())
    }

    fn update_shelf(&mut self) -> Result<(), GlesError> {
        let place = self.shelf_place();
        let first = self.shelf_first();
        let Some(shelf) = &self.ui.shelf else {
            self.ui.shelf_drawn = None;
            return Ok(());
        };
        let count = place.columns * place.rows;
        let apps = &self.ui.apps;
        let is_kept = |app: usize| self.ui.kept.contains(&apps[app].entry.id);
        let is = ShelfIs {
            theme: self.theme,
            scale: self.scale(),
            place,
            searched: shelf.searched.clone(),
            shown: shelf.found.iter().skip(first).take(count).map(|a| (*a, *a < apps.len() && is_kept(*a))).collect(),
            folder: shelf.folder,
            chosen: shelf.chosen,
            row: shelf.row,
            scan: self.ui.scan,
        };
        if self.ui.shelf_drawn.as_ref().is_some_and(|(was, _)| *was == is) {
            return Ok(());
        }
        let folder_icon = match self.theme.smooth() {
            true => icon::draw_smooth(icon::Kind::Files),
            false => icon::draw(icon::Kind::Files),
        };
        let cards: Vec<shelf::Card> = is.shown.iter().map(|(app, kept)| match apps.get(*app) {
            Some(a) => shelf::Card { name: &a.entry.name, icon: a.icon_for(self.theme.smooth()), colour: a.colour, kept: *kept },
            None => shelf::Card {
                name: shelf.folders.get(*app - apps.len()).map_or("", |f| &f.0),
                icon: &folder_icon,
                colour: self.theme.accent,
                kept: false,
            },
        }).collect();
        let chosen = shelf.found.get(shelf.chosen).copied();
        let of_folder = chosen.and_then(|a| shelf.folders.get(a.checked_sub(apps.len())?));
        let about = match chosen.filter(|a| *a < apps.len()).map(|a| (&apps[a].entry, is_kept(a))) {
            Some((e, kept)) => {
                let what = if e.about.is_empty() { e.name.clone() } else { format!("{} — {}", e.name, e.about) };
                let dock = if kept { "out of the dock" } else { "keep in the dock" };
                format!("{what} · right click: {dock}")
            }
            None if of_folder.is_some() => {
                let (name, inside) = of_folder.expect("there is one");
                format!("{name} — a folder of {} apps", inside.len())
            }
            None if self.ui.scan == 0 => "Looking for apps…".into(),
            None => "No app by that name".into(),
        };
        let sheet = lemnis_pixels::at_density(UNIT as f64 * is.scale, || shelf::draw(self.theme, &place, &shelf::Look {
            cards: &cards,
            chosen: shelf.chosen.checked_sub(first).filter(|i| *i < cards.len()),
            searched: &is.searched,
            count: shelf.found.len(),
            about: &about,
            above: shelf.row > 0,
            below: first + cards.len() < shelf.found.len(),
        }));
        let drawn = Drawn::new(
            &sheet, (place.x, place.y), is.scale, &mut self.scene.words, self.backend.renderer(),
        )?;
        self.ui.shelf_drawn = Some((is, drawn));
        Ok(())
    }

    /// The id of the app a window calls itself after.
    pub fn app_of_window(&self, name: &str) -> Option<String> {
        lemnis_apps::of_window(&self.ui.apps, name).map(|i| self.ui.apps[i].entry.id.clone())
    }

    // ---- for those who ask ----------------------------------------------

    pub fn describe_dock(&mut self) -> Value {
        let (items, shown) = (self.items(), self.dock_shown());
        let place = self.dock_place();
        let at = |i| {
            let (x, y) = place.middle(i);
            [x * UNIT, y * UNIT]
        };
        let apps: Vec<Value> = items.iter().take(place.apps).enumerate()
            .map(|(i, item)| json!({"id": item.id, "windows": item.windows.len(), "at": at(i + 1)}))
            .collect();
        let signs: serde_json::Map<String, Value> = self.signs().into_iter().enumerate()
            .map(|(i, sign)| {
                let ((x, y), words) = (place.sign_middle(i), self.sign_look(sign).1);
                (format!("{sign:?}").to_lowercase(), json!({"at": [x * UNIT, y * UNIT], "says": words}))
            })
            .collect();
        json!({"signs": signs, "shown": shown, "top": place.y * UNIT, "all": at(0), "apps": apps})
    }

    pub fn describe_shelf(&self) -> Value {
        let Some(shelf) = &self.ui.shelf else { return Value::Null };
        let place = self.shelf_place();
        let shown = shelf.found.iter().skip(self.shelf_first()).take(place.columns * place.rows);
        let cards: Vec<Value> = shown.enumerate()
            .map(|(i, app)| {
                let (x, y) = place.middle(i);
                let id = match self.ui.apps.get(*app) {
                    Some(a) => a.entry.id.clone(),
                    None => format!("folder:{}", shelf.folders.get(*app - self.ui.apps.len()).map_or("", |f| &f.0)),
                };
                json!({"id": id, "at": [x * UNIT, y * UNIT]})
            })
            .collect();
        json!({"searched": shelf.searched, "found": shelf.found.len(), "chosen": shelf.chosen, "cards": cards})
    }
}

fn calls_itself(p: &Placed) -> String {
    with_states(p.surface(), |states| {
        states.data_map.get::<XdgToplevelSurfaceData>()?.lock().ok()?.app_id.clone()
    })
    .unwrap_or_default()
}

fn title(p: &Placed) -> String {
    with_states(p.surface(), |states| {
        let data = states.data_map.get::<XdgToplevelSurfaceData>()?.lock().ok()?;
        data.title.clone().or(data.app_id.clone())
    })
    .unwrap_or_default()
}
