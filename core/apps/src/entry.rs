//! A desktop file: https://specifications.freedesktop.org/desktop-entry-spec

use std::path::{Path, PathBuf};

use lemnis_pixels::icon::Kind;

use crate::Places;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    /// The file's name, as windows and settings know it.
    pub id: String,
    /// In the user's language.
    pub name: String,
    /// What it is: "Web Browser".
    pub about: String,
    pub icon: String,
    /// The program and what it is told.
    pub command: Vec<String>,
    /// The same, with marks where the files go that it is to open.
    open: Vec<String>,
    /// Of files it opens.
    pub kinds: Vec<String>,
    pub folder: Option<PathBuf>,
    /// It has to be in a terminal.
    pub terminal: bool,
    /// For a terminal: what comes before the program it is to run.
    pub run_with: String,
    pub window_class: String,
    pub categories: Vec<String>,
    /// More it may be searched by.
    pub words: Vec<String>,
}

impl Entry {
    /// None: it is not an app to show.
    pub fn read(id: &str, file: &Path, text: &str, places: &Places) -> Option<Self> {
        let group = Group::read(text);
        let is = |key| group.get(key) == Some("true");
        let list = |key| group.get(key).map(split).unwrap_or_default();
        if group.get("Type") != Some("Application") || is("NoDisplay") || is("Hidden") {
            return None;
        }
        let only = list("OnlyShowIn");
        let here = |list: &[String]| list.contains(&places.desktop);
        if (!only.is_empty() && !here(&only)) || here(&list("NotShowIn")) {
            return None;
        }
        if group.get("TryExec").is_some_and(|t| !exists(&unescape(t), places)) {
            return None;
        }
        let name = group.local("Name", &places.language)?;
        let icon = group.local("Icon", &places.language).unwrap_or_default();
        let open = command(&unescape(group.get("Exec")?), &name, &icon, file);
        let command = with(&open, &[]);
        if command.is_empty() {
            return None;
        }
        let generic = group.local("GenericName", &places.language);
        let comment = group.local("Comment", &places.language);
        let mut words: Vec<String> = group.local("Keywords", &places.language).map(|k| split(&k)).unwrap_or_default();
        words.extend(["Name", "GenericName"].iter().filter_map(|k| group.get(k)).map(unescape));
        words.extend(list("Keywords"));
        words.extend(generic.clone());
        Some(Self {
            id: id.into(),
            about: generic.or(comment).unwrap_or_default(),
            name,
            icon,
            command,
            open,
            kinds: list("MimeType"),
            folder: group.get("Path").map(|p| PathBuf::from(unescape(p))).filter(|p| p.is_absolute()),
            terminal: is("Terminal"),
            run_with: (["TerminalArgExec", "X-TerminalArgExec"].iter().find_map(|k| group.get(k)))
                .map_or_else(|| "-e".into(), unescape),
            window_class: group.get("StartupWMClass").map(unescape).unwrap_or_default(),
            categories: list("Categories"),
            words,
        })
    }

    /// What is started to open some files.
    pub fn to_open(&self, files: &[&Path]) -> Vec<String> {
        let mut words = with(&self.open, files);
        // It says nothing of files: they may still be what it wants.
        if !self.open.iter().any(|w| w.contains([ONE, ALL, LINK, LINKS])) {
            words.extend(files.iter().map(|f| f.to_string_lossy().into()));
        }
        words
    }

    /// The program it starts, without its folder.
    pub fn program(&self) -> &str {
        let mut words = self.command.iter().map(String::as_str);
        let mut first = words.next().unwrap_or_default();
        if first.ends_with("env") {
            first = words.find(|w| !w.contains('=') && !w.starts_with('-')).unwrap_or(first);
        }
        first.rsplit('/').next().unwrap_or(first)
    }

    /// Which of our icons it has when it brings none.
    pub fn kind(&self) -> Kind {
        let has = |name: &str| self.categories.iter().any(|c| c == name);
        match () {
            _ if has("TerminalEmulator") || self.terminal => Kind::Terminal,
            _ if has("FileManager") => Kind::Files,
            _ if has("WebBrowser") => Kind::Browser,
            _ if has("TextEditor") || has("IDE") => Kind::Editor,
            _ if has("Viewer") || has("Photography") || has("2DGraphics") => Kind::Images,
            _ if has("Video") || has("Player") => Kind::Video,
            _ if has("Settings") => Kind::Settings,
            _ => Kind::Any,
        }
    }
}

