//! The session bus, where apps say what they want the user to know:
//! org.freedesktop.Notifications. Spoken with the client in libsystemd, which
//! is loaded for the seat anyway, on the desktop's own loop.

use std::{
    ffi::CStr,
    os::fd::OwnedFd,
    time::Duration,
};

pub use lemnis_bus::{Bus, Message, Wrong};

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

pub fn listen(state: &mut Lemnis) -> Result<(), Box<dyn std::error::Error>> {
    let bus = match Bus::session(Some(NAME.to_str().unwrap_or_default()), PATIENCE) {
        Ok(bus) => bus,
        Err(e) => {
            tracing::warn!("apps cannot notify: {e}");
            return Ok(());
        }
    };
    let fd: OwnedFd = bus.fd().map_err(|e| e.to_string())?;
    state.bus = Some(bus);
    // What came while the name was asked for is not on the socket any more.
    state.hear();
    state.handle.insert_source(Generic::new(fd, Interest::READ, Mode::Level), |_, _, state| {
        state.hear();
        Ok(if state.bus.is_some() { PostAction::Continue } else { PostAction::Remove })
    })?;
    Ok(())
}

/// What the user did to a notice, said to its app.
pub fn closed(bus: &Bus, id: u32, why: u32) {
    bus.signal(PATH, NAME, c"NotificationClosed", |m| m.add_unsigned(id).and_then(|_| m.add_unsigned(why)));
}

pub fn chosen(bus: &Bus, id: u32, key: &str) {
    bus.signal(PATH, NAME, c"ActionInvoked", |m| m.add_unsigned(id).and_then(|_| m.add_text(key)));
}

impl Lemnis {
    fn hear(&mut self) {
        while let Some(bus) = &self.bus {
            match bus.next() {
                Ok(Some(call)) => self.hear_one(&call),
                Ok(None) => {
                    bus.flush();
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
    while let Some(text) = m.next_text()? {
        words.push(text);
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
