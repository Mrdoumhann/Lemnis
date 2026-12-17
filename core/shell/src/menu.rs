//! The lists that come up to choose from: what to do with the computer, and
//! what was copied.

use lemnis_pixels::{list, symbol, UNIT};
use serde_json::{json, Value};
use smithay::backend::renderer::gles::GlesError;

use crate::{state::Lemnis, ui::{Drawn, Typed}};
#[cfg(feature = "screen")]
use crate::ending::Why;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Computer,
    Copied,
    /// What to do with the windows a box was drawn round.
    Chosen,
    /// An app's own list, from its sign beside the clock.
    Tray,
}

pub struct Menu {
    pub kind: Kind,
    chosen: usize,
    /// The first in view.
    first: usize,
    /// Of the wheel, less than a row.
    rest: f64,
    /// Where the pointer was as it came up, in Lemnis pixels of the screen.
    at: (i32, i32),
}

#[derive(PartialEq)]
pub struct Is {
    theme: &'static lemnis_pixels::Theme,
    scale: f64,
    place: list::Place,
    rows: Vec<list::Row>,
    chosen: usize,
}

const COMPUTER: [(symbol::Symbol, &str); 5] = [
    (symbol::PADLOCK, "Lock"),
    (symbol::MOON, "Sleep"),
    (symbol::LEAVE, "Log out"),
    (symbol::AGAIN, "Restart"),
    (symbol::POWER, "Shut down"),
];

impl Lemnis {
    /// Up, whatever was.
    #[cfg(feature = "screen")]
    pub fn open_menu(&mut self, kind: Kind) {
        self.ui.menu = None;
        self.toggle_menu(kind);
    }

    #[cfg(feature = "screen")]
    fn tray_rows(&self) -> &[crate::tray::Row] {
        self.tray.as_ref().map(|t| t.rows.as_slice()).unwrap_or_default()
    }

    /// The row as it is said.
    fn tray_text(&self, _index: usize) -> String {
        #[cfg(feature = "screen")]
        if let Some(row) = self.tray_rows().get(_index) {
            return row.text.clone();
        }
        String::new()
    }

    pub fn toggle_menu(&mut self, kind: Kind) {
        let was = self.ui.menu.take().map(|m| m.kind);
        if self.ui.is_open() {
            self.toggle_shelf();
        }
        // In a window, the computer is the affair of the desktop around.
        let may = kind != Kind::Computer || !self.backend.windowed();
        if was != Some(kind) && may {
            self.motion.stop();
            let pointer = self.input.pointer;
            let at = ((pointer.x / UNIT as f64) as i32, (pointer.y / UNIT as f64) as i32);
            self.ui.menu = Some(Menu { kind, chosen: 0, first: 0, rest: 0.0, at });
        }
        self.dirty = true;
        self.refresh_pointer();
    }

    fn menu_length(&self, kind: Kind) -> usize {
        match kind {
            Kind::Computer => COMPUTER.len(),
            Kind::Copied => self.clips.len(),
            Kind::Chosen => self.deeds().len(),
            #[cfg(feature = "screen")]
            Kind::Tray => self.tray_rows().len(),
            #[cfg(not(feature = "screen"))]
            Kind::Tray => 0,
        }
    }

    pub fn menu_place(&self) -> Option<list::Place> {
        let menu = self.ui.menu.as_ref()?;
        let room = self.room();
        let (width, height) = ((room.width / UNIT as f64) as i32, (room.height / UNIT as f64) as i32);
        let count = self.menu_length(menu.kind).clamp(1, list::Place::most(self.theme, height - 20).min(10));
        let wide = match menu.kind {
            Kind::Copied => 300.min(width),
            Kind::Tray => 220.min(width),
            _ => 150,
        };
        let mut place = list::Place::sized(self.theme, wide, count);
        place.x = (width - place.width) / 2;
        place.y = (height - place.height) / 2;
        if menu.kind == Kind::Chosen {
            place.x = menu.at.0.clamp(0, (width - place.width).max(0));
            place.y = menu.at.1.clamp(0, (height - place.height).max(0));
        }
        if menu.kind == Kind::Tray {
            // Over the signs, where the pointer was.
            place.x = (menu.at.0 - place.width / 2).clamp(0, (width - place.width).max(0));
            place.y = (menu.at.1 - place.height - 14).clamp(0, (height - place.height).max(0));
        }
        if menu.kind == Kind::Computer {
            if let Some((x, y)) = self.power_sign() {
                place.x = (x - place.width / 2).clamp(0, (width - place.width).max(0));
                place.y = y - place.height - 4;
            }
        }
        Some(place)
    }

