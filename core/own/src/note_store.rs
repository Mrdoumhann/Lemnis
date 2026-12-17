//! Notes as they are kept, each in a file of its own: the files the GNOME
//! extension keeps, written as it writes them, so that either reads what the
//! other wrote. What is in a file and not known here is left in it.

use std::{
    fs,
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::{json, Map, Value};

/// Of a note's letters, as the extension has it.
pub const MOST: usize = 50_000;
/// Sizes of the words, and the usual one.
pub const SIZES: [i64; 10] = [11, 12, 13, 15, 17, 19, 22, 26, 30, 36];
pub const SIZE: i64 = 15;

pub fn folder() -> PathBuf {
    let home = || std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    data.unwrap_or_else(|| home().join(".local/share")).join("gnome-canvas/notes")
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_millis() as i64)
}

fn is_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub id: String,
    /// All that its file says.
    data: Map<String, Value>,
}

impl Note {
    pub fn text(&self) -> &str {
        self.data.get("text").and_then(Value::as_str).unwrap_or_default()
    }

    pub fn updated(&self) -> i64 {
        self.data.get("updated").and_then(Value::as_i64).unwrap_or(0)
    }

    /// One of six, "theme:0" to "theme:5".
    pub fn colour(&self) -> usize {
        let name = self.data.get("colour").and_then(Value::as_str).unwrap_or_default();
        name.strip_prefix("theme:").and_then(|n| n.parse().ok()).filter(|n| *n < 6).unwrap_or(3)
    }

    pub fn set_colour(&mut self, colour: usize) {
        self.data.insert("colour".into(), json!(format!("theme:{}", colour % 6)));
    }

    pub fn size(&self) -> i64 {
        self.data.get("textSize").and_then(Value::as_i64).filter(|s| SIZES.contains(s)).unwrap_or(SIZE)
    }

    pub fn set_size(&mut self, size: i64) {
        if size == SIZE {
            self.data.remove("textSize");
        } else {
            self.data.insert("textSize".into(), json!(size));
        }
    }

    /// Put `with` in place of the bytes from `from` to `to`. What is bold,
    /// struck out and so stays on its letters.
    pub fn replace(&mut self, from: usize, to: usize, with: &str) {
        let text = self.text();
        let units = |end: usize| text[..end].encode_utf16().count() as i64;
        let (a, b, added) = (units(from), units(to), with.encode_utf16().count() as i64);
        let mut new = String::with_capacity(text.len() + with.len());
        new += &text[..from];
        new += with;
        new += &text[to..];
        if let Some(spans) = self.data.get_mut("spans").and_then(Value::as_array_mut) {
            spans.retain_mut(|span| {
                let (Some(start), Some(end)) = (span[0].as_i64(), span[1].as_i64()) else { return false };
                let gone = |x: i64| if x <= a { x } else if x >= b { x - (b - a) } else { a };
                let (mut start, mut end) = (gone(start), gone(end));
                if added > 0 {
                    if start >= a {
                        start += added;
                        end += added;
                    } else if end >= a {
                        end += added;
                    }
                }
                span[0] = json!(start);
                span[1] = json!(end);
                end > start
            });
        }
        self.data.insert("text".into(), json!(new));
        self.data.insert("updated".into(), json!(now()));
    }

    pub fn new() -> Self {
        let id = format!("note-{:08x}", (now() as u64).wrapping_mul(2654435761) as u32 ^ std::process::id());
        let mut data = Map::new();
        for (key, value) in [("version", json!(1)), ("id", json!(id)), ("text", json!("")), ("colour", json!("theme:3")),
            ("created", json!(now())), ("updated", json!(now()))] {
            data.insert(key.into(), value);
        }
        Self { id, data }
    }
}

/// None: no such note, or one that cannot be read; it is left as it is.
pub fn read(folder: &Path, id: &str) -> Option<Note> {
    let text = is_id(id).then(|| fs::read_to_string(folder.join(format!("{id}.json"))).ok())??;
    let Value::Object(data) = serde_json::from_str(&text).ok()? else { return None };
    (data.get("id").and_then(Value::as_str) == Some(id)).then(|| Note { id: id.into(), data })
}

/// All there are, the latest changed first.
pub fn all(folder: &Path) -> Vec<Note> {
    let mut all: Vec<Note> = fs::read_dir(folder).into_iter().flatten().flatten()
        .filter_map(|e| read(folder, e.file_name().to_str()?.strip_suffix(".json")?))
        .collect();
    all.sort_by(|a, b| b.updated().cmp(&a.updated()).then_with(|| a.id.cmp(&b.id)));
    all
}

/// A new file put in the old one's place, so that it is always whole; for the
/// user only.
pub fn write(folder: &Path, note: &Note) -> io::Result<()> {
    fs::DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
    let new = folder.join(format!("{}.new", note.id));
    let mut file = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&new)?;
    file.write_all(Value::Object(note.data.clone()).to_string().as_bytes())?;
    fs::rename(new, folder.join(format!("{}.json", note.id)))
}

/// The file of a note, when there may be one of that name.
pub fn file(folder: &Path, id: &str) -> Option<PathBuf> {
    is_id(id).then(|| folder.join(format!("{id}.json")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_and_read_with_what_is_not_known_here() {
        let folder = std::env::temp_dir().join(format!("lemnis-notes-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("note-1.json"),
            r#"{"version":1,"id":"note-1","text":"aa bold","colour":"theme:2","spans":[[3,7,"bold"]],"created":1,"updated":2,"place":{"x":1}}"#).unwrap();
        fs::write(folder.join("broken.json"), "{").unwrap();
        let mut note = read(&folder, "note-1").unwrap();
        assert_eq!((note.text(), note.colour(), note.size()), ("aa bold", 2, SIZE));
        note.replace(0, 2, "çğ €");
        write(&folder, &note).unwrap();
        let again = read(&folder, "note-1").unwrap();
        assert_eq!(again.text(), "çğ € bold");
        // Still on the word, counted as the extension counts.
        assert_eq!(again.data["spans"], json!([[5, 9, "bold"]]));
        assert_eq!(again.data["place"], json!({"x": 1}));
        assert_eq!(all(&folder).len(), 1);
        assert!(folder.join("broken.json").exists());
        assert!(read(&folder, "../note-1").is_none());
        assert!(file(&folder, "../note-1").is_none());
        fs::remove_dir_all(folder).unwrap();
    }
}
