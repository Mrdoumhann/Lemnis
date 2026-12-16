//! The session bus, where apps say what they want the user to know:
//! org.freedesktop.Notifications. Spoken with the client in libsystemd, which
//! is loaded for the seat anyway, on the desktop's own loop.

use std::{
    ffi::{c_char, c_int, c_void, CStr, CString},
    os::fd::{BorrowedFd, OwnedFd, RawFd},
    ptr,
    time::Duration,
};

use smithay::reexports::calloop::{generic::Generic, Interest, Mode, PostAction};

use crate::{notices::{Gone, Notice, Stay}, state::Lemnis};

const NAME: &CStr = c"org.freedesktop.Notifications";
const PATH: &CStr = c"/org/freedesktop/Notifications";
/// So long is waited for the bus itself when Lemnis starts.
const PATIENCE: Duration = Duration::from_secs(2);
/// Nobody reads more on a card.
const LONGEST: usize = 600;

const INTROSPECT: &str = r#"<!DOCTYPE node PUBLIC "-//freedesktop//DTD D-BUS Object Introspection 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd">
<node><interface name="org.freedesktop.Notifications">
<method name="Notify"><arg type="s" direction="in"/><arg type="u" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="as" direction="in"/><arg type="a{sv}" direction="in"/><arg type="i" direction="in"/><arg type="u" direction="out"/></method>
<method name="CloseNotification"><arg type="u" direction="in"/></method>
<method name="GetCapabilities"><arg type="as" direction="out"/></method>
<method name="GetServerInformation"><arg type="s" direction="out"/><arg type="s" direction="out"/><arg type="s" direction="out"/><arg type="s" direction="out"/></method>
<signal name="NotificationClosed"><arg type="u"/><arg type="u"/></signal>
<signal name="ActionInvoked"><arg type="u"/><arg type="s"/></signal>
</interface></node>"#;

#[repr(C)]
struct SdBus {
    _private: [u8; 0],
}

#[repr(C)]
struct SdMessage {
    _private: [u8; 0],
}

#[repr(C)]
struct SdError {
    name: *const c_char,
    message: *const c_char,
    need_free: c_int,
}

#[link(name = "systemd")]
unsafe extern "C" {
    fn sd_bus_open_system(bus: *mut *mut SdBus) -> c_int;
    fn sd_bus_wait(bus: *mut SdBus, usec: u64) -> c_int;
    fn sd_bus_call(bus: *mut SdBus, m: *mut SdMessage, usec: u64, error: *mut SdError, reply: *mut *mut SdMessage) -> c_int;
    fn sd_bus_message_new_method_call(bus: *mut SdBus, m: *mut *mut SdMessage, to: *const c_char, path: *const c_char, interface: *const c_char, member: *const c_char) -> c_int;
    fn sd_bus_message_append(m: *mut SdMessage, types: *const c_char, ...) -> c_int;
    fn sd_bus_message_set_auto_start(m: *mut SdMessage, on: c_int) -> c_int;
    fn sd_bus_message_get_sender(m: *mut SdMessage) -> *const c_char;
    fn sd_bus_message_get_path(m: *mut SdMessage) -> *const c_char;
    fn sd_bus_message_is_signal(m: *mut SdMessage, interface: *const c_char, member: *const c_char) -> c_int;
    fn sd_bus_open_user(bus: *mut *mut SdBus) -> c_int;
    fn sd_bus_flush_close_unref(bus: *mut SdBus) -> *mut SdBus;
    fn sd_bus_set_method_call_timeout(bus: *mut SdBus, usec: u64) -> c_int;
    fn sd_bus_request_name(bus: *mut SdBus, name: *const c_char, flags: u64) -> c_int;
    fn sd_bus_get_fd(bus: *mut SdBus) -> c_int;
    fn sd_bus_process(bus: *mut SdBus, message: *mut *mut SdMessage) -> c_int;
    fn sd_bus_send(bus: *mut SdBus, message: *mut SdMessage, cookie: *mut u64) -> c_int;
    fn sd_bus_flush(bus: *mut SdBus) -> c_int;
    fn sd_bus_reply_method_error(call: *mut SdMessage, error: *const SdError) -> c_int;

    fn sd_bus_message_unref(m: *mut SdMessage) -> *mut SdMessage;
    fn sd_bus_message_is_method_call(m: *mut SdMessage, interface: *const c_char, member: *const c_char) -> c_int;
    fn sd_bus_message_get_interface(m: *mut SdMessage) -> *const c_char;
    fn sd_bus_message_get_member(m: *mut SdMessage) -> *const c_char;
    fn sd_bus_message_new_method_return(call: *mut SdMessage, reply: *mut *mut SdMessage) -> c_int;
    fn sd_bus_message_new_signal(bus: *mut SdBus, m: *mut *mut SdMessage, path: *const c_char, interface: *const c_char, member: *const c_char) -> c_int;
    fn sd_bus_message_append_basic(m: *mut SdMessage, kind: c_char, value: *const c_void) -> c_int;
    fn sd_bus_message_open_container(m: *mut SdMessage, kind: c_char, contents: *const c_char) -> c_int;
    fn sd_bus_message_close_container(m: *mut SdMessage) -> c_int;
    fn sd_bus_message_read_basic(m: *mut SdMessage, kind: c_char, value: *mut c_void) -> c_int;
    fn sd_bus_message_peek_type(m: *mut SdMessage, kind: *mut c_char, contents: *mut *const c_char) -> c_int;
    fn sd_bus_message_enter_container(m: *mut SdMessage, kind: c_char, contents: *const c_char) -> c_int;
    fn sd_bus_message_exit_container(m: *mut SdMessage) -> c_int;
    fn sd_bus_message_skip(m: *mut SdMessage, types: *const c_char) -> c_int;
}

