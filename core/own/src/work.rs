//! What is done to files: copied, moved, put in the trash and taken out of it.
//! Nothing that is there is ever written over.

use std::{
    ffi::{CString, OsStr, OsString},
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::{ffi::{OsStrExt, OsStringExt}, fs::{symlink, MetadataExt, OpenOptionsExt, PermissionsExt}},
    path::{Component, Path, PathBuf},
    sync::{atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}, Arc},
};

#[derive(Debug, Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub all: AtomicU64,
    pub stop: AtomicBool,
}

impl Progress {
    fn go_on(&self) -> io::Result<()> {
        if self.stop.load(Relaxed) { Err(io::Error::other("stopped")) } else { Ok(()) }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Task {
    Copy(Vec<PathBuf>, PathBuf),
    Move(Vec<PathBuf>, PathBuf),
    Trash(Vec<PathBuf>),
    /// For good.
    Erase(Vec<PathBuf>),
    Restore(Vec<Thrown>),
    EraseThrown(Vec<Thrown>),
}

/// What came of it: what is there now, and the first thing that went wrong.
#[derive(Debug, Default)]
pub struct Done {
    pub made: Vec<PathBuf>,
    pub trouble: Option<String>,
}

pub fn run(task: &Task, progress: &Arc<Progress>) -> Done {
    let mut done = Done::default();
    let mut each = |path: &Path, made: io::Result<Option<PathBuf>>| match made {
        Ok(made) => done.made.extend(made),
        Err(e) => {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            done.trouble.get_or_insert_with(|| format!("{name}: {}", plain(&e)));
        }
    };
    match task {
        Task::Copy(what, to) | Task::Move(what, to) => {
            let moves = matches!(task, Task::Move(..));
            // What is only given another place has no size to wait for.
            let slow = what.iter().filter(|p| !moves || !same_disk(p, to));
            progress.all.store(slow.map(|p| size(p)).sum(), Relaxed);
            for path in what {
                if progress.stop.load(Relaxed) {
                    break;
                }
                let made = if moves { move_into(path, to, progress) } else { copy_into(path, to, progress) };
                each(path, made);
            }
        }
        Task::Trash(what) => what.iter().for_each(|p| each(p, trash(p).map(|_| None))),
        Task::Erase(what) => what.iter().for_each(|p| each(p, erase(p).map(|_| None))),
        Task::Restore(what) => what.iter().for_each(|t| each(&t.from, restore(t).map(Some))),
        Task::EraseThrown(what) => {
            for t in what {
                // The note goes last: what could not be erased is still known.
                each(&t.from, erase(&t.file).and_then(|_| fs::remove_file(&t.note)).map(|_| None));
            }
        }
    }
    done
}

/// An error, as one says it.
pub fn plain(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::PermissionDenied => "it is not yours to change".into(),
        io::ErrorKind::NotFound => "it is not there any more".into(),
        io::ErrorKind::AlreadyExists => "there is one with that name".into(),
        io::ErrorKind::StorageFull => "the disk is full".into(),
        io::ErrorKind::ReadOnlyFilesystem => "this disk can only be read".into(),
        _ => e.to_string().split(" (os error").next().unwrap_or_default().into(),
    }
}

fn exists(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

fn same_disk(a: &Path, b: &Path) -> bool {
    let disk = |p: &Path| p.symlink_metadata().map(|m| m.dev()).ok();
    disk(a) == disk(b)
}

fn size(path: &Path) -> u64 {
    let Ok(meta) = path.symlink_metadata() else { return 0 };
    if !meta.is_dir() {
        return if meta.is_file() { meta.len() } else { 0 };
    }
    fs::read_dir(path).into_iter().flatten().flatten().map(|e| size(&e.path())).sum()
}

/// A name that is free in a folder: "letter (2).txt" beside "letter.txt".
pub fn free_name(folder: &Path, name: &OsStr) -> PathBuf {
    let first = folder.join(name);
    if !exists(&first) {
        return first;
    }
    let is_folder = first.is_dir();
    let bytes = name.as_bytes();
    let dot = bytes.iter().rposition(|b| *b == b'.').filter(|at| *at > 0 && !is_folder).unwrap_or(bytes.len());
    (2..)
        .map(|n| folder.join(OsString::from_vec([&bytes[..dot], format!(" ({n})").as_bytes(), &bytes[dot..]].concat())))
        .find(|p| !exists(p))
        .expect("there is always another number")
}

/// Into itself it would never end.
fn check(from: &Path, to: &Path) -> io::Result<()> {
    let (from, to) = (fs::canonicalize(from).unwrap_or_else(|_| from.into()), fs::canonicalize(to)?);
    let itself = to.starts_with(&from) && !from.is_file();
    if itself { Err(io::Error::other("a folder cannot go into itself")) } else { Ok(()) }
}

fn name(path: &Path) -> io::Result<&OsStr> {
    path.file_name().ok_or_else(|| io::Error::other("it has no name"))
}

fn copy_into(from: &Path, folder: &Path, progress: &Progress) -> io::Result<Option<PathBuf>> {
    if !from.symlink_metadata()?.is_symlink() {
        check(from, folder)?;
    }
    let to = free_name(folder, name(from)?);
    copy(from, &to, progress)?;
    Ok(Some(to))
}

fn copy(from: &Path, to: &Path, progress: &Progress) -> io::Result<()> {
    progress.go_on()?;
    let meta = from.symlink_metadata()?;
    let kind = meta.file_type();
    if kind.is_symlink() {
        return symlink(fs::read_link(from)?, to);
    }
    if kind.is_dir() {
        fs::create_dir(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy(&entry.path(), &to.join(entry.file_name()), progress)?;
        }
        return fs::set_permissions(to, meta.permissions());
    }
    if !kind.is_file() {
        return Err(io::Error::other("it is not a file that can be copied"));
    }
    let copied = copy_file(from, to, &meta, progress);
    if copied.as_ref().is_err_and(|e| e.kind() != io::ErrorKind::AlreadyExists) {
        // Half a file looks like a whole one.
        let _ = fs::remove_file(to);
    }
    copied
}

fn copy_file(from: &Path, to: &Path, meta: &fs::Metadata, progress: &Progress) -> io::Result<()> {
    const STEP: u64 = 32 << 20;
    let mut read = File::open(from)?;
    let mut write = OpenOptions::new().write(true).create_new(true).mode(0o600).open(to)?;
    loop {
        progress.go_on()?;
        // The disk does it by itself where it can.
        let step = io::copy(&mut (&mut read).take(STEP), &mut write)?;
        progress.done.fetch_add(step, Relaxed);
        if step == 0 {
            break;
        }
    }
    if let Ok(time) = meta.modified() {
        let _ = write.set_modified(time);
    }
    // Not every disk knows them.
    let _ = write.set_permissions(fs::Permissions::from_mode(meta.mode() & 0o777));
    // Until it is really there, what it was taken from must stay.
    write.sync_data()
}

/// Give it another place or name, if that is free.
pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    let c = |p: &Path| CString::new(p.as_os_str().as_bytes()).map_err(|_| io::Error::other("it has no such name"));
    let (a, b) = (c(from)?, c(to)?);
    // SAFETY: two strings that end in nothing, and live until it is done.
    let renamed = unsafe { libc::renameat2(libc::AT_FDCWD, a.as_ptr(), libc::AT_FDCWD, b.as_ptr(), libc::RENAME_NOREPLACE) };
    if renamed == 0 {
        return Ok(());
    }
    let e = io::Error::last_os_error();
    // Some disks, as those over the network, cannot promise it.
    if matches!(e.raw_os_error(), Some(libc::EINVAL | libc::ENOSYS | libc::ENOTSUP)) && !exists(to) {
        return fs::rename(from, to);
    }
    Err(e)
}

fn move_into(from: &Path, folder: &Path, progress: &Progress) -> io::Result<Option<PathBuf>> {
    if from.parent() == Some(folder) {
        return Ok(Some(from.into()));
    }
    if !from.symlink_metadata()?.is_symlink() {
        check(from, folder)?;
    }
    let to = free_name(folder, name(from)?);
    match rename(from, &to) {
        Err(e) if e.raw_os_error() == Some(libc::EXDEV) => {
            copy(from, &to, progress)?;
            // All of it is there: only now is the first one taken away.
            erase(from)?;
        }
        moved => moved?,
    }
    Ok(Some(to))
}

pub fn erase(path: &Path) -> io::Result<()> {
    if path.symlink_metadata()?.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) }
}

