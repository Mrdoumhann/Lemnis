//! The files: what is in a folder, one line each, and what one does with it.

use std::{
    collections::HashSet,
    ffi::OsString,
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{atomic::Ordering::Relaxed, mpsc::{self, Receiver, Sender}, Arc},
    time::Duration,
};

use lemnis_apps::App;
use lemnis_pixels::{font, symbol, Image};

use crate::{
    page::{follow, scrolled, Area, Page, Spot, ROW},
    places::{self, Goal, Place},
    window::{self, Button, Given, Held, Key, Press, Wake, Want},
    work::{self, Done, Progress, Task, Thrown},
};

const SIDE: i32 = 104;
const TOP: i32 = 26;
const HEAD: i32 = 14;
const FOOT: i32 = 18;

// What can be pressed.
const PLACE: u16 = 0;
const ENTRY: u16 = 1;
const EMPTY: u16 = 2;
const BACK: u16 = 3;
const AHEAD: u16 = 4;
const UP: u16 = 5;
const PATH: u16 = 6;
const FIELD: u16 = 7;
const SORT: u16 = 8;
const MENU: u16 = 9;
const YES: u16 = 10;
const NO: u16 = 11;
const EJECT: u16 = 12;
const STOP: u16 = 13;
const CRUMB: u16 = 14;
const ELSEWHERE: u16 = 15;

#[derive(Debug, Clone, PartialEq)]
enum Where {
    Folder(PathBuf),
    Trash,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Sort {
    Name,
    Size,
    Time,
}

struct Entry {
    path: PathBuf,
    name: String,
    folder: bool,
    link: bool,
    size: u64,
    /// When it was last changed, or thrown away.
    time: String,
    stamp: i64,
    thrown: Option<Thrown>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Act {
    Open,
    Cut,
    Copy,
    Paste,
    CopyPath,
    Rename,
    NewFolder,
    Trash,
    Erase,
    Restore,
    EmptyTrash,
    OpenWith,
    /// Of those that open it.
    In(usize),
    Terminal,
    Hidden,
    All,
}

enum Writing {
    Rename(PathBuf),
    NewFolder,
    Path,
}

enum Found {
    Work(Done),
    Disks(Vec<Place>),
    Opened(Result<(), String>),
    Apps(Vec<App>),
}

pub struct Files {
    here: Where,
    before: Vec<Where>,
    after: Vec<Where>,
    all: Vec<Entry>,
    /// Those shown, of `all`.
    shown: Vec<usize>,
    chosen: HashSet<PathBuf>,
    /// Of those shown: the one used last, and the one a row of them begins at.
    at: usize,
    from: usize,
    first: usize,
    rows: usize,
    sort: Sort,
    down: bool,
    hidden: bool,
    searched: String,
    writing: Option<(Writing, String)>,
    menu: Option<((i32, i32), Vec<(Act, String)>)>,
    menu_at: (i32, i32),
    apps: Vec<App>,
    app_places: lemnis_apps::Places,
    asked: Option<(String, Task)>,
    trouble: String,
    work: Option<Arc<Progress>>,
    places: Vec<Place>,
    disks: Vec<Place>,
    disks_stamp: String,
    /// When the folder was last changed.
    stamp: Option<(i64, i64)>,
    /// What to choose once it is there.
    awaited: Vec<PathBuf>,
    /// Pressed, and how far the mouse has gone with it.
    held: Option<(f64, f64)>,
    /// What the mouse takes along.
    dragged: Vec<PathBuf>,
    /// Only the one pressed stays chosen, if it is let go there.
    only: Option<usize>,
    wants: Vec<Want>,
    tell: Sender<Found>,
    found: Receiver<Found>,
    wake: Wake,
}

impl Files {
    pub fn new(wake: Wake, words: Vec<OsString>) -> Self {
        let (tell, found) = mpsc::channel();
        let given = words.first().map(|w| work::from_link(&w.to_string_lossy()).unwrap_or_else(|| w.into()));
        let given = given.and_then(|p| std::path::absolute(p).ok()).unwrap_or_else(places::home);
        let is_folder = given.is_dir();
        let here = if is_folder { given.clone() } else { given.parent().map_or_else(places::home, Path::to_path_buf) };
        let mut files = Self {
            here: Where::Folder(here), before: Vec::new(), after: Vec::new(), all: Vec::new(),
            shown: Vec::new(), chosen: HashSet::new(), at: 0, from: 0, first: 0, rows: 1,
            sort: Sort::Name, down: false, hidden: false, searched: String::new(), writing: None,
            menu_at: (0, 0), apps: Vec::new(), app_places: lemnis_apps::Places::from_env(), menu: None, asked: None, trouble: String::new(), work: None, places: places::all(&[]),
            disks: Vec::new(), disks_stamp: String::new(), stamp: None,
            awaited: if is_folder { Vec::new() } else { vec![given] }, held: None, dragged: Vec::new(),
            only: None, wants: Vec::new(), tell, found, wake,
        };
        files.read();
        files.beside(|| Found::Apps(lemnis_apps::all(&lemnis_apps::Places::from_env())));
        files
    }

    fn beside(&self, what: impl FnOnce() -> Found + Send + 'static) {
        let (tell, wake) = (self.tell.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let _ = tell.send(what());
            wake.wake();
        });
    }

    // ---- what is there --------------------------------------------------

    fn folder(&self) -> Option<&Path> {
        match &self.here {
            Where::Folder(path) => Some(path),
            Where::Trash => None,
        }
    }

    fn changed(&self) -> Option<(i64, i64)> {
        let meta = self.folder()?.metadata().ok()?;
        Some((meta.mtime(), meta.mtime_nsec()))
    }

