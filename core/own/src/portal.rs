//! For other apps: their Open and Save windows are ours (the FileChooser of
//! xdg-desktop-portal), and "Show in folder" opens our files
//! (org.freedesktop.FileManager1). Each window is one of `lemnis-own choose`,
//! which says on its output what was chosen.

use std::{
    collections::HashMap,
    ffi::CStr,
    io::{Read, Write},
    os::{fd::AsRawFd, unix::net::UnixStream},
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::Duration,
};

use lemnis_bus::{Bus, Message, Wrong};

const NAME: &str = "org.freedesktop.impl.portal.desktop.lemnis";
const CHOOSER: &CStr = c"org.freedesktop.impl.portal.FileChooser";
const REQUEST: &CStr = c"org.freedesktop.impl.portal.Request";
const FILES: &CStr = c"org.freedesktop.FileManager1";

const INTROSPECT: &str = r#"<!DOCTYPE node PUBLIC "-//freedesktop//DTD D-BUS Object Introspection 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd">
<node>
<interface name="org.freedesktop.impl.portal.FileChooser">
<method name="OpenFile"><arg type="o" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="a{sv}" direction="in"/><arg type="u" direction="out"/><arg type="a{sv}" direction="out"/></method>
<method name="SaveFile"><arg type="o" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="a{sv}" direction="in"/><arg type="u" direction="out"/><arg type="a{sv}" direction="out"/></method>
<method name="SaveFiles"><arg type="o" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="a{sv}" direction="in"/><arg type="u" direction="out"/><arg type="a{sv}" direction="out"/></method>
<property name="version" type="u" access="read"/>
</interface>
<interface name="org.freedesktop.FileManager1">
<method name="ShowFolders"><arg type="as" direction="in"/><arg type="s" direction="in"/></method>
<method name="ShowItems"><arg type="as" direction="in"/><arg type="s" direction="in"/></method>
<method name="ShowItemProperties"><arg type="as" direction="in"/><arg type="s" direction="in"/></method>
</interface>
</node>"#;

/// One window asked for, and the call that waits for it.
struct Asked {
    call: Message,
    child: Child,
    /// Saving many: their names, in the folder chosen.
    names: Vec<String>,
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let bus = Bus::session(Some(NAME), Duration::from_secs(5))?;
    // Only if no other has it: "Show in folder" is for whoever was first.
    if let Err(e) = bus.request("org.freedesktop.FileManager1") {
        eprintln!("lemnis-own portal: \"Show in folder\" is another's: {e}");
    }
    let (tell, told) = mpsc::channel::<(String, Option<String>)>();
    let (mut woken, wake) = UnixStream::pair()?;
    woken.set_nonblocking(true)?;
    let fd = bus.fd()?;
    let mut asked: HashMap<String, Asked> = HashMap::new();
    loop {
        while let Some(call) = bus.next()? {
            if let Err(e) = hear(&bus, &call, &mut asked, &tell, &wake) {
                eprintln!("lemnis-own portal: {} was not understood: {e}", call.name());
                bus.refuse(&call, c"org.freedesktop.DBus.Error.InvalidArgs", c"Not understood");
            }
        }
        while let Ok((handle, said)) = told.try_recv() {
            let Some(mut one) = asked.remove(&handle) else { continue };
            let _ = one.child.wait();
            let uris = said.map(|s| uris(&s, &one.names));
            let answered = bus.answer(&one.call, |m| {
                m.add_unsigned(if uris.is_some() { 0 } else { 1 })?;
                m.open(b'a', c"{sv}")?;
                if let Some(uris) = &uris {
                    m.open(b'e', c"sv")?;
                    m.add_text("uris")?;
                    m.open(b'v', c"as")?;
                    m.add_texts(&uris.iter().map(String::as_str).collect::<Vec<_>>())?;
                    m.close()?;
                    m.close()?;
                }
                m.close()
            });
            if let Err(e) = answered {
                eprintln!("lemnis-own portal: an app was not answered: {e}");
            }
        }
        bus.flush();
        let mut fds = [
            libc::pollfd { fd: fd.as_raw_fd(), events: libc::POLLIN, revents: 0 },
            libc::pollfd { fd: woken.as_raw_fd(), events: libc::POLLIN, revents: 0 },
        ];
        // Safety: two of them, whole, for as long as it waits.
        unsafe { libc::poll(fds.as_mut_ptr(), 2, -1) };
        let mut sink = [0u8; 64];
        while woken.read(&mut sink).is_ok_and(|n| n > 0) {}
    }
}

