//! Something wants to do what only an administrator may, such as installing a
//! program: polkit asks Lemnis, Lemnis asks the user. The password goes to
//! polkit's own helper, which alone decides and tells polkit.

use std::{
    collections::VecDeque,
    ffi::CStr,
    io::{BufRead, BufReader, Read, Write},
    os::{fd::{FromRawFd, IntoRawFd}, unix::net::UnixStream},
    process::{Command, Stdio},
    sync::mpsc,
    time::Duration,
};

use lemnis_pixels::{ask, UNIT};
use smithay::{
    backend::renderer::gles::GlesError,
    reexports::calloop::channel::{self, Sender},
};

use crate::{
    auth::{self, Secret},
    bus::{Bus, Message, Wrong},
    lock::Key,
    state::Lemnis,
    ui::Drawn,
};

const POLKIT: &str = "org.freedesktop.PolicyKit1";
const AGENT: &CStr = c"org.freedesktop.PolicyKit1.AuthenticationAgent";
const PATH: &str = "/org/lemnis/Agent";
const CANCELLED: &CStr = c"org.freedesktop.PolicyKit1.Error.Cancelled";
const FAILED: &CStr = c"org.freedesktop.PolicyKit1.Error.Failed";
const HELPER: &str = "/run/polkit/agent-helper.socket";
const HELPERS: [&str; 2] = ["/usr/lib/polkit-1/polkit-agent-helper-1", "/usr/libexec/polkit-agent-helper-1"];
const TRIES: u32 = 3;

enum Heard {
    Asked { id: u32, wanted: String, user: String },
    Wrong(u32, String),
    Done(u32),
}

/// What the user says to the one by that number. None: no.
pub type Answer = (u32, Option<Secret>);

struct Job {
    id: u32,
    call: Message,
    cookie: String,
    wanted: String,
    user: String,
    tries: u32,
}

#[derive(PartialEq)]
struct Is {
    theme: &'static lemnis_pixels::Theme,
    scale: f64,
    at: (i32, i32),
    typed: usize,
    checking: bool,
    wrong: String,
}

pub struct Asked {
    id: u32,
    wanted: String,
    user: String,
    secret: Secret,
    checking: bool,
    wrong: String,
    drawn: Option<(Is, Drawn)>,
}

impl Asked {
    pub fn drawn(&self) -> Option<&Drawn> {
        self.drawn.as_ref().map(|(_, drawn)| drawn)
    }

    pub fn describe(&self) -> serde_json::Value {
        serde_json::json!({"wanted": self.wanted, "user": self.user, "checking": self.checking, "wrong": self.wrong})
    }
}

pub fn listen(state: &mut Lemnis) -> Result<(), Box<dyn std::error::Error>> {
    let Ok(session) = std::env::var("XDG_SESSION_ID") else {
        tracing::warn!("not in a session: nobody is asked for a password");
        return Ok(());
    };
    let (tell, told) = channel::channel();
    let (answers, answered) = mpsc::channel();
    state.handle.insert_source(told, |event, _, state| {
        if let channel::Event::Msg(heard) = event {
            state.hear_agent(heard);
        }
    })?;
    state.agent = Some(answers);
    std::thread::Builder::new().name("agent".into()).spawn(move || {
        if let Err(e) = follow(&session, &tell, &answered) {
            tracing::warn!("nobody is asked for a password: {e}");
        }
    })?;
    Ok(())
}

impl Lemnis {
    fn hear_agent(&mut self, heard: Heard) {
        self.dirty = true;
        match heard {
            Heard::Asked { id, wanted, user } => {
                self.close_ui();
                self.asked = Some(Asked {
                    id, wanted, user, secret: Secret::default(), checking: false, wrong: String::new(), drawn: None,
                });
            }
            Heard::Wrong(id, wrong) => {
                if let Some(asked) = self.asked.as_mut().filter(|a| a.id == id) {
                    asked.checking = false;
                    asked.wrong = wrong;
                }
            }
            Heard::Done(id) => {
                self.asked.take_if(|a| a.id == id);
            }
        }
        self.refresh_pointer();
    }

    pub fn type_in_asked(&mut self, typed: Key) {
        let Some(asked) = self.asked.as_mut() else { return };
        self.dirty = true;
        let no = matches!(typed, Key::Escape) && (asked.checking || asked.secret.letters() == 0);
        let said = match typed {
            _ if no => None,
            _ if asked.checking => return,
            Key::Letter(c) => return asked.secret.push(c),
            Key::Back => return asked.secret.pop(),
            Key::Clear | Key::Escape => return asked.secret.clear(),
            Key::Enter => {
                asked.checking = true;
                asked.wrong.clear();
                Some(std::mem::take(&mut asked.secret))
            }
        };
        let id = asked.id;
        let sent = self.agent.as_ref().is_some_and(|a| a.send((id, said)).is_ok());
        if no || !sent {
            self.asked = None;
            self.refresh_pointer();
        }
    }