/// What went wrong, as the system numbers it.
#[derive(Debug)]
pub struct Wrong(c_int);

impl std::fmt::Display for Wrong {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        std::io::Error::from_raw_os_error(-self.0).fmt(f)
    }
}

impl Wrong {
    pub fn invalid() -> Self {
        Self(-libc::EINVAL)
    }
}

fn right(code: c_int) -> Result<c_int, Wrong> {
    if code < 0 { Err(Wrong(code)) } else { Ok(code) }
}

fn words(text: &str) -> CString {
    CString::new(text.replace('\0', "")).unwrap_or_default()
}

/// A message, for as long as it is looked at.
pub struct Message(*mut SdMessage);

impl Drop for Message {
    fn drop(&mut self) {
        // Safety: it was given to us to keep, and nothing read from it is left.
        unsafe { sd_bus_message_unref(self.0) };
    }
}

// Safety, for all of these: the message is whole while `self` is, the library
// checks each type against what is really in it, and the types asked for have
// the size of what they are put in. Texts are copied before anything else.
impl Message {
    pub fn text(&self) -> Result<String, Wrong> {
        self.words(b's')
    }

    pub fn path(&self) -> Result<String, Wrong> {
        self.words(b'o')
    }

    /// The same in a variant.
    pub fn text_inside(&self) -> Result<String, Wrong> {
        self.enter(b'v', c"s")?;
        self.text()
    }

    pub fn path_inside(&self) -> Result<String, Wrong> {
        self.enter(b'v', c"o")?;
        self.path()
    }

    pub fn truth(&self) -> Result<bool, Wrong> {
        let mut value: c_int = 0;
        unsafe { right(sd_bus_message_read_basic(self.0, b'b' as c_char, (&raw mut value).cast()))? };
        Ok(value != 0)
    }

    /// The message's own is closed with it, so this is another for the same.
    pub fn file(&self) -> Result<OwnedFd, Wrong> {
        let mut fd: RawFd = -1;
        unsafe {
            right(sd_bus_message_read_basic(self.0, b'h' as c_char, (&raw mut fd).cast()))?;
            BorrowedFd::borrow_raw(fd).try_clone_to_owned()
        }
        .map_err(|e| Wrong(-e.raw_os_error().unwrap_or(libc::EIO)))
    }

