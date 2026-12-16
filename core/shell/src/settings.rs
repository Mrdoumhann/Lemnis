//! What the user chose: ~/.config/lemnis/settings, lines of `name = value`.
//! It is for people to write in too, so what is not understood is left alone.

use std::{fs, io, path::{Path, PathBuf}};

use lemnis_pixels::{theme::THEMES, Theme};

fn file() -> Option<PathBuf> {
    let folder = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    let folder = folder.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?;
    Some(folder.join("lemnis/settings"))
}

pub fn theme() -> &'static Theme {
    let name = file().and_then(|f| fs::read_to_string(f).ok()).and_then(|text| read(&text, "theme"));
    let found = name.as_deref().and_then(Theme::named);
    if let (Some(name), None) = (&name, found) {
        tracing::warn!("there is no theme {name:?}");
    }
    found.unwrap_or(&THEMES[0])
}

/// The apps kept in the dock, by their ids. None: never chosen.
pub fn dock() -> Option<Vec<String>> {
    let list = read(&fs::read_to_string(file()?).ok()?, "dock")?;
    Some(list.split(',').map(|id| id.trim().to_string()).filter(|id| !id.is_empty()).collect())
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
