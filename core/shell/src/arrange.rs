//! A window on the move: sized at the screen's edges and by the wheel, let go
//! onto the grid, and shown what it lines up with.

use lemnis_canvas::{arrange, camera::grid_spacing, snap, snap::Side, Camera, Point, Rect};
use smithay::{
    desktop::Window,
    utils::Size,
    wayland::{compositor::with_states, shell::xdg::SurfaceCachedState},
};

use crate::{menu::Kind, state::Lemnis};

/// Something to be seen on the screen over the windows while one is moved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    /// On the screen.
    pub area: Rect,
    /// How much it hides.
    pub alpha: f32,
}

impl Lemnis {
    /// Whether a window can be given another size at all.
    fn sizable(window: &Window) -> bool {
        let Some(toplevel) = window.toplevel() else { return false };
        let fixed = with_states(toplevel.wl_surface(), |states| {
            let mut cached = states.cached_state.get::<SurfaceCachedState>();
            let data = cached.current();
            data.min_size.w > 0 && data.min_size.h > 0 && data.min_size == data.max_size
        });
        !fixed && toplevel.parent().is_none()
    }

    pub(crate) fn grid(&self) -> f64 {
        grid_spacing(1.0) * self.theme.spacing.clamp(1, 4) as f64
    }

    /// The size a window is asked to open at: its app's rule, else what was
    /// chosen for all. A side that is nothing is for the app to say.
    pub fn opening_size(&self, app: &str, bar: i32) -> (Option<i32>, Option<i32>) {
        // Notes are small sheets, whatever other windows are.
        if app == "lemnis-notes" {
            return (None, None);
        }
        let rules = self.settings.get("size-rules");
        // By what the window calls itself, else by the app it is of.
        let of = self.app_of_window(app);
        let (width, height) = snap::rule(&rules, app)
            .or_else(|| snap::rule(&rules, of.as_deref()?))
            .map_or_else(|| (self.settings.get("new-width"), self.settings.get("new-height")), |(w, h)| (w.into(), h.into()));
        let room = self.room();
        // A margin all round, as beside one another.
        let of = |name: &str, side: f64| snap::share(name).map(|s| ((side - 32.0).max(200.0) * s).floor() as i32);
        (of(&width, room.width), of(&height, room.height).map(|h| (h - bar).max(100)))
    }

    /// Where a window so large goes, on the canvas, when let go at an edge.
    fn slot(&self, side: Side, wanted: Option<(f64, f64)>) -> Rect {
        let (room, area, zoom) = (self.room(), self.area(), self.camera.zoom);
        let (width, height) = match side {
            Side::Top => (room.width, room.height),
            _ => wanted.unwrap_or(((room.width / 2.0).floor(), room.height)),
        };
        let x = match side {
            Side::Left => 0.0,
            Side::Right => area.width - width * zoom,
            Side::Top => (area.width - width * zoom) / 2.0,
        };
        let at = self.camera.to_world(Point { x, y: 0.0 });
        Rect::new(at.x.round(), at.y.round(), width, height)
    }

    /// The edge a moved window would be let go at.
    fn at_edge(&self, window: &Window) -> Option<Side> {
        if !self.settings.is_on("edge-snap") || !Self::sizable(window) {
            return None;
        }
        let (at, area) = (self.input.pointer, self.area());
        snap::side((at.x, at.y), (area.width, area.height))
    }

    /// The window went along with the pointer: what is to be seen.
    pub fn moving(&mut self, window: &Window, wanted: Option<(f64, f64)>) {
        self.marks.clear();
        let Some(frame) = self.placed(window).and_then(|p| p.rect()) else { return };
        if let Some(side) = self.at_edge(window) {
            let area = self.camera.rect_to_screen(self.slot(side, wanted));
            self.marks.push(Seen { area, alpha: 0.18 });
            for line in [
                Rect::new(area.x, area.y, area.width, 2.0),
                Rect::new(area.x, area.y + area.height - 2.0, area.width, 2.0),
                Rect::new(area.x, area.y, 2.0, area.height),
                Rect::new(area.x + area.width - 2.0, area.y, 2.0, area.height),
            ] {
                self.marks.push(Seen { area: line, alpha: 1.0 });
            }
            return;
        }
        if !self.settings.is_on("guides") {
            return;
        }
        let mut lands = frame;
        if self.settings.is_on("grid-snap") {
            let grid = self.grid();
            (lands.x, lands.y) = (snap::on_grid(frame.x, grid), snap::on_grid(frame.y, grid));
        }
        let others: Vec<Rect> = self.windows.iter().filter(|p| p.window != *window).filter_map(|p| p.rect()).collect();
        for guide in snap::guides(lands, &others) {
            let along = guide.to - guide.from;
            let line = match guide.upright {
                true => Rect::new(guide.at, guide.from, 0.0, along),
                false => Rect::new(guide.from, guide.at, along, 0.0),
            };
            let mut area = self.camera.rect_to_screen(line);
            if guide.upright { area.width = 1.0 } else { area.height = 1.0 }
            self.marks.push(Seen { area, alpha: 0.7 });
        }
    }