    fn choose_row(&mut self, to: i64) {
        let (Some(rows), Some(kind)) = (self.menu_place().map(|p| p.rows), self.ui.menu.as_ref().map(|m| m.kind)) else {
            return;
        };
        let last = self.menu_length(kind).saturating_sub(1);
        if let Some(menu) = &mut self.ui.menu {
            menu.chosen = to.clamp(0, last as i64) as usize;
            menu.first = menu.first.clamp((menu.chosen + 1).saturating_sub(rows), menu.chosen);
            self.dirty = true;
        }
    }

    pub fn type_in_menu(&mut self, typed: Typed) {
        let Some((kind, chosen)) = self.ui.menu.as_ref().map(|m| (m.kind, m.chosen)) else { return };
        match typed {
            Typed::Go(x, y) => self.choose_row(chosen as i64 + (x + y) as i64),
            Typed::End(end) => self.choose_row(if end { i64::MAX } else { 0 }),
            Typed::Open => self.take_row(chosen),
            Typed::Leave => self.toggle_menu(kind),
            Typed::Back if kind == Kind::Copied => self.forget_row(chosen),
            _ => {}
        }
    }

    /// The row the pointer came to is the one chosen.
    pub fn choose_menu_row(&mut self, row: usize) {
        if let Some(menu) = &self.ui.menu {
            let to = menu.first + row;
            if to != menu.chosen && to < self.menu_length(menu.kind) {
                self.choose_row(to as i64);
            }
        }
    }

    pub fn press_menu(&mut self, row: usize, right: bool) {
        let Some((kind, index)) = self.ui.menu.as_ref().map(|m| (m.kind, m.first + row)) else { return };
        match right {
            false => self.take_row(index),
            true if kind == Kind::Copied => self.forget_row(index),
            true => {}
        }
    }

    pub fn scroll_menu(&mut self, steps: f64) {
        let Some(rows) = self.menu_place().map(|p| p.rows) else { return };
        let Some(length) = self.ui.menu.as_ref().map(|m| self.menu_length(m.kind)) else { return };
        let Some(menu) = &mut self.ui.menu else { return };
        menu.rest += steps;
        let whole = menu.rest.trunc();
        menu.rest -= whole;
        let first = (menu.first as f64 + whole).clamp(0.0, length.saturating_sub(rows) as f64) as usize;
        if first != menu.first {
            menu.chosen = menu.chosen + first - menu.first;
            menu.first = first;
            self.dirty = true;
        }
    }

    fn forget_row(&mut self, index: usize) {
        self.forget_clip(index);
        let to = self.ui.menu.as_ref().map_or(0, |m| m.chosen);
        self.choose_row(to as i64);
    }

    fn take_row(&mut self, index: usize) {
        let Some(kind) = self.ui.menu.as_ref().map(|m| m.kind).filter(|k| index < self.menu_length(*k)) else {
            return;
        };
        // Asked before the menu is gone: the rows are of what there is now.
        let deed = self.deeds().get(index).copied();
        self.toggle_menu(kind);
        match kind {
            Kind::Chosen => {
                if let Some(deed) = deed {
                    self.do_to_chosen(deed);
                }
            }
            Kind::Copied => self.copy_again(index),
            #[cfg(feature = "screen")]
            Kind::Tray => self.take_tray_row(index),
            #[cfg(not(feature = "screen"))]
            Kind::Tray => {}
            Kind::Computer => {
                #[cfg(feature = "screen")]
                match COMPUTER[index].1 {
                    "Lock" => drop(self.lock()),
                    "Sleep" => {
                        std::thread::spawn(|| system("suspend"));
                    }
                    "Log out" => self.end(Why::Asked),
                    "Restart" => self.end_and("reboot"),
                    _ => self.end_and("poweroff"),
                }
            }
        }
    }

