//! What is done to files: copied, moved, put in the trash and taken out of it,
//! and undone. Nothing that is there is ever written over: what is replaced
//! goes to the trash.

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

/// When there is one of the same name where it goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Same {
    /// Both kept: the new one with a number.
    Both,
    /// The one there goes to the trash.
    Replace,
    Skip,
    /// Of two folders, what is in the new one goes into the other.
    Merge,
}

/// One thing done, to be undone.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Moved(PathBuf, PathBuf),
    Made(PathBuf),
    /// Put in the trash: from there, to there.
    Thrown(PathBuf, PathBuf),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Task {
    /// Copied or moved, with what to do with each of the same name.
    Put { what: Vec<(PathBuf, Same)>, to: PathBuf, moves: bool },
    Link(Vec<PathBuf>, PathBuf),
    /// Many given new names at once.
    Rename(Vec<(PathBuf, PathBuf)>),
    /// Into one archive, its kind by its name's ending.
    Compress { what: Vec<PathBuf>, to: PathBuf, password: Option<String> },
    /// Who may do what, for all in a folder as for the folder: files may
    /// read and write as it says, and run only if they did.
    Permit(PathBuf),
    /// What is in an archive, into a folder.
    Extract { archive: PathBuf, to: PathBuf, password: Option<String> },
    /// What was done, undone, last first.
    Undo(Vec<Step>),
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
    /// To undo it.
    pub steps: Vec<Step>,
}