    pub fn update_asked(&mut self) -> Result<(), GlesError> {
        let (scale, area) = (self.scale(), self.area());
        let capitals = self.seat.get_keyboard().is_some_and(|k| k.modifier_state().caps_lock);
        let Some(asked) = &mut self.asked else { return Ok(()) };
        let middle = |whole: f64, size: i32| ((whole / UNIT as f64) as i32 - size) / 2;
        let is = Is {
            theme: self.theme,
            scale,
            at: (middle(area.width, ask::SIZE.0), middle(area.height, ask::SIZE.1)),
            typed: asked.secret.letters(),
            checking: asked.checking,
            wrong: if capitals { "Caps Lock is on".into() } else { asked.wrong.clone() },
        };
        if asked.drawn.as_ref().is_some_and(|(was, _)| *was == is) {
            return Ok(());
        }
        let lines = lines(&asked.wanted, (ask::LINE / 6) as usize);
        let sheet = lemnis_pixels::at_density(UNIT as f64 * scale, || ask::draw(self.theme, &ask::Look {
            wanted: &lines, user: &asked.user, typed: is.typed, checking: is.checking, wrong: &is.wrong,
        }));
        let drawn = Drawn::new(&sheet, is.at, scale, &mut self.scene.words, self.backend.renderer())?;
        asked.drawn = Some((is, drawn));
        Ok(())
    }
}

/// In two lines, if it is too long for one.
fn lines(text: &str, long: usize) -> Vec<String> {
    let mut all = vec![String::new()];
    for word in text.split_whitespace() {
        let last = all.len() - 1;
        if last == 0 && !all[0].is_empty() && all[0].chars().count() + word.chars().count() >= long {
            all.push(word.into());
        } else {
            let line = &mut all[last];
            line.push_str(if line.is_empty() { "" } else { " " });
            line.push_str(word);
        }
    }
    all
}

fn follow(session: &str, tell: &Sender<Heard>, answers: &mpsc::Receiver<Answer>) -> Result<(), Wrong> {
    let bus = Bus::system()?;
    let locale = std::env::var("LANG").unwrap_or_else(|_| "C".into());
    bus.register_agent(session, &locale, PATH)?;
    tracing::info!("passwords are asked for here");
    let mut jobs: VecDeque<Job> = VecDeque::new();
    let (mut count, mut shown) = (0, 0);
    loop {
        while let Some(m) = bus.next()? {
            let begin = m.is(AGENT, c"BeginAuthentication");
            let cancel = m.is(AGENT, c"CancelAuthentication");
            if !begin && !cancel {
                bus.refuse(&m, c"org.freedesktop.DBus.Error.UnknownMethod", c"There is no such method");
                continue;
            }
            // Not for anybody who would like to see a password typed.
            if bus.owner(POLKIT).ok() != Some(m.from().0) {
                bus.refuse(&m, c"org.freedesktop.DBus.Error.AccessDenied", c"Only for polkit");
                continue;
            }
            if cancel {
                let cookie = m.text()?;
                if let Some(at) = jobs.iter().position(|j| j.cookie == cookie) {
                    let job = jobs.remove(at).expect("it was just found");
                    bus.refuse(&job.call, CANCELLED, c"Not wanted any more");
                    let _ = tell.send(Heard::Done(job.id));
                }
                bus.answer(&m, |_| Ok(()))?;
                continue;
            }
            match read(&m) {
                Ok((wanted, cookie, user)) => {
                    count += 1;
                    jobs.push_back(Job { id: count, call: m, cookie, wanted, user, tries: 0 });
                }
                Err(e) => {
                    tracing::warn!("what polkit asks is not understood: {e}");
                    bus.refuse(&m, FAILED, c"Not understood");
                }
            }
        }
        if let Some(job) = jobs.front().filter(|j| j.id != shown) {
            shown = job.id;
            let _ = tell.send(Heard::Asked { id: job.id, wanted: job.wanted.clone(), user: job.user.clone() });
        }
        while let Ok((id, secret)) = answers.try_recv() {
            let Some(job) = jobs.front_mut().filter(|j| j.id == id) else { continue };
            let wrong = match secret {
                None => {
                    bus.refuse(&job.call, CANCELLED, c"The user said no");
                    jobs.pop_front();
                    continue;
                }
                Some(secret) => check(&job.user, &job.cookie, &secret).err(),
            };
            job.tries += 1;
            match wrong {
                None => bus.answer(&job.call, |_| Ok(()))?,
                Some(wrong) if job.tries < TRIES => {
                    let _ = tell.send(Heard::Wrong(id, wrong));
                    continue;
                }
                Some(_) => bus.refuse(&job.call, FAILED, c"Not the password"),
            }
            let _ = tell.send(Heard::Done(id));
            jobs.pop_front();
        }
        bus.flush();
        // What the user types does not wake the bus.
        let next = jobs.front().is_some_and(|j| j.id != shown);
        bus.wait_for(if next { Some(Duration::ZERO) } else if jobs.is_empty() { None } else { Some(Duration::from_millis(100)) })?;
    }
}

