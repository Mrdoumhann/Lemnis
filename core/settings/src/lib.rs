//! What the user chose: ~/.config/lemnis/settings, lines of `name = value`.
//! It is for people to write in too, so what is not understood is left alone.
//! Lemnis and its own apps read it and hear when it changes; there is no other
//! way for them to tell each other.

use lemnis_pixels::{theme::{self, THEMES}, Theme};
use std::{
    ffi::CString,
    fs, io,
    os::{
        fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd},
        unix::ffi::OsStrExt,
    },
    path::{Path, PathBuf},
};

/// All there are, and what each is when nothing was chosen.
pub const NAMES: [(&str, &str); 44] = [
    ("canvas-drag", "select"),
    ("corner-top-left", "windows"),
    ("new-width", "app"),
    ("dock-perf", "no"),
    ("app-folders", ""),
    ("new-height", "app"),
    ("size-rules", ""),
    ("corner-top-right", "nothing"),
    ("corner-bottom-right", "nothing"),
    ("corner-bottom-left", "nothing"),
    ("edge-snap", "yes"),
    ("wheel-size", "yes"),
    ("grid-snap", "yes"),
    ("guides", "yes"),
    ("theme", "Lemnis"),
    ("icons", "Papirus"),
    ("dock", ""),
    ("scale", "1"),
    ("window-key", "super"),
    ("terminal", ""),
    ("keyboard", ""),
    ("keyboard-options", ""),
    ("repeat-delay", "300"),
    ("repeat-rate", "30"),
    ("pointer-theme", ""),
    ("pointer-size", "24"),
    ("pointer-speed", "0"),
    ("pointer-even", "no"),
    ("left-handed", "no"),
    ("natural-wheel", "no"),
    ("natural-touchpad", "yes"),
    ("tap", "yes"),
    ("clock", "24"),
    ("monitor", ""),
    ("mode", ""),
    // As Files was left: a list or a grid, and how large.
    ("files-view", "list"),
    ("files-zoom", "48"),
    ("files-columns", "size,changed"),
    ("files-click", "double"),
    ("files-thumbs", "yes"),
    ("files-folders-first", "yes"),
    ("files-expand", "yes"),
    ("files-count", "yes"),
    ("do-not-disturb", "no"),
];

pub fn file() -> Option<PathBuf> {
    let folder = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    let folder = folder.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?;
    Some(folder.join("lemnis/settings"))
}

/// All of the file, as it was when it was read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Settings(String);

impl Settings {
    pub fn read() -> Self {
        Self(file().and_then(|f| fs::read_to_string(f).ok()).unwrap_or_default())
    }

    /// None: never chosen.
    pub fn chosen(&self, name: &str) -> Option<String> {
        read(&self.0, name)
    }

    /// Chosen, or as it is for everybody.
    pub fn get(&self, name: &str) -> String {
        let usual = || NAMES.iter().find(|(n, _)| *n == name).map_or("", |(_, v)| v).to_string();
        self.chosen(name).filter(|v| !v.is_empty()).unwrap_or_else(usual)
    }

    pub fn number(&self, name: &str, least: f64, most: f64) -> f64 {
        let number = |t: &str| t.parse::<f64>().ok().filter(|v| v.is_finite());
        let usual = NAMES.iter().find(|(n, _)| *n == name).and_then(|(_, v)| number(v)).unwrap_or(least);
        number(&self.get(name)).unwrap_or(usual).clamp(least, most)
    }

    pub fn is_on(&self, name: &str) -> bool {
        matches!(self.get(name).as_str(), "yes" | "on" | "true" | "1")
    }

    /// With commas between. None: never chosen; chosen to be empty is empty.
    pub fn list(&self, name: &str) -> Option<Vec<String>> {
        let list = self.chosen(name)?;
        Some(list.split(',').map(|id| id.trim().to_string()).filter(|id| !id.is_empty()).collect())
    }
}

/// Tells when the file is changed, by whatever means.
pub struct Watch(OwnedFd);

impl Watch {
    pub fn new() -> io::Result<Self> {
        let file = file().ok_or_else(|| io::Error::other("no home folder"))?;
        let folder = file.parent().unwrap_or(Path::new("/"));
        fs::create_dir_all(folder)?;
        // Safety: the descriptor is new, and nobody else's.
        let fd = unsafe {
            let fd = libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK);
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            OwnedFd::from_raw_fd(fd)
        };
        // Files are put in place whole, so it is the folder that changes; and
        // that of the file itself, if it is a link to elsewhere.
        let real = fs::canonicalize(&file).ok().and_then(|f| f.parent().map(Path::to_path_buf));
        for folder in std::iter::once(folder.to_path_buf()).chain(real) {
            let path = CString::new(folder.as_os_str().as_bytes())?;
            let what = libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_DELETE;
            // Safety: the path is whole during the call.
            if unsafe { libc::inotify_add_watch(fd.as_raw_fd(), path.as_ptr(), what) } < 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(Self(fd))
    }