pub fn run(task: &Task, progress: &Arc<Progress>) -> Done {
    let mut steps = Vec::new();
    let mut done = Done::default();
    let mut each = |path: &Path, made: io::Result<Option<PathBuf>>| match made {
        Ok(made) => done.made.extend(made),
        Err(e) => {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            done.trouble.get_or_insert_with(|| format!("{name}: {}", plain(&e)));
        }
    };
    match task {
        Task::Put { what: put, to, moves } => {
            let moves = *moves;
            // What is only given another place has no size to wait for.
            let slow = put.iter().filter(|(p, same)| *same != Same::Skip && (!moves || !same_disk(p, to)));
            progress.all.store(slow.map(|(p, _)| size(p)).sum(), Relaxed);
            for (path, same) in put {
                if progress.stop.load(Relaxed) {
                    break;
                }
                let made = if moves {
                    move_into(path, to, *same, progress, &mut steps)
                } else {
                    copy_into(path, to, *same, progress, &mut steps)
                };
                each(path, made);
            }
        }
        Task::Link(what, to) => {
            for path in what {
                let made = name(path).and_then(|name| {
                    let named = if path.parent() == Some(to) { format!("Link to {}", name.to_string_lossy()).into() } else { name.to_os_string() };
                    let at = free_name(to, &named);
                    symlink(std::path::absolute(path)?, &at)?;
                    steps.push(Step::Made(at.clone()));
                    Ok(Some(at))
                });
                each(path, made);
            }
        }
        Task::Rename(pairs) => {
            let pairs: Vec<&(PathBuf, PathBuf)> = pairs.iter().filter(|(a, b)| a != b).collect();
            let sources: Vec<&PathBuf> = pairs.iter().map(|(a, _)| a).collect();
            let mut targets = std::collections::HashSet::new();
            let wrong = pairs.iter().find_map(|(from, to)| {
                if !targets.insert(to) {
                    return Some((from, "two would have the same name".to_string()));
                }
                (exists(to) && !sources.contains(&to)).then(|| (from, plain(&io::ErrorKind::AlreadyExists.into())))
            });
            if let Some((from, why)) = wrong {
                let name = from.file_name().unwrap_or_default().to_string_lossy();
                done.trouble = Some(format!("{name}: {why}"));
                return done;
            }
            // By other names first, so that two may change places.
            let mut between = Vec::new();
            for (from, to) in &pairs {
                let folder = from.parent().unwrap_or(Path::new("/"));
                let on_way = name(from).map(|n| on_its_way(folder, n));
                match on_way.and_then(|w| rename(from, &w).map(|_| w)) {
                    Ok(w) => between.push((w, from, to)),
                    Err(e) => each(from, Err(e)),
                }
            }
            for (way, from, to) in between {
                let made = rename(&way, to).map(|_| {
                    steps.push(Step::Moved(from.clone(), to.clone()));
                    Some(to.clone())
                }).inspect_err(|_| {
                    let _ = rename(&way, from);
                });
                each(from, made);
            }
        }
        Task::Compress { what, to, password } => {
            let made = compress(what, to, password.as_deref(), progress).map(|made| {
                steps.push(Step::Made(made.clone()));
                Some(made)
            });
            each(to, made);
        }
        Task::Extract { archive, to, password } => {
            let made = extract(archive, to, password.as_deref(), progress).map(|made| {
                steps.push(Step::Made(made.clone()));
                Some(made)
            });
            each(archive, made);
        }
        Task::Permit(top) => {
            let made = top.metadata().map(|m| m.permissions().mode() & 0o777).and_then(|mode| {
                let mut folders = vec![top.clone()];
                while let Some(folder) = folders.pop() {
                    progress.go_on()?;
                    for entry in fs::read_dir(&folder)? {
                        let entry = entry?;
                        let kind = entry.file_type()?;
                        let path = entry.path();
                        let new = if kind.is_dir() {
                            folders.push(path.clone());
                            mode
                        } else if kind.is_file() {
                            let own = entry.metadata()?.permissions().mode();
                            (mode & 0o666) | (own & 0o111)
                        } else {
                            continue;
                        };
                        if let Err(e) = fs::set_permissions(&path, fs::Permissions::from_mode(new)) {
                            each(&path, Err(e));
                        }
                    }
                }
                Ok(None)
            });
            each(top, made);
        }
        Task::Undo(what) => {
            // Where one is to go back to that another still holds, it waits by
            // another name until the other has gone.
            let held: std::collections::HashSet<&PathBuf> =
                what.iter().filter_map(|s| if let Step::Moved(_, to) = s { Some(to) } else { None }).collect();
            let mut waiting = Vec::new();
            for step in what.iter().rev() {
                let (path, made) = match step {
                    Step::Moved(from, to) if exists(from) && held.contains(from) => {
                        let folder = to.parent().unwrap_or(Path::new("/"));
                        match name(to).map(|n| on_its_way(folder, n)).and_then(|w| rename(to, &w).map(|_| w)) {
                            Ok(way) => waiting.push((way, from, to)),
                            Err(e) => each(to, Err(e)),
                        }
                        continue;
                    }
                    Step::Moved(from, to) => (to, put_back(to, from).map(|_| {
                        steps.push(Step::Moved(to.clone(), from.clone()));
                        Some(from.clone())
                    })),
                    Step::Made(path) => (path, trash(path).map(|file| {
                        steps.push(Step::Thrown(path.clone(), file));
                        None
                    })),
                    Step::Thrown(path, file) => (path, in_trash(file).and_then(|t| restore(&t)).map(|back| {
                        steps.push(Step::Made(back.clone()));
                        Some(back)
                    })),
                };
                each(path, made);
            }
            for (way, from, to) in waiting {
                let made = put_back(&way, from).map(|_| {
                    steps.push(Step::Moved(to.clone(), from.clone()));
                    Some(from.clone())
                });
                each(to, made);
            }
        }
        Task::Trash(what) => what.iter().for_each(|p| each(p, trash(p).map(|file| {
            steps.push(Step::Thrown(p.clone(), file));
            None
        }))),
        Task::Erase(what) => what.iter().for_each(|p| each(p, erase(p).map(|_| None))),
        Task::Restore(what) => what.iter().for_each(|t| each(&t.from, restore(t).map(|back| {
            steps.push(Step::Made(back.clone()));
            Some(back)
        }))),
        Task::EraseThrown(what) => {
            for t in what {
                // The note goes last: what could not be erased is still known.
                each(&t.from, erase(&t.file).and_then(|_| fs::remove_file(&t.note)).map(|_| None));
            }
        }
    }
    done.steps = steps;
    done
}

/// What is said when an archive is locked and no password was given.
pub const LOCKED: &str = "it is locked with a password";

/// The endings of the archives that can be opened.
pub const ARCHIVES: [&str; 14] = [
    ".tar.gz", ".tar.xz", ".tar.zst", ".tar.bz2", ".tgz", ".txz", ".tar", ".zip", ".7z", ".rar", ".cpio", ".iso", ".xz", ".gz",
];

pub fn is_archive(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    ARCHIVES.iter().any(|end| name.ends_with(end)) && path.is_file()
}