    fn read(&mut self) {
        let used = self.used();
        self.stamp = self.changed();
        let mut trouble = None;
        self.all = match &self.here {
            Where::Trash => work::thrown().into_iter().map(|t| {
                let meta = t.file.symlink_metadata();
                let size = meta.as_ref().map_or(0, |m| m.len());
                Entry {
                    path: t.file.clone(), name: t.from.file_name().unwrap_or_default().to_string_lossy().into(),
                    folder: meta.is_ok_and(|m| m.is_dir()), link: false, size,
                    time: t.when.get(..16).unwrap_or_default().replace('T', " "),
                    stamp: t.when.bytes().filter(u8::is_ascii_digit).fold(0, |n, b| n * 10 + (b - b'0') as i64),
                    thrown: Some(t),
                }
            }).collect(),
            Where::Folder(path) => match fs::read_dir(path) {
                Ok(all) => all.flatten().map(|e| {
                    let path = e.path();
                    let link = e.file_type().is_ok_and(|t| t.is_symlink());
                    let meta = path.metadata().or_else(|_| path.symlink_metadata()).ok();
                    let stamp = meta.as_ref().map_or(0, |m| m.mtime());
                    let t = work::when(stamp);
                    Entry {
                        name: e.file_name().to_string_lossy().into(), link, stamp,
                        folder: meta.as_ref().is_some_and(|m| m.is_dir()), size: meta.map_or(0, |m| m.len()),
                        time: format!("{:04}-{:02}-{:02} {:02}:{:02}", t.tm_year + 1900, t.tm_mon + 1, t.tm_mday, t.tm_hour, t.tm_min),
                        path, thrown: None,
                    }
                }).collect(),
                Err(e) => {
                    trouble = Some(format!("This folder cannot be opened: {}", work::plain(&e)));
                    Vec::new()
                }
            },
        };
        if let Some(trouble) = trouble {
            self.trouble = trouble;
        }
        self.arrange_around(used);
    }

    fn used(&self) -> Option<PathBuf> {
        self.entry(self.at).map(|e| e.path.clone())
    }

    fn arrange(&mut self) {
        self.arrange_around(self.used());
    }

    /// Those that are shown, in their order. The same one stays in use.
    fn arrange_around(&mut self, used: Option<PathBuf>) {
        let searched = self.searched.to_lowercase();
        let all = &self.all;
        let mut shown: Vec<usize> = (0..all.len())
            .filter(|i| self.hidden || !all[*i].name.starts_with('.') || all[*i].thrown.is_some())
            .filter(|i| all[*i].name.to_lowercase().contains(&searched))
            .collect();
        shown.sort_by_cached_key(|i| places::order(&all[*i].name));
        match self.sort {
            Sort::Name => {}
            Sort::Size => shown.sort_by_key(|i| all[*i].size),
            Sort::Time => shown.sort_by_key(|i| all[*i].stamp),
        }
        if self.down {
            shown.reverse();
        }
        shown.sort_by_key(|i| !all[*i].folder);
        self.shown = shown;
        let there: HashSet<&PathBuf> = self.shown.iter().map(|i| &self.all[*i].path).collect();
        self.chosen.retain(|p| there.contains(p));
        let find = |path: &Path| self.shown.iter().position(|i| self.all[*i].path == *path);
        let awaited: Vec<usize> = self.awaited.iter().filter_map(|p| find(p)).collect();
        if let Some(first) = awaited.first().copied() {
            self.chosen = self.awaited.drain(..).collect();
            (self.at, self.from) = (first, first);
            self.first = follow(self.first, first, self.rows);
        } else if let Some(at) = used.and_then(|p| find(&p)) {
            self.at = at;
        }
        let last = self.shown.len().saturating_sub(1);
        (self.at, self.from) = (self.at.min(last), self.from.min(last));
        self.first = self.first.min(self.shown.len().saturating_sub(self.rows));
    }

    fn entry(&self, row: usize) -> Option<&Entry> {
        self.shown.get(row).map(|i| &self.all[*i])
    }

    /// In the order they are seen.
    fn all_chosen(&self) -> Vec<&Entry> {
        self.shown.iter().map(|i| &self.all[*i]).filter(|e| self.chosen.contains(&e.path)).collect()
    }

    fn chosen_paths(&self) -> Vec<PathBuf> {
        self.all_chosen().iter().map(|e| e.path.clone()).collect()
    }

    // ---- going about ----------------------------------------------------

    fn show(&mut self, there: Where) {
        // Where one came from is found again on the way up.
        self.awaited = match (&self.here, &there) {
            (Where::Folder(from), Where::Folder(to)) => {
                from.strip_prefix(to).ok().and_then(|p| p.components().next()).map(|c| to.join(c)).into_iter().collect()
            }
            _ => Vec::new(),
        };
        self.here = there;
        self.chosen.clear();
        self.searched.clear();
        self.trouble.clear();
        self.writing = None;
        (self.at, self.from, self.first) = (0, 0, 0);
        self.read();
        self.awaited.clear();
    }

    fn go(&mut self, there: Where) {
        if there != self.here {
            self.before.push(self.here.clone());
            self.after.clear();
            self.show(there);
        }
    }

    fn back(&mut self) {
        if let Some(there) = self.before.pop() {
            self.after.push(self.here.clone());
            self.show(there);
        }
    }

    fn ahead(&mut self) {
        if let Some(there) = self.after.pop() {
            self.before.push(self.here.clone());
            self.show(there);
        }
    }

    fn up(&mut self) {
        if let Some(there) = self.folder().and_then(Path::parent).map(Path::to_path_buf) {
            self.go(Where::Folder(there));
        }
    }

    fn open(&mut self, row: usize) {
        let Some(entry) = self.entry(row) else { return };
        if entry.thrown.is_some() {
            self.trouble = "It is opened after it is put back".into();
            return;
        }
        let path = entry.path.clone();
        if entry.folder {
            return self.go(Where::Folder(path));
        }
        self.open_in(None, &[path]);
    }

