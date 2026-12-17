//! The mouse and the keyboard: what moves the canvas or a window, and what
//! goes to the apps. Apps are spoken to in canvas coordinates, so a window is
//! used as it is at any zoom.

use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

use lemnis_canvas::{camera::MAX_ZOOM, place, Camera, Point, Rect};
use smithay::{
    backend::input::{
        AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputBackend, InputEvent,
        KeyState, KeyboardKeyEvent, Keycode, PointerAxisEvent, PointerButtonEvent,
        PointerMotionEvent,
    },
    desktop::{PopupManager, Window},
    input::{
        keyboard::{keysyms as key, FilterResult, ModifiersState},
        pointer::{
            AxisFrame, ButtonEvent, CursorIcon, CursorImageStatus, MotionEvent, RelativeMotionEvent,
        },
    },
    reexports::{
        calloop::{timer::{TimeoutAction, Timer}, RegistrationToken},
        wayland_protocols::xdg::shell::server::xdg_toplevel::{ResizeEdge, State},
        wayland_server::protocol::wl_surface::WlSurface,
    },
    utils::{Logical, Point as Spot, Serial, Size, SERIAL_COUNTER},
    wayland::{
        compositor::with_states,
        pointer_constraints::{with_pointer_constraint, PointerConstraint},
        shell::xdg::SurfaceCachedState,
    },
};

use crate::{
    bar::Part,
    ending::Why,
    menu::Kind,
    shot::Of,
    sound::Ask,
    state::{Anchor, Hit, Lemnis},
    ui::{Over, Typed},
};

