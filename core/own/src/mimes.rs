//! The picture of a file or a folder: that of the icon theme for what it is.

use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, LazyLock, Mutex},
};

use lemnis_apps::Places;
use lemnis_pixels::{finder::{self, Finder}, Image};

struct Kept {
    finder: Finder,
    places: Places,
    /// By a name of the icon theme.
    pictures: HashMap<String, Option<Arc<Image>>>,
    /// By the end of a name, or all of it: which picture it has.
    named: HashMap<String, String>,
    /// By the same: what the kind is called, and what it is.
    told: HashMap<String, (String, String)>,
}

static KEPT: LazyLock<Mutex<Kept>> = LazyLock::new(|| {
    let places = Places::from_env();
    let finder = Finder::new(&finder::data_dirs(), &finder::chosen_theme());
    Mutex::new(Kept { finder, places, pictures: HashMap::new(), named: HashMap::new(), told: HashMap::new() })
});

fn picture(kept: &mut Kept, name: &str) -> Option<Arc<Image>> {
    let Kept { finder, pictures, .. } = kept;
    pictures.entry(name.to_string()).or_insert_with(|| finder.find(name).map(|(_, smooth)| Arc::new(smooth))).clone()
}

/// The picture of a file or folder. For a folder of the usual kind, as
/// Pictures or Downloads, its own.
pub fn of(path: &Path, folder: bool) -> Option<Arc<Image>> {
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let key = match path.extension() {
        Some(end) if !folder => end.to_string_lossy().to_lowercase(),
        _ => name.clone(),
    };
    let key = if folder { format!("/{key}") } else { key };
    if let Some(done) = kept.named.get(&key).cloned() {
        return picture(&mut kept, &done);
    }
    let found = if folder { folder_name(path) } else { file_name(&mut kept, path) };
    kept.named.insert(key, found.clone());
    picture(&mut kept, &found)
}

/// Folders the home has for something are shown as so.
fn folder_name(path: &Path) -> String {
    let in_home = std::env::var_os("HOME").is_some_and(|h| path.parent() == Some(Path::new(&h)));
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let special = match name.as_ref() {
        "Documents" => "folder-documents",
        "Downloads" => "folder-download",
        "Music" => "folder-music",
        "Pictures" => "folder-pictures",
        "Videos" => "folder-videos",
        "Desktop" => "user-desktop",
        _ => "folder",
    };
    if in_home { special.into() } else { "folder".into() }
}

fn file_name(kept: &mut Kept, path: &Path) -> String {
    let kinds = lemnis_apps::kinds(path, &kept.places);
    let has = |kept: &mut Kept, name: &str| picture(kept, name).is_some();
    for kind in &kinds {
        let name = kind.replace('/', "-");
        if has(kept, &name) {
            return name;
        }
    }
    for kind in &kinds {
        if let Some((major, _)) = kind.split_once('/') {
            let name = format!("{major}-x-generic");
            if has(kept, &name) {
                return name;
            }
        }
    }
    "text-x-generic".into()
}

/// A picture of the theme by its name, the first of those that there is.
pub fn named_picture(names: &[&str]) -> Option<Arc<Image>> {
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    names.iter().find_map(|n| picture(&mut kept, n))
}

/// The small picture on one that is a link.
pub fn link() -> Option<Arc<Image>> {
    picture(&mut KEPT.lock().unwrap_or_else(|e| e.into_inner()), "emblem-symbolic-link")
}

/// What kind a file is, in words, and its name for programs: ("PNG image",
/// "image/png"). Folders are Folders.
pub fn told(path: &Path, folder: bool) -> (String, String) {
    if folder {
        return ("Folder".into(), "inode/directory".into());
    }
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let key = match path.extension() {
        Some(end) => end.to_string_lossy().to_lowercase(),
        None => path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
    };
    if let Some(done) = kept.told.get(&key) {
        return done.clone();
    }
    let kinds = lemnis_apps::kinds(path, &kept.places);
    let kind = kinds.first().cloned().unwrap_or_else(|| "application/octet-stream".into());
    let words = kept.places.data.iter()
        .find_map(|d| std::fs::read_to_string(d.join("mime").join(format!("{kind}.xml"))).ok())
        .and_then(|text| comment(&text))
        .unwrap_or_else(|| kind.clone());
    kept.told.insert(key, (words.clone(), kind.clone()));
    (words, kind)
}

/// The first comment of a type that has no language: its name in English.
fn comment(xml: &str) -> Option<String> {
    let from = xml.match_indices("<comment>").next()?.0 + "<comment>".len();
    let end = xml[from..].find("</comment>")?;
    Some(xml[from..from + end].trim().to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_comment_is_read() {
        let xml = "<mime-type><comment>PNG image</comment><comment xml:lang=\"de\">PNG-Bild</comment></mime-type>";
        assert_eq!(super::comment(xml).as_deref(), Some("PNG image"));
    }
}