/// BeginAuthentication(action, message, icon, details, cookie, identities)
fn read(m: &Message) -> Result<(String, String, String), Wrong> {
    let _action = m.text()?;
    let (wanted, _icon) = (m.text()?, m.text()?);
    m.skip(c"a{ss}")?;
    let cookie = m.text()?;
    let mut users = Vec::new();
    m.enter(b'a', c"(sa{sv})")?;
    while m.enter(b'r', c"sa{sv}")? {
        m.text()?;
        m.enter(b'a', c"{sv}")?;
        while m.enter(b'e', c"sv")? {
            if (m.text()?.as_str(), m.inside()?) == ("uid", b'u') {
                m.enter(b'v', c"u")?;
                users.push(m.unsigned()?);
                m.exit()?;
            } else {
                m.skip(c"v")?;
            }
            m.exit()?;
        }
        m.exit()?;
        m.exit()?;
    }
    m.exit()?;
    // Oneself, if one may.
    // Safety: it only says who runs this.
    let own = unsafe { libc::getuid() };
    let uid = users.iter().copied().find(|u| *u == own).or(users.first().copied());
    let user = uid.and_then(auth::name_of).ok_or(Wrong::invalid())?;
    Ok((wanted, cookie, user.to_string_lossy().into()))
}

/// The helper runs as root: started by the system, or, where it is made so,
/// by Lemnis.
fn check(user: &str, cookie: &str, secret: &Secret) -> Result<(), String> {
    let no = |e: std::io::Error| format!("It could not be checked: {e}");
    let mut child = None;
    let stream = match UnixStream::connect(HELPER) {
        Ok(mut stream) => {
            stream.write_all(format!("{user}\n{cookie}\n").as_bytes()).map_err(no)?;
            stream
        }
        Err(e) => {
            let helper = HELPERS.iter().find(|h| std::path::Path::new(h).exists()).ok_or_else(|| no(e))?;
            let (mut ours, theirs) = UnixStream::pair().map_err(no)?;
            let end = |s: UnixStream| {
                // Safety: the descriptor is handed over, and nobody else has it.
                unsafe { Stdio::from_raw_fd(s.into_raw_fd()) }
            };
            let start = Command::new(helper).arg(user).env_clear()
                .stdin(end(theirs.try_clone().map_err(no)?)).stdout(end(theirs)).stderr(Stdio::null()).spawn();
            child = Some(start.map_err(no)?);
            ours.write_all(format!("{cookie}\n").as_bytes()).map_err(no)?;
            ours
        }
    };
    let said = talk(stream, secret);
    if let Some(mut child) = child {
        let _ = child.wait();
    }
    said
}

/// A line for each thing PAM asks or says, and how it ended.
fn talk(stream: UnixStream, secret: &Secret) -> Result<(), String> {
    let no = |e: std::io::Error| format!("It could not be checked: {e}");
    stream.set_read_timeout(Some(Duration::from_secs(60))).map_err(no)?;
    let mut about = String::from("That is not the password");
    let mut given = false;
    let mut lines = BufReader::new((&stream).take(64 << 10));
    loop {
        let mut line = String::new();
        if lines.read_line(&mut line).map_err(no)? == 0 {
            return Err(about);
        }
        let line = line.trim_end();
        let (kind, rest) = line.split_once(' ').unwrap_or((line, ""));
        match kind {
            "PAM_PROMPT_ECHO_OFF" if !given => {
                given = true;
                (&stream).write_all(secret.bytes()).and_then(|_| (&stream).write_all(b"\n")).map_err(no)?;
            }
            "PAM_PROMPT_ECHO_OFF" | "PAM_PROMPT_ECHO_ON" => {
                return Err(format!("More is wanted than a password: {rest}"));
            }
            "PAM_ERROR_MSG" if !rest.is_empty() => about = rest.into(),
            "SUCCESS" => return Ok(()),
            "FAILURE" => return Err(about),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_helper_is_spoken_to() {
        let mut secret = Secret::default();
        "pş".chars().for_each(|c| secret.push(c));
        let ask = |script: &'static str| {
            let (ours, theirs) = UnixStream::pair().unwrap();
            let helper = std::thread::spawn(move || {
                let mut lines = BufReader::new(&theirs);
                for line in script.lines() {
                    (&theirs).write_all(format!("{line}\n").as_bytes()).unwrap();
                    if line.starts_with("PAM_PROMPT_ECHO_OFF") {
                        let mut said = String::new();
                        lines.read_line(&mut said).unwrap();
                        assert_eq!(said, "pş\n");
                    }
                }
            });
            let answer = talk(ours, &secret);
            helper.join().unwrap();
            answer
        };
        assert_eq!(ask("PAM_PROMPT_ECHO_OFF Password: \nSUCCESS"), Ok(()));
        assert_eq!(ask("PAM_PROMPT_ECHO_OFF Password: \nFAILURE"), Err("That is not the password".into()));
        assert_eq!(ask("PAM_ERROR_MSG Locked\nFAILURE"), Err("Locked".into()));
        assert!(ask("PAM_TEXT_INFO SUCCESS").is_err());
    }

    #[test]
    fn long_wishes_take_two_lines() {
        assert_eq!(lines("one two three four", 9), ["one two", "three four"]);
        assert_eq!(lines("short", 9), ["short"]);
    }
}
