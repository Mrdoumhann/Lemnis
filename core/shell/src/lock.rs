//! The screen locked: nothing of the canvas is drawn and no app hears of the
//! mouse or the keyboard, until the password is typed. If Lemnis itself should
//! end meanwhile, so does the session, and the login screen is next.

use lemnis_pixels::{lock, UNIT};
use smithay::{
    backend::renderer::gles::GlesError,
    input::{
        keyboard::{keysyms as key, Keysym},
        pointer::{CursorIcon, CursorImageStatus, MotionEvent},
    },
    reexports::calloop::channel::{self, Sender},
    utils::SERIAL_COUNTER,
};

use crate::{auth::{self, Secret}, clock, state::Lemnis, ui::Drawn};

#[derive(Debug, Clone, Copy)]
pub enum Key {
    Letter(char),
    Back,
    Clear,
    Escape,
    Enter,
}

impl Key {
    pub fn from(sym: Keysym, ctrl: bool) -> Option<Self> {
        Some(match sym.raw() {
            key::KEY_Return | key::KEY_KP_Enter => Self::Enter,
            key::KEY_Escape => Self::Escape,
            key::KEY_BackSpace if ctrl => Self::Clear,
            key::KEY_BackSpace => Self::Back,
            _ if ctrl => return None,
            _ => Self::Letter(sym.key_char().filter(|c| !c.is_control())?),
        })
    }
}

#[derive(PartialEq)]
struct Is {
    theme: &'static lemnis_pixels::Theme,
    scale: f64,
    at: (i32, i32),
    time: (String, String),
    typed: usize,
    checking: bool,
    about: String,
}

pub struct Lock {
    user: String,
    secret: Secret,
    checking: bool,
    about: String,
    answer: Sender<(u32, Result<(), String>)>,
    /// Which of the passwords is being checked.
    attempt: u32,
    drawn: Option<(Is, Drawn)>,
}

impl Lock {
    pub fn drawn(&self) -> Option<&Drawn> {
        self.drawn.as_ref().map(|(_, drawn)| drawn)
    }

    /// For those who ask: not what was typed, nor how much.
    pub fn describe(&self) -> serde_json::Value {
        serde_json::json!({"checking": self.checking, "about": self.about})
    }
}

impl Lemnis {
    /// Whether it is locked now. Not without a way to open it again.
    pub fn lock(&mut self) -> bool {
        if self.lock.is_some() {
            return true;
        }
        let (Some(_), Some(user)) = (auth::rules(), auth::user()) else {
            tracing::error!("not locked: there are no rules for a password");
            return false;
        };
        // In a window, the desktop around is what is locked.
        if self.backend.windowed() {
            return false;
        }
        let (answer, answered) = channel::channel();
        let set = self.handle.insert_source(answered, |event, _, state| {
            if let channel::Event::Msg((attempt, answer)) = event {
                state.answered(attempt, answer);
            }
        });
        if let Err(e) = set {
            tracing::error!("not locked: {e}");
            return false;
        }
        self.let_go();
        self.lock = Some(Lock {
            user: user.to_string_lossy().into(),
            secret: Secret::default(),
            checking: false,
            about: String::new(),
            attempt: self.attempts,
            answer,
            drawn: None,
        });
        // After the lock: what hears of this does not take them back.
        let serial = SERIAL_COUNTER.next_serial();
        let time = self.start.elapsed().as_millis() as u32;
        if let Some(keyboard) = self.seat.get_keyboard() {
            keyboard.unset_grab(self);
            keyboard.set_focus(self, None, serial);
        }
        if let Some(pointer) = self.seat.get_pointer() {
            pointer.unset_grab(self, serial, time);
            let event = MotionEvent { location: pointer.current_location(), serial, time };
            pointer.motion(self, None, &event);
            pointer.frame(self);
        }
        self.dnd_icon = None;
        self.show_cursor(CursorImageStatus::Named(CursorIcon::Default));
        self.dirty = true;
        tracing::info!("locked");
        true
    }

    /// The only ways here: the right password, and the system's own word.
    pub fn unlock(&mut self) {
        if self.lock.take().is_none() {
            return;
        }
        tracing::info!("unlocked");
        let surface = self.focused.as_ref().and_then(|w| w.toplevel()).map(|t| t.wl_surface().clone());
        if let Some(keyboard) = self.seat.get_keyboard() {
            keyboard.set_focus(self, surface, SERIAL_COUNTER.next_serial());
        }
        self.dirty = true;
        self.refresh_pointer();
    }

    /// Nothing typed, and nothing said of what was.
    pub fn forget_typed(&mut self) {
        if let Some(lock) = self.lock.as_mut() {
            lock.secret.clear();
            lock.about.clear();
            self.dirty = true;
        }
    }

    pub fn type_in_lock(&mut self, typed: Key) {
        let Some(lock) = self.lock.as_mut().filter(|l| !l.checking) else { return };
        self.dirty = true;
        match typed {
            Key::Letter(c) => lock.secret.push(c),
            Key::Back => lock.secret.pop(),
            Key::Clear | Key::Escape => lock.secret.clear(),
            Key::Enter => {
                lock.checking = true;
                lock.about.clear();
                let secret = std::mem::take(&mut lock.secret);
                self.attempts = self.attempts.wrapping_add(1);
                lock.attempt = self.attempts;
                let (answer, attempt) = (lock.answer.clone(), lock.attempt);
                let asked = std::thread::Builder::new().spawn(move || {
                    let said = std::panic::catch_unwind(|| auth::is_right(secret));
                    let said = said.unwrap_or_else(|_| Err("It could not be checked".into()));
                    let _ = answer.send((attempt, said));
                });
                if let Err(e) = asked {
                    lock.checking = false;
                    lock.about = e.to_string();
                }
            }
        }
    }

    fn answered(&mut self, attempt: u32, answer: Result<(), String>) {
        // An answer may come after the lock it was for.
        let Some(lock) = self.lock.as_mut().filter(|l| l.checking && l.attempt == attempt) else { return };
        match answer {
            Ok(()) => self.unlock(),
            Err(about) => {
                lock.checking = false;
                lock.about = about;
                self.dirty = true;
            }
        }
    }

    pub fn update_lock(&mut self) -> Result<(), GlesError> {
        let (scale, area) = (self.scale(), self.area());
        let capitals = self.seat.get_keyboard().is_some_and(|k| k.modifier_state().caps_lock);
        let Some(lock) = &mut self.lock else { return Ok(()) };
        let middle = |whole: f64, size: i32| ((whole / UNIT as f64) as i32 - size) / 2;
        let is = Is {
            theme: self.theme,
            scale,
            at: (middle(area.width, lock::SIZE.0), middle(area.height, lock::SIZE.1)),
            time: clock::now(self.settings.get("clock") == "12"),
            typed: lock.secret.letters(),
            checking: lock.checking,
            about: if capitals { "Caps Lock is on".into() } else { lock.about.clone() },
        };
        if lock.drawn.as_ref().is_some_and(|(was, _)| *was == is) {
            return Ok(());
        }
        let sheet = lemnis_pixels::at_density(UNIT as f64 * scale, || lock::draw(self.theme, &lock::Look {
            time: &is.time.0,
            date: &is.time.1,
            user: &lock.user,
            typed: is.typed,
            checking: is.checking,
            about: &is.about,
        }));
        let drawn = Drawn::new(&sheet, is.at, scale, &mut self.scene.words, self.backend.renderer())?;
        lock.drawn = Some((is, drawn));
        Ok(())
    }
}