/// The lines of the file's first part; the others are of its actions.
struct Group<'a>(Vec<(&'a str, &'a str)>);

impl<'a> Group<'a> {
    fn read(text: &'a str) -> Self {
        let lines = text.lines().map(str::trim).skip_while(|l| *l != "[Desktop Entry]").skip(1);
        let pairs = lines.take_while(|l| !l.starts_with('[')).filter(|l| !l.starts_with('#'));
        Self(pairs.filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim_end(), v.trim_start())).collect())
    }

    fn get(&self, key: &str) -> Option<&'a str> {
        self.0.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
    }

    /// In a language as LANG has it, or as near as there is.
    fn local(&self, key: &str, language: &str) -> Option<String> {
        let (rest, variant) = match language.split_once('@') {
            Some((rest, variant)) => (rest, Some(variant)),
            None => (language, None),
        };
        let place = rest.split('.').next().unwrap_or_default();
        let alone = place.split('_').next().unwrap_or_default();
        let mut names = Vec::new();
        if let Some(variant) = variant {
            names.extend([format!("{place}@{variant}"), format!("{alone}@{variant}")]);
        }
        names.extend([place.to_string(), alone.to_string()]);
        let found = names.iter().filter(|n| !n.is_empty()).find_map(|n| self.get(&format!("{key}[{n}]")));
        found.or_else(|| self.get(key)).map(unescape).filter(|v| !v.is_empty())
    }
}

/// A value as it is meant: what all strings in the file may have escaped.
fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            // Not one of the file's: left for who reads it next.
            Some(other) => out.extend(['\\', other]),
            None => out.push('\\'),
        }
    }
    out
}

fn split(list: &str) -> Vec<String> {
    list.split(';').map(|v| unescape(v.trim())).filter(|v| !v.is_empty()).collect()
}

fn exists(program: &str, places: &Places) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let runs = |p: &Path| p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0);
    match program.contains('/') {
        true => runs(Path::new(program)),
        false => places.path.iter().any(|folder| runs(&folder.join(program))),
    }
}

// Where files go, in the words of a command: no text has these letters.
const ONE: char = '\u{f0001}';
const ALL: char = '\u{f0002}';
const LINK: char = '\u{f0003}';
const LINKS: char = '\u{f0004}';

fn link(file: &Path) -> String {
    let plain = |b: &u8| b.is_ascii_alphanumeric() || b"/-_.~".contains(b);
    let letters = file.to_str().unwrap_or_default().as_bytes().iter();
    let path: String = letters.map(|b| if plain(b) { (*b as char).into() } else { format!("%{b:02X}") }).collect();
    format!("file://{path}")
}

/// The words of a command with files in their places; a word that was only a
/// place for one is gone when there is none.
fn with(words: &[String], files: &[&Path]) -> Vec<String> {
    let name = |f: &&Path| f.to_string_lossy().into_owned();
    let mut out = Vec::new();
    for word in words {
        let mut letters = word.chars();
        match (letters.next(), letters.next()) {
            (Some(ALL), None) => out.extend(files.iter().map(name)),
            (Some(LINKS), None) => out.extend(files.iter().map(|f| link(f))),
            (Some(ONE), None) => out.extend(files.first().map(name)),
            (Some(LINK), None) => out.extend(files.first().map(|f| link(f))),
            _ => {
                let one = files.first().map(name).unwrap_or_default();
                let link = files.first().map(|f| link(f)).unwrap_or_default();
                out.push(word.replace([ONE, ALL], &one).replace([LINK, LINKS], &link));
            }
        }
    }
    out
}