    /// Who sent it, by the name the bus gave them, which nobody can make up;
    /// and about what.
    pub fn from(&self) -> (String, String) {
        let text = |t: *const c_char| {
            if t.is_null() { String::new() } else { unsafe { CStr::from_ptr(t) }.to_string_lossy().into() }
        };
        unsafe { (text(sd_bus_message_get_sender(self.0)), text(sd_bus_message_get_path(self.0))) }
    }

    /// Whether it is that signal. Anyone may send one.
    pub fn says(&self, interface: &str, member: &str) -> bool {
        let (interface, member) = (words(interface), words(member));
        unsafe { sd_bus_message_is_signal(self.0, interface.as_ptr(), member.as_ptr()) > 0 }
    }

    fn words(&self, kind: u8) -> Result<String, Wrong> {
        let mut text: *const c_char = ptr::null();
        unsafe {
            right(sd_bus_message_read_basic(self.0, kind as c_char, (&raw mut text).cast()))?;
            Ok(if text.is_null() { String::new() } else { CStr::from_ptr(text).to_string_lossy().into() })
        }
    }

    pub fn unsigned(&self) -> Result<u32, Wrong> {
        let mut value = 0u32;
        unsafe { right(sd_bus_message_read_basic(self.0, b'u' as c_char, (&raw mut value).cast()))? };
        Ok(value)
    }

    fn signed(&self) -> Result<i32, Wrong> {
        let mut value = 0i32;
        unsafe { right(sd_bus_message_read_basic(self.0, b'i' as c_char, (&raw mut value).cast()))? };
        Ok(value)
    }

    fn byte(&self) -> Result<u8, Wrong> {
        let mut value = 0u8;
        unsafe { right(sd_bus_message_read_basic(self.0, b'y' as c_char, (&raw mut value).cast()))? };
        Ok(value)
    }

    /// Whether there was another one to go into.
    pub fn enter(&self, kind: u8, contents: &CStr) -> Result<bool, Wrong> {
        unsafe { Ok(right(sd_bus_message_enter_container(self.0, kind as c_char, contents.as_ptr()))? > 0) }
    }

    pub fn exit(&self) -> Result<(), Wrong> {
        unsafe { right(sd_bus_message_exit_container(self.0)).map(|_| ()) }
    }

    pub fn skip(&self, types: &CStr) -> Result<(), Wrong> {
        unsafe { right(sd_bus_message_skip(self.0, types.as_ptr())).map(|_| ()) }
    }

    /// The type in the variant that is next.
    pub fn inside(&self) -> Result<u8, Wrong> {
        let (mut kind, mut contents): (c_char, *const c_char) = (0, ptr::null());
        unsafe {
            right(sd_bus_message_peek_type(self.0, &mut kind, &mut contents))?;
            let one = !contents.is_null() && CStr::from_ptr(contents).count_bytes() == 1;
            Ok(if one { *contents as u8 } else { 0 })
        }
    }

    pub fn is(&self, interface: &CStr, member: &CStr) -> bool {
        unsafe { sd_bus_message_is_method_call(self.0, interface.as_ptr(), member.as_ptr()) > 0 }
    }

    fn name(&self) -> String {
        unsafe {
            [sd_bus_message_get_interface(self.0), sd_bus_message_get_member(self.0)]
                .map(|n| if n.is_null() { "?".into() } else { CStr::from_ptr(n).to_string_lossy() })
                .join(".")
        }
    }

    fn add_text(&self, text: &str) -> Result<(), Wrong> {
        let text = words(text);
        unsafe { right(sd_bus_message_append_basic(self.0, b's' as c_char, text.as_ptr().cast())).map(|_| ()) }
    }

    fn add_unsigned(&self, value: u32) -> Result<(), Wrong> {
        unsafe { right(sd_bus_message_append_basic(self.0, b'u' as c_char, (&raw const value).cast())).map(|_| ()) }
    }

    fn add_texts(&self, all: &[&str]) -> Result<(), Wrong> {
        unsafe { right(sd_bus_message_open_container(self.0, b'a' as c_char, c"s".as_ptr()))? };
        for text in all {
            self.add_text(text)?;
        }
        unsafe { right(sd_bus_message_close_container(self.0)).map(|_| ()) }
    }
}

