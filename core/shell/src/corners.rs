//! The screen's four corners: the pointer in one does what was chosen for it.

use lemnis_canvas::{Camera, Point, Rect};

use crate::{arrange::Deed, state::Lemnis};

/// How near the corner the pointer is in it, and how far it has to go away
/// before the corner does it again.
const IN: f64 = 2.0;
const OUT: f64 = 40.0;

/// Which of the four a point of a screen so large is near: 0 top left, then
/// clockwise.
fn corner((x, y): (f64, f64), (width, height): (f64, f64), near: f64) -> Option<usize> {
    let (left, right) = (x <= near, x >= width - 1.0 - near);
    let (top, bottom) = (y <= near, y >= height - 1.0 - near);
    match () {
        _ if left && top => Some(0),
        _ if right && top => Some(1),
        _ if right && bottom => Some(2),
        _ if left && bottom => Some(3),
        _ => None,
    }
}

pub const NAMES: [&str; 4] = ["corner-top-left", "corner-top-right", "corner-bottom-right", "corner-bottom-left"];

impl Lemnis {
    /// The pointer moved, with no button held.
    pub fn at_corner(&mut self) {
        let (p, area) = (self.input.pointer, self.area());
        let at = (p.x, p.y);
        let size = (area.width, area.height);
        if self.cornered && corner(at, size, OUT).is_none() {
            self.cornered = false;
        }
        let Some(which) = corner(at, size, IN).filter(|_| !self.cornered) else { return };
        self.cornered = true;
        // Not over a game or a film.
        let filled = self.focused.as_ref().and_then(|w| self.placed(w)).is_some_and(|p| p.fullscreen);
        if filled || self.ui.is_open() {
            return;
        }
        let chosen = self.settings.get(NAMES[which]);
        // Any corner puts an overview away.
        if self.overview.is_some() {
            return self.leave_overview();
        }
        match chosen.as_str() {
            "windows" => {
                let from = self.camera;
                if self.windows.iter().any(|p| p.at.is_some()) {
                    self.overview = Some(from);
                    self.show_all();
                }
            }
            "reveal" => {
                let from = self.camera;
                if self.spread_out() {
                    self.overview = Some(from);
                    self.show_all();
                }
            }
            "back" => {
                if let Some(to) = self.previous {
                    self.fly(to);
                }
            }
            "home" => {
                let (home, room) = (self.home.unwrap_or_default(), self.room());
                self.fly(Camera::at(home, 1.0, room));
            }
            "centre" => {
                if let Some(window) = self.focused.clone() {
                    self.centre(&window);
                }
            }
            "tidy" | "line-up" => {
                self.chosen = self.windows.iter().filter(|p| p.at.is_some()).map(|p| p.window.clone()).collect();
                self.do_to_chosen(if chosen == "tidy" { Deed::Tidy } else { Deed::Row });
            }
            #[cfg(feature = "screen")]
            "lock" => drop(self.lock()),
            _ => {}
        }
    }

    /// All windows beside each other, none over another, until one is picked.
    fn spread_out(&mut self) -> bool {
        let shown: Vec<_> = self.windows.iter()
            .filter(|p| !p.fullscreen)
            .filter_map(|p| Some((p.window.clone(), p.at?, p.rect()?, p.bar_height())))
            .collect();
        let rects: Vec<Rect> = shown.iter().map(|s| s.2).collect();
        let at = lemnis_canvas::arrange::tidy(&rects, self.grid());
        for ((window, was, _, bar), to) in shown.into_iter().zip(at) {
            if let Some(p) = self.placed_mut(&window) {
                p.at = Some((to.x.round() as i32, to.y.round() as i32 + bar).into());
                self.spread.push((window, was));
            }
        }
        self.dirty = true;
        !self.spread.is_empty()
    }

    /// Each back where it was.
    pub fn gather(&mut self) {
        for (window, at) in std::mem::take(&mut self.spread) {
            if let Some(p) = self.placed_mut(&window) {
                p.at = Some(at);
                self.dirty = true;
            }
        }
    }

    /// Back to where the view was.
    pub fn leave_overview(&mut self) {
        self.gather();
        if let Some(to) = self.overview.take() {
            self.fly(to);
        }
    }

    /// A press while all windows are shown to pick one: the one pressed, else
    /// back. Whether it was such a press.
    pub fn pick_from_overview(&mut self, at: Point) -> bool {
        if self.overview.is_none() {
            return false;
        }
        let has = |r: Rect| at.x >= r.x && at.x < r.x + r.width && at.y >= r.y && at.y < r.y + r.height;
        let pressed = self.windows.iter().rev().find(|p| p.rect().is_some_and(has)).map(|p| p.window.clone());
        match pressed {
            Some(window) => {
                self.gather();
                self.overview = None;
                self.focus(Some(window.clone()));
                self.centre(&window);
            }
            None => self.leave_overview(),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_of_the_screen() {
        let size = (1600.0, 900.0);
        assert_eq!(corner((0.0, 0.0), size, IN), Some(0));
        assert_eq!(corner((1599.0, 0.0), size, IN), Some(1));
        assert_eq!(corner((1599.0, 899.0), size, IN), Some(2));
        assert_eq!(corner((0.0, 899.0), size, IN), Some(3));
        assert_eq!(corner((0.0, 450.0), size, IN), None);
        assert_eq!(corner((800.0, 0.0), size, IN), None);
    }
}