/// The name without the archive's ending.
fn without_ending(name: &str) -> &str {
    let lower = name.to_lowercase();
    ARCHIVES.iter().find(|end| lower.ends_with(*end) && lower.len() > end.len()).map_or(name, |end| &name[..name.len() - end.len()])
}

/// bsdtar, which knows all kinds of archive. A password goes in by what it
/// reads, not by its words, which others could see.
fn tar(words: &[&OsStr], password: Option<&str>, progress: &Progress) -> io::Result<()> {
    use std::{os::unix::process::CommandExt, process::{Command, Stdio}};
    let mut command = Command::new("bsdtar");
    command.args(words).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
    // SAFETY: only a call that is safe between fork and exec. Without a
    // terminal of its own, it asks for the password on what it reads.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut child = command.spawn().map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => io::Error::other("bsdtar is not installed"),
        _ => e,
    })?;
    if let Some(mut input) = child.stdin.take() {
        // Asked once, or twice to be sure; more is a wrong one.
        let _ = input.write_all(password.map(|p| format!("{p}\n{p}\n")).unwrap_or_default().as_bytes());
    }
    let mut said = String::new();
    let mut errors = child.stderr.take().ok_or_else(|| io::Error::other("no way to hear it"))?;
    let (tell, heard) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut buffer = [0; 4096];
        while let Ok(n) = errors.read(&mut buffer) {
            if n == 0 || tell.send(buffer[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let asked = |said: &str| said.matches("passphrase:").count();
    loop {
        if let Ok(bytes) = heard.recv_timeout(std::time::Duration::from_millis(100)) {
            said.push_str(&String::from_utf8_lossy(&bytes));
        }
        let too_many = asked(&said) > if password.is_some() { 2 } else { 0 };
        if progress.stop.load(Relaxed) || too_many {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::other(match (too_many, password) {
                (true, None) => LOCKED,
                (true, Some(_)) => "the password is not right",
                _ => "stopped",
            }));
        }
        if let Some(status) = child.try_wait()? {
            while let Ok(bytes) = heard.recv_timeout(std::time::Duration::from_millis(50)) {
                said.push_str(&String::from_utf8_lossy(&bytes));
            }
            if status.success() {
                return Ok(());
            }
            let line = said.lines().rfind(|l| !l.trim().is_empty() && !l.contains("passphrase:")).unwrap_or("it could not be done");
            let line = line.trim_start_matches("bsdtar: ").to_string();
            return Err(io::Error::other(if line.to_lowercase().contains("passphrase") { "the password is not right".into() } else { line }));
        }
    }
}

fn compress(what: &[PathBuf], to: &Path, password: Option<&str>, progress: &Progress) -> io::Result<PathBuf> {
    let folder = to.parent().ok_or_else(|| io::Error::other("it has no place"))?;
    let named = name(to)?;
    let new = on_its_way(folder, named);
    // As the ending says, which on its way it is still.
    let new = new.with_file_name(format!("{}{}", new.file_name().unwrap_or_default().to_string_lossy(), named.to_string_lossy()));
    let zip = named.to_string_lossy().to_lowercase().ends_with(".zip");
    let mut words: Vec<&OsStr> = Vec::new();
    if password.is_some() && zip {
        words.extend(["--options", "zip:encryption=aes256"].map(OsStr::new));
    }
    words.extend(["-a", "-cf"].map(OsStr::new));
    words.push(new.as_os_str());
    for path in what {
        words.extend([OsStr::new("-C"), path.parent().unwrap_or(Path::new("/")).as_os_str(), name(path)?]);
    }
    progress.all.store(what.iter().map(|p| size(p)).sum(), Relaxed);
    if let Err(e) = tar(&words, password.filter(|_| zip), progress) {
        let _ = fs::remove_file(&new);
        return Err(e);
    }
    let to = free_name(folder, named);
    rename(&new, &to)?;
    Ok(to)
}

/// Into a folder of the archive's name; what is alone in it, without one.
fn extract(archive: &Path, folder: &Path, password: Option<&str>, progress: &Progress) -> io::Result<PathBuf> {
    let named = archive.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let inside = on_its_way(folder, OsStr::new(without_ending(&named)));
    fs::create_dir(&inside)?;
    let words = [OsStr::new("-xf"), archive.as_os_str(), OsStr::new("-C"), inside.as_os_str()];
    if let Err(e) = tar(&words, password, progress) {
        let _ = fs::remove_dir_all(&inside);
        return Err(e);
    }
    let all: Vec<PathBuf> = fs::read_dir(&inside)?.flatten().map(|e| e.path()).collect();
    if let [one] = all.as_slice() {
        let to = free_name(folder, name(one)?);
        rename(one, &to)?;
        fs::remove_dir(&inside)?;
        return Ok(to);
    }
    let to = free_name(folder, OsStr::new(without_ending(&named)));
    rename(&inside, &to)?;
    Ok(to)
}

/// To where it was, as it was moved.
fn put_back(now: &Path, was: &Path) -> io::Result<()> {
    if let Some(folder) = was.parent() {
        fs::create_dir_all(folder)?;
    }
    match rename(now, was) {
        Err(e) if e.raw_os_error() == Some(libc::EXDEV) => {
            copy(now, was, &Progress::default())?;
            erase(now)
        }
        done => done,
    }
}

/// Of what is in the trash, the one that is there.
fn in_trash(file: &Path) -> io::Result<Thrown> {
    thrown().into_iter().find(|t| t.file == file).ok_or_else(|| io::Error::other("it is not in the trash any more"))
}

/// A name for what is on its way, beside where it goes.
fn on_its_way(folder: &Path, name: &OsStr) -> PathBuf {
    free_name(folder, &OsString::from_vec([b".", name.as_bytes(), b".lemnis-new"].concat()))
}

/// What would be replaced must not hold what replaces it.
fn may_replace(from: &Path, there: &Path) -> io::Result<()> {
    let real = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.into());
    if real(from).starts_with(real(there)) {
        return Err(io::Error::other("it is inside the one it would replace"));
    }
    Ok(())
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

fn copy_into(from: &Path, folder: &Path, same: Same, progress: &Progress, steps: &mut Vec<Step>) -> io::Result<Option<PathBuf>> {
    if !from.symlink_metadata()?.is_symlink() {
        check(from, folder)?;
    }
    let there = folder.join(name(from)?);
    // Onto itself, it is only made twice.
    let same = if !exists(&there) || there == from { Same::Both } else { same };
    match same {
        Same::Skip => Ok(None),
        Same::Merge if from.is_dir() && there.is_dir() && !from.is_symlink() => {
            for entry in fs::read_dir(from)? {
                let path = entry?.path();
                let inner = if path.is_dir() { Same::Merge } else { Same::Both };
                copy_into(&path, &there, inner, progress, steps)?;
            }
            Ok(Some(there))
        }
        Same::Replace => {
            may_replace(from, &there)?;
            let new = on_its_way(folder, name(from)?);
            copy(from, &new, progress)?;
            let file = trash(&there).inspect_err(|_| {
                let _ = erase(&new);
            })?;
            steps.push(Step::Thrown(there.clone(), file));
            rename(&new, &there)?;
            steps.push(Step::Made(there.clone()));
            Ok(Some(there))
        }
        _ => {
            let to = free_name(folder, name(from)?);
            copy(from, &to, progress)?;
            steps.push(Step::Made(to.clone()));
            Ok(Some(to))
        }
    }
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

fn move_into(from: &Path, folder: &Path, same: Same, progress: &Progress, steps: &mut Vec<Step>) -> io::Result<Option<PathBuf>> {
    if from.parent() == Some(folder) {
        return Ok(Some(from.into()));
    }
    if !from.symlink_metadata()?.is_symlink() {
        check(from, folder)?;
    }
    let there = folder.join(name(from)?);
    let same = if exists(&there) { same } else { Same::Both };
    let to = match same {
        Same::Skip => return Ok(None),
        Same::Merge if from.is_dir() && there.is_dir() && !from.is_symlink() => {
            for entry in fs::read_dir(from)? {
                let path = entry?.path();
                let inner = if path.is_dir() { Same::Merge } else { Same::Both };
                move_into(&path, &there, inner, progress, steps)?;
            }
            // Empty now; if not, what is left stays.
            let _ = fs::remove_dir(from);
            return Ok(Some(there));
        }
        Same::Replace => {
            may_replace(from, &there)?;
            on_its_way(folder, name(from)?)
        }
        _ => free_name(folder, name(from)?),
    };
    match rename(from, &to) {
        Err(e) if e.raw_os_error() == Some(libc::EXDEV) => {
            copy(from, &to, progress)?;
            // All of it is there: only now is the first one taken away.
            erase(from)?;
        }
        moved => moved?,
    }
    if same == Same::Replace {
        let file = trash(&there).inspect_err(|_| {
            let _ = rename(&to, from);
        })?;
        steps.push(Step::Thrown(there.clone(), file));
        rename(&to, &there)?;
        steps.push(Step::Moved(from.into(), there.clone()));
        return Ok(Some(there));
    }
    steps.push(Step::Moved(from.into(), to.clone()));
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

pub(crate) fn trash(path: &Path) -> io::Result<PathBuf> {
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

/// Where in the trash it is now.
fn trash_in(path: &Path, trash: &Path, noted: &Path) -> io::Result<PathBuf> {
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
            moved => return moved.map(|_| files.join(&called)),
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

    fn copying(what: Vec<PathBuf>, to: PathBuf) -> Task {
        Task::Put { what: what.into_iter().map(|p| (p, Same::Both)).collect(), to, moves: false }
    }

    fn moving(what: Vec<PathBuf>, to: PathBuf) -> Task {
        Task::Put { what: what.into_iter().map(|p| (p, Same::Both)).collect(), to, moves: true }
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

        let done = go(copying(vec![a.join("note.txt"), a.join("deep")], b.clone()));
        assert!(done.trouble.is_none());
        assert_eq!(fs::read_to_string(b.join("note.txt")).unwrap(), "old");
        assert_eq!(fs::read_to_string(b.join("note (2).txt")).unwrap(), "new");
        assert_eq!(fs::read_to_string(b.join("deep/er/x")).unwrap(), "x");
        assert_eq!(fs::read_link(b.join("deep/link")).unwrap(), Path::new("nowhere"));

        let done = go(moving(vec![a.join("note.txt")], b.clone()));
        assert_eq!(done.made, [b.join("note (3).txt")]);
        assert!(!a.join("note.txt").exists());
        assert_eq!(rename(&b.join("note.txt"), &b.join("note (2).txt")).unwrap_err().kind(), io::ErrorKind::AlreadyExists);

        for task in [copying(vec![a.clone()], a.join("deep")), moving(vec![a.clone()], a.join("deep"))] {
            assert!(go(task).trouble.unwrap().contains("itself"));
        }
        assert!(a.join("deep/er/x").exists());
        fs::remove_dir_all(here).unwrap();
    }

    #[test]
    fn same_names_skipped_merged_and_undone() {
        let here = place("same");
        let (a, b) = (here.join("a"), here.join("b"));
        fs::create_dir_all(a.join("f/in")).unwrap();
        fs::create_dir_all(b.join("f")).unwrap();
        fs::write(a.join("note"), "new").unwrap();
        fs::write(b.join("note"), "old").unwrap();
        fs::write(a.join("f/one"), "1").unwrap();
        fs::write(a.join("f/in/two"), "2").unwrap();
        fs::write(b.join("f/one"), "old 1").unwrap();
        let put = |what: Vec<(PathBuf, Same)>, moves| go(Task::Put { what, to: b.clone(), moves });

        let done = put(vec![(a.join("note"), Same::Skip)], false);
        assert!(done.made.is_empty() && done.steps.is_empty());
        assert_eq!(fs::read_to_string(b.join("note")).unwrap(), "old");

        let done = put(vec![(a.join("f"), Same::Merge)], true);
        assert!(done.trouble.is_none(), "{:?}", done.trouble);
        assert_eq!(fs::read_to_string(b.join("f/one")).unwrap(), "old 1");
        assert_eq!(fs::read_to_string(b.join("f/one (2)")).unwrap(), "1");
        assert_eq!(fs::read_to_string(b.join("f/in/two")).unwrap(), "2");
        assert!(!a.join("f").exists());

        // Undone, all is where it was, and the undoing undone again.
        let back = go(Task::Undo(done.steps));
        assert!(back.trouble.is_none(), "{:?}", back.trouble);
        assert_eq!(fs::read_to_string(a.join("f/one")).unwrap(), "1");
        assert_eq!(fs::read_to_string(a.join("f/in/two")).unwrap(), "2");
        assert!(!b.join("f/one (2)").exists() && b.join("f/one").exists());
        let again = go(Task::Undo(back.steps));
        assert!(again.trouble.is_none() && b.join("f/one (2)").exists() && !a.join("f/one").exists());

        let done = go(Task::Link(vec![b.join("note")], b.clone()));
        assert_eq!(done.made, [b.join("Link to note")]);
        assert_eq!(fs::read_to_string(b.join("Link to note")).unwrap(), "old");
        fs::remove_dir_all(here).unwrap();
    }

    #[test]
    fn many_renamed_even_into_each_other() {
        let here = place("names");
        for (name, text) in [("a", "1"), ("b", "2"), ("c", "3")] {
            fs::write(here.join(name), text).unwrap();
        }
        let pairs = vec![(here.join("a"), here.join("b")), (here.join("b"), here.join("a")), (here.join("c"), here.join("d"))];
        let done = go(Task::Rename(pairs));
        assert!(done.trouble.is_none(), "{:?}", done.trouble);
        let read = |n: &str| fs::read_to_string(here.join(n)).unwrap();
        assert_eq!((read("a"), read("b"), read("d")), ("2".into(), "1".into(), "3".into()));
        let back = go(Task::Undo(done.steps));
        assert!(back.trouble.is_none(), "{:?}", back.trouble);
        assert_eq!((read("a"), read("b"), read("c")), ("1".into(), "2".into(), "3".into()));
        // Not over one that is there.
        let done = go(Task::Rename(vec![(here.join("a"), here.join("c"))]));
        assert!(done.trouble.is_some() && read("c") == "3" && read("a") == "1");
        fs::remove_dir_all(here).unwrap();
    }

    #[test]
    fn archives_made_and_opened() {
        let here = place("archives");
        fs::create_dir_all(here.join("in/deep")).unwrap();
        fs::write(here.join("in/deep/a.txt"), "a").unwrap();
        fs::write(here.join("b.txt"), "b").unwrap();
        let what = vec![here.join("in"), here.join("b.txt")];
        for (name, password) in [("x.zip", Some("pw")), ("x.tar.xz", None), ("x.7z", None)] {
            let to = here.join(name);
            let done = go(Task::Compress { what: what.clone(), to: to.clone(), password: password.map(Into::into) });
            assert!(done.trouble.is_none(), "{name}: {:?}", done.trouble);
            let out = here.join(format!("out-{name}"));
            fs::create_dir(&out).unwrap();
            if password.is_some() {
                let locked = go(Task::Extract { archive: to.clone(), to: out.clone(), password: None });
                assert!(locked.trouble.unwrap().contains(LOCKED));
                let wrong = go(Task::Extract { archive: to.clone(), to: out.clone(), password: Some("no".into()) });
                assert!(wrong.trouble.unwrap().contains("not right"));
                assert_eq!(fs::read_dir(&out).unwrap().count(), 0, "nothing is left of a wrong one");
            }
            let done = go(Task::Extract { archive: to.clone(), to: out.clone(), password: password.map(Into::into) });
            assert!(done.trouble.is_none(), "{name}: {:?}", done.trouble);
            assert_eq!(done.made, [out.join("x")]);
            assert_eq!(fs::read_to_string(out.join("x/in/deep/a.txt")).unwrap(), "a");
            assert_eq!(fs::read_to_string(out.join("x/b.txt")).unwrap(), "b");
        }
        // One thing alone in it comes out by itself.
        let done = go(Task::Compress { what: vec![here.join("b.txt")], to: here.join("one.zip"), password: None });
        assert!(done.trouble.is_none());
        fs::remove_file(here.join("b.txt")).unwrap();
        let done = go(Task::Extract { archive: here.join("one.zip"), to: here.clone(), password: None });
        assert_eq!(done.made, [here.join("b.txt")]);
        fs::remove_dir_all(here).unwrap();
    }

    #[test]
    fn all_inside_as_the_folder() {
        let here = place("permit");
        fs::create_dir_all(here.join("a/b")).unwrap();
        fs::write(here.join("a/b/run"), "").unwrap();
        fs::write(here.join("a/text"), "").unwrap();
        fs::set_permissions(here.join("a/b/run"), fs::Permissions::from_mode(0o700)).unwrap();
        fs::set_permissions(here.join("a"), fs::Permissions::from_mode(0o750)).unwrap();
        assert!(go(Task::Permit(here.join("a"))).trouble.is_none());
        let mode = |p: &str| here.join(p).metadata().unwrap().permissions().mode() & 0o777;
        assert_eq!((mode("a/b"), mode("a/text"), mode("a/b/run")), (0o750, 0o640, 0o740));
        fs::set_permissions(here.join("a"), fs::Permissions::from_mode(0o755)).unwrap();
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