/// The connection; closed with the last thing that holds it.
pub struct Bus(*mut SdBus);

impl Drop for Bus {
    fn drop(&mut self) {
        // Safety: it is ours alone, and not used again.
        unsafe { sd_bus_flush_close_unref(self.0) };
    }
}

// Safety, as above: the connection is whole while `self` is, and all of it is
// used from one thread.
impl Bus {
    fn open() -> Result<Self, Wrong> {
        let mut bus = ptr::null_mut();
        unsafe {
            right(sd_bus_open_user(&mut bus))?;
            let bus = Self(bus);
            right(sd_bus_set_method_call_timeout(bus.0, PATIENCE.as_micros() as u64))?;
            // Never out of the hands of another.
            right(sd_bus_request_name(bus.0, NAME.as_ptr(), 0))?;
            Ok(bus)
        }
    }

    pub fn system() -> Result<Self, Wrong> {
        let mut bus = ptr::null_mut();
        unsafe {
            right(sd_bus_open_system(&mut bus))?;
            Ok(Self(bus))
        }
    }

    /// Ask with words, and wait for the answer.
    pub fn call(&self, to: &str, path: &str, interface: &str, member: &str, with: &[&str]) -> Result<Message, Wrong> {
        let (to, path, interface, member) = (words(to), words(path), words(interface), words(member));
        let (mut m, mut answer) = (ptr::null_mut(), ptr::null_mut());
        unsafe {
            right(sd_bus_message_new_method_call(
                self.0, &mut m, to.as_ptr(), path.as_ptr(), interface.as_ptr(), member.as_ptr(),
            ))?;
            let m = Message(m);
            // Who is not there is not started for this.
            right(sd_bus_message_set_auto_start(m.0, 0))?;
            with.iter().try_for_each(|w| m.add_text(w))?;
            right(sd_bus_call(self.0, m.0, 5_000_000, ptr::null_mut(), &mut answer))?;
        }
        Ok(Message(answer))
    }

    /// Hear the signals that match.
    pub fn watch(&self, rule: &str) -> Result<(), Wrong> {
        let driver = "org.freedesktop.DBus";
        self.call(driver, "/org/freedesktop/DBus", driver, "AddMatch", &[rule]).map(|_| ())
    }

    /// Who has that name now.
    pub fn owner(&self, name: &str) -> Result<String, Wrong> {
        let driver = "org.freedesktop.DBus";
        self.call(driver, "/org/freedesktop/DBus", driver, "GetNameOwner", &[name])?.text()
    }

    /// Lemnis is the one to ask for passwords in that session of the user.
    pub fn register_agent(&self, session: &str, locale: &str, path: &str) -> Result<(), Wrong> {
        let (session, locale, path) = (words(session), words(locale), words(path));
        let (mut m, mut answer) = (ptr::null_mut(), ptr::null_mut());
        unsafe {
            right(sd_bus_message_new_method_call(
                self.0, &mut m, c"org.freedesktop.PolicyKit1".as_ptr(),
                c"/org/freedesktop/PolicyKit1/Authority".as_ptr(),
                c"org.freedesktop.PolicyKit1.Authority".as_ptr(), c"RegisterAuthenticationAgent".as_ptr(),
            ))?;
            let m = Message(m);
            right(sd_bus_message_append(
                m.0, c"(sa{sv})ss".as_ptr(), c"unix-session".as_ptr(), 1 as c_int,
                c"session-id".as_ptr(), c"s".as_ptr(), session.as_ptr(), locale.as_ptr(), path.as_ptr(),
            ))?;
            right(sd_bus_call(self.0, m.0, 25_000_000, ptr::null_mut(), &mut answer))?;
        }
        drop(Message(answer));
        Ok(())
    }

    pub fn flush(&self) {
        unsafe { sd_bus_flush(self.0) };
    }

    /// Until there is more.
    pub fn wait(&self) -> Result<(), Wrong> {
        self.wait_for(None)
    }

    pub fn wait_for(&self, time: Option<Duration>) -> Result<(), Wrong> {
        let time = time.map_or(u64::MAX, |t| t.as_micros() as u64);
        match unsafe { right(sd_bus_wait(self.0, time)) } {
            Err(Wrong(e)) if e == -libc::EINTR => Ok(()),
            other => other.map(|_| ()),
        }
    }