// ---- the trash, as all desktops keep it -------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Thrown {
    /// Where it lies, and the note about it.
    pub file: PathBuf,
    pub note: PathBuf,
    /// Where it was.
    pub from: PathBuf,
    /// "2026-12-16T14:32:10"
    pub when: String,
}

fn home_trash() -> Option<PathBuf> {
    let full = |p: OsString| Some(PathBuf::from(p)).filter(|p| p.is_absolute());
    let data = std::env::var_os("XDG_DATA_HOME").and_then(full);
    Some(data.or_else(|| Some(full(std::env::var_os("HOME")?)?.join(".local/share")))?.join("Trash"))
}

fn encoded(path: &Path) -> String {
    path.as_os_str().as_bytes().iter().map(|b| match b {
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => (*b as char).to_string(),
        b => format!("%{b:02X}"),
    }).collect()
}

pub fn decoded(text: &str) -> PathBuf {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex.filter(|_| bytes[i] == b'%') {
            Some(b) => {
                out.push(b);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    OsString::from_vec(out).into()
}

/// "file:///home/a%20b", for what is copied to other apps, and back.
pub fn link(path: &Path) -> String {
    format!("file://{}", encoded(path))
}

pub fn from_link(link: &str) -> Option<PathBuf> {
    let rest = link.trim().strip_prefix("file://")?;
    Some(decoded(&rest[rest.find('/')?..]))
}

/// Of the clock on the wall.
pub fn when(seconds: i64) -> libc::tm {
    // SAFETY: an empty one is a right one, and is only written to.
    unsafe {
        let mut tm = std::mem::zeroed();
        libc::localtime_r(&seconds, &mut tm);
        tm
    }
}

fn trash(path: &Path) -> io::Result<()> {
    let home = home_trash().ok_or_else(|| io::Error::other("there is no home folder"))?;
    let path = &std::path::absolute(path)?;
    if path.starts_with(&home) || home.starts_with(path) {
        return Err(io::Error::other("it is the trash itself"));
    }
    match trash_in(path, &home, path) {
        Err(e) if e.raw_os_error() == Some(libc::EXDEV) => {}
        done => return done,
    }
    // Of another disk: that disk's own.
    let disk = path.symlink_metadata()?.dev();
    let top = path.ancestors().skip(1).take_while(|p| p.metadata().is_ok_and(|m| m.dev() == disk)).last();
    let top = top.ok_or_else(|| io::Error::other("its disk has no trash"))?;
    // SAFETY: it only says a number.
    let own = top.join(format!(".Trash-{}", unsafe { libc::getuid() }));
    trash_in(path, &own, path.strip_prefix(top).unwrap_or(path))
        .map_err(|_| io::Error::other("its disk has no trash; Shift + Delete erases it"))
}

fn trash_in(path: &Path, trash: &Path, noted: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    let (files, info) = (trash.join("files"), trash.join("info"));
    for folder in [&files, &info] {
        fs::DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
    }
    let t = when(std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs() as i64));
    let text = format!(
        "[Trash Info]\nPath={}\nDeletionDate={:04}-{:02}-{:02}T{:02}:{:02}:{:02}\n",
        encoded(noted), t.tm_year + 1900, t.tm_mon + 1, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec,
    );
    let name = name(path)?;
    for n in 1.. {
        let mut called = name.to_os_string();
        if n > 1 {
            called.push(format!(".{n}"));
        }
        let mut noted = called.clone();
        noted.push(".trashinfo");
        let note = info.join(noted);
        let mut open = match OpenOptions::new().write(true).create_new(true).mode(0o600).open(&note) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            open => open?,
        };
        let moved = open.write_all(text.as_bytes()).and_then(|_| rename(path, &files.join(&called)));
        if moved.is_err() {
            let _ = fs::remove_file(&note);
        }
        match moved {
            // A file without a note: another number.
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            moved => return moved,
        }
    }
    unreachable!("there is always another number")
}