    /// What is heard so far is done with: now read the file.
    pub fn heard(&self) {
        let mut some = [0u8; 4096];
        // Safety: no more is written than there is room for.
        while unsafe { libc::read(self.0.as_raw_fd(), some.as_mut_ptr().cast(), some.len()) } > 0 {}
    }
}

impl AsFd for Watch {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

// ---- the user's own themes, beside the settings ------------------------------

fn themes_file() -> Option<PathBuf> {
    Some(file()?.with_file_name("themes"))
}

/// Lemnis's and the user's, in that order.
pub fn themes() -> Vec<&'static Theme> {
    let text = themes_file().and_then(|f| fs::read_to_string(f).ok()).unwrap_or_default();
    THEMES.iter().chain(theme::own(&text)).collect()
}

/// By its name, however it is written; else the first.
pub fn theme(name: &str) -> &'static Theme {
    let name = name.trim();
    let all = themes();
    all.iter().find(|t| t.name.eq_ignore_ascii_case(name)).copied().unwrap_or(&THEMES[0])
}

/// The one after it, round and round.
pub fn next_theme(now: &Theme) -> &'static Theme {
    let all = themes();
    let at = all.iter().position(|t| t.name == now.name).unwrap_or(0);
    all[(at + 1) % all.len()]
}

/// One of the user's own, as it is now; in place of the one called `was`.
pub fn keep_theme(was: &str, theme: &Theme) -> io::Result<()> {
    change_themes(|all| match all.iter().position(|t| t.name == was) {
        Some(at) => all[at] = theme.clone(),
        None => all.push(theme.clone()),
    })
}

pub fn forget_theme(name: &str) -> io::Result<()> {
    change_themes(|all| all.retain(|t| t.name != name))
}

fn change_themes(change: impl FnOnce(&mut Vec<Theme>)) -> io::Result<()> {
    let file = themes_file().ok_or_else(|| io::Error::other("no home folder"))?;
    let text = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let mut all: Vec<Theme> = theme::own(&text).into_iter().cloned().collect();
    change(&mut all);
    let text: Vec<String> = all.iter().map(|t| t.to_text()).collect();
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = file.with_extension("new");
    fs::write(&new, text.join("\n"))?;
    fs::rename(new, file)
}

pub fn keep(name: &str, value: &str) -> io::Result<()> {
    let file = file().ok_or_else(|| io::Error::other("no home folder"))?;
    keep_in(&file, name, value)
}

fn is(line: &str, name: &str) -> bool {
    line.split_once('=').is_some_and(|(n, _)| n.trim() == name)
}

/// The last one counts, as when the file is read from the top.
fn read(text: &str, name: &str) -> Option<String> {
    let line = text.lines().rfind(|line| is(line, name))?;
    Some(line.split_once('=')?.1.trim().to_string())
}

fn keep_in(file: &Path, name: &str, value: &str) -> io::Result<()> {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        // One that cannot be read is not written over.
        Err(e) => return Err(e),
    };
    let mut lines: Vec<String> = text.lines().map(Into::into).collect();
    let line = format!("{name} = {value}");
    match lines.iter().rposition(|l| is(l, name)) {
        Some(at) => lines[at] = line,
        None => lines.push(line),
    }
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    // Through a link to where it really is, and in place whole.
    let file = fs::canonicalize(file).unwrap_or_else(|_| file.into());
    let new = file.with_extension("new");
    fs::write(&new, lines.join("\n") + "\n")?;
    fs::rename(new, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_beside_what_was_there() {
        let folder = std::env::temp_dir().join(format!("lemnis-settings-{}", std::process::id()));
        let file = folder.join("lemnis/settings");
        keep_in(&file, "theme", "Paper").unwrap();
        fs::write(&file, "# mine\nother=1\ntheme=Paper\n").unwrap();
        keep_in(&file, "theme", "16-bit night").unwrap();
        let text = fs::read_to_string(&file).unwrap();
        assert_eq!(text, "# mine\nother=1\ntheme = 16-bit night\n");
        assert_eq!(read(&text, "theme").as_deref(), Some("16-bit night"));
        assert_eq!(read(&text, "none"), None);
        fs::remove_dir_all(folder).unwrap();
    }
}
