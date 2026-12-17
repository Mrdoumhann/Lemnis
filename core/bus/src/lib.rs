//! The bus apps speak on, through the client in libsystemd, which is there
//! wherever systemd is.

use std::{
    ffi::{c_char, c_int, c_void, CStr, CString},
    os::fd::{BorrowedFd, OwnedFd, RawFd},
    ptr,
    time::Duration,
};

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
    fn sd_bus_message_ref(m: *mut SdMessage) -> *mut SdMessage;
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
    fn sd_bus_message_read_array(m: *mut SdMessage, kind: c_char, at: *mut *const c_void, size: *mut usize) -> c_int;
}

/// What went wrong, as the system numbers it.
#[derive(Debug)]
pub struct Wrong(pub c_int);

impl std::fmt::Display for Wrong {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        std::io::Error::from_raw_os_error(-self.0).fmt(f)
    }
}

impl std::error::Error for Wrong {}

impl Wrong {
    pub fn invalid() -> Self {
        Self(-libc::EINVAL)
    }
}

pub fn right(code: c_int) -> Result<c_int, Wrong> {
    if code < 0 { Err(Wrong(code)) } else { Ok(code) }
}

pub fn words(text: &str) -> CString {
    CString::new(text.replace('\0', "")).unwrap_or_default()
}

/// A message, for as long as it is looked at.
pub struct Message(*mut SdMessage);

// One message is used by one thread at a time, as the library allows.
unsafe impl Send for Message {}

impl Clone for Message {
    fn clone(&self) -> Self {
        // Safety: one more holds it, and lets go of it when dropped.
        unsafe { sd_bus_message_ref(self.0) };
        Self(self.0)
    }
}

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

    pub fn signed(&self) -> Result<i32, Wrong> {
        let mut value = 0i32;
        unsafe { right(sd_bus_message_read_basic(self.0, b'i' as c_char, (&raw mut value).cast()))? };
        Ok(value)
    }

    pub fn byte(&self) -> Result<u8, Wrong> {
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

    pub fn name(&self) -> String {
        unsafe {
            [sd_bus_message_get_interface(self.0), sd_bus_message_get_member(self.0)]
                .map(|n| if n.is_null() { "?".into() } else { CStr::from_ptr(n).to_string_lossy() })
                .join(".")
        }
    }

    pub fn add_text(&self, text: &str) -> Result<(), Wrong> {
        let text = words(text);
        unsafe { right(sd_bus_message_append_basic(self.0, b's' as c_char, text.as_ptr().cast())).map(|_| ()) }
    }

    pub fn add_unsigned(&self, value: u32) -> Result<(), Wrong> {
        unsafe { right(sd_bus_message_append_basic(self.0, b'u' as c_char, (&raw const value).cast())).map(|_| ()) }
    }

    /// Bytes, as of a path.
    pub fn bytes(&self) -> Result<Vec<u8>, Wrong> {
        let (mut at, mut size): (*const c_void, usize) = (ptr::null(), 0);
        unsafe {
            right(sd_bus_message_read_array(self.0, b'y' as c_char, &mut at, &mut size))?;
            Ok(if at.is_null() { Vec::new() } else { std::slice::from_raw_parts(at.cast::<u8>(), size).to_vec() })
        }
    }

    /// The next text in an array, if there is another.
    pub fn next_text(&self) -> Result<Option<String>, Wrong> {
        let mut text: *const c_char = ptr::null();
        unsafe {
            if right(sd_bus_message_read_basic(self.0, b's' as c_char, (&raw mut text).cast()))? == 0 {
                return Ok(None);
            }
            Ok(Some(CStr::from_ptr(text).to_string_lossy().into_owned()))
        }
    }

    pub fn open(&self, kind: u8, contents: &CStr) -> Result<(), Wrong> {
        unsafe { right(sd_bus_message_open_container(self.0, kind as c_char, contents.as_ptr())).map(|_| ()) }
    }

    pub fn close(&self) -> Result<(), Wrong> {
        unsafe { right(sd_bus_message_close_container(self.0)).map(|_| ()) }
    }

    pub fn add_signed(&self, value: i32) -> Result<(), Wrong> {
        unsafe { right(sd_bus_message_append_basic(self.0, b'i' as c_char, (&raw const value).cast())).map(|_| ()) }
    }

    pub fn add_truth(&self, value: bool) -> Result<(), Wrong> {
        let value = value as c_int;
        unsafe { right(sd_bus_message_append_basic(self.0, b'b' as c_char, (&raw const value).cast())).map(|_| ()) }
    }

    pub fn add_path(&self, path: &str) -> Result<(), Wrong> {
        let path = words(path);
        unsafe { right(sd_bus_message_append_basic(self.0, b'o' as c_char, path.as_ptr().cast())).map(|_| ()) }
    }

    pub fn add_texts(&self, all: &[&str]) -> Result<(), Wrong> {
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
    /// The session's, with a name of its own if one is given: a name that is
    /// never taken from it, nor given to another while it has it.
    pub fn session(name: Option<&str>, patience: Duration) -> Result<Self, Wrong> {
        let mut bus = ptr::null_mut();
        unsafe {
            right(sd_bus_open_user(&mut bus))?;
            let bus = Self(bus);
            right(sd_bus_set_method_call_timeout(bus.0, patience.as_micros() as u64))?;
            if let Some(name) = name {
                right(sd_bus_request_name(bus.0, words(name).as_ptr(), 0))?;
            }
            Ok(bus)
        }
    }

    /// Another name, if nobody has it.
    pub fn request(&self, name: &str) -> Result<(), Wrong> {
        unsafe { right(sd_bus_request_name(self.0, words(name).as_ptr(), 0)).map(|_| ()) }
    }

    /// Where to wait for more.
    pub fn fd(&self) -> Result<std::os::fd::OwnedFd, Wrong> {
        unsafe {
            let fd = right(sd_bus_get_fd(self.0))?;
            BorrowedFd::borrow_raw(fd).try_clone_to_owned().map_err(|e| Wrong(-e.raw_os_error().unwrap_or(libc::EIO)))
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

    /// Ask with what `fill` puts in, and wait for the answer.
    pub fn ask(&self, to: &str, path: &str, interface: &str, member: &str,
        fill: impl FnOnce(&Message) -> Result<(), Wrong>) -> Result<Message, Wrong> {
        let (to, path, interface, member) = (words(to), words(path), words(interface), words(member));
        let (mut m, mut answer) = (ptr::null_mut(), ptr::null_mut());
        unsafe {
            right(sd_bus_message_new_method_call(
                self.0, &mut m, to.as_ptr(), path.as_ptr(), interface.as_ptr(), member.as_ptr(),
            ))?;
            let m = Message(m);
            right(sd_bus_message_set_auto_start(m.0, 0))?;
            fill(&m)?;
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

    pub fn signal(&self, path: &CStr, interface: &CStr, member: &CStr, fill: impl FnOnce(&Message) -> Result<(), Wrong>) {
        let mut m = ptr::null_mut();
        let sent = unsafe {
            right(sd_bus_message_new_signal(self.0, &mut m, path.as_ptr(), interface.as_ptr(), member.as_ptr()))
                .map(|_| Message(m))
                .and_then(|m| fill(&m).and_then(|_| right(sd_bus_send(self.0, m.0, ptr::null_mut()))))
                .and_then(|_| right(sd_bus_flush(self.0)))
        };
        if let Err(e) = sent {
            eprintln!("an app was not told: {e}");
        }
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