/// What a window said: a path a line, or a folder and the names to be in it.
fn uris(said: &str, names: &[String]) -> Vec<String> {
    let paths: Vec<&str> = said.lines().filter(|l| !l.is_empty()).collect();
    let all: Vec<std::path::PathBuf> = match (names.is_empty(), paths.first()) {
        (false, Some(folder)) => names.iter().map(|n| std::path::Path::new(folder).join(n)).collect(),
        _ => paths.iter().map(std::path::PathBuf::from).collect(),
    };
    all.iter().map(|p| crate::work::link(p)).collect()
}

/// What the options of the call say, as words for `lemnis-own choose`.
#[derive(Default, Debug)]
struct Options {
    words: Vec<String>,
    names: Vec<String>,
}

fn options(m: &Message, saving: bool) -> Result<Options, Wrong> {
    let mut o = Options::default();
    let path = |bytes: Vec<u8>| String::from_utf8_lossy(bytes.strip_suffix(&[0]).unwrap_or(&bytes)).into_owned();
    m.enter(b'a', c"{sv}")?;
    while m.enter(b'e', c"sv")? {
        let key = m.text()?;
        match (key.as_str(), m.inside()?) {
            ("accept_label", b's') => {
                m.enter(b'v', c"s")?;
                o.words.extend(["--accept".into(), m.text()?.replace('_', "")]);
                m.exit()?;
            }
            ("multiple" | "directory", b'b') => {
                m.enter(b'v', c"b")?;
                if m.truth()? {
                    o.words.push(if key == "multiple" { "--many".into() } else { "--folder".into() });
                }
                m.exit()?;
            }
            ("current_name", b's') => {
                m.enter(b'v', c"s")?;
                o.words.extend(["--name".into(), m.text()?]);
                m.exit()?;
            }
            ("current_folder" | "current_file", _) => {
                m.enter(b'v', c"ay")?;
                let at = path(m.bytes()?);
                m.exit()?;
                if !at.is_empty() {
                    o.words.extend([if key == "current_folder" { "--in" } else { "--file" }.into(), at]);
                }
            }
            ("files", _) => {
                m.enter(b'v', c"aay")?;
                m.enter(b'a', c"ay")?;
                loop {
                    match m.bytes() {
                        Ok(bytes) if !bytes.is_empty() => {
                            let name = path(bytes);
                            o.names.push(name.rsplit('/').next().unwrap_or_default().to_string());
                        }
                        _ => break,
                    }
                }
                m.exit()?;
                m.exit()?;
            }
            ("filters", _) => {
                m.enter(b'v', c"a(sa(us))")?;
                m.enter(b'a', c"(sa(us))")?;
                while m.enter(b'r', c"sa(us)")? {
                    let name = m.text()?;
                    let mut spec = vec![name.replace('|', " ")];
                    m.enter(b'a', c"(us)")?;
                    while m.enter(b'r', c"us")? {
                        let kind = m.unsigned()?;
                        spec.push(format!("{}:{}", if kind == 1 { "m" } else { "g" }, m.text()?.replace('|', "")));
                        m.exit()?;
                    }
                    m.exit()?;
                    m.exit()?;
                    o.words.extend(["--filter".into(), spec.join("|")]);
                }
                m.exit()?;
                m.exit()?;
            }
            _ => m.skip(c"v")?,
        }
        m.exit()?;
    }
    m.exit()?;
    if saving {
        o.words.insert(0, "--save".into());
    }
    Ok(o)
}

