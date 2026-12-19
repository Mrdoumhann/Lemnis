//! What apps have to say, until it is read or its time is over; and the level
//! that was just changed. Apps tell it over the session bus (`bus`).

use std::{path::PathBuf, time::{Duration, Instant}};

use lemnis_pixels::theme::Num;
use lemnis_pixels::{icon, notice::{self, Place, Spot}, symbol, Image, UNIT};
use serde_json::{json, Value};
use smithay::{
    backend::renderer::gles::GlesError,
    reexports::calloop::timer::{TimeoutAction, Timer},
};

use crate::{sound::Level, state::Lemnis, ui::{Drawn, Over}};

const MARGIN: i32 = 8;
const SHOWN: usize = 4;
/// More than these are not waited with.
const MOST: usize = 30;
const USUAL: Duration = Duration::from_secs(6);
const TICK: Duration = Duration::from_millis(200);
const LEVEL: Duration = Duration::from_millis(1500);

/// Why one is gone, as the apps are told.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gone {
    Expired = 1,
    Dismissed = 2,
    /// The app itself took it back.
    #[cfg_attr(not(feature = "screen"), allow(dead_code))]
    Closed = 3,
    Other = 4,
}

/// How long one stays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stay {
    Usual,
    #[cfg_attr(not(feature = "screen"), allow(dead_code))]
    For(Duration),
    /// Until it is pressed.
    #[cfg_attr(not(feature = "screen"), allow(dead_code))]
    Always,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub id: u32,
    pub app: String,
    /// What the app may be known by.
    pub names: Vec<String>,
    pub title: String,
    pub body: String,
    /// What the app calls it, and the words on it.
    pub buttons: Vec<(String, String)>,
    /// The app wants to know when the card itself is pressed.
    pub main: bool,
    pub urgent: bool,
    pub stay: Stay,
    /// Of Lemnis itself: what is opened by a press.
    pub file: Option<PathBuf>,
    /// Missed, it is kept in the dock's bell.
    pub keep: bool,
}

struct Card {
    notice: Notice,
    lines: Vec<String>,
    left: Option<Duration>,
    /// It was missed, and is looked at now; its app has been told it is gone.
    old: bool,
}

#[derive(PartialEq)]
struct Is {
    theme: &'static lemnis_pixels::Theme,
    scale: f64,
    scan: usize,
    cards: Vec<(Notice, Place, Option<Spot>)>,
    level: Option<(Level, (i32, i32))>,
}

#[derive(Default)]
pub struct Notices {
    /// The newest first.
    cards: Vec<Card>,
    /// Those nobody was there for, the newest first.
    missed: Vec<Card>,
    /// So many are scrolled past.
    past: usize,
    last: u32,
    level: Option<(Level, Instant)>,
    ticking: bool,
    unknown: Option<[Image; 2]>,
    own: Option<[Image; 2]>,
    drawn: Option<(Is, Vec<Drawn>)>,
}

impl Notices {
    pub fn missed(&self) -> usize {
        self.missed.len() + self.cards.iter().filter(|c| c.old).count()
    }

    pub fn drawn(&self) -> impl Iterator<Item = &Drawn> {
        self.drawn.iter().flat_map(|(_, all)| all)
    }
}

impl Lemnis {
    /// Show one, in the place of that with its id. 0: it has none yet.
    pub fn notify(&mut self, mut notice: Notice) -> u32 {
        let lines = notice::lines(self.theme, &notice.body);
        let left = match notice.stay {
            Stay::Usual if notice.urgent => None,
            Stay::Usual => Some(USUAL + Duration::from_secs(lines.len() as u64)),
            Stay::For(time) => Some(time.clamp(Duration::from_secs(2), Duration::from_secs(120))),
            Stay::Always => None,
        };
        self.notices.missed.retain(|c| notice.id == 0 || c.notice.id != notice.id);
        self.notices.past = 0;
        let cards = &mut self.notices.cards;
        let there = cards.iter().position(|c| notice.id != 0 && c.notice.id == notice.id);
        if there.is_none() {
            loop {
                self.notices.last = self.notices.last.wrapping_add(1).max(1);
                if cards.iter().all(|c| c.notice.id != self.notices.last) {
                    break;
                }
            }
            notice.id = self.notices.last;
        }
        let id = notice.id;
        let card = Card { notice, lines, left, old: false };
        match there {
            Some(at) => cards[at] = card,
            None => cards.insert(0, card),
        }
        while self.notices.cards.len() > MOST {
            let oldest = self.notices.cards[MOST].notice.id;
            self.dismiss(oldest, Gone::Other);
        }
        self.dirty = true;
        self.tick();
        id
    }