    /// With the app for it, or another that was chosen.
    fn open_in(&mut self, app: Option<&str>, files: &[PathBuf]) {
        let Some(first) = files.first() else { return };
        let (apps, places) = (&self.apps, &self.app_places);
        let app = match app {
            Some(id) => apps.iter().find(|a| a.entry.id == id),
            None => lemnis_apps::openers(apps, places, &lemnis_apps::kinds(first, places)).first().map(|i| &apps[*i]),
        };
        let Some(entry) = app.map(|a| &a.entry) else {
            self.trouble = "No app here opens this".into();
            return;
        };
        let mut command = entry.to_open(&files.iter().map(PathBuf::as_path).collect::<Vec<_>>());
        if entry.terminal {
            let (_, mut whole) = lemnis_apps::terminal(apps, &lemnis_settings::Settings::read().get("terminal"));
            whole.extend(command);
            command = whole;
        }
        let folder = first.parent().map(Path::to_path_buf);
        let with: Vec<OsString> = command[1..].iter().map(Into::into).collect();
        self.start(&command[0], &with, folder.as_deref());
    }

    /// Something of its own, that stays when the window is closed.
    fn start(&mut self, program: &str, with: &[OsString], folder: Option<&Path>) {
        use std::os::unix::process::CommandExt;
        let mut start = Command::new(program);
        start.args(with).stdin(Stdio::null()).stdout(Stdio::null()).process_group(0);
        if let Some(folder) = folder {
            start.current_dir(folder);
        }
        match start.spawn() {
            // Waited for, so that it does not stay when it has ended.
            Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
            Err(_) => self.trouble = format!("{program} is not installed"),
        }
    }

    // ---- what is done ---------------------------------------------------

    fn work(&mut self, task: Task) {
        if self.work.is_some() {
            self.trouble = "The one before is not done yet".into();
            return;
        }
        self.trouble.clear();
        let progress = Arc::new(Progress::default());
        self.work = Some(progress.clone());
        self.beside(move || Found::Work(work::run(&task, &progress)));
    }

    fn act(&mut self, act: Act) {
        let chosen = self.chosen_paths();
        let some = !chosen.is_empty();
        let thrown = || self.all_chosen().iter().filter_map(|e| e.thrown.clone()).collect::<Vec<_>>();
        let in_trash = self.here == Where::Trash;
        let many = match chosen.len() {
            1 => format!("“{}”", self.all_chosen()[0].name),
            n => format!("{n} things"),
        };
        match act {
            Act::Open if chosen.len() == 1 => {
                if let Some(row) = self.shown.iter().position(|i| self.all[*i].path == chosen[0]) {
                    self.open(row);
                }
            }
            Act::OpenWith if some => {
                let kinds = lemnis_apps::kinds(&chosen[0], &self.app_places);
                let all = lemnis_apps::openers(&self.apps, &self.app_places, &kinds);
                let all: Vec<_> = all.into_iter().take(12).map(|i| (Act::In(i), self.apps[i].entry.name.clone())).collect();
                if all.is_empty() {
                    self.trouble = "No app here opens this".into();
                } else {
                    self.menu = Some((self.menu_at, all));
                }
            }
            Act::In(i) => {
                let id = self.apps[i].entry.id.clone();
                self.open_in(Some(&id), &chosen);
            }
            Act::Copy | Act::Cut if some && !in_trash => {
                let word = if act == Act::Cut { "cut" } else { "copy" };
                self.wants.push(Want::Copy(given(&chosen, word)));
            }
            Act::CopyPath if some => {
                let all: Vec<_> = chosen.iter().map(|p| p.to_string_lossy()).collect();
                let text = all.join("\n").into_bytes();
                self.wants.push(Want::Copy(window::TEXT.iter().map(|k| (*k, text.clone())).collect()));
            }
            Act::Paste if !in_trash => self.wants.push(Want::Paste),
            Act::Rename if chosen.len() == 1 && !in_trash => {
                let name = self.all_chosen()[0].name.clone();
                self.writing = Some((Writing::Rename(chosen[0].clone()), name));
            }
            Act::NewFolder if !in_trash => self.writing = Some((Writing::NewFolder, "New folder".into())),
            Act::Trash if some && !in_trash => self.work(Task::Trash(chosen)),
            Act::Erase if some && in_trash => {
                self.asked = Some((format!("Erase {many} for good?"), Task::EraseThrown(thrown())));
            }
            Act::Erase if some => self.asked = Some((format!("Erase {many} for good?"), Task::Erase(chosen))),
            Act::Restore if some && in_trash => self.work(Task::Restore(thrown())),
            Act::EmptyTrash if in_trash && !self.all.is_empty() => {
                let all = self.all.iter().filter_map(|e| e.thrown.clone()).collect();
                self.asked = Some((format!("Erase all {} for good?", self.all.len()), Task::EraseThrown(all)));
            }
            Act::Terminal => {
                let Some(folder) = self.folder().map(Path::to_path_buf) else { return };
                let (command, _) = lemnis_apps::terminal(&self.apps, &lemnis_settings::Settings::read().get("terminal"));
                let with: Vec<OsString> = command[1..].iter().map(Into::into).collect();
                self.start(&command[0], &with, Some(&folder));
            }
            Act::Hidden => {
                self.hidden = !self.hidden;
                self.arrange();
            }
            Act::All => self.chosen = self.shown.iter().map(|i| self.all[*i].path.clone()).collect(),
            _ => {}
        }
    }

