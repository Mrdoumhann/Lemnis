//! Apps of the older kind, which speak X11 (Steam, and many games): the door
//! they knock on is Lemnis's, and behind it is `xwayland-satellite`, which
//! makes ordinary windows of theirs. It is started by the first knock, so that
//! it takes no memory from those who have no such app.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    os::{
        fd::{AsRawFd, OwnedFd},
        linux::net::SocketAddrExt,
        unix::{
            fs::PermissionsExt,
            net::{SocketAddr, UnixListener},
            process::CommandExt,
        },
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

use smithay::reexports::calloop::{
    channel::{self, Sender},
    generic::Generic,
    Interest, Mode, PostAction,
};

use crate::state::Lemnis;

const SATELLITE: &str = "xwayland-satellite";
const FOLDER: &str = "/tmp/.X11-unix";
/// After it ended, before it is started again: not over and over.
const REST: Duration = Duration::from_secs(1);

pub struct X11 {
    /// As apps are told it: ":1".
    pub display: String,
    doors: Vec<OwnedFd>,
    files: [PathBuf; 2],
    ended: Sender<()>,
    running: bool,
}

impl Drop for X11 {
    fn drop(&mut self) {
        for file in &self.files {
            let _ = fs::remove_file(file);
        }
    }
}

pub fn listen(state: &mut Lemnis) -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    if !std::env::split_paths(&path).any(|folder| folder.join(SATELLITE).is_file()) {
        tracing::info!("no {SATELLITE}: X11 apps do not open");
        return Ok(());
    }
    let (ended, heard) = channel::channel();
    let found = (0..64).find_map(|number| take(number).ok().map(|t| (number, t)));
    let Some((number, (doors, files))) = found else {
        tracing::warn!("no X11 display is free: X11 apps do not open");
        return Ok(());
    };
    state.x11 = Some(X11 { display: format!(":{number}"), doors, files, ended, running: false });
    state.handle.insert_source(heard, |event, _, state| {
        if let channel::Event::Msg(()) = event {
            state.after(REST, |state| {
                if let Some(x11) = &mut state.x11 {
                    x11.running = false;
                }
                state.watch_doors();
            });
        }
    })?;
    state.watch_doors();
    Ok(())
}

/// A display nobody has: its lock, and the two ways to it.
fn take(number: u32) -> io::Result<(Vec<OwnedFd>, [PathBuf; 2])> {
    let lock = PathBuf::from(format!("/tmp/.X{number}-lock"));
    let door = PathBuf::from(format!("{FOLDER}/X{number}"));
    let own = || OpenOptions::new().write(true).create_new(true).open(&lock);
    let mut file = own().or_else(|e| {
        // Left by one that is gone?
        let pid = fs::read_to_string(&lock).ok().and_then(|t| t.trim().parse::<u32>().ok());
        match pid {
            Some(pid) if !Path::new(&format!("/proc/{pid}")).exists() => {
                fs::remove_file(&lock)?;
                own()
            }
            _ => Err(e),
        }
    })?;
    let bind = || -> io::Result<Vec<OwnedFd>> {
        if fs::create_dir(FOLDER).is_ok() {
            fs::set_permissions(FOLDER, fs::Permissions::from_mode(0o1777))?;
        }
        let hidden = SocketAddr::from_abstract_name(format!("{FOLDER}/X{number}"))?;
        // First the one that a living server is sure to hold.
        let hidden = UnixListener::bind_addr(&hidden)?;
        let _ = fs::remove_file(&door);
        Ok(vec![hidden.into(), UnixListener::bind(&door)?.into()])
    };
    match writeln!(file, "{:>10}", std::process::id()).and_then(|()| bind()) {
        Ok(doors) => Ok((doors, [lock, door])),
        Err(e) => {
            let _ = fs::remove_file(&lock);
            Err(e)
        }
    }
}

impl Lemnis {
    /// Until somebody knocks; from then on it is the satellite that answers.
    fn watch_doors(&mut self) {
        let Some(x11) = &self.x11 else { return };
        for door in &x11.doors {
            let Ok(door) = door.try_clone() else { continue };
            let set = self.handle.insert_source(
                Generic::new(door, Interest::READ, Mode::Level),
                |_, _, state| {
                    state.start_satellite();
                    Ok(PostAction::Remove)
                },
            );
            if let Err(e) = set {
                tracing::warn!("X11 apps are not waited for: {e}");
            }
        }
    }

    fn start_satellite(&mut self) {
        let Some(x11) = self.x11.as_mut().filter(|x| !x.running) else { return };
        let doors: Vec<i32> = x11.doors.iter().map(|d| d.as_raw_fd()).collect();
        let mut start = Command::new(SATELLITE);
        start.arg(&x11.display);
        for door in &doors {
            start.arg("-listenfd").arg(door.to_string());
        }
        start
            .env("WAYLAND_DISPLAY", &self.socket)
            .env_remove("DISPLAY")
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        // Safety: between the two processes only fcntl is called.
        unsafe {
            start.pre_exec(move || {
                for door in &doors {
                    if libc::fcntl(*door, libc::F_SETFD, 0) < 0 {
                        return Err(io::Error::last_os_error());
                    }
                }
                Ok(())
            });
        }
        x11.running = true;
        let ended = x11.ended.clone();
        match start.spawn() {
            Ok(mut child) => {
                tracing::info!("an X11 app knocks at {}", x11.display);
                std::thread::spawn(move || {
                    let how = child.wait();
                    tracing::info!("{SATELLITE} ended: {how:?}");
                    let _ = ended.send(());
                });
            }
            Err(e) => {
                tracing::error!("{SATELLITE} did not start: {e}");
                let _ = ended.send(());
            }
        }
    }
}