    /// A moved window is let go: at an edge it takes the place shown, else it
    /// slides onto the grid.
    pub fn land(&mut self, window: &Window, wanted: Option<(f64, f64)>) {
        self.marks.clear();
        self.dirty = true;
        let side = self.at_edge(window);
        let slot = side.map(|s| self.slot(s, wanted));
        let grid = self.settings.is_on("grid-snap").then(|| self.grid());
        let Some(p) = self.placed_mut(window) else { return };
        let bar = p.bar_height();
        if let Some(slot) = slot {
            let was = p.window.geometry().size;
            p.snapped = p.snapped.or(Some(was));
            p.at = Some((slot.x as i32, slot.y as i32 + bar).into());
            Self::ask_size(window, slot.width, slot.height - bar as f64, false);
        } else if let (Some(grid), Some(at)) = (grid, p.at) {
            let x = snap::on_grid(at.x as f64, grid);
            let y = snap::on_grid((at.y - bar) as f64, grid);
            p.at = Some((x as i32, y as i32 + bar).into());
        }
    }

    /// Off the edge it was sized at: the size it had before. Returns how much
    /// narrower or wider it becomes.
    pub fn unsnap(&mut self, window: &Window) -> Option<f64> {
        let p = self.placed_mut(window)?;
        let was: Size<i32, _> = p.snapped.take()?;
        let now = p.window.geometry().size.w.max(1);
        Self::ask_size(window, was.w as f64, was.h as f64, false);
        Some(was.w as f64 / now as f64)
    }

    /// The wheel, a notch, while a window is held: wider or narrower, or with
    /// `tall` taller or shorter. Returns the size of its frame to be.
    pub fn wheel_size(&mut self, window: &Window, wanted: Option<(f64, f64)>, up: bool, tall: bool) -> Option<(f64, f64)> {
        if !Self::sizable(window) {
            return wanted;
        }
        let room = self.room();
        let p = self.placed_mut(window)?;
        let frame = p.rect()?;
        let bar = p.bar_height() as f64;
        p.snapped = None;
        let (mut width, mut height) = wanted.unwrap_or((frame.width, frame.height));
        match tall {
            true => height = snap::step(&snap::HEIGHTS, height, room.height, up),
            false => width = snap::step(&snap::WIDTHS, width, room.width, up),
        }
        Self::ask_size(window, width, height - bar, false);
        Some((width, height))
    }
}

/// What can be done with the windows chosen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Deed {
    Show,
    Tidy,
    Row,
    Column,
    /// Half of the room, or all of it if all are half already.
    Height(bool),
    Width(bool),
    Undo,
}

impl Deed {
    pub fn words(self) -> &'static str {
        match self {
            Self::Show => "Go to them",
            Self::Tidy => "Tidy up",
            Self::Row => "In a row",
            Self::Column => "In a column",
            Self::Height(true) => "Half the height",
            Self::Height(false) => "Full height",
            Self::Width(true) => "Half the width",
            Self::Width(false) => "Full width",
            Self::Undo => "Undo arrange",
        }
    }
}

/// The box between two corners.
fn between(a: Point, b: Point) -> Rect {
    Rect::new(a.x.min(b.x), a.y.min(b.y), (a.x - b.x).abs(), (a.y - b.y).abs())
}

fn outline(all: &mut Vec<Seen>, area: Rect) {
    all.extend([
        Rect::new(area.x, area.y, area.width, 2.0),
        Rect::new(area.x, area.y + area.height - 2.0, area.width, 2.0),
        Rect::new(area.x, area.y, 2.0, area.height),
        Rect::new(area.x + area.width - 2.0, area.y, 2.0, area.height),
    ].map(|area| Seen { area, alpha: 1.0 }));
}