    fn written(&mut self) {
        let Some((what, text)) = self.writing.take() else { return };
        let Some(folder) = self.folder().map(Path::to_path_buf) else { return };
        let wrong = text.is_empty() || text == "." || text == ".." || text.contains('/');
        let made = match &what {
            Writing::Path => {
                let path = match text.strip_prefix('~') {
                    Some(rest) => places::home().join(rest.trim_start_matches('/')),
                    None => folder.join(&text),
                };
                let path: PathBuf = path.components().collect();
                match path.is_dir() {
                    true => self.go(Where::Folder(path)),
                    false => self.trouble = format!("There is no folder {text}"),
                }
                return;
            }
            _ if wrong => {
                self.trouble = "That cannot be a name".into();
                return;
            }
            Writing::NewFolder => {
                let path = folder.join(&text);
                fs::create_dir(&path).map(|_| path)
            }
            Writing::Rename(from) => {
                let to = folder.join(&text);
                if to == *from { Ok(to) } else { work::rename(from, &to).map(|_| to) }
            }
        };
        match made {
            Ok(path) => {
                self.searched.clear();
                self.awaited = vec![path];
                self.read();
            }
            Err(e) => {
                self.trouble = format!("“{text}”: {}", work::plain(&e));
                self.writing = Some((what, text));
            }
        }
    }

    fn choose(&mut self, row: usize, held: Held) {
        let Some(path) = self.entry(row).map(|e| e.path.clone()) else { return };
        if held.shift {
            let (a, b) = (self.from.min(row), self.from.max(row));
            if !held.ctrl {
                self.chosen.clear();
            }
            let more: Vec<PathBuf> = (a..=b).filter_map(|r| self.entry(r)).map(|e| e.path.clone()).collect();
            self.chosen.extend(more);
        } else if held.ctrl {
            if !self.chosen.remove(&path) {
                self.chosen.insert(path);
            }
            self.from = row;
        } else {
            self.chosen = HashSet::from([path]);
            self.from = row;
        }
        self.at = row;
    }

    fn step(&mut self, to: isize, held: Held) {
        if self.shown.is_empty() {
            return;
        }
        let last = self.shown.len() as isize - 1;
        // The first press only says where one is.
        let to = if self.chosen.is_empty() && !held.shift { self.at as isize } else { to }.clamp(0, last) as usize;
        self.choose(to, Held { ctrl: false, ..held });
        self.first = follow(self.first, to, self.rows);
    }

    fn open_menu(&mut self, at: (i32, i32), on_entry: bool) {
        let trash = self.here == Where::Trash;
        let one = self.chosen.len() == 1;
        self.menu_at = at;
        let mut all: Vec<(Act, &str)> = Vec::new();
        match (trash, on_entry) {
            (true, true) => all.extend([(Act::Restore, "Put back"), (Act::Erase, "Erase for good")]),
            (true, false) => all.push((Act::EmptyTrash, "Empty the trash")),
            (false, true) => {
                all.extend([(Act::Open, "Open")].into_iter().filter(|_| one));
                all.push((Act::OpenWith, "Open with…"));
                all.extend([(Act::Cut, "Cut"), (Act::Copy, "Copy"), (Act::CopyPath, "Copy the path")]);
                all.extend([(Act::Rename, "Rename")].into_iter().filter(|_| one));
                all.push((Act::Trash, "To the trash"));
            }
            (false, false) => all.extend([
                (Act::NewFolder, "New folder"), (Act::Paste, "Paste"), (Act::Terminal, "Terminal here"), (Act::All, "Choose all"),
                (Act::Hidden, if self.hidden { "Hide hidden files" } else { "Show hidden files" }),
            ]),
        }
        self.menu = Some((at, all.into_iter().map(|(act, name)| (act, name.into())).collect()));
    }

    /// The folder under a place on the page, for what is let go there.
    fn folder_at(&self, at: (i32, i32)) -> Option<PathBuf> {
        let (x, y) = at;
        if x < SIDE {
            return self.place_areas().find(|(area, _)| area.has(at)).and_then(|(_, i)| match &self.places[i].goal {
                Goal::Folder(path) => Some(path.clone()),
                _ => None,
            });
        }
        let here = self.folder()?;
        let row = (y - TOP - HEAD).div_euclid(ROW);
        let under = (row >= 0 && (row as usize) < self.rows).then(|| self.entry(self.first + row as usize)).flatten();
        Some(under.filter(|e| e.folder).map_or(here, |e| &e.path).to_path_buf())
    }

    fn place_areas(&self) -> impl Iterator<Item = (Area, usize)> + '_ {
        let mut y = 4;
        self.places.iter().enumerate().map(move |(i, place)| {
            y += if place.first { 8 } else { 0 };
            y += 17;
            (Area::new(0, y - 17, SIDE, 17), i)
        })
    }

    // ---- how it looks ---------------------------------------------------

    fn draw_side(&self, page: &mut Page) {
        let side = page.shade(0.05);
        page.fill(Area::new(0, 0, SIDE, page.height), side);
        let line = page.shade(0.2);
        page.fill(Area::new(SIDE, 0, 1, page.height), line);
        for (area, i) in self.place_areas() {
            let place = &self.places[i];
            if place.first {
                page.fill(Area::new(8, area.y - 5, SIDE - 16, 1), line);
            }
            let here = match (&place.goal, &self.here) {
                (Goal::Folder(a), Where::Folder(b)) => a == b,
                (Goal::Trash, Where::Trash) => true,
                _ => false,
            };
            page.row(area, here, (PLACE, i));
            let closed = matches!(place.goal, Goal::Closed(_));
            let room = SIDE - 16 - if place.device.is_some() { 14 } else { 0 };
            let ink = if closed { page.theme.dim } else { page.theme.text };
            page.sheet.write(&place.name, 10, area.y + 5, room, false, ink);
            if place.device.is_some() && !closed {
                let eject = Area::new(SIDE - 16, area.y + 1, 14, 15);
                let ink = if page.over(eject) { page.theme.accent } else { page.theme.dim };
                page.symbol(symbol::UP, eject, ink);
                page.spot(eject, (EJECT, i));
            }
        }
    }