    /// The next one to be answered. None: that was all for now.
    pub fn next(&self) -> Result<Option<Message>, Wrong> {
        loop {
            let mut message = ptr::null_mut();
            let more = unsafe { right(sd_bus_process(self.0, &mut message))? };
            if !message.is_null() {
                return Ok(Some(Message(message)));
            }
            if more == 0 {
                return Ok(None);
            }
        }
    }

    fn signal(&self, member: &CStr, fill: impl FnOnce(&Message) -> Result<(), Wrong>) {
        let mut m = ptr::null_mut();
        let sent = unsafe {
            right(sd_bus_message_new_signal(self.0, &mut m, PATH.as_ptr(), NAME.as_ptr(), member.as_ptr()))
                .map(|_| Message(m))
                .and_then(|m| fill(&m).and_then(|_| right(sd_bus_send(self.0, m.0, ptr::null_mut()))))
                .and_then(|_| right(sd_bus_flush(self.0)))
        };
        if let Err(e) = sent {
            tracing::debug!("an app was not told: {e}");
        }
    }

    pub fn closed(&self, id: u32, why: u32) {
        self.signal(c"NotificationClosed", |m| m.add_unsigned(id).and_then(|_| m.add_unsigned(why)));
    }

    pub fn chosen(&self, id: u32, key: &str) {
        self.signal(c"ActionInvoked", |m| m.add_unsigned(id).and_then(|_| m.add_text(key)));
    }

    pub fn answer(&self, call: &Message, fill: impl FnOnce(&Message) -> Result<(), Wrong>) -> Result<(), Wrong> {
        let mut m = ptr::null_mut();
        unsafe {
            right(sd_bus_message_new_method_return(call.0, &mut m))?;
            let m = Message(m);
            fill(&m)?;
            right(sd_bus_send(self.0, m.0, ptr::null_mut())).map(|_| ())
        }
    }

    pub fn refuse(&self, call: &Message, name: &CStr, message: &CStr) {
        let error = SdError { name: name.as_ptr(), message: message.as_ptr(), need_free: 0 };
        // One that is no call, or wants no answer, gets none.
        unsafe { sd_bus_reply_method_error(call.0, &error) };
    }
}

pub fn listen(state: &mut Lemnis) -> Result<(), Box<dyn std::error::Error>> {
    let bus = match Bus::open() {
        Ok(bus) => bus,
        Err(e) => {
            tracing::warn!("apps cannot notify: {e}");
            return Ok(());
        }
    };
    // Safety: the bus is open, and the copy is our own to close.
    let fd: OwnedFd = unsafe {
        let fd = right(sd_bus_get_fd(bus.0)).map_err(|e| e.to_string())?;
        BorrowedFd::borrow_raw(fd).try_clone_to_owned()?
    };
    state.bus = Some(bus);
    // What came while the name was asked for is not on the socket any more.
    state.hear();
    state.handle.insert_source(Generic::new(fd, Interest::READ, Mode::Level), |_, _, state| {
        state.hear();
        Ok(if state.bus.is_some() { PostAction::Continue } else { PostAction::Remove })
    })?;
    Ok(())
}

impl Lemnis {
    fn hear(&mut self) {
        while let Some(bus) = &self.bus {
            match bus.next() {
                Ok(Some(call)) => self.hear_one(&call),
                Ok(None) => {
                    // Safety: as for the rest of the bus.
                    unsafe { sd_bus_flush(bus.0) };
                    break;
                }
                Err(e) => {
                    tracing::warn!("the session bus is gone: {e}");
                    self.bus = None;
                }
            }
        }
    }

