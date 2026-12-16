//! What was copied, the last of it first, to copy again; and what was copied
//! from an app stays when the app is closed. Only in memory, and not what a
//! password manager says is a secret.

use std::{
    collections::VecDeque,
    io::Read,
    os::{fd::OwnedFd, unix::net::UnixStream},
    sync::Arc,
    time::{Duration, Instant},
};

use lemnis_pixels::list;
use smithay::{
    reexports::{
        calloop::channel::{self, Sender},
        wayland_server::{backend::ClientId, Resource},
    },
    wayland::selection::data_device::{
        clear_data_device_selection, request_data_device_client_selection, set_data_device_selection,
    },
};

use crate::state::Lemnis;

const TEXT: [&str; 5] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "TEXT", "STRING"];
const PICTURE: &str = "image/png";
const SECRET: &str = "x-kde-passwordManagerHint";
const MOST: usize = 40;
/// Of one, and of all together.
const LARGEST: usize = 12 << 20;
const ALL: usize = 24 << 20;
/// An app has so long to hand it over.
const PATIENCE: Duration = Duration::from_secs(5);

struct Clip {
    picture: bool,
    data: Arc<Vec<u8>>,
    text: String,
    note: String,
}

type Taken = (u32, bool, Vec<u8>);

#[derive(Default)]
pub struct Clips {
    all: VecDeque<Clip>,
    taken: Option<Sender<Taken>>,
    /// Counts what is copied, so that one that comes late is known.
    count: u32,
    /// Whose the last is, while it is theirs to give. And whether it is kept.
    owner: Option<(ClientId, bool)>,
}

impl Clips {
    pub fn len(&self) -> usize {
        self.all.len()
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn rows(&self, first: usize, count: usize) -> Vec<list::Row> {
        let all = self.all.iter().skip(first).take(count);
        all.map(|c| list::Row { symbol: None, text: c.text.clone(), note: c.note.clone() }).collect()
    }

    /// As the last one copied; there once, however often it was.
    pub fn keep(&mut self, picture: bool, data: Arc<Vec<u8>>) {
        let (text, note) = if picture { ("Picture".into(), size(&data)) } else { look(&data) };
        if text.is_empty() {
            return;
        }
        self.all.retain(|c| c.data != data);
        self.all.push_front(Clip { picture, data, text, note });
        self.all.truncate(MOST);
        while self.all.len() > 1 && self.all.iter().map(|c| c.data.len()).sum::<usize>() > ALL {
            self.all.pop_back();
        }
    }
}

/// Its first line with something on it, and how many there are.
fn look(data: &[u8]) -> (String, String) {
    let text = String::from_utf8_lossy(data);
    let first = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default();
    let words = first.chars().take(400).collect::<String>();
    let words = words.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty());
    let lines = text.trim().lines().count();
    let note = if lines > 1 { format!("{lines} lines") } else { String::new() };
    (words.collect::<Vec<_>>().join(" ").chars().take(120).collect(), note)
}

/// As a PNG says it at its beginning.
fn size(png: &[u8]) -> String {
    let number = |at: usize| png.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    match (number(16), number(20)) {
        (Some(w), Some(h)) => format!("{w}x{h}"),
        _ => String::new(),
    }
}

pub fn listen(state: &mut Lemnis) -> Result<(), Box<dyn std::error::Error>> {
    let (taken, heard) = channel::channel::<Taken>();
    state.clips.taken = Some(taken);
    state.handle.insert_source(heard, |event, _, state| {
        if let channel::Event::Msg((count, picture, data)) = event {
            state.clips.keep(picture, Arc::new(data));
            if let Some((_, kept)) = state.clips.owner.as_mut().filter(|_| count == state.clips.count) {
                *kept = true;
            }
            state.dirty |= state.ui.menu.is_some();
        }
    })?;
    Ok(())
}

impl Lemnis {
    /// An app copied something, in one of these forms.
    pub fn copied(&mut self, forms: Option<Vec<String>>) {
        self.clips.count += 1;
        let focus = self.seat.get_keyboard().and_then(|k| k.current_focus());
        self.clips.owner = focus.and_then(|s| s.client()).map(|c| (c.id(), false)).filter(|_| forms.is_some());
        let Some(forms) = forms.filter(|f| !f.iter().any(|f| f == SECRET)) else { return };
        let has = |form: &&str| forms.iter().any(|f| f == *form);
        let Some(form) = TEXT.into_iter().find(has).or(Some(PICTURE).filter(has)) else { return };
        // It is the app's to give only after this.
        let count = self.clips.count;
        self.handle.insert_idle(move |state| {
            if state.clips.count == count {
                state.take_clip(form, count);
            }
        });
    }

    fn take_clip(&mut self, form: &'static str, count: u32) {
        let Some(taken) = self.clips.taken.clone() else { return };
        let Ok((from, to)) = UnixStream::pair() else { return };
        if request_data_device_client_selection::<Self>(&self.seat, form.into(), OwnedFd::from(to)).is_err() {
            return;
        }
        std::thread::spawn(move || {
            if let Some(data) = read(from) {
                let _ = taken.send((count, form == PICTURE, data));
            }
        });
    }

    /// To be pasted again.
    pub fn copy_again(&mut self, index: usize) {
        let Some(clip) = self.clips.all.remove(index) else { return };
        let forms = if clip.picture { vec![PICTURE.into()] } else { TEXT.map(String::from).into() };
        set_data_device_selection::<Self>(&self.display, &self.seat, forms, clip.data.clone());
        self.clips.all.push_front(clip);
        self.clips.count += 1;
        self.clips.owner = None;
    }

    /// The last one is also what would be pasted: that goes too.
    pub fn forget_clip(&mut self, index: usize) {
        if self.clips.all.remove(index).is_some() && index == 0 {
            clear_data_device_selection::<Self>(&self.display, &self.seat);
            self.clips.count += 1;
            self.clips.owner = None;
        }
        self.dirty = true;
    }

    /// A window went, perhaps with its app and what was copied there.
    pub fn save_clip(&mut self) {
        self.after(Duration::from_millis(300), |state| {
            let Some((owner, kept)) = &state.clips.owner else { return };
            if *kept && state.display.backend_handle().get_client_credentials(owner.clone()).is_err() {
                state.copy_again(0);
            }
        });
    }
}

/// All of it, or nothing.
fn read(mut from: UnixStream) -> Option<Vec<u8>> {
    let (mut data, mut part) = (Vec::new(), vec![0; 64 << 10]);
    let end = Instant::now() + PATIENCE;
    loop {
        from.set_read_timeout(Some(end.checked_duration_since(Instant::now()).filter(|t| !t.is_zero())?)).ok()?;
        match from.read(&mut part) {
            Ok(0) => return Some(data).filter(|d| !d.is_empty()),
            Ok(n) if data.len() + n <= LARGEST => data.extend_from_slice(&part[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_once_and_the_last_first() {
        let mut clips = Clips::default();
        for text in ["one", "\n\n  two\tof   them \nmore\n", "one", "  \n"] {
            clips.keep(false, Arc::new(text.into()));
        }
        let rows: Vec<_> = clips.rows(0, 9).into_iter().map(|r| (r.text, r.note)).collect();
        assert_eq!(rows, [("one".into(), String::new()), ("two of them".into(), "2 lines".into())]);
        (0..100).for_each(|i| clips.keep(false, Arc::new(vec![b'a' + i % 26; 3 << 20])));
        assert!(clips.len() <= ALL / (3 << 20));
    }
}
