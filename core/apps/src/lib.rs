//! The apps there are on the computer: their names, icons, and how they are
//! started, from the desktop files every desktop reads.

mod entry;
mod open;
mod search;

use std::{
    collections::{BTreeMap, HashSet},
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

pub use open::{choose, kinds, openers};

use lemnis_pixels::{finder as icons, icon, shelf, Colour, Image};

pub use entry::Entry;

/// Where to look, and as whom.
#[derive(Debug, Clone)]
pub struct Places {
    /// With `applications` and `icons` in them, the user's first.
    pub data: Vec<PathBuf>,
    /// With `mimeapps.list` in it.
    pub config: PathBuf,
    pub path: Vec<PathBuf>,
    /// As in LANG: tr_TR.UTF-8
    pub language: String,
    /// As in XDG_CURRENT_DESKTOP.
    pub desktop: String,
    /// The icon theme chosen, by its folder's name.
    pub icons: String,
}

impl Places {
    pub fn from_env() -> Self {
        let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
        let list = |v: OsString| std::env::split_paths(&v).filter(|p| p.is_absolute()).collect::<Vec<_>>();
        let home = var("HOME").map(PathBuf::from).unwrap_or_default();
        let own = var("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
        let mut data = vec![own, home.join(".local/share/flatpak/exports/share")];
        data.push("/var/lib/flatpak/exports/share".into());
        data.extend(list(var("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into())));
        let mut seen = HashSet::new();
        data.retain(|d| seen.insert(d.components().collect::<PathBuf>()));
        let language = ["LC_ALL", "LC_MESSAGES", "LANG"].into_iter().find_map(|n| var(n)?.into_string().ok());
        let config = var("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
        Self {
            data,
            config,
            path: list(var("PATH").unwrap_or_else(|| "/usr/local/bin:/usr/bin".into())),
            language: language.unwrap_or_default(),
            desktop: "Lemnis".into(),
            icons: lemnis_settings::Settings::read().get("icons"),
        }
    }

    /// When the folders with apps last changed: the same, the same apps.
    pub fn stamp(&self) -> Vec<Option<SystemTime>> {
        let mut folders = Vec::new();
        for data in &self.data {
            walk(&data.join("applications"), &mut |_| {}, &mut |folder| folders.push(folder.to_path_buf()));
        }
        folders.iter().map(|f| fs::metadata(f).and_then(|m| m.modified()).ok()).collect()
    }
}

#[derive(Debug, Clone)]
pub struct App {
    pub entry: Entry,
    pub icon: Image,
    /// The same, smooth and with many more pixels.
    pub smooth: Image,
    /// Of its box on the shelf.
    pub colour: Colour,
}

impl App {
    /// Its icon, smooth or in Lemnis's pixels.
    pub fn icon_for(&self, smooth: bool) -> &Image {
        if smooth { &self.smooth } else { &self.icon }
    }
}

/// All that can be started, by name.
pub fn all(places: &Places) -> Vec<App> {
    let finder = icons::Finder::new(&places.data, &places.icons);
    let mut apps: Vec<App> = entries(places)
        .into_iter()
        .map(|entry| {
            // A picture that cannot be read costs its app the icon, no more.
            let picture = std::panic::catch_unwind(|| finder.find(&entry.icon)).ok().flatten();
            let (icon, smooth) = picture.unwrap_or_else(|| (icon::draw(entry.kind()), icon::draw_smooth(entry.kind())));
            App { colour: shelf::colour(&entry.id, &icon), icon, smooth, entry }
        })
        .collect();
    apps.sort_by_cached_key(|a| (search::fold(&a.entry.name), a.entry.id.clone()));
    apps
}

/// Pictures by their names, for who shows an app's sign and not the app.
pub struct Pictures(icons::Finder);

impl Pictures {
    pub fn new(places: &Places) -> Self {
        Self(icons::Finder::new(&places.data, &places.icons))
    }

    /// The smooth one of a name or a file; `beside` is a folder of the app's
    /// own, looked into first.
    pub fn find(&self, name: &str, beside: &str) -> Option<Image> {
        let own = || {
            let folder = Some(Path::new(beside)).filter(|p| p.is_absolute() && !name.contains('/'))?;
            let mut file = None;
            walk_all(folder, 4, &mut |f| {
                if file.is_none() && f.file_stem().is_some_and(|s| s == name) {
                    file = Some(f.to_path_buf());
                }
            });
            self.0.find(file?.to_str()?)
        };
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| own().or_else(|| self.0.find(name)))).ok()
            .flatten().map(|(_, smooth)| smooth)
    }
}

fn walk_all(folder: &Path, depth: u32, file: &mut impl FnMut(&Path)) {
    for path in fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()) {
        if path.is_dir() && depth > 0 {
            walk_all(&path, depth - 1, file);
        } else {
            file(&path);
        }
    }
}

fn entries(places: &Places) -> Vec<Entry> {
    let mut found: BTreeMap<String, PathBuf> = BTreeMap::new();
    for data in &places.data {
        let root = data.join("applications");
        walk(&root, &mut |file| {
            let Ok(inside) = file.strip_prefix(&root) else { return };
            let Some(id) = inside.to_str().and_then(|s| s.strip_suffix(".desktop")) else { return };
            // The first folder has the say, also to hide one.
            found.entry(id.replace('/', "-")).or_insert_with(|| file.to_path_buf());
        }, &mut |_| {});
    }
    found
        .into_iter()
        .filter_map(|(id, file)| {
            let text = String::from_utf8_lossy(&fs::read(&file).ok()?).into_owned();
            Entry::read(&id, &file, &text, places)
        })
        .collect()
}

fn walk(folder: &Path, file: &mut impl FnMut(&Path), inside: &mut impl FnMut(&Path)) {
    fn go(folder: &Path, depth: u32, file: &mut dyn FnMut(&Path), inside: &mut dyn FnMut(&Path)) {
        let Ok(read) = fs::read_dir(folder) else { return };
        inside(folder);
        let mut paths: Vec<PathBuf> = read.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            if path.extension().is_some_and(|e| e == "desktop") {
                file(&path);
            } else if depth < 4 && path.is_dir() {
                go(&path, depth + 1, file, inside);
            }
        }
    }
    go(folder, 0, file, inside);
}

/// Those that answer to some words, the likeliest first. None: all, in order.
pub fn search(apps: &[App], words: &str) -> Vec<usize> {
    let words = search::fold(words);
    let words: Vec<&str> = words.split_whitespace().collect();
    let mut found: Vec<(u32, usize)> = apps
        .iter()
        .enumerate()
        .filter_map(|(i, app)| Some((search::rank(&app.entry, &words)?, i)))
        .collect();
    found.sort();
    found.into_iter().map(|(_, i)| i).collect()
}

/// The app the user opens a kind of file with; else the first of a category.
pub fn usual(apps: &[App], places: &Places, kind: &str, category: &str) -> Option<usize> {
    let of = |a: &App| !a.entry.terminal && a.entry.categories.iter().any(|c| c == category);
    open::chosen(apps, places, kind).or_else(|| apps.iter().position(of))
}

/// How a terminal is opened, and how it is told to run something: the one that
/// was chosen, by its id, or the one all programs open.
pub fn terminal(apps: &[App], chosen: &str) -> (Vec<String>, Vec<String>) {
    let by_name = |name: String| (vec![name.clone()], vec![name, "-e".into()]);
    if let Ok(given) = std::env::var("LEMNIS_TERMINAL") {
        return by_name(given);
    }
    let chosen = apps.iter().position(|a| a.entry.id == chosen);
    let usual = || usual(apps, &Places::from_env(), "x-scheme-handler/terminal", "TerminalEmulator");
    match chosen.or_else(usual).map(|i| &apps[i].entry) {
        Some(e) => {
            let mut run = vec![e.command.first().cloned().unwrap_or_default()];
            run.extend(Some(e.run_with.clone()).filter(|w| !w.is_empty()));
            (e.command.clone(), run)
        }
        None => by_name("alacritty".into()),
    }
}

/// The app a window is of, by what it calls itself.
pub fn of_window(apps: &[App], name: &str) -> Option<usize> {
    if name.is_empty() {
        return None;
    }
    let is = |other: &str| other.eq_ignore_ascii_case(name);
    let by = |test: &dyn Fn(&Entry) -> bool| apps.iter().position(|a| test(&a.entry));
    by(&|e| is(&e.id))
        .or_else(|| by(&|e| is(&e.window_class)))
        .or_else(|| by(&|e| e.id.rsplit('.').next().is_some_and(is)))
        .or_else(|| by(&|e| !e.terminal && is(e.program())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, text: &str) -> App {
        let places = Places { data: vec![], config: PathBuf::new(), path: vec![], language: "tr_TR.UTF-8".into(), desktop: "Lemnis".into(), icons: String::new() };
        let text = format!("[Desktop Entry]\nType=Application\n{text}");
        let entry = Entry::read(id, Path::new("/x.desktop"), &text, &places).unwrap();
        App { entry, icon: Image::new(1, 1), smooth: Image::new(1, 1), colour: 0 }
    }

    #[test]
    fn found_by_words() {
        let apps = [
            app("a", "Name=Files\nExec=nautilus"),
            app("b", "Name=Firefox\nExec=firefox\nKeywords=web;browser;"),
            app("c", "Name=System Monitor\nName[tr]=İş Izleyici\nExec=monitor"),
            app("d", "Name=Profile\nExec=p"),
        ];
        assert_eq!(search(&apps, ""), [0, 1, 2, 3]);
        assert_eq!(search(&apps, "fi"), [0, 1, 3]);
        assert_eq!(search(&apps, "BROWSER"), [1]);
        assert_eq!(search(&apps, "iş"), [2]);
        assert_eq!(search(&apps, "IŞ ız"), [2]);
        assert_eq!(search(&apps, "system"), [2]);
        assert_eq!(search(&apps, "nautil"), [0]);
        assert!(search(&apps, "nothing").is_empty());
    }

    #[test]
    fn a_window_s_app() {
        let apps = [
            app("org.gnome.Nautilus", "Name=Files\nExec=nautilus --new-window"),
            app("brave-browser", "Name=Brave\nExec=/usr/bin/brave %U\nStartupWMClass=Brave-Browser-Stable"),
            app("top", "Name=Top\nExec=foot-like\nTerminal=true"),
            app("player", "Name=Player\nExec=env A=1 mpv --x"),
        ];
        assert_eq!(of_window(&apps, "org.gnome.Nautilus"), Some(0));
        assert_eq!(of_window(&apps, "nautilus"), Some(0));
        assert_eq!(of_window(&apps, "brave-browser-stable"), Some(1));
        assert_eq!(of_window(&apps, "mpv"), Some(3));
        assert_eq!(of_window(&apps, "foot-like"), None);
        assert_eq!(of_window(&apps, ""), None);
    }

    /// A folder of its own for each test, away when it is done.
    struct Folder(PathBuf);
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn from_folders() {
        let root = Folder(std::env::temp_dir().join(format!("lemnis-apps-{}", std::process::id())));
        let (own, shared) = (root.0.join("own"), root.0.join("shared"));
        let write = |file: PathBuf, text: &str| {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        };
        let entry = |name: &str, more: &str| format!("[Desktop Entry]\nType=Application\nName={name}\nExec=x\n{more}");
        write(shared.join("applications/one.desktop"), &entry("One", "Icon=one"));
        write(shared.join("applications/two.desktop"), &entry("Two", "Icon=broken"));
        write(shared.join("applications/kde/three.desktop"), &entry("Three", ""));
        write(own.join("applications/two.desktop"), &entry("Two", "Hidden=true"));
        write(own.join("applications/one.desktop"), &entry("My One", "Icon=one"));
        write(shared.join("icons/hicolor/scalable/apps/one.svg"),
            "<svg xmlns='http://www.w3.org/2000/svg' width='10' height='10'><rect width='10' height='10' fill='#0000ff'/></svg>");
        write(shared.join("icons/hicolor/scalable/apps/broken.svg"), "<svg");
        let places = Places { data: vec![own.clone(), shared], config: root.0.clone(), path: vec![], language: String::new(), desktop: "Lemnis".into(), icons: String::new() };
        let apps = all(&places);
        let names: Vec<_> = apps.iter().map(|a| (a.entry.name.as_str(), a.entry.id.as_str())).collect();
        assert_eq!(names, [("My One", "one"), ("Three", "kde-three")]);
        // Blue stays blue.
        assert_eq!(apps[0].icon.at(16, 16), 0xff00_00ff);
        let stamp = places.stamp();
        assert_eq!(stamp, places.stamp());
        write(own.join("applications/new/four.desktop"), &entry("Four", ""));
        assert_ne!(stamp, places.stamp());
        // What the user chose to open a kind of file with, else one for it.
        write(root.0.join("mimeapps.list"), "[Added Associations]\ntext/plain=x.desktop\n[Default Applications]\ntext/plain=gone.desktop;kde-three.desktop;\n");
        assert_eq!(usual(&apps, &places, "text/plain", "TextEditor"), Some(1));
        assert_eq!(usual(&apps, &places, "inode/directory", "FileManager"), None);
    }
}
