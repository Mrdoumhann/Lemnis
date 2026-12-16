//! The places there are for files: the user's own folders, those kept at the
//! side, and the disks that come and go.

use std::{env, fs, path::{Path, PathBuf}, process::Command};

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
    Trash,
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
}

pub fn all(disks: &[Place]) -> Vec<Place> {
    let place = |name: String, path: PathBuf| Place { name, goal: Goal::Folder(path), device: None, first: false };
    let named = |p: &Path| p.file_name().map_or_else(|| "/".into(), |n| n.to_string_lossy().into_owned());
    let mut all = vec![place("Home".into(), home())];
    for name in ["DESKTOP", "DOCUMENTS", "DOWNLOAD", "PICTURES", "MUSIC", "VIDEOS"] {
        all.extend(own(&format!("XDG_{name}_DIR")).map(|p| place(named(&p), p)));
    }
    all.push(Place { goal: Goal::Trash, ..place("Trash".into(), PathBuf::new()) });
    // What was kept at the side in other file managers is here too.
    let text = fs::read_to_string(home().join(".config/gtk-3.0/bookmarks")).unwrap_or_default();
    let mut first = true;
    for line in text.lines() {
        let (link, name) = line.split_once(' ').unwrap_or((line, ""));
        let Some(path) = crate::work::from_link(link).filter(|p| p.is_dir()) else { continue };
        if all.iter().any(|p| p.goal == Goal::Folder(path.clone())) {
            continue;
        }
        let name = if name.is_empty() { named(&path) } else { name.into() };
        all.push(Place { first, ..place(name, path) });
        first = false;
    }
    all.push(Place { first: true, ..place("Computer".into(), "/".into()) });
    all.extend(disks.iter().cloned());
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
        })
    }).collect()
}

/// Opens a disk, or makes it ready to be taken out.
pub fn udisks(what: &str, device: &str) -> Result<(), String> {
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