    /// Once the apps are closed, as for a log out.
    #[cfg(feature = "screen")]
    fn end_and(&mut self, what: &'static str) {
        self.then = Some(what);
        self.end(Why::Asked);
    }

    pub fn update_menu(&mut self) -> Result<(), GlesError> {
        let (Some(place), Some(menu)) = (self.menu_place(), &self.ui.menu) else {
            self.ui.menu_drawn = None;
            // However the menu went, what it was for is marked no longer.
            if std::mem::take(&mut self.outlined) {
                self.marks.clear();
            }
            return Ok(());
        };
        let (title, about) = match menu.kind {
            Kind::Computer => ("Computer", "Apps close first"),
            Kind::Copied if self.clips.is_empty() => ("Copied", "Nothing was copied yet"),
            Kind::Copied => ("Copied", "Enter: copy it again   Right click: forget it"),
            Kind::Chosen => ("Windows", "Those in the box"),
            Kind::Tray => ("App", "Of a sign beside the clock"),
        };
        let rows: Vec<list::Row> = match menu.kind {
            Kind::Computer => COMPUTER
                .iter()
                .map(|(s, text)| list::Row { symbol: Some(s), text: (*text).into(), note: String::new() })
                .collect(),
            Kind::Copied => self.clips.rows(menu.first, place.rows),
            Kind::Chosen => self.deeds().into_iter().skip(menu.first)
                .map(|d| list::Row { symbol: None, text: d.words().into(), note: String::new() })
                .collect(),
            Kind::Tray => (menu.first..self.menu_length(Kind::Tray))
                .map(|i| list::Row { symbol: None, text: self.tray_text(i), note: String::new() })
                .collect(),
        };
        let chosen = menu.chosen - menu.first;
        let is = Is { theme: self.theme, scale: self.scale(), place, rows, chosen };
        if self.ui.menu_drawn.as_ref().is_some_and(|(was, _)| *was == is) {
            return Ok(());
        }
        let sheet = lemnis_pixels::at_density(UNIT as f64 * is.scale, || list::draw(self.theme, &place, &list::Look { title, rows: &is.rows, chosen: Some(chosen), about }));
        let drawn = Drawn::new(&sheet, (place.x, place.y), is.scale, &mut self.scene.words, self.backend.renderer())?;
        self.ui.menu_drawn = Some((is, drawn));
        Ok(())
    }

    pub fn describe_menu(&self) -> Value {
        let (Some(place), Some(menu)) = (self.menu_place(), &self.ui.menu) else { return Value::Null };
        let length = self.menu_length(menu.kind);
        let rows: Vec<Value> = (menu.first..length.min(menu.first + place.rows))
            .map(|i| {
                let (x, y) = place.middle(i - menu.first);
                let text = match menu.kind {
                    Kind::Computer => COMPUTER[i].1.into(),
                    Kind::Copied => self.clips.rows(i, 1).remove(0).text,
                    Kind::Chosen => self.deeds()[i].words().into(),
                    Kind::Tray => self.tray_text(i),
                };
                json!({"text": text, "at": [x * UNIT, y * UNIT]})
            })
            .collect();
        json!({"kind": format!("{:?}", menu.kind), "chosen": menu.chosen, "count": length, "rows": rows})
    }
}

#[cfg(feature = "screen")]
pub fn system(what: &str) {
    match std::process::Command::new("systemctl").arg(what).status() {
        Ok(status) if status.success() => {}
        Ok(status) => tracing::error!("systemctl {what}: {status}"),
        Err(e) => tracing::error!("systemctl {what}: {e}"),
    }
}