/// All that was thrown away, the latest first.
pub fn thrown() -> Vec<Thrown> {
    let mut all = Vec::new();
    // SAFETY: it only says a number.
    let own = format!(".Trash-{}", unsafe { libc::getuid() });
    let mounts = fs::read_to_string("/proc/mounts").unwrap_or_default();
    let disks = mounts.lines().filter_map(|l| l.split(' ').nth(1)).map(|p| PathBuf::from(p.replace("\\040", " ")));
    let mut trashes: Vec<(PathBuf, PathBuf)> = home_trash().map(|t| (t, "/".into())).into_iter().collect();
    trashes.extend(disks.map(|d| (d.join(&own), d)).filter(|(t, _)| t.is_dir()));
    trashes.dedup();
    for (trash, top) in trashes {
        for entry in fs::read_dir(trash.join("info")).into_iter().flatten().flatten() {
            let note = entry.path();
            let Some(name) = note.file_name().and_then(|n| n.as_bytes().strip_suffix(b".trashinfo")) else { continue };
            let file = trash.join("files").join(OsStr::from_bytes(name));
            let text = fs::read_to_string(&note).unwrap_or_default();
            let get = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('='));
            let Some(from) = get("Path").map(decoded).filter(|_| exists(&file)) else { continue };
            if from.components().any(|c| c == Component::ParentDir) {
                continue;
            }
            all.push(Thrown { from: top.join(from), when: get("DeletionDate").unwrap_or_default().into(), file, note });
        }
    }
    all.sort_by(|a, b| b.when.cmp(&a.when));
    all
}