    fn crumbs(&self) -> Vec<(String, PathBuf)> {
        let Some(here) = self.folder() else { return Vec::new() };
        let home = places::home();
        here.ancestors().take_while(|p| p.starts_with(&home) || !here.starts_with(&home)).map(|p| {
            let name = match p.file_name() {
                _ if p == home => "Home".into(),
                Some(name) => name.to_string_lossy().into_owned(),
                None => "Computer".into(),
            };
            (name, p.to_path_buf())
        }).collect()
    }

    fn draw_top(&self, page: &mut Page) {
        let x = SIDE + 6;
        page.symbol_button(symbol::LEFT, x, 5, (BACK, 0));
        page.symbol_button(symbol::RIGHT, x + 20, 5, (AHEAD, 0));
        page.symbol_button(symbol::UP, x + 40, 5, (UP, 0));
        let field = 90.min(page.width / 4);
        let path = Area::new(x + 64, 4, page.width - x - 64 - field - 10, 18);
        if let Some((Writing::Path, text)) = &self.writing {
            page.field(text, "", path, true, (PATH, 0));
        } else {
            page.spot(path, (PATH, 0));
            if self.here == Where::Trash {
                page.text("Trash", path.x + 4, path.y + 6, path.width);
            }
            // From the end: the last ones are what one wants to see.
            let crumbs = self.crumbs();
            let wide = |name: &str| font::width(&font::fit(name, 110)) + 12;
            let mut room = path.width;
            let many = crumbs.iter().take_while(|(name, _)| {
                room -= wide(name);
                room > 0
            }).count().max(1);
            let mut at = path.x;
            for (i, (name, _)) in crumbs.iter().enumerate().take(many).rev() {
                let area = Area::new(at, path.y, wide(name) - 4, 18);
                let ink = if i == 0 || page.over(area) { page.theme.text } else { page.theme.dim };
                page.sheet.write(name, at + 4, path.y + 6, 110.min(path.width), false, ink);
                page.spot(area, (CRUMB, i));
                at += wide(name);
                if i > 0 {
                    page.dim("/", at - 5, path.y + 6, 6);
                }
            }
        }
        let area = Area::new(page.width - field - 5, 4, field, 18);
        let used = !self.searched.is_empty();
        page.field(&self.searched, "Type to search", area, used, (FIELD, 0));
    }

    fn draw_rows(&self, page: &mut Page) {
        let (x, width) = (SIDE + 1, page.width - SIDE - 1);
        let (time, size) = (page.width - 98, page.width - 150);
        let wide = size - x - 30;
        let shade = page.shade(0.08);
        page.fill(Area::new(x, TOP, width, HEAD), shade);
        let last = if self.here == Where::Trash { "Thrown away" } else { "Changed" };
        for (i, (name, sort, at, room)) in
            [("Name", Sort::Name, x + 22, wide), ("Size", Sort::Size, size, 48), (last, Sort::Time, time, 90)].into_iter().enumerate()
        {
            let area = Area::new(at, TOP, room, HEAD);
            let ink = if page.over(area) { page.theme.text } else { page.theme.dim };
            page.sheet.write(name, at, TOP + 4, room, false, ink);
            if self.sort == sort {
                let symbol = if self.down { symbol::DOWN } else { symbol::UP };
                page.symbol(symbol, Area::new(at + font::width(name) + 3, TOP + 3, 9, 8), page.theme.dim);
            }
            page.spot(area, (SORT, i));
        }
        let list = Area::new(x, TOP + HEAD, width, self.rows as i32 * ROW);
        page.spot(Area::new(x, TOP + HEAD, width, page.height - TOP - HEAD - FOOT), (EMPTY, 0));
        for (row, index) in (self.first..self.shown.len()).take(self.rows).enumerate() {
            let entry = &self.all[self.shown[index]];
            let area = Area::new(x, list.y + row as i32 * ROW, width - 5, ROW);
            page.row(area, self.chosen.contains(&entry.path), (ENTRY, index));
            sign(&mut page.sheet.image, entry, x + 6, area.y + 3);
            match &self.writing {
                Some((Writing::Rename(path), text)) if *path == entry.path => {
                    page.field(text, "", Area::new(x + 18, area.y, wide + 4, ROW), true, (FIELD, 1));
                }
                _ => page.text(&entry.name, x + 22, area.y + 6, wide),
            }
            if !entry.folder {
                page.dim(&sized(entry.size), size, area.y + 6, 48);
            }
            page.dim(&entry.time, time, area.y + 6, 92);
        }
        page.bar(Area::new(page.width - 4, list.y, 3, list.height), self.first, self.rows, self.shown.len());
        if self.shown.is_empty() {
            let text = if self.searched.is_empty() { "There is nothing here" } else { "Nothing is called that" };
            page.sheet.write(text, x, list.y + 30, width, true, page.theme.dim);
        }
        if let Some((Writing::NewFolder, text)) = &self.writing {
            let area = Area::new(x + 20, list.y + 14, 190.min(width - 40), 40);
            let (ground, edge) = (page.theme.surface, page.shade(0.5));
            page.fill(area, edge);
            page.fill(Area::new(area.x + 1, area.y + 1, area.width - 2, area.height - 2), ground);
            page.dim("A new folder, called", area.x + 6, area.y + 6, area.width - 12);
            page.field(text, "", Area::new(area.x + 5, area.y + 18, area.width - 10, 17), true, (FIELD, 1));
        }
    }

