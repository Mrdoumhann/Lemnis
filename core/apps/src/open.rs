//! What a file is, and which apps open it:
//! https://specifications.freedesktop.org/mime-apps-spec

use std::{fs, io::{self, Read}, path::{Path, PathBuf}};

use crate::{App, Places};

/// The kinds a file is of, the closest first: what it is, then what it is a
/// kind of, as a script is also a text.
pub fn kinds(file: &Path, places: &Places) -> Vec<String> {
    let mut all = Vec::new();
    if file.is_dir() {
        return vec!["inode/directory".into()];
    }
    let name = file.file_name().unwrap_or_default().to_string_lossy().to_string();
    let found = places.data.iter().find_map(|d| by_name(&fs::read_to_string(d.join("mime/globs2")).ok()?, &name));
    all.push(found.unwrap_or_else(|| by_inside(file).into()));
    let parents: Vec<String> =
        places.data.iter().filter_map(|d| fs::read_to_string(d.join("mime/subclasses")).ok()).collect();
    let mut at = 0;
    while at < all.len() && all.len() < 16 {
        let own = all[at].clone();
        let found = parents.iter().flat_map(|t| t.lines()).filter_map(|l| l.split_once(' '));
        let found: Vec<String> = found.filter(|(child, _)| *child == own).map(|(_, p)| p.into()).collect();
        let text = own.starts_with("text/").then(|| "text/plain".to_string());
        for parent in found.into_iter().chain(text) {
            if !all.contains(&parent) {
                all.push(parent);
            }
        }
        at += 1;
    }
    all
}

/// From lines as "50:image/png:*.png". The heavier says it, then the longer.
fn by_name(globs: &str, name: &str) -> Option<String> {
    let small = name.to_lowercase();
    let lines = globs.lines().filter(|l| !l.starts_with('#')).filter_map(|line| {
        let mut parts = line.splitn(4, ':');
        let (weight, kind, glob) = (parts.next()?.parse::<u32>().ok()?, parts.next()?, parts.next()?);
        let exact = parts.next().is_some_and(|f| f.contains("cs"));
        let (name, glob) = if exact { (name, glob.to_string()) } else { (small.as_str(), glob.to_lowercase()) };
        let is = match (glob.strip_prefix('*'), glob.strip_suffix('*')) {
            (Some(end), _) => !end.contains(['*', '[', '?']) && name.ends_with(end),
            (_, Some(start)) => !start.contains(['*', '[', '?']) && name.starts_with(start),
            _ => name == glob,
        };
        is.then_some((weight, glob.len(), kind))
    });
    lines.max_by_key(|(weight, long, _)| (*weight, *long)).map(|(.., kind)| kind.into())
}

/// A file with no name that says it.
fn by_inside(file: &Path) -> &'static str {
    let mut start = Vec::new();
    let read = fs::File::open(file).and_then(|f| f.take(1024).read_to_end(&mut start));
    let starts = |with: &[u8]| start.starts_with(with);
    let letters = || match std::str::from_utf8(&start) {
        Ok(text) => !text.contains('\0'),
        // Cut in the middle of a letter.
        Err(e) => e.error_len().is_none() && !start.contains(&0),
    };
    match () {
        _ if read.is_err() => "application/octet-stream",
        _ if starts(b"\x89PNG") => "image/png",
        _ if starts(b"\xff\xd8\xff") => "image/jpeg",
        _ if starts(b"%PDF") => "application/pdf",
        _ if letters() => "text/plain",
        _ => "application/octet-stream",
    }
}

/// The lists in which users and desktops say what opens what, the first first.
fn lists(places: &Places) -> Vec<PathBuf> {
    let own = format!("{}-mimeapps.list", places.desktop.to_lowercase());
    let folders = std::iter::once(places.config.clone()).chain(places.data.iter().map(|d| d.join("applications")));
    folders.flat_map(|f| [f.join(&own), f.join("mimeapps.list")]).collect()
}

/// Of one part of such a list: the ids for a kind.
fn said<'a>(text: &'a str, part: &str, kind: &str) -> Vec<&'a str> {
    let lines = text.lines().skip_while(|l| l.trim() != part).skip(1).take_while(|l| !l.starts_with('['));
    let ids = lines.filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == kind).map_or("", |(_, ids)| ids);
    ids.split(';').filter_map(|id| id.trim().strip_suffix(".desktop")).collect()
}