const LEFT: u32 = 0x110;
const RIGHT: u32 = 0x111;
const MIDDLE: u32 = 0x112;
const CLICK: Duration = Duration::from_millis(250);
const DOUBLE_CLICK: Duration = Duration::from_millis(400);
const CLICK_PX: f64 = 8.0;
/// Zoom for one notch of the wheel.
const NOTCH: f64 = 1.15;
/// The last moments of a drag tell how fast it was let go.
const FLING_WINDOW: f64 = 0.08;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Modifier {
    Alt,
    Super,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Edges {
    pub left: bool,
    pub right: bool,
    pub top: bool,
    pub bottom: bool,
}

impl From<ResizeEdge> for Edges {
    fn from(edge: ResizeEdge) -> Self {
        let bits = edge as u32;
        Self { top: bits & 1 != 0, bottom: bits & 2 != 0, left: bits & 4 != 0, right: bits & 8 != 0 }
    }
}

const TAP: Duration = Duration::from_millis(400);

/// An app that has the pointer stay.
#[derive(Clone, Copy, PartialEq)]
enum Hold {
    Still,
    Inside,
}

enum Drag {
    Pan { last: Point, trail: Vec<(Instant, Point)> },
    /// A box round windows, from a place on the canvas.
    Choose { from: Point },
    /// `wanted`: the size of its frame, chosen with the wheel on the way.
    Move { window: Window, offset: Point, from: Point, start: Instant, was: Spot<i32, Logical>, wanted: Option<(f64, f64)> },
    Resize { window: Window, edges: Edges, from: Point, rect: Rect },
}

pub struct Input {
    pub modifier: Modifier,
    /// On the screen; apps hear of it on the canvas.
    pub pointer: Point,
    drag: Option<(Drag, u32)>,
    /// The app saw the press that became this drag.
    from_app: bool,
    /// It began on the title bar, so letting go at once is not a way there.
    from_bar: bool,
    /// The part of a frame the pointer is on.
    pub hover: Option<(Window, Part)>,
    /// The button of a title bar that is held down.
    armed: Option<(Window, Part)>,
    /// The last press on a title bar, for the second of a double click.
    last_press: Option<(Window, Instant)>,
    /// What of an app the pointer is on, and where on the canvas that begins.
    on: Option<(WlSurface, Spot<f64, Logical>)>,
    /// Keys Lemnis took; their release is not for the app either.
    taken: HashSet<Keycode>,
    /// The window key is down, and nothing else was since.
    tap: Option<Instant>,
    /// The key that turns the sound up or down for as long as it is held.
    held: Option<(Keycode, RegistrationToken)>,
}

impl Input {
    pub fn new(modifier: Modifier) -> Self {
        Self {
            modifier,
            pointer: Point::default(),
            drag: None,
            from_app: false,
            from_bar: false,
            hover: None,
            armed: None,
            last_press: None,
            on: None,
            taken: HashSet::new(),
            tap: None,
            held: None,
        }
    }

    pub fn forget(&mut self, gone: &Window) {
        self.hover.take_if(|(w, _)| w == gone);
        self.armed.take_if(|(w, _)| w == gone);
        self.last_press.take_if(|(w, _)| w == gone);
        if let Some((Drag::Move { window, .. } | Drag::Resize { window, .. }, _)) = &self.drag {
            if window == gone {
                self.drag = None;
            }
        }
    }

    fn held(&self, mods: &ModifiersState) -> bool {
        match self.modifier {
            Modifier::Alt => mods.alt,
            Modifier::Super => mods.logo,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Action {
    Terminal,
    Close,
    ShowAll,
    Full,
    Zoom(f64),
    Go(f64, f64),
    Next,
    Fill,
    Theme,
    /// All apps, or away with them.
    Shelf,
    Typed(Typed),
    Sound(Ask),
    Picture(Of),
    /// From all windows, to where the view was.
    Back,
    /// A key for what is playing.
    #[cfg(feature = "screen")]
    Media(crate::media::Say),
    /// No picture after all.
    Unpick,
    /// To another of the computer's terminals.
    #[cfg(feature = "screen")]
    Switch(i32),
    Quit,
    #[cfg(feature = "screen")]
    Lock,
    #[cfg(feature = "screen")]
    Password(crate::lock::Key),
    /// For something other than the lock.
    #[cfg(feature = "screen")]
    Allow(crate::lock::Key),
    Menu(Kind),
}

impl Lemnis {
    fn serial() -> Serial {
        SERIAL_COUNTER.next_serial()
    }

    fn now(&self) -> u32 {
        self.start.elapsed().as_millis() as u32
    }

    fn modifier_held(&self) -> bool {
        self.seat.get_keyboard().is_some_and(|k| self.input.held(&k.modifier_state()))
    }

    pub fn handle_input<B: InputBackend>(&mut self, event: InputEvent<B>) {
        match event {
            InputEvent::Keyboard { event } => self.key::<B>(event),
            InputEvent::PointerMotion { event } => {
                if self.hold() != Some(Hold::Still) {
                    let before = self.input.pointer;
                    self.input.pointer.x += event.delta_x();
                    self.input.pointer.y += event.delta_y();
                    self.keep_pointer_in();
                    self.keep_in_hold(before);
                    self.pointer_moved();
                }
                // Games look around by how far the mouse went, not to where.
                let on = self.input.on.clone();
                if let Some(pointer) = self.seat.get_pointer().filter(|_| on.is_some()) {
                    let delta = (event.delta_x(), event.delta_y()).into();
                    let delta_unaccel = (event.delta_x_unaccel(), event.delta_y_unaccel()).into();
                    let utime = event.time();
                    pointer.relative_motion(self, on, &RelativeMotionEvent { delta, delta_unaccel, utime });
                    pointer.frame(self);
                }
            }
            InputEvent::PointerMotionAbsolute { event } => {
                let area = self.area();
                let size = Size::from((area.width as i32, area.height as i32));
                let p = event.position_transformed(size);
                self.input.pointer = Point { x: p.x, y: p.y };
                self.pointer_moved();
            }
            InputEvent::PointerButton { event } => {
                self.button(event.button_code(), event.state());
            }
            InputEvent::PointerAxis { event } => self.wheel::<B>(event),
            _ => {}
        }
    }

    /// How the app under the pointer holds it, if it does. Not while Lemnis
    /// itself needs it, so that there is always a way out: Super.
    fn hold(&self) -> Option<Hold> {
        if self.locked() || self.asking() || self.picking() || self.ui.is_open() || self.input.drag.is_some() {
            return None;
        }
        let (surface, _) = self.input.on.as_ref()?;
        with_pointer_constraint(surface, &self.seat.get_pointer()?, |held| {
            let held = held.filter(|h| h.is_active())?;
            Some(match &*held {
                PointerConstraint::Locked(_) => Hold::Still,
                PointerConstraint::Confined(_) => Hold::Inside,
            })
        })
    }

    /// Not out of the window that keeps the pointer: along its side.
    fn keep_in_hold(&mut self, before: Point) {
        if self.hold() != Some(Hold::Inside) {
            return;
        }
        let to = self.input.pointer;
        let inside = |p: &Point| {
            let under = self.under(self.camera.to_world(*p));
            under.map(|(_, s, _)| s) == self.input.on.as_ref().map(|(s, _)| s.clone())
        };
        let ways = [to, Point { x: to.x, y: before.y }, Point { x: before.x, y: to.y }];
        self.input.pointer = ways.into_iter().find(inside).unwrap_or(before);
    }

    /// Only an app in use may hold the pointer, and only when it is there.
    fn grant_hold(&mut self) {
        let (Some((surface, origin)), Some(pointer)) = (&self.input.on, self.seat.get_pointer()) else {
            return;
        };
        let at = self.camera.to_world(self.input.pointer);
        let used = self.under(at).is_some_and(|(w, ..)| Some(&w) == self.focused.as_ref());
        if !used || self.ui.is_open() || self.input.drag.is_some() {
            return;
        }
        let inside = Spot::<f64, Logical>::from((at.x - origin.x, at.y - origin.y)).to_i32_floor();
        with_pointer_constraint(surface, &pointer, |held| {
            if let Some(held) = held.filter(|h| !h.is_active()) {
                if held.region().is_none_or(|r| r.contains(inside)) {
                    held.activate();
                }
            }
        });
    }

    /// Where the app drew a pointer of its own while it held the real one.
    pub fn place_held_pointer(&mut self, surface: &WlSurface, at: Spot<f64, Logical>) {
        if self.hold() != Some(Hold::Still) {
            return;
        }
        if let Some((_, origin)) = self.input.on.as_ref().filter(|(s, _)| s == surface) {
            let world = Point { x: origin.x + at.x, y: origin.y + at.y };
            self.input.pointer = self.camera.to_screen(world);
            self.keep_pointer_in();
        }
    }

    pub fn keep_pointer_in(&mut self) {
        let area = self.area();
        let p = &mut self.input.pointer;
        p.x = p.x.clamp(0.0, (area.width - 1.0).max(0.0));
        p.y = p.y.clamp(0.0, (area.height - 1.0).max(0.0));
    }

    // ---- keyboard -------------------------------------------------------

    fn key<B: InputBackend>(&mut self, event: B::KeyboardKeyEvent) {
        let Some(keyboard) = self.seat.get_keyboard() else { return };
        let (code, pressed) = (event.key_code(), event.state() == KeyState::Pressed);
        let time = self.now();
        let windowed = self.backend.windowed();
        let action = keyboard.input(self, code, event.state(), Self::serial(), time, |state, mods, k| {
            let sym = k.modified_sym();
            let alone = match state.input.modifier {
                Modifier::Alt => sym.raw() == key::KEY_Alt_L,
                Modifier::Super => matches!(sym.raw(), key::KEY_Super_L | key::KEY_Super_R),
            };
            if pressed {
                let plain = !(mods.ctrl || mods.shift);
                state.input.tap = (alone && plain).then(Instant::now);
            } else if !alone {
                state.input.tap = None;
            }
            if !pressed {
                return if state.input.taken.remove(&code) {
                    FilterResult::Intercept(None)
                } else {
                    FilterResult::Forward
                };
            }
            // The ways out, whatever an app or Lemnis itself is doing.
            if !windowed && mods.ctrl && mods.alt {
                #[cfg(feature = "screen")]
                let switch = k.modified_sym().raw().wrapping_sub(key::KEY_XF86Switch_VT_1);
                let plain = k.raw_latin_sym_or_raw_current_sym().map(|s| s.raw());
                let way = match plain {
                    #[cfg(feature = "screen")]
                    _ if switch < 12 => Some(Action::Switch(switch as i32 + 1)),
                    Some(key::KEY_BackSpace) if !state.locked() => Some(Action::Quit),
                    _ => None,
                };
                if let Some(way) = way {
                    state.input.taken.insert(code);
                    return FilterResult::Intercept(Some(way));
                }
            }
            // Keys for the computer, not for an app; they mean the same always.
            let everywhere = match sym.raw() {
                key::KEY_XF86AudioRaiseVolume => Some(Action::Sound(Ask::Up)),
                key::KEY_XF86AudioLowerVolume => Some(Action::Sound(Ask::Down)),
                key::KEY_XF86AudioMute => Some(Action::Sound(Ask::Mute)),
                key::KEY_XF86AudioMicMute => Some(Action::Sound(Ask::Microphone)),
                #[cfg(feature = "screen")]
                key::KEY_XF86AudioPlay | key::KEY_XF86AudioPause => Some(Action::Media(crate::media::Say::PlayPause)),
                #[cfg(feature = "screen")]
                key::KEY_XF86AudioNext => Some(Action::Media(crate::media::Say::Next)),
                #[cfg(feature = "screen")]
                key::KEY_XF86AudioPrev => Some(Action::Media(crate::media::Say::Previous)),
                #[cfg(feature = "screen")]
                key::KEY_XF86AudioStop => Some(Action::Media(crate::media::Say::Stop)),
                key::KEY_Print | key::KEY_Sys_Req => Some(Action::Picture(match mods {
                    m if m.shift => Of::Part,
                    m if m.alt => Of::Window,
                    _ => Of::Screen,
                })),
                _ => None,
            };
            #[cfg(feature = "screen")]
            if state.locked() {
                state.input.taken.insert(code);
                let typed = || crate::lock::Key::from(sym, mods.ctrl).map(Action::Password);
                return FilterResult::Intercept(everywhere.or_else(typed));
            }
            if everywhere.is_some() {
                state.input.taken.insert(code);
                return FilterResult::Intercept(everywhere);
            }
            #[cfg(feature = "screen")]
            if state.asking() && !sym.is_modifier_key() {
                state.input.taken.insert(code);
                let plain = k.raw_latin_sym_or_raw_current_sym().map(|s| s.raw());
                let action = match state.input.held(mods) {
                    true => (plain == Some(key::KEY_l)).then_some(Action::Lock),
                    false => crate::lock::Key::from(sym, mods.ctrl).map(Action::Allow),
                };
                return FilterResult::Intercept(action);
            }
            if state.picking() && !sym.is_modifier_key() {
                state.input.taken.insert(code);
                let stop = sym.raw() == key::KEY_Escape;
                return FilterResult::Intercept(stop.then_some(Action::Unpick));
            }
            let shelf = state.ui.is_open();
            if sym.raw() == key::KEY_Escape && state.overview.is_some() && !shelf {
                state.input.taken.insert(code);
                return FilterResult::Intercept(Some(Action::Back));
            }
            // Those that only change others are for all to know of.
            if sym.is_modifier_key() {
                return FilterResult::Forward;
            }
            let other = |state: &mut Self| {
                if !shelf {
                    return FilterResult::Forward;
                }
                state.input.taken.insert(code);
                FilterResult::Intercept(None)
            };
            if shelf && !state.input.held(mods) {
                state.input.taken.insert(code);
                return FilterResult::Intercept(Typed::from(sym, mods.ctrl).map(Action::Typed));
            }
            if !state.input.held(mods) || mods.ctrl {
                return other(state);
            }
            // By the plain key, whatever the modifiers make of it.
            let sym = k.raw_latin_sym_or_raw_current_sym().map(|s| s.raw()).unwrap_or_default();
            let action = match sym {
                key::KEY_Return => Action::Terminal,
                key::KEY_q => Action::Close,
                key::KEY_f => Action::Fill,
                key::KEY_t => Action::Theme,
                #[cfg(feature = "screen")]
                key::KEY_l => Action::Lock,
                key::KEY_a => Action::Shelf,
                key::KEY_v => Action::Menu(Kind::Copied),
                key::KEY_Escape => Action::Menu(Kind::Computer),
                key::KEY_0 => Action::ShowAll,
                key::KEY_1 => Action::Full,
                key::KEY_plus | key::KEY_equal | key::KEY_KP_Add => Action::Zoom(NOTCH * NOTCH),
                key::KEY_minus | key::KEY_KP_Subtract => Action::Zoom(1.0 / (NOTCH * NOTCH)),
                key::KEY_Left => Action::Go(-1.0, 0.0),
                key::KEY_Right => Action::Go(1.0, 0.0),
                key::KEY_Up => Action::Go(0.0, -1.0),
                key::KEY_Down => Action::Go(0.0, 1.0),
                key::KEY_Tab => Action::Next,
                _ => return other(state),
            };
            state.input.taken.insert(code);
            FilterResult::Intercept(Some(action))
        });
        // The lock says whether Caps Lock is on.
        self.dirty |= self.locked() || self.asking();
        if pressed || self.input.held.as_ref().is_some_and(|(held, _)| *held == code) {
            self.stop_repeat();
        }
        if let Some(Some(action)) = action {
            if let Action::Sound(ask @ (Ask::Up | Ask::Down)) = action {
                self.repeat(code, ask);
            }
            self.act(action);
        }
        if !pressed && self.input.tap.take().is_some_and(|t| t.elapsed() < TAP) {
            self.act(Action::Shelf);
        }
    }

    /// Again and again, until the key is let go.
    fn repeat(&mut self, code: Keycode, ask: Ask) {
        let timer = Timer::from_duration(Duration::from_millis(350));
        let set = self.handle.insert_source(timer, move |_, _, state| {
            state.act(Action::Sound(ask));
            TimeoutAction::ToDuration(Duration::from_millis(80))
        });
        self.input.held = set.ok().map(|token| (code, token));
    }

    pub fn stop_repeat(&mut self) {
        if let Some((_, token)) = self.input.held.take() {
            self.handle.remove(token);
        }
    }

    /// Nothing is held or half done any more.
    #[cfg(feature = "screen")]
    pub fn let_go(&mut self) {
        self.stop_repeat();
        self.input.drag = None;
        self.input.armed = None;
        self.input.hover = None;
        self.input.tap = None;
        self.forget_shot();
        self.close_ui();
    }

    fn act(&mut self, action: Action) {
        #[cfg(feature = "screen")]
        if self.locked() && !matches!(action, Action::Sound(_) | Action::Switch(_) | Action::Password(_)) {
            return;
        }
        // Anything else done while windows are spread out: back they go.
        // The keys for the computer itself leave them spread.
        #[cfg(feature = "screen")]
        let media = matches!(action, Action::Media(_));
        #[cfg(not(feature = "screen"))]
        let media = false;
        #[cfg(feature = "screen")]
        let switch = matches!(action, Action::Switch(_));
        #[cfg(not(feature = "screen"))]
        let switch = false;
        if !self.spread.is_empty() && !media && !switch && !matches!(action, Action::Back | Action::Sound(_) | Action::Picture(_)) {
            self.gather();
            self.overview = None;
        }
        let area = self.area();
        match action {
            Action::Terminal => {
                let terminal = self.terminal().0;
                self.spawn(&terminal, None);
            }
            Action::Quit => self.end(Why::Asked),
            #[cfg(feature = "screen")]
            Action::Lock => {
                self.lock();
            }
            #[cfg(feature = "screen")]
            Action::Password(typed) => self.type_in_lock(typed),
            #[cfg(feature = "screen")]
            Action::Allow(typed) => self.type_in_asked(typed),
            Action::Menu(kind) => self.toggle_menu(kind),
            #[cfg(feature = "screen")]
            Action::Switch(vt) => {
                if let crate::backend::Backend::Screen(screen) = &mut self.backend {
                    screen.change_vt(vt);
                }
            }
            Action::Close => {
                if let Some(window) = &self.focused {
                    self.close(window);
                }
            }
            Action::Fill => {
                if let Some(window) = self.focused.clone() {
                    self.toggle_fill(&window);
                }
            }
            Action::Sound(ask) => {
                if let Some(sound) = &self.sound {
                    let _ = sound.send(ask);
                }
            }
            Action::Picture(of) => self.take(of),
            Action::Back => self.leave_overview(),
            #[cfg(feature = "screen")]
            Action::Media(say) => crate::media::say(say),
            Action::Unpick => self.stop_picking(),
            Action::Shelf if self.asking() => {}
            Action::Shelf => self.toggle_shelf(),
            Action::Typed(typed) => self.type_in_shelf(typed),
            Action::Theme => self.wear(lemnis_settings::next_theme(self.theme)),
            Action::ShowAll => self.show_all(),
            Action::Full => match self.focused.clone() {
                Some(window) => self.centre(&window),
                None => {
                    let middle = self.view().centre();
                    self.fly(Camera::at(middle, MAX_ZOOM, area));
                }
            },
            Action::Zoom(factor) => {
                self.motion.zoom_by(self.camera, factor, self.room().centre());
                self.dirty = true;
            }
            Action::Go(dx, dy) => {
                let all: Vec<(Window, Rect)> = self
                    .windows
                    .iter()
                    .filter_map(|p| Some((p.window.clone(), p.rect()?)))
                    .collect();
                let here = self.focused.as_ref().and_then(|w| all.iter().find(|(o, _)| o == w));
                let from = here.map_or_else(|| self.view(), |(_, r)| *r);
                let rects: Vec<Rect> = all.iter().map(|(_, r)| *r).collect();
                if let Some(i) = place::toward(from, &rects, (dx, dy)) {
                    self.go_to(all[i].0.clone());
                }
            }
            Action::Next => {
                // The one longest unused: again and again, it goes round them all.
                if let Some(p) = self.windows.iter().find(|p| p.at.is_some()) {
                    self.go_to(p.window.clone());
                }
            }
        }
    }

    pub fn go_to(&mut self, window: Window) {
        self.focus(Some(window.clone()));
        if let Some(rect) = self.placed(&window).and_then(|p| p.rect()) {
            let zoom = self.motion.destination(self.camera).zoom;
            self.fly(Camera::for_window(rect, self.room_for(&window), zoom));
        }
    }

    // ---- pointer --------------------------------------------------------

    /// Where the pointer is on the canvas, for the app under it: it moved, or
    /// the canvas or a window did.
    pub fn refresh_pointer(&mut self) {
        let Some(pointer) = self.seat.get_pointer() else { return };
        if self.locked() {
            return;
        }
        // Apps know nothing of it while a part of the screen is chosen.
        if self.picking() {
            self.show_cursor(CursorImageStatus::Named(CursorIcon::Crosshair));
            return;
        }
        let at = self.camera.to_world(self.input.pointer);
        let over = if self.input.drag.is_some() || pointer.is_grabbed() { None } else { self.ui_over() };
        if self.ui.hover != over {
            let there = |o| matches!(o, Some(Over::Dock(_)));
            if there(over) && !there(self.ui.hover) {
                // Another may have changed it.
                self.act(Action::Sound(Ask::Look));
            }
            self.ui.hover = over;
            self.dirty = true;
        }
        let hit = if self.input.drag.is_some() || over.is_some() { None } else { self.hit(at) };
        let (under, part) = match hit {
            Some(Hit::App(_, surface, origin)) => (Some((surface, origin)), None),
            // Not while an app holds the pointer, or has a menu open.
            Some(Hit::Bar(window, part)) if !pointer.is_grabbed() => (None, Some((window, part))),
            _ => (None, None),
        };
        let event =
            MotionEvent { location: (at.x, at.y).into(), serial: Self::serial(), time: self.now() };
        pointer.motion(self, under.clone(), &event);
        pointer.frame(self);
        self.input.on = under.clone();
        self.grant_hold();
        if under.is_none() && !pointer.is_grabbed() {
            // While a side is dragged, the pointer stays as it was on it.
            let icon = match &self.input.drag {
                Some((Drag::Resize { edges, .. }, _)) => Part::Edge(*edges).cursor(),
                _ => part.as_ref().map_or(CursorIcon::Default, |(_, part)| part.cursor()),
            };
            self.show_cursor(CursorImageStatus::Named(icon));
        }
        if self.input.hover != part {
            self.input.hover = part;
            self.dirty = true;
        }
    }

    fn pointer_moved(&mut self) {
        if self.locked() {
            self.dirty = true;
            return;
        }
        let screen = self.input.pointer;
        let world = self.camera.to_world(screen);
        match &mut self.input.drag {
            Some((Drag::Pan { last, trail }, _)) => {
                let (dx, dy) = (screen.x - last.x, screen.y - last.y);
                *last = screen;
                let now = Instant::now();
                trail.retain(|(t, _)| (now - *t).as_secs_f64() < FLING_WINDOW);
                trail.push((now, screen));
                self.camera = self.camera.panned(-dx, -dy);
                self.dirty = true;
            }
            Some((Drag::Move { window, offset, from, wanted, .. }, _)) => {
                let (window, mut held, wanted) = (window.clone(), *offset, *wanted);
                let moved = (screen.x - from.x).hypot(screen.y - from.y) >= CLICK_PX;
                // A click moves nothing and sizes nothing.
                if moved {
                    if let Some(by) = self.unsnap(&window) {
                        held.x *= by;
                        if let Some((Drag::Move { offset, .. }, _)) = &mut self.input.drag {
                            *offset = held;
                        }
                    }
                }
                let at = ((world.x - held.x).round() as i32, (world.y - held.y).round() as i32);
                if let Some(p) = self.placed_mut(&window) {
                    p.at = Some(at.into());
                }
                if moved {
                    self.moving(&window, wanted);
                }
                self.dirty = true;
            }
            Some((Drag::Resize { window, edges, from, rect }, _)) => {
                let (dx, dy) = (world.x - from.x, world.y - from.y);
                let width = rect.width + if edges.left { -dx } else if edges.right { dx } else { 0.0 };
                let height = rect.height + if edges.top { -dy } else if edges.bottom { dy } else { 0.0 };
                let window = window.clone();
                let bar = self.placed(&window).map_or(0, |p| p.bar_height());
                Self::ask_size(&window, width, height - bar as f64, true);
            }
            Some((Drag::Choose { from }, _)) => {
                let from = *from;
                self.choosing(from);
            }
            None => self.at_corner(),
        }
        self.refresh_pointer();
        self.choose_under_pointer();
        self.dirty |= self.draws_pointer() || self.picking();
    }

    /// Ask an app for a size it can take.
    pub fn ask_size(window: &Window, width: f64, height: f64, resizing: bool) {
        let Some(toplevel) = window.toplevel() else { return };
        let (min, max) = with_states(toplevel.wl_surface(), |states| {
            let mut cached = states.cached_state.get::<SurfaceCachedState>();
            let data = cached.current();
            (data.min_size, data.max_size)
        });
        let limit = |v: f64, min: i32, max: i32| {
            let min = min.max(1);
            (v.round() as i32).clamp(min, if max == 0 { i32::MAX } else { max.max(min) })
        };
        toplevel.with_pending_state(|s| {
            s.size = Some((limit(width, min.w, max.w), limit(height, min.h, max.h)).into());
            if resizing {
                s.states.set(State::Resizing);
            }
        });
        toplevel.send_pending_configure();
    }

    fn button(&mut self, button: u32, state: ButtonState) {
        if self.locked() {
            return;
        }
        let Some(pointer) = self.seat.get_pointer() else { return };
        let pressed = state == ButtonState::Pressed;
        self.input.tap = None;
        // Not the end of a press that was there before.
        if self.picking() && (pressed || button != LEFT || self.picks_from()) {
            match button {
                LEFT => self.pick(pressed),
                _ if !pressed => self.stop_picking(),
                _ => {}
            }
            return;
        }
        if !pressed {
            if self.ui_release(button) {
                return;
            }
            if let Some((_, with)) = &self.input.drag {
                if *with == button {
                    self.end_drag(button);
                }
                return;
            }
            if button == LEFT {
                if let Some(armed) = self.input.armed.take() {
                    if self.input.hover.as_ref() == Some(&armed) {
                        match armed.1 {
                            Part::Close => self.close(&armed.0),
                            _ => self.toggle_fill(&armed.0),
                        }
                    }
                    return;
                }
            }
        } else if self.input.drag.is_some() {
            return;
        } else {
            if !pointer.is_grabbed() && self.ui_press(button) {
                return;
            }
            let at = self.camera.to_world(self.input.pointer);
            if button == LEFT && !pointer.is_grabbed() && self.pick_from_overview(at) {
                return;
            }
            let under = self.under(at);
            // An open menu closes by a press anywhere; that is its own affair.
            let menu = pointer.is_grabbed();
            if !menu {
                if let Some(Hit::Bar(window, part)) = self.hit(at) {
                    self.press_bar(window, part, button, at);
                    return;
                }
            }
            if under.is_some() || menu {
                self.motion.stop();
            }
            match &under {
                Some((window, ..)) if self.modifier_held() && button == LEFT && !menu => {
                    self.focus(Some(window.clone()));
                    self.begin_move(window.clone(), None);
                    return;
                }
                Some((window, ..)) if self.modifier_held() && button == RIGHT && !menu => {
                    self.focus(Some(window.clone()));
                    self.resize_nearest(window, at);
                    return;
                }
                Some((window, ..)) if !menu => self.focus(Some(window.clone())),
                None if !menu && (button == LEFT || button == MIDDLE) => {
                    self.focus(None);
                    self.motion.stop();
                    let last = self.input.pointer;
                    self.input.from_app = false;
                    // The left button draws a box, unless it is to move the
                    // canvas, as the middle one does.
                    let shift = self.seat.get_keyboard().is_some_and(|k| k.modifier_state().shift);
                    let choose = button == LEFT && !shift && !self.modifier_held()
                        && self.settings.get("canvas-drag") == "select";
                    let drag = if choose { Drag::Choose { from: at } } else { Drag::Pan { last, trail: vec![] } };
                    self.input.drag = Some((drag, button));
                    self.refresh_pointer();
                    return;
                }
                _ => {}
            }
        }
        let event = ButtonEvent { button, state, serial: Self::serial(), time: self.now() };
        pointer.button(self, &event);
        pointer.frame(self);
        if !pressed {
            // What the press held back: the window the pointer is over now.
            self.refresh_pointer();
        }
    }

    /// By the corner nearest to the pointer.
    fn resize_nearest(&mut self, window: &Window, at: Point) {
        if let Some(r) = self.placed(window).and_then(|p| p.rect()) {
            let c = r.centre();
            let (left, top) = (at.x < c.x, at.y < c.y);
            let edges = Edges { left, right: !left, top, bottom: !top };
            self.begin_resize(window.clone(), edges, None);
        }
    }

    /// A press on the frame Lemnis drew for a window.
    fn press_bar(&mut self, window: Window, part: Part, button: u32, at: Point) {
        self.motion.stop();
        self.focus(Some(window.clone()));
        let before = self.input.last_press.take();
        match (button, part) {
            (LEFT, _) if self.modifier_held() => self.begin_move(window, None),
            (RIGHT, _) if self.modifier_held() => self.resize_nearest(&window, at),
            (LEFT, Part::Title) => {
                if before.is_some_and(|(w, t)| w == window && t.elapsed() < DOUBLE_CLICK) {
                    self.toggle_fill(&window);
                    return;
                }
                self.input.last_press = Some((window.clone(), Instant::now()));
                self.begin_move(window, None);
                self.input.from_bar = true;
            }
            (LEFT, Part::Edge(edges)) => {
                self.begin_resize(window, edges, None);
                // Let go by the button it was taken with.
                if let Some((_, with)) = &mut self.input.drag {
                    *with = LEFT;
                }
            }
            (LEFT, Part::Close | Part::Fill) => self.input.armed = Some((window, part)),
            _ => {}
        }
    }

    fn toggle_fill(&mut self, window: &Window) {
        let on = self.placed(window).is_some_and(|p| p.restore.is_none());
        self.fill(window, on, State::Maximized);
    }

    /// The press an app was given becomes a drag of its window. Where it was
    /// pressed: an app waits for a few pixels before it asks, and those count.
    pub fn take_from_app(&mut self, serial: Serial) -> Option<Point> {
        let pointer = self.seat.get_pointer()?;
        let pressed = pointer.grab_start_data().map(|d| d.location);
        pointer.unset_grab(self, serial, self.now());
        pressed.map(|p| Point { x: p.x, y: p.y })
    }

    /// `pressed`: where on the canvas an app's title bar was, if it is one.
    pub fn begin_move(&mut self, window: Window, pressed: Option<Point>) {
        if self.locked() {
            return;
        }
        let Some(was) = self.placed(&window).and_then(|p| p.at) else { return };
        let from_app = pressed.is_some();
        let from = pressed.unwrap_or_else(|| self.camera.to_world(self.input.pointer));
        let offset = Point { x: from.x - was.x as f64, y: from.y - was.y as f64 };
        let from = self.input.pointer;
        self.input.from_app = from_app;
        self.input.from_bar = false;
        self.input.drag = Some((Drag::Move { window, offset, from, start: Instant::now(), was, wanted: None }, LEFT));
        self.pointer_moved();
    }

    pub fn begin_resize(&mut self, window: Window, edges: Edges, pressed: Option<Point>) {
        if self.locked() {
            return;
        }
        let from_app = pressed.is_some();
        let from = pressed.unwrap_or_else(|| self.camera.to_world(self.input.pointer));
        let Some(p) = self.placed_mut(&window) else { return };
        let Some(rect) = p.rect() else { return };
        p.anchor = Some(Anchor {
            right: edges.left.then_some((rect.x + rect.width) as i32),
            bottom: edges.top.then_some((rect.y + rect.height) as i32),
            last: false,
        });
        p.restore = None;
        let button = if from_app { LEFT } else { RIGHT };
        self.input.from_app = from_app;
        self.input.drag = Some((Drag::Resize { window, edges, from, rect }, button));
        self.refresh_pointer();
    }

    fn end_drag(&mut self, button: u32) {
        let Some((drag, _)) = self.input.drag.take() else { return };
        match drag {
            Drag::Pan { trail, last } => {
                let now = Instant::now();
                let first = trail.iter().find(|(t, _)| (now - *t).as_secs_f64() < FLING_WINDOW);
                if let Some((t, p)) = first {
                    let dt = (now - *t).as_secs_f64().max(0.008);
                    self.motion.fling((last.x - p.x) / dt, (last.y - p.y) / dt);
                }
                if !self.motion.busy() {
                    self.camera = self.camera.snapped();
                }
                self.dirty = true;
            }
            Drag::Move { window, from, start, was, wanted, .. } => {
                let p = self.input.pointer;
                if (p.x - from.x).hypot(p.y - from.y) >= CLICK_PX {
                    self.land(&window, wanted);
                } else {
                    self.marks.clear();
                }
                let still = (p.x - from.x).hypot(p.y - from.y) < CLICK_PX;
                // The modifier and a click: to that window.
                if !self.input.from_app && !self.input.from_bar && still && start.elapsed() < CLICK {
                    if let Some(p) = self.placed_mut(&window) {
                        p.at = Some(was);
                    }
                    self.centre(&window);
                }
            }
            Drag::Choose { from } => {
                let start = self.camera.to_screen(from);
                let p = self.input.pointer;
                if (p.x - start.x).hypot(p.y - start.y) >= CLICK_PX {
                    self.chose(from);
                    if !self.chosen.is_empty() {
                        self.mark_chosen();
                    }
                } else {
                    self.marks.clear();
                }
                self.dirty = true;
            }
            Drag::Resize { window, .. } => {
                if let Some(anchor) = self.placed_mut(&window).and_then(|p| p.anchor.as_mut()) {
                    anchor.last = true;
                }
                if let Some(toplevel) = window.toplevel() {
                    toplevel.with_pending_state(|s| s.states.unset(State::Resizing));
                    toplevel.send_pending_configure();
                }
            }
        }
        if self.input.from_app {
            // The seat still counts the button as down.
            if let Some(pointer) = self.seat.get_pointer() {
                let event = ButtonEvent {
                    button,
                    state: ButtonState::Released,
                    serial: Self::serial(),
                    time: self.now(),
                };
                pointer.button(self, &event);
                pointer.frame(self);
            }
        }
        self.refresh_pointer();
    }

    /// Whether a window is held, and the wheel is for its size.
    fn wheel_on_the_move(&mut self, notches: f64) -> bool {
        let Some((Drag::Move { window, wanted, .. }, _)) = &self.input.drag else { return false };
        let (window, mut wanted) = (window.clone(), *wanted);
        if notches == 0.0 || !self.settings.is_on("wheel-size") {
            return true;
        }
        // Alt is the other key only where Super is the window's.
        let tall = self.input.modifier == Modifier::Super
            && self.seat.get_keyboard().is_some_and(|k| k.modifier_state().alt);
        for _ in 0..notches.abs().round().max(1.0) as usize {
            wanted = self.wheel_size(&window, wanted, notches < 0.0, tall);
        }
        if let Some((Drag::Move { wanted: kept, .. }, _)) = &mut self.input.drag {
            *kept = wanted;
        }
        self.moving(&window, wanted);
        self.dirty = true;
        true
    }

    fn wheel<B: InputBackend>(&mut self, event: B::PointerAxisEvent) {
        if self.locked() {
            return;
        }
        let Some(pointer) = self.seat.get_pointer() else { return };
        let notches = |axis| event.amount_v120(axis).map(|v| v / 120.0);
        let amount = |axis| {
            event.amount(axis).unwrap_or_else(|| notches(axis).unwrap_or(0.0) * 15.0)
        };
        let (dx, dy) = (amount(Axis::Horizontal), amount(Axis::Vertical));
        let at = self.camera.to_world(self.input.pointer);
        let held = self.modifier_held();
        self.input.tap = None;
        if self.picking() {
            return;
        }
        if self.wheel_on_the_move(notches(Axis::Vertical).unwrap_or(0.0)) {
            return;
        }
        if !pointer.is_grabbed() && self.ui_over().is_some() {
            let steps = match event.source() {
                AxisSource::Finger => dy / 60.0,
                _ => notches(Axis::Vertical).unwrap_or(dy / 15.0),
            };
            self.ui_wheel(steps);
            return;
        }
        if !pointer.is_grabbed() && (held || self.under(at).is_none()) {
            // A touchpad moves the canvas; a wheel, or the modifier, zooms it.
            if event.source() == AxisSource::Finger && !held {
                self.motion.stop();
                self.camera = self.camera.panned(dx, dy);
                self.refresh_pointer();
            } else {
                let steps = notches(Axis::Vertical).unwrap_or(dy / 15.0);
                self.motion.zoom_by(self.camera, NOTCH.powf(-steps), self.input.pointer);
            }
            self.dirty = true;
            return;
        }
        let mut frame = AxisFrame::new(self.now()).source(event.source());
        for (axis, value) in [(Axis::Horizontal, dx), (Axis::Vertical, dy)] {
            if value != 0.0 {
                frame = frame.value(axis, value);
                if let Some(v120) = event.amount_v120(axis) {
                    frame = frame.v120(axis, v120 as i32);
                }
            } else if event.source() == AxisSource::Finger && event.amount(axis) == Some(0.0) {
                frame = frame.stop(axis);
            }
        }
        pointer.axis(self, frame);
        pointer.frame(self);
    }

    /// Whether a window has a menu open.
    pub fn has_menu(surface: &WlSurface) -> bool {
        PopupManager::popups_for_surface(surface).next().is_some()
    }
}