/// The words of an Exec line, with marks where files go.
fn command(line: &str, name: &str, icon: &str, file: &Path) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    // Whether there is a word at all, empty between quotes perhaps; and
    // whether a code for files was all it had.
    let (mut begun, mut quoted) = (false, false);
    let mut chars = line.chars();
    let mut end = |word: &mut String, begun: &mut bool| {
        if std::mem::take(begun) {
            words.push(std::mem::take(word));
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                begun = true;
            }
            '\\' if quoted => {
                word.extend(chars.next());
            }
            ' ' | '\t' | '\n' if !quoted => end(&mut word, &mut begun),
            '%' => match chars.next() {
                Some('%') => {
                    word.push('%');
                    begun = true;
                }
                Some('c') => {
                    word.push_str(name);
                    begun = true;
                }
                Some('k') => {
                    word.push_str(&file.to_string_lossy());
                    begun = true;
                }
                Some('i') if !icon.is_empty() => {
                    end(&mut word, &mut begun);
                    for part in ["--icon", icon] {
                        word.push_str(part);
                        begun = true;
                        end(&mut word, &mut begun);
                    }
                }
                Some(c @ ('f' | 'F' | 'u' | 'U')) => {
                    word.push(match c {
                        'f' => ONE,
                        'F' => ALL,
                        'u' => LINK,
                        _ => LINKS,
                    });
                    begun = true;
                }
                _ => {}
            },
            c => {
                word.push(c);
                begun = true;
            }
        }
    }
    end(&mut word, &mut begun);
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> Places {
        Places {
            data: vec![], config: PathBuf::new(), path: vec!["/usr/bin".into(), "/bin".into()],
            language: "tr_TR.UTF-8".into(), desktop: "Lemnis".into(), icons: String::new(),
        }
    }

    fn read(text: &str) -> Option<Entry> {
        Entry::read("x", Path::new("/a/x.desktop"), &format!("[Desktop Entry]\nType=Application\n{text}"), &places())
    }

    fn words(exec: &str) -> Vec<String> {
        read(&format!("Name=A Name\nIcon=pic\nExec={exec}")).map(|e| e.command).unwrap_or_default()
    }

    #[test]
    fn what_is_started() {
        assert_eq!(words("app %U"), ["app"]);
        assert_eq!(words("app --file=%f -x %F"), ["app", "--file=", "-x"]);
        assert_eq!(words("app %i %c 100%%"), ["app", "--icon", "pic", "A Name", "100%"]);
        assert_eq!(words("\"/opt/My App/run\" \"\" a\\sb"), ["/opt/My App/run", "", "a", "b"]);
        // Escaped once for the file and once for the quotes.
        assert_eq!(words(r#"sh -c "echo \\"hi\\" \\$HOME""#), ["sh", "-c", "echo \"hi\" $HOME"]);
        assert_eq!(words("app %k"), ["app", "/a/x.desktop"]);
        assert!(words("%U").is_empty());
    }

    #[test]
    fn files_are_handed_over() {
        let open = |exec: &str| {
            let entry = read(&format!("Name=A\nExec={exec}")).unwrap();
            entry.to_open(&[Path::new("/a b"), Path::new("/c")]).join("|")
        };
        assert_eq!(open("app -x"), "app|-x|/a b|/c");
        assert_eq!(open("app %U"), "app|file:///a%20b|file:///c");
        assert_eq!(open("app --file=%f -x"), "app|--file=/a b|-x");
        assert_eq!(open("app %F -x"), "app|/a b|/c|-x");
    }

    #[test]
    fn what_is_shown() {
        assert!(read("Name=A\nExec=a").is_some());
        for hidden in ["NoDisplay=true", "Hidden=true", "OnlyShowIn=GNOME;KDE;", "NotShowIn=Lemnis;", "TryExec=no-such-program"] {
            assert!(read(&format!("Name=A\nExec=a\n{hidden}")).is_none(), "{hidden}");
        }
        for shown in ["NoDisplay=false", "OnlyShowIn=Lemnis;GNOME;", "NotShowIn=KDE;", "TryExec=sh", "TryExec=/bin/sh"] {
            assert!(read(&format!("Name=A\nExec=a\n{shown}")).is_some(), "{shown}");
        }
        assert!(read("Exec=a").is_none());
        assert!(read("Name=A").is_none());
        let link = "[Desktop Entry]\nType=Link\nName=A\nExec=a";
        assert!(Entry::read("x", Path::new("/x"), link, &places()).is_none());
    }

    #[test]
    fn in_the_user_s_language() {
        let e = read("Name=Files\nName[tr]=Dosyalar\nGenericName[de]=Ordner\nComment=Look\nExec=a\nKeywords=one;two;\n\
            [Desktop Action new]\nName=New Window\nExec=other").unwrap();
        assert_eq!((e.name.as_str(), e.about.as_str()), ("Dosyalar", "Look"));
        assert_eq!(e.command, ["a"]);
        assert!(e.words.contains(&"Files".to_string()) && e.words.contains(&"two".to_string()));
    }

    #[test]
    fn the_program() {
        let of = |exec: &str| read(&format!("Name=A\nExec={exec}")).unwrap().program().to_string();
        assert_eq!(of("/usr/bin/brave %U"), "brave");
        assert_eq!(of("env GDK_BACKEND=x11 -u B app --x"), "B");
        assert_eq!(of("env A=1 app"), "app");
    }
}