fn restore(thrown: &Thrown) -> io::Result<PathBuf> {
    let folder = thrown.from.parent().ok_or_else(|| io::Error::other("it has no place"))?;
    fs::create_dir_all(folder)?;
    let to = free_name(folder, name(&thrown.from)?);
    rename(&thrown.file, &to)?;
    fs::remove_file(&thrown.note)?;
    Ok(to)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(name: &str) -> PathBuf {
        let place = std::env::temp_dir().join(format!("lemnis-work-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&place);
        fs::create_dir_all(&place).unwrap();
        place
    }

    fn go(task: Task) -> Done {
        run(&task, &Arc::default())
    }

    #[test]
    fn nothing_is_written_over() {
        let here = place("over");
        let (a, b) = (here.join("a"), here.join("b"));
        fs::create_dir_all(a.join("deep/er")).unwrap();
        fs::create_dir(&b).unwrap();
        fs::write(a.join("note.txt"), "new").unwrap();
        fs::write(a.join("deep/er/x"), "x").unwrap();
        symlink("nowhere", a.join("deep/link")).unwrap();
        fs::write(b.join("note.txt"), "old").unwrap();

        let done = go(Task::Copy(vec![a.join("note.txt"), a.join("deep")], b.clone()));
        assert!(done.trouble.is_none());
        assert_eq!(fs::read_to_string(b.join("note.txt")).unwrap(), "old");
        assert_eq!(fs::read_to_string(b.join("note (2).txt")).unwrap(), "new");
        assert_eq!(fs::read_to_string(b.join("deep/er/x")).unwrap(), "x");
        assert_eq!(fs::read_link(b.join("deep/link")).unwrap(), Path::new("nowhere"));

        let done = go(Task::Move(vec![a.join("note.txt")], b.clone()));
        assert_eq!(done.made, [b.join("note (3).txt")]);
        assert!(!a.join("note.txt").exists());
        assert_eq!(rename(&b.join("note.txt"), &b.join("note (2).txt")).unwrap_err().kind(), io::ErrorKind::AlreadyExists);

        for task in [Task::Copy(vec![a.clone()], a.join("deep")), Task::Move(vec![a.clone()], a.join("deep"))] {
            assert!(go(task).trouble.unwrap().contains("itself"));
        }
        assert!(a.join("deep/er/x").exists());
        fs::remove_dir_all(here).unwrap();
    }

    #[test]
    fn thrown_away_and_back() {
        let here = place("trash");
        let trash = here.join("Trash");
        let file = here.join("ığ %20.txt");
        for text in ["one", "two"] {
            fs::write(&file, text).unwrap();
            trash_in(&file, &trash, &file).unwrap();
            assert!(!file.exists());
        }
        let note = trash.join("info/ığ %20.txt.2.trashinfo");
        let text = fs::read_to_string(&note).unwrap();
        let from = decoded(text.lines().nth(1).unwrap().strip_prefix("Path=").unwrap());
        assert_eq!(from, file);
        let back = restore(&Thrown { file: trash.join("files/ığ %20.txt.2"), note: note.clone(), from, when: String::new() });
        assert_eq!(fs::read_to_string(back.unwrap()).unwrap(), "two");
        assert!(!note.exists());
        fs::remove_dir_all(here).unwrap();
    }

    #[test]
    fn stopped_leaves_no_half_file() {
        let here = place("stop");
        fs::write(here.join("big"), vec![1; 1000]).unwrap();
        fs::create_dir(here.join("to")).unwrap();
        let progress = Arc::new(Progress::default());
        let meta = here.join("big").metadata().unwrap();
        progress.stop.store(true, Relaxed);
        assert!(copy_file(&here.join("big"), &here.join("to/big"), &meta, &progress).is_err());
        let _ = fs::remove_file(here.join("to/big"));
        assert!(copy(&here.join("big"), &here.join("to/big"), &progress).is_err());
        assert!(!here.join("to/big").exists());
        fs::remove_dir_all(here).unwrap();
    }

    #[test]
    fn links() {
        let path = Path::new("/a b/ç#?.txt");
        assert_eq!(from_link(&link(path)).unwrap(), path);
        assert_eq!(from_link("file://computer/a%20b\r").unwrap(), Path::new("/a b"));
        assert!(from_link("https://a/b").is_none());
    }
}