    fn draw_foot(&self, page: &mut Page) {
        let (x, y) = (SIDE + 8, page.height - FOOT);
        let line = page.shade(0.2);
        page.fill(Area::new(SIDE + 1, y, page.width, 1), line);
        let room = page.width - x - 8;
        if let Some((question, _)) = &self.asked {
            page.text(question, x, y + 6, room - 100);
            page.wide_button("Erase", Area::new(page.width - 98, y + 2, 46, 15), true, (YES, 0));
            page.wide_button("No", Area::new(page.width - 48, y + 2, 42, 15), false, (NO, 0));
        } else if let Some(work) = &self.work {
            let (done, all) = (work.done.load(Relaxed), work.all.load(Relaxed));
            page.dim(&format!("{} of {}", sized(done), sized(all)), x, y + 6, 110);
            let bar = Area::new(x + 112, y + 6, room - 170, 6);
            let rest = page.shade(0.15);
            page.fill(bar, rest);
            let done = (bar.width as f64 * done as f64 / all.max(1) as f64).min(bar.width as f64);
            page.fill(Area::new(bar.x, bar.y, done as i32, 6), page.theme.accent);
            page.wide_button("Stop", Area::new(page.width - 50, y + 2, 44, 15), false, (STOP, 0));
        } else if !self.trouble.is_empty() {
            page.sheet.write(&self.trouble, x, y + 6, room, false, page.theme.accent);
        } else {
            let chosen = self.all_chosen();
            let text = match chosen.len() {
                0 => format!("{} things", self.shown.len()),
                n => {
                    let size = chosen.iter().filter(|e| !e.folder).map(|e| e.size).sum();
                    format!("{n} of {} chosen   {}", self.shown.len(), if size > 0 { sized(size) } else { String::new() })
                }
            };
            page.dim(&text, x, y + 6, room);
        }
    }

    fn draw_menu(&self, page: &mut Page) {
        let Some((at, all)) = &self.menu else { return };
        let width = all.iter().map(|(_, n)| font::width(n)).max().unwrap_or(0) + 24;
        let height = all.len() as i32 * 17 + 4;
        let (x, y) = (at.0.min(page.width - width - 2).max(0), at.1.min(page.height - height - 2).max(0));
        page.spot(Area::new(0, 0, page.width, page.height), (ELSEWHERE, 0));
        let (edge, ground, shadow) = (page.shade(0.6), page.theme.surface, page.shade(0.35));
        page.fill(Area::new(x + 2, y + 2, width, height), shadow);
        page.fill(Area::new(x, y, width, height), edge);
        page.fill(Area::new(x + 1, y + 1, width - 2, height - 2), ground);
        for (i, (_, name)) in all.iter().enumerate() {
            let area = Area::new(x + 2, y + 2 + i as i32 * 17, width - 4, 17);
            if page.over(area) {
                page.fill(area, page.theme.accent);
            }
            let ink = if page.over(area) { page.theme.on } else { page.theme.text };
            page.sheet.write(name, x + 10, area.y + 5, width - 14, false, ink);
            page.spot(area, (MENU, i));
        }
    }
}

/// What other apps understand of files that are copied.
fn given(paths: &[PathBuf], word: &str) -> Given {
    let links: Vec<String> = paths.iter().map(|p| work::link(p)).collect();
    let names: Vec<_> = paths.iter().map(|p| p.to_string_lossy()).collect();
    vec![
        ("x-special/gnome-copied-files", format!("{word}\n{}", links.join("\n")).into_bytes()),
        ("text/uri-list", (links.join("\r\n") + "\r\n").into_bytes()),
        ("text/plain;charset=utf-8", names.join("\n").into_bytes()),
        ("text/plain", names.join("\n").into_bytes()),
    ]
}

fn sized(bytes: u64) -> String {
    let mut size = bytes as f64;
    for unit in ["B", "KB", "MB", "GB"] {
        if size < 1000.0 {
            return if size < 10.0 && unit != "B" { format!("{size:.1} {unit}") } else { format!("{size:.0} {unit}") };
        }
        size /= 1000.0;
    }
    format!("{size:.1} TB")
}

/// The small picture before a name, of 11 by 12.
fn sign(image: &mut Image, entry: &Entry, x: i32, y: i32) {
    const INK: u32 = 0x17141f;
    if entry.folder {
        image.fill(x, y + 1, 5, 2, INK);
        image.fill(x, y + 2, 12, 9, INK);
        image.fill(x + 1, y + 2, 3, 1, 0xffd25e);
        image.fill(x + 1, y + 3, 10, 7, 0xf5a83a);
        image.fill(x + 1, y + 5, 10, 5, 0xffd25e);
    } else {
        let end = entry.path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        let colour = match end.as_str() {
            _ if crate::pictures::is_one(&entry.path) => 0x3fae6a,
            "svg" | "avif" | "heic" | "tif" | "tiff" | "psd" | "xcf" => 0x3fae6a,
            "mp4" | "mkv" | "webm" | "mov" | "avi" => 0x7b54c9,
            "mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a" => 0x2f6fd0,
            "pdf" | "epub" => 0xe0475b,
            "zip" | "gz" | "xz" | "zst" | "7z" | "rar" | "tar" | "bz2" => 0xf5822a,
            "txt" | "md" | "odt" | "doc" | "docx" | "csv" | "ods" | "xlsx" => 0x67c6f2,
            _ => 0xbdb7cf,
        };
        image.fill(x + 1, y, 7, 12, INK);
        image.fill(x + 1, y + 2, 10, 10, INK);
        image.fill(x + 2, y + 1, 5, 10, 0xf5f2fb);
        image.fill(x + 2, y + 4, 8, 7, 0xf5f2fb);
        image.fill(x + 7, y + 2, 2, 2, 0xbdb7cf);
        image.fill(x + 2, y + 7, 8, 4, colour);
    }
    if entry.link {
        image.fill(x - 1, y + 8, 5, 5, INK);
        image.fill(x, y + 9, 3, 3, 0x67c6f2);
    }
}