/// The one that was chosen for a kind.
pub(crate) fn chosen(apps: &[App], places: &Places, kind: &str) -> Option<usize> {
    lists(places).iter().find_map(|file| {
        let text = fs::read_to_string(file).ok()?;
        said(&text, "[Default Applications]", kind).iter().find_map(|id| apps.iter().position(|a| a.entry.id == *id))
    })
}

/// All that open a file, the one it is opened with first.
pub fn openers(apps: &[App], places: &Places, kinds: &[String]) -> Vec<usize> {
    let mut all: Vec<usize> = Vec::new();
    for kind in kinds {
        // All that any list names: ours are only in one, so that other desktops
        // do not take them for theirs.
        let texts = lists(places).into_iter().filter_map(|f| fs::read_to_string(f).ok());
        let mut found: Vec<usize> = texts.flat_map(|text| {
            let ids = said(&text, "[Default Applications]", kind).into_iter().map(String::from).collect::<Vec<_>>();
            ids.into_iter().filter_map(|id| apps.iter().position(|a| a.entry.id == id)).collect::<Vec<_>>()
        }).collect();
        found.extend((0..apps.len()).filter(|i| apps[*i].entry.kinds.contains(kind)));
        for app in found {
            if !all.contains(&app) {
                all.push(app);
            }
        }
    }
    all
}

/// From now on, an app for some kinds. Only for this desktop: what others use
/// is theirs.
pub fn choose(places: &Places, id: &str, kinds: &[&str]) -> io::Result<()> {
    const PART: &str = "[Default Applications]";
    let file = places.config.join(format!("{}-mimeapps.list", places.desktop.to_lowercase()));
    let text = match fs::read_to_string(&file) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        text => text?,
    };
    let is_old = |line: &str| line.split_once('=').is_some_and(|(k, _)| kinds.contains(&k.trim()));
    let mut lines: Vec<String> = Vec::new();
    let mut within = false;
    for line in text.lines() {
        if line.starts_with('[') {
            within = line.trim() == PART;
        }
        if !(within && is_old(line)) {
            lines.push(line.into());
        }
    }
    let at = lines.iter().position(|l| l.trim() == PART).unwrap_or_else(|| {
        lines.push(PART.into());
        lines.len() - 1
    });
    for kind in kinds {
        lines.insert(at + 1, format!("{kind}={id}.desktop"));
    }
    fs::create_dir_all(&places.config)?;
    let new = file.with_extension("new");
    fs::write(&new, lines.join("\n") + "\n")?;
    fs::rename(new, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn by_its_name() {
        let globs = "# x\n50:image/png:*.png\n50:application/gzip:*.gz\n50:application/x-compressed-tar:*.tar.gz\n\
                     50:text/x-makefile:makefile\n50:text/x-readme:readme*\n50:text/x-c++src:*.C:cs\n50:text/x-csrc:*.c\n";
        let is = |name| by_name(globs, name).unwrap_or_default();
        assert_eq!(is("A.PNG"), "image/png");
        assert_eq!(is("a.tar.gz"), "application/x-compressed-tar");
        assert_eq!((is("Makefile"), is("README.x")), ("text/x-makefile".into(), "text/x-readme".into()));
        assert_eq!((is("a.c"), is("none")), ("text/x-csrc".into(), String::new()));
    }

    #[test]
    fn chosen_once() {
        let config = std::env::temp_dir().join(format!("lemnis-open-{}", std::process::id()));
        let places = Places { data: vec![], config: config.clone(), path: vec![], language: String::new(), desktop: "Lemnis".into(), icons: String::new() };
        let file = config.join("lemnis-mimeapps.list");
        choose(&places, "a", &["image/png", "text/plain"]).unwrap();
        let more = fs::read_to_string(&file).unwrap() + "[Added Associations]\nimage/png=z.desktop\n";
        fs::write(&file, more).unwrap();
        choose(&places, "b", &["image/png"]).unwrap();
        let text = fs::read_to_string(&file).unwrap();
        fs::remove_dir_all(config).unwrap();
        assert_eq!(said(&text, "[Default Applications]", "image/png"), ["b"]);
        assert_eq!(said(&text, "[Default Applications]", "text/plain"), ["a"]);
        assert_eq!(said(&text, "[Added Associations]", "image/png"), ["z"]);
    }
}