    /// Whether there was one by that id.
    pub fn dismiss(&mut self, id: u32, why: Gone) -> bool {
        let Some(at) = self.notices.cards.iter().position(|c| c.notice.id == id) else {
            return false;
        };
        let mut card = self.notices.cards.remove(at);
        self.dirty = true;
        if card.old {
            return true;
        }
        if why == Gone::Expired && card.notice.keep {
            // What its buttons were for is over.
            card.notice.buttons.clear();
            card.notice.main = false;
            card.left = None;
            card.old = true;
            self.notices.missed.push(card);
            // Several may be over at once.
            self.notices.missed.sort_by_key(|c| std::cmp::Reverse(c.notice.id));
            self.notices.missed.truncate(MOST);
        }
        #[cfg(feature = "screen")]
        if let Some(bus) = &self.bus {
            crate::bus::closed(bus, id, why as u32);
        }
        #[cfg(not(feature = "screen"))]
        let _ = why;
        self.dirty = true;
        true
    }

    /// Those that were missed, to be looked at, or away again.
    pub fn toggle_missed(&mut self) {
        let Notices { cards, missed, past, .. } = &mut self.notices;
        if missed.is_empty() {
            let all = std::mem::take(cards);
            (*missed, *cards) = all.into_iter().partition(|c| c.old);
        } else {
            cards.append(missed);
        }
        *past = 0;
        self.dirty = true;
        self.refresh_pointer();
    }

    pub fn forget_missed(&mut self) {
        self.notices.missed.clear();
        self.notices.cards.retain(|c| !c.old);
        self.dirty = true;
        self.refresh_pointer();
    }

    pub fn scroll_notices(&mut self, down: bool) {
        let most = self.notices.cards.len().saturating_sub(1);
        let past = &mut self.notices.past;
        *past = if down { (*past + 1).min(most) } else { past.saturating_sub(1) };
        self.dirty = true;
        self.refresh_pointer();
    }

    /// Those of Lemnis itself, and the level.
    pub fn clear_own(&mut self) {
        self.notices.cards.retain(|c| c.notice.file.is_none());
        self.notices.level = None;
    }

    pub fn show_level(&mut self, level: Level) {
        self.notices.level = Some((level, Instant::now() + LEVEL));
        self.dirty = true;
        self.tick();
    }

    /// Count the time of those shown, for as long as there are any.
    fn tick(&mut self) {
        if self.notices.ticking {
            return;
        }
        let mut last = Instant::now();
        let set = self.handle.insert_source(Timer::from_duration(TICK), move |_, _, state| {
            let passed = last.elapsed();
            last = Instant::now();
            if state.count(passed) {
                TimeoutAction::ToDuration(TICK)
            } else {
                state.notices.ticking = false;
                TimeoutAction::Drop
            }
        });
        self.notices.ticking = set.is_ok();
    }

    /// Whether there is more to count.
    fn count(&mut self, passed: Duration) -> bool {
        if self.notices.level.take_if(|(_, until)| *until <= Instant::now()).is_some() {
            self.dirty = true;
        }
        let shown: Vec<u32> = self.shown_cards().iter().map(|(i, _)| self.notices.cards[*i].notice.id).collect();
        // Not under the pointer of one who reads them.
        if !matches!(self.ui.hover, Some(Over::Notice(..))) {
            let mut over = Vec::new();
            for card in self.notices.cards.iter_mut().filter(|c| shown.contains(&c.notice.id)) {
                if let Some(left) = &mut card.left {
                    *left = left.saturating_sub(passed);
                    if left.is_zero() {
                        over.push(card.notice.id);
                    }
                }
            }
            for id in &over {
                self.dismiss(*id, Gone::Expired);
            }
            if !over.is_empty() {
                self.refresh_pointer();
            }
        }
        self.notices.level.is_some() || self.notices.cards.iter().any(|c| c.left.is_some())
    }

    /// Which of them, and where. Over a window that has the whole screen only
    /// what is urgent, or Lemnis's own; the others wait.
    fn shown_cards(&self) -> Vec<(usize, Place)> {
        if self.locked() {
            return Vec::new();
        }
        let room = self.room();
        let (width, height) = ((room.width / UNIT as f64) as i32, (room.height / UNIT as f64) as i32);
        let whole = !self.dock_shown();
        let quiet = self.settings.is_on("do-not-disturb");
        let mut y = MARGIN;
        let mut all = Vec::new();
        for (i, card) in self.notices.cards.iter().enumerate().skip(self.notices.past) {
            let notice = &card.notice;
            if (whole || quiet) && !notice.urgent && notice.file.is_none() {
                continue;
            }
            let place = Place::new(self.theme, width - self.theme.n(Num::NoticeWidth) - MARGIN, y, card.lines.len(), notice.buttons.len());
            y += place.height + 6;
            if all.len() == SHOWN || (y > height && !all.is_empty()) {
                break;
            }
            all.push((i, place));
        }
        all
    }

    pub fn notice_at(&self, x: f64, y: f64) -> Option<Over> {
        self.shown_cards().into_iter().find_map(|(i, place)| {
            Some(Over::Notice(self.notices.cards[i].notice.id, place.at(x, y)?))
        })
    }