    fn hear_one(&mut self, call: &Message) {
        let answered = if call.is(NAME, c"Notify") {
            read(call).map(|notice| self.notify(notice)).and_then(|id| self.reply(call, |m| m.add_unsigned(id)))
        } else if call.is(NAME, c"CloseNotification") {
            call.unsigned().and_then(|id| {
                self.dismiss(id, Gone::Closed);
                self.reply(call, |_| Ok(()))
            })
        } else if call.is(NAME, c"GetCapabilities") {
            self.reply(call, |m| m.add_texts(&["body", "actions"]))
        } else if call.is(NAME, c"GetServerInformation") {
            self.reply(call, |m| {
                ["Lemnis", "Lemnis", env!("CARGO_PKG_VERSION"), "1.2"].iter().try_for_each(|t| m.add_text(t))
            })
        } else if call.is(c"org.freedesktop.DBus.Introspectable", c"Introspect") {
            self.reply(call, |m| m.add_text(INTROSPECT))
        } else {
            tracing::debug!("not for us: {}", call.name());
            if let Some(bus) = &self.bus {
                bus.refuse(call, c"org.freedesktop.DBus.Error.UnknownMethod", c"There is no such method");
            }
            Ok(())
        };
        if let (Err(e), Some(bus)) = (answered, &self.bus) {
            tracing::debug!("{} was not understood: {e}", call.name());
            bus.refuse(call, c"org.freedesktop.DBus.Error.InvalidArgs", c"Not understood");
        }
    }

    fn reply(&self, call: &Message, fill: impl FnOnce(&Message) -> Result<(), Wrong>) -> Result<(), Wrong> {
        self.bus.as_ref().map_or(Ok(()), |bus| bus.answer(call, fill))
    }
}

/// Only so much of it, and nothing that is not a letter but for new lines.
fn tidy(text: &str, lines: bool) -> String {
    let keep = |c: char| if c.is_control() && !(lines && c == '\n') { ' ' } else { c };
    text.chars().take(LONGEST).map(keep).collect::<String>().trim().into()
}

/// Notify(app, replaces, icon, title, body, actions, hints, time)
fn read(m: &Message) -> Result<Notice, Wrong> {
    let (app, id) = (m.text()?, m.unsigned()?);
    let icon = m.text()?;
    let (title, body) = (m.text()?, m.text()?);

    let mut words = Vec::new();
    m.enter(b'a', c"s")?;
    loop {
        let mut text: *const c_char = ptr::null();
        // Safety: as for `Message::text`.
        let there = unsafe { right(sd_bus_message_read_basic(m.0, b's' as c_char, (&raw mut text).cast()))? };
        if there == 0 {
            break;
        }
        // Safety: there was one, so it is a text.
        words.push(unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned());
    }
    m.exit()?;

    let (mut urgency, mut desktop, mut keep) = (1, String::new(), true);
    m.enter(b'a', c"{sv}")?;
    while m.enter(b'e', c"sv")? {
        match (m.text()?.as_str(), m.inside()?) {
            ("urgency", b'y') => {
                m.enter(b'v', c"y")?;
                urgency = m.byte()?;
                m.exit()?;
            }
            ("desktop-entry", b's') => {
                m.enter(b'v', c"s")?;
                desktop = m.text()?;
                m.exit()?;
            }
            ("transient", b'b') => {
                m.enter(b'v', c"b")?;
                keep = !m.truth()?;
                m.exit()?;
            }
            _ => m.skip(c"v")?,
        }
        m.exit()?;
    }
    m.exit()?;
    let time = m.signed()?;

    let mut buttons: Vec<(String, String)> =
        words.chunks_exact(2).map(|w| (w[0].clone(), tidy(&w[1], false))).collect();
    let main = buttons.iter().any(|(key, _)| key == "default");
    buttons.retain(|(key, words)| key != "default" && !words.is_empty());
    buttons.truncate(lemnis_pixels::notice::BUTTONS);
    let (app, title) = (tidy(&app, false), tidy(&title, false));
    Ok(Notice {
        id,
        names: [desktop.trim_end_matches(".desktop").into(), app.clone(), icon].into(),
        app: if app.is_empty() { "Notice".into() } else { app },
        title,
        body: tidy(&body, true),
        buttons,
        main,
        urgent: urgency == 2,
        stay: match time {
            0 => Stay::Always,
            t if t > 0 => Stay::For(Duration::from_millis(t as u64)),
            _ => Stay::Usual,
        },
        file: None,
        keep,
    })
}