impl Lemnis {
    /// A box is being drawn on the canvas, from a place on it to the pointer.
    pub fn choosing(&mut self, from: Point) {
        let area = self.camera.rect_to_screen(between(from, self.camera.to_world(self.input.pointer)));
        self.marks.clear();
        self.marks.push(Seen { area, alpha: 0.12 });
        outline(&mut self.marks, area);
        self.dirty = true;
    }

    /// The box is let go: the windows it touched, and what to do with them.
    pub fn chose(&mut self, from: Point) {
        self.marks.clear();
        self.dirty = true;
        let area = between(from, self.camera.to_world(self.input.pointer));
        self.chosen = self.windows.iter()
            .filter(|p| p.rect().is_some_and(|r| {
                r.x < area.x + area.width && area.x < r.x + r.width && r.y < area.y + area.height && area.y < r.y + r.height
            }))
            .map(|p| p.window.clone())
            .collect();
        if !self.chosen.is_empty() {
            self.toggle_menu(Kind::Chosen);
        }
    }

    /// The frames of those chosen that are still there.
    fn chosen_frames(&self) -> Vec<(Window, Rect)> {
        self.chosen.iter().filter_map(|w| Some((w.clone(), self.placed(w)?.rect()?))).collect()
    }

    /// Round each chosen one, while there is something to choose from for them.
    pub fn mark_chosen(&mut self) {
        let frames = self.chosen_frames();
        self.marks.clear();
        for (_, frame) in frames {
            let area = self.camera.rect_to_screen(frame);
            outline(&mut self.marks, area);
        }
        self.outlined = true;
        self.dirty = true;
    }

    pub fn deeds(&self) -> Vec<Deed> {
        let (frames, room) = (self.chosen_frames(), self.room());
        let not_half = |of: fn(Rect) -> f64, all: f64| frames.iter().any(|(_, r)| (of(*r) - all / 2.0).abs() > 24.0);
        let mut deeds = vec![Deed::Show];
        if frames.len() > 1 {
            deeds.extend([Deed::Tidy, Deed::Row, Deed::Column]);
        }
        deeds.push(Deed::Height(not_half(|r| r.height, room.height)));
        deeds.push(Deed::Width(not_half(|r| r.width, room.width)));
        if !self.undone.is_empty() {
            deeds.push(Deed::Undo);
        }
        deeds
    }

    pub fn do_to_chosen(&mut self, deed: Deed) {
        let frames = self.chosen_frames();
        let rects: Vec<Rect> = frames.iter().map(|(_, r)| *r).collect();
        let (gap, room) = (self.grid(), self.room());
        self.dirty = true;
        if let Deed::Show = deed {
            if let Some(all) = Rect::around(&rects) {
                self.fly(Camera::fitting(all, room, gap));
            }
            return;
        }
        if let Deed::Undo = deed {
            for (window, at, size) in std::mem::take(&mut self.undone) {
                if let Some(p) = self.placed_mut(&window) {
                    p.at = Some(at);
                    Self::ask_size(&window, size.w as f64, size.h as f64, false);
                }
            }
            return;
        }
        self.undone = frames.iter()
            .filter_map(|(w, _)| Some((w.clone(), self.placed(w)?.at?, w.geometry().size)))
            .collect();
        let at = match deed {
            Deed::Tidy => arrange::tidy(&rects, gap),
            Deed::Row => arrange::line_up(&rects, gap, false),
            Deed::Column => arrange::line_up(&rects, gap, true),
            _ => rects.iter().map(|r| Point { x: r.x, y: r.y }).collect(),
        };
        for ((window, frame), at) in frames.iter().zip(at) {
            let Some(p) = self.placed_mut(window) else { continue };
            let bar = p.bar_height() as f64;
            p.snapped = None;
            p.at = Some((at.x.round() as i32, (at.y + bar).round() as i32).into());
            let size = match deed {
                Deed::Height(half) => Some((frame.width, if half { room.height / 2.0 } else { room.height })),
                Deed::Width(half) => Some((if half { room.width / 2.0 } else { room.width }, frame.height)),
                _ => None,
            };
            if let Some((width, height)) = size.filter(|_| Self::sizable(window)) {
                Self::ask_size(window, width, height - bar, false);
            }
        }
    }
}