    /// `left`: the button it was pressed with; another puts it away.
    pub fn press_notice(&mut self, id: u32, spot: Spot, left: bool) {
        let Some(card) = self.notices.cards.iter().find(|c| c.notice.id == id) else { return };
        let notice = card.notice.clone();
        if left && spot != Spot::Close {
            let key = match spot {
                Spot::Button(i) => notice.buttons.get(i).map(|(key, _)| key.as_str()),
                _ => notice.main.then_some("default"),
            };
            #[cfg(feature = "screen")]
            if let (Some(key), Some(bus)) = (key, &self.bus) {
                crate::bus::chosen(bus, id, key);
            }
            #[cfg(not(feature = "screen"))]
            let _ = key;
            if let Some(file) = &notice.file {
                self.spawn(&["xdg-open".as_ref(), file.as_os_str()], None);
            } else if spot == Spot::Card {
                self.go_to_app(&notice.names);
            }
        }
        self.dismiss(id, Gone::Dismissed);
    }

    pub fn update_notices(&mut self) -> Result<(), GlesError> {
        let shown = self.shown_cards();
        let level = self.notices.level.map(|(level, _)| {
            let room = self.room();
            let (w, h) = notice::LEVEL;
            let x = ((room.width / UNIT as f64) as i32 - w) / 2;
            (level, (x, (room.height / UNIT as f64) as i32 - h - 16))
        });
        if shown.is_empty() && level.is_none() {
            self.notices.drawn = None;
            return Ok(());
        }
        let hover = |id| match self.ui.hover {
            Some(Over::Notice(over, spot)) if over == id => Some(spot),
            _ => None,
        };
        let cards = &self.notices.cards;
        let is = Is {
            theme: self.theme,
            scale: self.scale(),
            scan: self.ui.scan,
            cards: shown.iter().map(|(i, place)| {
                let notice = cards[*i].notice.clone();
                let hover = hover(notice.id);
                (notice, *place, hover)
            }).collect(),
            level,
        };
        if self.notices.drawn.as_ref().is_some_and(|(was, _)| *was == is) {
            return Ok(());
        }
        let smooth = 1usize;
        let unknown = &self.notices.unknown.get_or_insert_with(|| icon::both(icon::Kind::Any))[smooth];
        let own = &self.notices.own.get_or_insert_with(|| icon::both(icon::Kind::Images))[smooth];
        let mut sheets = Vec::new();
        for ((i, place), (notice, _, hover)) in shown.iter().zip(&is.cards) {
            let words: Vec<&str> = notice.buttons.iter().map(|(_, words)| words.as_str()).collect();
            let app = self.ui.app_named(&notice.names);
            let picture = match app {
                Some(app) => app.icon_for(smooth == 1),
                None if notice.file.is_some() => own,
                None => unknown,
            };
            let sheet = lemnis_pixels::at_density(UNIT as f64 * is.scale, || notice::draw(self.theme, place, &notice::Look {
                app: app.map_or(&notice.app, |a| &a.entry.name),
                title: &notice.title,
                lines: &self.notices.cards[*i].lines,
                buttons: &words,
                icon: picture,
                urgent: notice.urgent,
                hover: *hover,
            }));
            sheets.push((sheet, (place.x, place.y)));
        }
        if let Some((level, at)) = &is.level {
            let sign = match (level.microphone, level.off) {
                (true, _) => symbol::MICROPHONE,
                (_, true) => symbol::SILENT,
                _ => symbol::SOUND,
            };
            let (value, words) = match level.microphone {
                true => (None, format!("Microphone {}", if level.off { "off" } else { "on" })),
                false => (Some(level.value), format!("{:.0}%", level.value * 100.0)),
            };
            let density = UNIT as f64 * is.scale;
            sheets.push((lemnis_pixels::at_density(density, || notice::level(self.theme, sign, value, level.off, &words)), *at));
        }
        let mut drawn = Vec::new();
        for (sheet, at) in &sheets {
            drawn.push(Drawn::new(sheet, *at, is.scale, &mut self.scene.words, self.backend.renderer())?);
        }
        self.notices.drawn = Some((is, drawn));
        Ok(())
    }

    pub fn describe_notices(&self) -> Value {
        let at = |place: &Place, spot| {
            let (x, y) = place.middle(spot);
            [x * UNIT, y * UNIT]
        };
        self.shown_cards().iter().map(|(i, place)| {
            let n = &self.notices.cards[*i].notice;
            let buttons: Vec<_> = (0..n.buttons.len()).map(|i| at(place, Spot::Button(i))).collect();
            json!({
                "id": n.id, "app": n.app, "title": n.title, "body": n.body, "urgent": n.urgent,
                "at": at(place, Spot::Card), "close": at(place, Spot::Close), "buttons": buttons,
            })
        }).collect()
    }

    pub fn describe_level(&self) -> Value {
        match &self.notices.level {
            Some((l, _)) => json!({"microphone": l.microphone, "value": l.value, "off": l.off}),
            None => Value::Null,
        }
    }
}
