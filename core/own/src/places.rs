//! The places there are for files: the user's own folders, those kept at the
//! side, and the disks that come and go.

use std::{env, fs, io, path::{Path, PathBuf}, process::Command};

use crate::work;

pub fn home() -> PathBuf {
    env::var_os("HOME").map_or_else(|| "/".into(), PathBuf::from)
}

/// One of the user's folders, by its name in user-dirs.dirs.
pub fn own(name: &str) -> Option<PathBuf> {
    let config = env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    let text = fs::read_to_string(config.unwrap_or_else(|| home().join(".config")).join("user-dirs.dirs")).ok()?;
    let value = text.lines().find_map(|l| l.trim().strip_prefix(name)?.strip_prefix('='))?.trim().trim_matches('"');
    let path = match value.strip_prefix("$HOME") {
        Some(rest) => home().join(rest.trim_start_matches('/')),
        None => value.into(),
    };
    Some(path).filter(|p| p.is_dir() && *p != home())
}

/// For sorting names as people do: "2" before "10", and no matter how large
/// the letters.
pub fn order(name: &str) -> Vec<(u8, u64, String)> {
    let mut parts: Vec<(u8, u64, String)> = Vec::new();
    for c in name.chars() {
        match (c.to_digit(10), parts.last_mut()) {
            (Some(d), Some((0, n, _))) => *n = n.saturating_mul(10).saturating_add(d as u64),
            (Some(d), _) => parts.push((0, d as u64, String::new())),
            (None, Some((1, _, text))) => text.extend(c.to_lowercase()),
            (None, _) => parts.push((1, 0, c.to_lowercase().collect())),
        }
    }
    parts
}

#[derive(Debug, Clone, PartialEq)]
pub enum Goal {
    Folder(PathBuf),
    Recent,
    Starred,
    Trash,
    /// All the disks and servers.
    Other,
    /// Not opened yet: its device.
    Closed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub name: String,
    pub goal: Goal,
    /// Of a disk that can be taken out.
    pub device: Option<String>,
    /// The first of a group.
    pub first: bool,
    /// Of the bookmarks, which.
    pub kept: Option<usize>,
}

pub fn all(disks: &[Place]) -> Vec<Place> {
    let place = |name: String, path: PathBuf| Place { name, goal: Goal::Folder(path), device: None, first: false, kept: None };
    let named = |p: &Path| p.file_name().map_or_else(|| "/".into(), |n| n.to_string_lossy().into_owned());
    let mut all = vec![Place { goal: Goal::Recent, ..place("Recent".into(), PathBuf::new()) }];
    all.push(Place { goal: Goal::Starred, ..place("Starred".into(), PathBuf::new()) });
    all.push(place("Home".into(), home()));
    for name in ["DOCUMENTS", "DOWNLOAD", "MUSIC", "PICTURES", "VIDEOS"] {
        all.extend(own(&format!("XDG_{name}_DIR")).map(|p| place(named(&p), p)));
    }
    all.push(Place { goal: Goal::Trash, ..place("Trash".into(), PathBuf::new()) });
    // What was kept at the side in other file managers is here too.
    let mut first = true;
    for (i, (link, name)) in bookmarks().into_iter().enumerate() {
        let Some(path) = work::from_link(&link).filter(|p| p.is_dir()) else { continue };
        if all.iter().any(|p| p.goal == Goal::Folder(path.clone())) {
            continue;
        }
        let name = if name.is_empty() { named(&path) } else { name };
        all.push(Place { first, kept: Some(i), ..place(name, path) });
        first = false;
    }
    let mut first = true;
    for disk in disks.iter().cloned().chain(crate::net::mounted().into_iter().map(|(shown, mount)| Place {
        name: crate::net::parse(&shown).map_or_else(|_| shown.clone(), |a| a.short()),
        goal: Goal::Folder(mount.clone()),
        device: Some(format!("net:{}", mount.display())),
        first: false,
        kept: None,
    })) {
        all.push(Place { first, ..disk });
        first = false;
    }
    all.push(Place { first: true, goal: Goal::Other, ..place("Other Locations".into(), PathBuf::new()) });
    all
}

/// Changes when a disk comes, goes, is opened or closed.
pub fn stamp() -> String {
    let mut names: Vec<String> =
        fs::read_dir("/sys/class/block").into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into()).collect();
    names.sort();
    names.join(" ") + &fs::read_to_string("/proc/self/mounts").unwrap_or_default()
}

/// The disks that can be taken out.
pub fn disks() -> Vec<Place> {
    let with = ["-P", "-o", "PATH,LABEL,SIZE,HOTPLUG,FSTYPE,MOUNTPOINT"];
    let out = Command::new("lsblk").args(with).output().map(|o| o.stdout).unwrap_or_default();
    read_disks(&String::from_utf8_lossy(&out))
}