fn hear(
    bus: &Bus,
    call: &Message,
    asked: &mut HashMap<String, Asked>,
    tell: &mpsc::Sender<(String, Option<String>)>,
    wake: &UnixStream,
) -> Result<(), Wrong> {
    let which = [c"OpenFile", c"SaveFile", c"SaveFiles"].into_iter().find(|m| call.is(CHOOSER, m));
    if let Some(which) = which {
        let (handle, app, _parent, title) = (call.path()?, call.text()?, call.text()?, call.text()?);
        let mut o = options(call, which != c"OpenFile")?;
        if which == c"SaveFiles" {
            o.words.retain(|w| w != "--save");
            o.words.insert(0, "--folder".into());
        }
        let title = if title.is_empty() { if which == c"OpenFile" { "Open" } else { "Save" }.into() } else { title };
        let own = std::env::current_exe().unwrap_or_else(|_| "lemnis-own".into());
        let child = Command::new(own).arg("choose").args(["--title", &title, "--app", &app]).args(&o.words)
            .stdin(Stdio::null()).stdout(Stdio::piped()).spawn();
        let mut child = match child {
            Ok(child) => child,
            Err(e) => {
                eprintln!("lemnis-own portal: no window for {app}: {e}");
                return bus.answer(call, |m| {
                    m.add_unsigned(2)?;
                    m.open(b'a', c"{sv}")?;
                    m.close()
                });
            }
        };
        let mut out = child.stdout.take();
        let (tell, wake, key) = (tell.clone(), wake.try_clone().ok(), handle.clone());
        std::thread::spawn(move || {
            let mut said = String::new();
            let read = out.as_mut().is_some_and(|o| o.read_to_string(&mut said).is_ok());
            let chosen = (read && !said.trim().is_empty()).then_some(said);
            let _ = tell.send((key, chosen));
            if let Some(mut wake) = wake {
                let _ = wake.write_all(&[1]);
            }
        });
        asked.insert(handle, Asked { call: call.clone(), child, names: o.names });
        return Ok(());
    }
    if call.is(REQUEST, c"Close") {
        let (_, path) = call.from();
        if let Some(one) = asked.get_mut(&path) {
            let _ = one.child.kill();
        }
        return bus.answer(call, |_| Ok(()));
    }
    let show = [c"ShowFolders", c"ShowItems", c"ShowItemProperties"].into_iter().find(|m| call.is(FILES, m));
    if let Some(show) = show {
        call.enter(b'a', c"s")?;
        let mut all = Vec::new();
        while let Some(uri) = call.next_text()? {
            all.extend(crate::work::from_link(&uri));
        }
        call.exit()?;
        let own = std::env::current_exe().unwrap_or_else(|_| "lemnis-own".into());
        for path in all.iter().take(8) {
            // A folder opens; anything else, its folder with it chosen.
            let _ = show;
            if let Ok(mut child) = Command::new(&own).arg("files").arg(path).spawn() {
                std::thread::spawn(move || child.wait());
            }
        }
        return bus.answer(call, |_| Ok(()));
    }
    if call.is(c"org.freedesktop.DBus.Properties", c"Get") || call.is(c"org.freedesktop.DBus.Properties", c"GetAll") {
        let all = call.is(c"org.freedesktop.DBus.Properties", c"GetAll");
        return bus.answer(call, |m| {
            if all {
                m.open(b'a', c"{sv}")?;
                m.open(b'e', c"sv")?;
                m.add_text("version")?;
            }
            m.open(b'v', c"u")?;
            m.add_unsigned(4)?;
            m.close()?;
            if all {
                m.close()?;
                m.close()?;
            }
            Ok(())
        });
    }
    if call.is(c"org.freedesktop.DBus.Introspectable", c"Introspect") {
        return bus.answer(call, |m| m.add_text(INTROSPECT));
    }
    if call.is(c"org.freedesktop.DBus.Peer", c"Ping") {
        return bus.answer(call, |_| Ok(()));
    }
    bus.refuse(call, c"org.freedesktop.DBus.Error.UnknownMethod", c"There is no such method");
    Ok(())
}
