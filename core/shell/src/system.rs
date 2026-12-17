//! What the rest of the computer says, over the system bus: that the session
//! is to be locked, that the computer goes to sleep, and what network there
//! is. Listened to on a thread of its own, so that nothing waits for it.

use std::{os::fd::OwnedFd, time::Duration};

use smithay::reexports::calloop::channel::{self, Sender};

use crate::{bus::{Bus, Message, Wrong}, state::Lemnis};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Network {
    pub kind: Kind,
    /// What the user calls it, as the name of a Wi-Fi.
    pub name: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Kind {
    #[default]
    None,
    Wireless,
    Wired,
}

enum Heard {
    /// None: there is nobody to ask.
    Network(Option<Network>),
    Lock,
    Unlock,
    Sleep,
    Woke,
    /// For as long as it is held, the computer waits before it sleeps.
    Hold(OwnedFd),
}

const LOGIN: &str = "org.freedesktop.login1";
const LOGIN_PATH: &str = "/org/freedesktop/login1";
const MANAGER: &str = "org.freedesktop.login1.Manager";
const SESSION: &str = "org.freedesktop.login1.Session";
const NETWORK: &str = "org.freedesktop.NetworkManager";
const NETWORK_PATH: &str = "/org/freedesktop/NetworkManager";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
/// Until the lock is on the screen, and not the canvas.
const DRAWN: Duration = Duration::from_millis(400);

pub fn listen(state: &mut Lemnis) -> Result<(), Box<dyn std::error::Error>> {
    let (tell, told) = channel::channel();
    state.handle.insert_source(told, |event, _, state| {
        if let channel::Event::Msg(heard) = event {
            state.hear_system(heard);
        }
    })?;
    std::thread::Builder::new().name("system".into()).spawn(move || {
        if let Err(e) = follow(&tell) {
            tracing::warn!("the system is not listened to any more: {e}");
            let _ = tell.send(Heard::Network(None));
        }
    })?;
    Ok(())
}

impl Lemnis {
    fn hear_system(&mut self, heard: Heard) {
        match heard {
            Heard::Network(network) => {
                self.ui.network = network;
                self.dirty = true;
            }
            Heard::Lock => {
                self.lock();
            }
            Heard::Unlock => self.unlock(),
            Heard::Hold(hold) => self.hold = Some(hold),
            // What was typed in the moment before, or as it woke, is not the
            // beginning of a password.
            Heard::Sleep | Heard::Woke if self.locked() => {
                self.forget_typed();
                if matches!(heard, Heard::Sleep) {
                    let hold = self.hold.take();
                    self.after(DRAWN, move |_| drop(hold));
                }
            }
            Heard::Woke => {}
            Heard::Sleep => {
                self.lock();
                self.forget_typed();
                let hold = self.hold.take();
                self.after(DRAWN, move |_| drop(hold));
            }
        }
    }
}

fn follow(tell: &Sender<Heard>) -> Result<(), Wrong> {
    let bus = Bus::system()?;
    let session = std::env::var("XDG_SESSION_ID").ok().and_then(|id| {
        let answer = bus.call(LOGIN, LOGIN_PATH, MANAGER, "GetSession", &[&id]);
        answer.and_then(|m| m.path()).inspect_err(|e| tracing::warn!("no session by that name: {e}")).ok()
    });
    if let Some(session) = &session {
        bus.watch(&format!("type='signal',sender='{LOGIN}',interface='{SESSION}',path='{session}'"))?;
    }
    bus.watch(&format!("type='signal',sender='{LOGIN}',interface='{MANAGER}',member='PrepareForSleep'"))?;
    bus.watch(&format!("type='signal',sender='{NETWORK}',interface='{PROPERTIES}',path='{NETWORK_PATH}'"))?;
    // Any user of the computer can send a signal straight to Lemnis, whatever
    // is watched for; only what the keeper of the sessions says counts.
    let true_word = |m: &Message, about: Option<&str>| {
        let (sender, path) = m.from();
        let keeper = bus.owner(LOGIN);
        let so = !sender.is_empty() && keeper.is_ok_and(|k| k == sender) && about == Some(path.as_str());
        if !so {
            tracing::warn!("{sender} said to be the system, about {path}");
        }
        so
    };
    let hold = || match bus.call(LOGIN, LOGIN_PATH, MANAGER, "Inhibit",
        &["sleep", "Lemnis", "The screen is locked first", "delay"]).and_then(|m| m.file()) {
        Ok(hold) => drop(tell.send(Heard::Hold(hold))),
        Err(e) => tracing::warn!("the computer will not wait for the lock before it sleeps: {e}"),
    };
    hold();
    let mut network = None;
    let mut again = true;
    loop {
        while let Some(m) = bus.next()? {
            let (lock, unlock) = (m.says(SESSION, "Lock"), m.says(SESSION, "Unlock"));
            if lock || unlock {
                if true_word(&m, session.as_deref()) {
                    let _ = tell.send(if lock { Heard::Lock } else { Heard::Unlock });
                }
            } else if m.says(MANAGER, "PrepareForSleep") {
                if !true_word(&m, Some(LOGIN_PATH)) {
                    continue;
                }
                match m.truth()? {
                    true => drop(tell.send(Heard::Sleep)),
                    false => {
                        hold();
                        let _ = tell.send(Heard::Woke);
                    }
                }
            } else if m.says(PROPERTIES, "PropertiesChanged") {
                again = true;
            }
        }
        if std::mem::take(&mut again) {
            let now = network_now(&bus);
            if now != network {
                network = now.clone();
                let _ = tell.send(Heard::Network(now));
            }
            // What came while that was asked for.
            continue;
        }
        bus.wait()?;
    }
}

fn network_now(bus: &Bus) -> Option<Network> {
    let get = |path: &str, interface: &str, name: &str| -> Result<Message, Wrong> {
        bus.call(NETWORK, path, PROPERTIES, "Get", &[interface, name])
    };
    let kind = get(NETWORK_PATH, NETWORK, "PrimaryConnectionType").and_then(|m| m.text_inside()).ok()?;
    let kind = match kind.as_str() {
        "" => return Some(Network::default()),
        "802-11-wireless" => Kind::Wireless,
        _ => Kind::Wired,
    };
    let name = get(NETWORK_PATH, NETWORK, "PrimaryConnection")
        .and_then(|m| m.path_inside())
        .and_then(|path| get(&path, "org.freedesktop.NetworkManager.Connection.Active", "Id"))
        .and_then(|m| m.text_inside())
        .unwrap_or_default();
    Some(Network { kind, name })
}