fn read_disks(text: &str) -> Vec<Place> {
    let get = |line: &str, key: &str| {
        let from = line.find(&format!("{key}=\""))? + key.len() + 2;
        let value = &line[from..];
        Some(value[..value.find('"')?].replace("\\x20", " "))
    };
    text.lines().filter_map(|line| {
        let kind = get(line, "FSTYPE")?;
        if get(line, "HOTPLUG")? != "1" || kind.is_empty() || kind == "swap" {
            return None;
        }
        let (device, label, mount) = (get(line, "PATH")?, get(line, "LABEL")?, get(line, "MOUNTPOINT")?);
        // The computer's own, though they say they can be taken out.
        if !mount.is_empty() && !["/run/media/", "/media/", "/mnt"].iter().any(|p| mount.starts_with(p)) {
            return None;
        }
        Some(Place {
            name: if label.is_empty() { format!("{} disk", get(line, "SIZE")?.trim()) } else { label },
            goal: if mount.is_empty() { Goal::Closed(device.clone()) } else { Goal::Folder(mount.into()) },
            device: Some(device),
            first: false,
            kept: None,
        })
    }).collect()
}

/// As one says it: the home folder as ~.
pub fn shown(path: &Path) -> String {
    match path.strip_prefix(home()) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

fn bookmarks_file() -> PathBuf {
    home().join(".config/gtk-3.0/bookmarks")
}

/// The folders kept at the side: their links and the names they were given,
/// as other file managers keep them too.
pub fn bookmarks() -> Vec<(String, String)> {
    let text = fs::read_to_string(bookmarks_file()).unwrap_or_default();
    text.lines().filter(|l| !l.trim().is_empty()).map(|line| {
        let (link, name) = line.split_once(' ').unwrap_or((line, ""));
        (link.to_string(), name.to_string())
    }).collect()
}

pub fn keep_bookmarks(all: &[(String, String)]) -> io::Result<()> {
    let text: String = all.iter().map(|(link, name)| if name.is_empty() { format!("{link}\n") } else { format!("{link} {name}\n") }).collect();
    write_whole(&bookmarks_file(), &text)
}

/// All at once: never half of it.
fn write_whole(file: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = file.with_extension(format!("{}.new", std::process::id()));
    fs::write(&new, text)?;
    fs::rename(new, file)
}

fn data() -> PathBuf {
    env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(".local/share"))
}

fn starred_file() -> PathBuf {
    data().join("lemnis/starred")
}

pub fn starred() -> Vec<PathBuf> {
    let text = fs::read_to_string(starred_file()).unwrap_or_default();
    text.lines().filter_map(work::from_link).collect()
}

pub fn keep_starred(all: &[PathBuf]) -> io::Result<()> {
    write_whole(&starred_file(), &all.iter().map(|p| work::link(p) + "\n").collect::<String>())
}

fn recent_file() -> PathBuf {
    data().join("recently-used.xbel")
}

/// The files apps said were used, and when, the latest first.
pub fn recent() -> Vec<(PathBuf, i64)> {
    read_recent(&fs::read_to_string(recent_file()).unwrap_or_default())
}

fn read_recent(text: &str) -> Vec<(PathBuf, i64)> {
    let mut all: Vec<(PathBuf, i64)> = text.split("<bookmark ").skip(1).filter_map(|one| {
        let head = &one[..one.find('>')?];
        let value = |key: &str| {
            let from = head.find(&format!(" {key}=\""))? + key.len() + 3;
            Some(head[from..][..head[from..].find('"')?].to_string())
        };
        let link = value("href").or_else(|| head.strip_prefix("href=\"")?.split('"').next().map(str::to_string))?;
        let path = work::from_link(&unescaped(&link))?;
        let when = value("visited").or_else(|| value("modified")).or_else(|| value("added")).map_or(0, |t| seconds(&t));
        Some((path, when))
    }).collect();
    all.sort_by_key(|(_, when)| -when);
    all
}

/// Takes those out of the list of what was used.
pub fn forget_recent(paths: &[PathBuf]) -> io::Result<()> {
    let text = fs::read_to_string(recent_file())?;
    write_whole(&recent_file(), &without(&text, paths))
}