impl window::App for Files {
    fn id(&self) -> &'static str {
        "lemnis-files"
    }

    fn title(&self) -> String {
        self.crumbs().first().map_or("Trash".into(), |(name, _)| name.clone())
    }

    fn size(&self) -> ((i32, i32), (i32, i32)) {
        ((470, 320), (360, 180))
    }

    fn draw(&mut self, page: &mut Page) {
        self.rows = ((page.height - TOP - HEAD - FOOT) / ROW).max(1) as usize;
        self.first = self.first.min(self.shown.len().saturating_sub(self.rows));
        self.draw_side(page);
        self.draw_top(page);
        self.draw_rows(page);
        self.draw_foot(page);
        self.draw_menu(page);
    }

    fn press(&mut self, press: Press) {
        let (what, i) = press.spot;
        if let Some((_, all)) = self.menu.take() {
            if what == MENU {
                self.act(all[i].0);
            }
            return;
        }
        if !matches!(what, FIELD) {
            // What was written is kept, as when one goes on to something else.
            match &self.writing {
                Some((Writing::Path, _)) => self.writing = None,
                Some(_) => self.written(),
                None => {}
            }
        }
        (self.held, self.only) = (None, None);
        match (what, press.button) {
            (ENTRY, Button::Left) if press.double && !press.held.ctrl && !press.held.shift => self.open(i),
            (ENTRY, Button::Left) => {
                self.trouble.clear();
                let chosen = self.entry(i).is_some_and(|e| self.chosen.contains(&e.path));
                // All of them may be about to be taken along.
                if chosen && !press.held.ctrl && !press.held.shift {
                    self.only = Some(i);
                } else {
                    self.choose(i, press.held);
                }
                self.held = Some((0.0, 0.0));
            }
            (ENTRY, Button::Right) => {
                if self.entry(i).is_some_and(|e| !self.chosen.contains(&e.path)) {
                    self.choose(i, Held::default());
                }
                self.open_menu(press.at, true);
            }
            (EMPTY, Button::Left) => self.chosen.clear(),
            (EMPTY, Button::Right) => {
                self.chosen.clear();
                self.open_menu(press.at, false);
            }
            (PLACE, Button::Left) => match self.places[i].goal.clone() {
                Goal::Folder(path) => self.go(Where::Folder(path)),
                Goal::Trash => self.go(Where::Trash),
                Goal::Closed(device) => self.beside(move || Found::Opened(places::udisks("mount", &device))),
            },
            (EJECT, Button::Left) => {
                // A window that looks at it keeps it in use.
                if matches!((&self.places[i].goal, &self.here), (Goal::Folder(a), Where::Folder(b)) if b.starts_with(a)) {
                    self.go(Where::Folder(places::home()));
                }
                if let Some(device) = self.places[i].device.clone() {
                    self.beside(move || Found::Opened(places::udisks("unmount", &device)));
                }
            }
            (BACK, Button::Left) => self.back(),
            (AHEAD, Button::Left) => self.ahead(),
            (UP, Button::Left) => self.up(),
            (CRUMB, Button::Left) => {
                let there = self.crumbs().swap_remove(i).1;
                self.go(Where::Folder(there));
            }
            (PATH, Button::Left) => {
                if let Some(here) = self.folder() {
                    self.writing = Some((Writing::Path, here.to_string_lossy().into()));
                }
            }
            (SORT, Button::Left) => {
                let sort = [Sort::Name, Sort::Size, Sort::Time][i];
                // The largest and the latest are what one looks for.
                self.down = if self.sort == sort { !self.down } else { sort != Sort::Name };
                self.sort = sort;
                self.arrange();
            }
            (YES, Button::Left) => {
                if let Some((_, task)) = self.asked.take() {
                    self.work(task);
                }
            }
            (NO, Button::Left) => self.asked = None,
            (STOP, Button::Left) => {
                if let Some(work) = &self.work {
                    work.stop.store(true, Relaxed);
                }
            }
            _ => {}
        }
    }

    fn drag(&mut self, spot: Spot, _: f64, by: (f64, f64)) {
        let Some((x, y)) = self.held.as_mut().filter(|_| spot.0 == ENTRY) else { return };
        (*x, *y) = (*x + by.0, *y + by.1);
        if x.abs().max(y.abs()) < 8.0 || self.here == Where::Trash {
            return;
        }
        (self.held, self.only) = (None, None);
        let chosen = self.all_chosen();
        let Some(first) = chosen.first() else { return };
        let name = if chosen.len() == 1 { font::fit(&first.name, 120) } else { format!("{} things", chosen.len()) };
        let mut picture = Image::new(font::width(&name) + 24, 18);
        let (w, h) = (picture.width, picture.height);
        picture.fill(0, 0, w, h, 0x17141f);
        picture.fill(1, 1, w - 2, h - 2, 0xf5f2fb);
        sign(&mut picture, first, 4, 3);
        font::write(&mut picture, &name, 19, 6, 0x17141f);
        self.dragged = self.chosen_paths();
        self.wants.push(Want::Drag(given(&self.dragged, "copy"), picture));
    }

    fn released(&mut self, _: Spot) {
        self.held = None;
        if let Some(row) = self.only.take() {
            self.choose(row, Held::default());
        }
    }

    fn typed(&mut self, key: Key, held: Held) {
        if self.menu.take().is_some() {
            return;
        }
        if self.asked.is_some() {
            match key {
                Key::Enter => self.press_yes(),
                Key::Escape => self.asked = None,
                _ => {}
            }
            return;
        }
        if let Some((_, text)) = &mut self.writing {
            match key {
                Key::Letter('v') if held.ctrl => self.wants.push(Want::Paste),
                Key::Letter(c) if !held.ctrl => text.push(c),
                Key::Back if held.ctrl => text.clear(),
                Key::Back => drop(text.pop()),
                Key::Escape => self.writing = None,
                Key::Enter => self.written(),
                _ => {}
            }
            return;
        }
        self.trouble.clear();
        let at = self.at as isize;
        match key {
            Key::Letter(c) if held.ctrl => match c.to_ascii_lowercase() {
                'c' => self.act(Act::Copy),
                'x' => self.act(Act::Cut),
                'v' => self.act(Act::Paste),
                'a' => self.act(Act::All),
                'h' => self.act(Act::Hidden),
                'n' if held.shift => self.act(Act::NewFolder),
                'n' => {
                    let here = self.folder().map(|p| p.as_os_str().into());
                    let own = std::env::current_exe().unwrap_or_else(|_| "lemnis-own".into());
                    self.start(&own.to_string_lossy(), &[vec!["files".into()], here.into_iter().collect()].concat(), None);
                }
                'l' => {
                    if let Some(here) = self.folder() {
                        self.writing = Some((Writing::Path, here.to_string_lossy().into()));
                    }
                }
                _ => {}
            },
            Key::Left if held.alt => self.back(),
            Key::Right if held.alt => self.ahead(),
            Key::Up if held.alt => self.up(),
            Key::Up => self.step(at - 1, held),
            Key::Down => self.step(at + 1, held),
            Key::PageUp => self.step(at - self.rows as isize, held),
            Key::PageDown => self.step(at + self.rows as isize, held),
            Key::Home => self.step(0, held),
            Key::End => self.step(isize::MAX, held),
            Key::Enter if self.chosen.is_empty() && !self.shown.is_empty() && !self.searched.is_empty() => self.open(0),
            Key::Enter => self.act(Act::Open),
            Key::Delete if held.shift || self.here == Where::Trash => self.act(Act::Erase),
            Key::Delete => self.act(Act::Trash),
            Key::F2 => self.act(Act::Rename),
            Key::F5 => self.read(),
            Key::Back if self.searched.is_empty() => self.up(),
            Key::Back => {
                self.searched.pop();
                self.arrange();
            }
            Key::Escape if !self.searched.is_empty() => {
                self.searched.clear();
                self.arrange();
            }
            Key::Escape => self.chosen.clear(),
            Key::Letter(c) if !held.alt && (c != ' ' || !self.searched.is_empty()) => {
                self.searched.push(c);
                self.chosen.clear();
                (self.at, self.first) = (0, 0);
                self.arrange();
            }
            _ => {}
        }
    }

    fn wheel(&mut self, steps: f64, at: (i32, i32), _: Held) {
        if at.0 > SIDE && self.menu.is_none() {
            self.first = scrolled(self.first, steps, self.rows, self.shown.len());
        }
    }

    fn heard(&mut self) -> bool {
        let mut new = self.work.is_some();
        while let Ok(found) = self.found.try_recv() {
            new = true;
            match found {
                Found::Work(done) => {
                    self.work = None;
                    if let Some(trouble) = done.trouble {
                        self.trouble = trouble;
                    }
                    let here = self.folder().map(Path::to_path_buf);
                    self.awaited = done.made.into_iter().filter(|p| p.parent() == here.as_deref()).collect();
                    self.read();
                    self.awaited.clear();
                }
                Found::Apps(apps) => self.apps = apps,
                Found::Disks(disks) => self.disks = disks,
                Found::Opened(Err(e)) => self.trouble = e,
                Found::Opened(Ok(())) => {}
            }
        }
        let places = places::all(&self.disks);
        if places != self.places {
            self.places = places;
            new = true;
        }
        let stamp = places::stamp();
        if stamp != self.disks_stamp {
            self.disks_stamp = stamp;
            self.beside(|| Found::Disks(places::disks()));
        }
        if self.folder().is_some() && self.changed() != self.stamp {
            self.read();
            new = true;
        }
        new
    }

    fn every(&self) -> Option<Duration> {
        Some(Duration::from_millis(700))
    }

    fn wants(&mut self) -> Vec<Want> {
        std::mem::take(&mut self.wants)
    }

    fn takes(&self) -> (&'static [&'static str], bool) {
        if self.writing.is_some() {
            return (window::TEXT, false);
        }
        (&["x-special/gnome-copied-files", "text/uri-list"], true)
    }

    fn given(&mut self, kind: &'static str, data: Vec<u8>, at: Option<(i32, i32)>) {
        let text = String::from_utf8_lossy(&data);
        if let Some((_, written)) = self.writing.as_mut().filter(|_| kind.starts_with("text/plain") || kind == "UTF8_STRING") {
            written.extend(text.lines().next().unwrap_or_default().chars().filter(|c| !c.is_control()));
            return;
        }
        let paths: Vec<PathBuf> = text.lines().filter_map(work::from_link).collect();
        let Some(to) = at.map_or_else(|| self.folder().map(Path::to_path_buf), |at| self.folder_at(at)) else { return };
        // Own things are moved from place to place, others' stay where they are.
        let own = at.is_some() && !self.dragged.is_empty() && paths == self.dragged;
        self.dragged.clear();
        if paths.is_empty() || own && paths.iter().all(|p| p.parent() == Some(&to)) || own && paths.contains(&to) {
            return;
        }
        let moves = own || at.is_none() && text.starts_with("cut\n");
        self.work(if moves { Task::Move(paths, to) } else { Task::Copy(paths, to) });
    }
}

impl Files {
    fn press_yes(&mut self) {
        if let Some((_, task)) = self.asked.take() {
            self.work(task);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!([sized(0), sized(999), sized(1500), sized(25_000_000), sized(3_200_000_000_000)], ["0 B", "999 B", "1.5 KB", "25 MB", "3.2 TB"]);
    }

    #[test]
    fn copied_files_are_understood_again() {
        let paths = vec![PathBuf::from("/a b/ç"), PathBuf::from("/c")];
        for (_, data) in &given(&paths, "cut")[..2] {
            let text = String::from_utf8_lossy(data).into_owned();
            assert_eq!(text.lines().filter_map(work::from_link).collect::<Vec<_>>(), paths);
        }
    }
}