fn without(text: &str, paths: &[PathBuf]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("<bookmark ") {
        let end = rest[start..].find("</bookmark>").map_or(rest.len(), |e| start + e + "</bookmark>".len());
        let one = &rest[start..end];
        let gone = read_recent(one).first().is_some_and(|(p, _)| paths.contains(p));
        // With the line it was on, if it had one to itself.
        let line_start = rest[..start].rfind('\n').map_or(0, |n| n + 1);
        let alone = rest[line_start..start].trim().is_empty();
        if gone {
            out.push_str(if alone { &rest[..line_start] } else { &rest[..start] });
            rest = &rest[end..];
            if alone {
                rest = rest.strip_prefix('\n').unwrap_or(rest);
            }
        } else {
            out.push_str(&rest[..end]);
            rest = &rest[end..];
        }
    }
    out.push_str(rest);
    out
}

fn unescaped(text: &str) -> String {
    text.replace("&amp;", "&").replace("&apos;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">")
}

/// Of a time as 2026-12-17T10:03:00.12Z, the seconds since 1970.
fn seconds(text: &str) -> i64 {
    let number = |from: usize, to: usize| text.get(from..to).and_then(|t| t.parse::<i64>().ok()).unwrap_or(0);
    let (year, month, day) = (number(0, 4), number(5, 7), number(8, 10));
    let (hour, minute, second) = (number(11, 13), number(14, 16), number(17, 19));
    // Days from the civil date: Howard Hinnant's way.
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let of_era = y - era * 400;
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let of_era_days = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    let days = era * 146097 + of_era_days - 719468;
    days * 86400 + hour * 3600 + minute * 60 + second
}

/// Opens a disk, or makes it ready to be taken out.
pub fn udisks(what: &str, device: &str) -> Result<(), String> {
    // A server is let go of as a disk is.
    if let Some(mount) = device.strip_prefix("net:") {
        return if what == "unmount" { crate::net::disconnect(Path::new(mount)) } else { Ok(()) };
    }
    let out = Command::new("udisksctl").args([what, "-b", device]).env("LC_ALL", "C.UTF-8").output();
    let out = out.map_err(|_| "udisks is not installed".to_string())?;
    if out.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Err(if said.contains("busy") { "It is still in use".into() } else { said })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_used_is_read_and_forgotten() {
        let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<xbel version="1.0">
  <bookmark href="file:///home/a/one%20two.txt" added="2026-12-17T10:00:00.1Z" modified="2026-12-17T10:00:00.1Z" visited="2026-12-17T10:00:00.1Z">
    <info/>
  </bookmark>
  <bookmark href="file:///home/a/b&amp;c.png" added="2026-12-16T00:00:00Z" modified="2026-12-18T00:00:00Z" visited="2026-12-18T00:00:00Z">
    <info/>
  </bookmark>
</xbel>"#;
        let all = read_recent(text);
        assert_eq!(all[0], (PathBuf::from("/home/a/b&c.png"), 1797552000));
        assert_eq!(all[1].0, PathBuf::from("/home/a/one two.txt"));
        let left = without(text, &[PathBuf::from("/home/a/one two.txt")]);
        assert_eq!(read_recent(&left).len(), 1);
        assert!(left.starts_with("<?xml") && left.ends_with("</xbel>") && !left.contains("one%20two") && !left.contains("\n\n"));
        assert_eq!(seconds("1970-01-01T00:00:00Z"), 0);
        assert_eq!(seconds("2000-03-01T01:02:03Z"), 951872523);
    }

    #[test]
    fn as_people_count() {
        let mut names = ["b10", "B2", "a", "10", "9 z", "b2a"];
        names.sort_by_key(|n| order(n));
        assert_eq!(names, ["9 z", "10", "a", "B2", "b2a", "b10"]);
    }

    #[test]
    fn disks_are_understood() {
        let all = read_disks(
            "PATH=\"/dev/sda1\" LABEL=\"MY KEY\" SIZE=\"  8G\" HOTPLUG=\"1\" FSTYPE=\"vfat\" MOUNTPOINT=\"\"\n\
             PATH=\"/dev/sdb1\" LABEL=\"\" SIZE=\"1T\" HOTPLUG=\"1\" FSTYPE=\"ext4\" MOUNTPOINT=\"/run/media/a/b c\"\n\
             PATH=\"/dev/nvme0n1p2\" LABEL=\"\" SIZE=\"1T\" HOTPLUG=\"0\" FSTYPE=\"btrfs\" MOUNTPOINT=\"/\"\n\
             PATH=\"/dev/sdc1\" LABEL=\"\" SIZE=\"1G\" HOTPLUG=\"1\" FSTYPE=\"vfat\" MOUNTPOINT=\"/boot\"\n");
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].name.as_str(), &all[0].goal), ("MY KEY", &Goal::Closed("/dev/sda1".into())));
        assert_eq!((all[1].name.as_str(), &all[1].goal), ("1T disk", &Goal::Folder("/run/media/a/b c".into())));
    }
}
