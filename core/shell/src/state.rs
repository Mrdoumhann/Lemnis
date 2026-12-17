//! What is on the canvas, and where the view is.

use std::{
    ffi::{OsStr, OsString},
    path::Path,
    process::{Command, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};

use lemnis_canvas::{camera, place, Camera, Motion, Point, Rect};
use lemnis_pixels::{dock, Theme, UNIT};
use smithay::{
    backend::renderer::{element::Id, ImportMemWl},
    desktop::{PopupManager, Window, WindowSurfaceType},
    input::{pointer::CursorImageStatus, Seat, SeatState},
    output::Output,
    reexports::{
        calloop::{generic::Generic, EventLoop, Interest, LoopHandle, LoopSignal, Mode, PostAction},
        wayland_protocols::xdg::{
            decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode as Decoration,
            shell::server::xdg_toplevel,
        },
        wayland_server::{
            backend::{ClientData, ClientId, DisconnectReason},
            protocol::wl_surface::WlSurface,
            Display, DisplayHandle,
        },
    },
    utils::{IsAlive, Logical, Point as Spot, Size, SERIAL_COUNTER},
    wayland::{
        compositor::{CompositorClientState, CompositorState},
        cursor_shape::CursorShapeManagerState,
        dmabuf::{DmabufGlobal, DmabufState},
        fractional_scale::FractionalScaleManagerState,
        output::OutputManagerState,
        pointer_constraints::PointerConstraintsState,
        relative_pointer::RelativePointerManagerState,
        selection::{data_device::DataDeviceState, primary_selection::PrimarySelectionState},
        shell::xdg::{decoration::XdgDecorationState, XdgShellState},
        shm::ShmState,
        single_pixel_buffer::SinglePixelBufferState,
        socket::ListeningSocketSource,
        viewporter::ViewporterState,
        xdg_activation::XdgActivationState,
    },
};

use crate::{
    bar::{self, Bar, Part},
    backend::Backend,
    ending::Ending,
    input::Input,
    notices::Notices,
    render::Scene,
    settings,
    shot::Shot,
    sound::Sound,
    ui::Ui,
};

/// Between windows placed beside each other.
const GAP: f64 = 24.0;
const MARGIN: f64 = 60.0;

/// An app's window and where its frame is on the canvas.
pub struct Placed {
    pub window: Window,
    /// None until it has drawn itself, and so has a size.
    pub at: Option<Spot<i32, Logical>>,
    /// Where it goes back to from filling the screen.
    pub restore: Option<(Spot<i32, Logical>, Size<i32, Logical>)>,
    /// While its left or top side is resized: the side that stays.
    pub anchor: Option<Anchor>,
    pub entered: bool,
    /// Its title bar is Lemnis's.
    pub barred: bool,
    /// What that bar and line are made after.
    pub theme: &'static lemnis_pixels::Theme,
    /// The size it had before it was sized at an edge of the screen.
    pub snapped: Option<Size<i32, Logical>>,
    pub fullscreen: bool,
    pub bar: Option<Bar>,
    /// Of the line on three of its sides, of its shadow on two, and of the
    /// line round its corners below.
    pub lines: [Id; 7],
}

#[derive(Clone, Copy)]
pub struct Anchor {
    pub right: Option<i32>,
    pub bottom: Option<i32>,
    /// The pointer let go; the app may still answer with a last size.
    pub last: bool,
}

impl Placed {
    /// The whole frame, with the title bar, if it is Lemnis's, above `at`.
    pub fn rect(&self) -> Option<Rect> {
        let at = self.at?;
        let size = self.window.geometry().size;
        let bar = self.bar_height();
        Some(Rect::new(at.x as f64, (at.y - bar) as f64, size.w as f64, (size.h + bar) as f64))
    }

    pub fn bar_height(&self) -> i32 {
        if self.barred && !self.fullscreen { bar::height(self.theme) } else { 0 }
    }

    pub fn part_at(&self, at: Point, zoom: f64) -> Option<Part> {
        (self.bar_height() > 0).then(|| bar::part_at(self.theme, self.rect()?, at, zoom)).flatten()
    }

    pub fn surface(&self) -> &WlSurface {
        self.window.toplevel().expect("only Wayland windows are made").wl_surface()
    }
}

pub enum Hit {
    App(Window, WlSurface, Spot<f64, Logical>),
    Bar(Window, Part),
}

/// The protocols spoken with apps.
pub struct Protocols {
    pub compositor: CompositorState,
    pub xdg_shell: XdgShellState,
    pub shm: ShmState,
    pub seats: SeatState<Lemnis>,
    pub data_device: DataDeviceState,
    pub primary: PrimarySelectionState,
    /// For programs without a window, as wl-copy: what is copied, and to copy.
    pub control: smithay::wayland::selection::ext_data_control::DataControlState,
    pub control_wlr: smithay::wayland::selection::wlr_data_control::DataControlState,
    pub activation: XdgActivationState,
    pub dmabuf: DmabufState,
    /// None where the processor draws: apps then share plain memory.
    pub _dmabuf_global: Option<DmabufGlobal>,
    pub _output: OutputManagerState,
    pub _decoration: XdgDecorationState,
    pub _viewporter: ViewporterState,
    pub _scale: FractionalScaleManagerState,
    pub _cursor: CursorShapeManagerState,
    pub _pixel: SinglePixelBufferState,
    pub _constraints: PointerConstraintsState,
    pub _relative: RelativePointerManagerState,
}

pub struct Lemnis {
    pub display: DisplayHandle,
    pub socket: OsString,
    pub signal: LoopSignal,
    pub handle: LoopHandle<'static, Self>,
    pub ending: Option<Ending>,
    pub start: Instant,
    pub protocols: Protocols,
    pub popups: PopupManager,
    pub seat: Seat<Self>,
    pub input: Input,
    pub cursor: CursorImageStatus,
    pub dnd_icon: Option<WlSurface>,

    pub backend: Backend,
    pub output: Output,
    pub scene: Scene,
    pub settings: lemnis_settings::Settings,
    pub theme: &'static Theme,
    pub ui: Ui,
    pub notices: Notices,
    #[cfg(feature = "screen")]
    pub bus: Option<crate::bus::Bus>,
    #[cfg(feature = "screen")]
    pub lock: Option<crate::lock::Lock>,
    /// How many passwords were checked.
    #[cfg(feature = "screen")]
    pub attempts: u32,
    /// The computer waits with its sleep until this is closed.
    #[cfg(feature = "screen")]
    pub hold: Option<std::os::fd::OwnedFd>,
    pub sound: Option<Sound>,
    pub shot: Shot,
    pub x11: Option<crate::x11::X11>,
    pub clips: crate::clips::Clips,
    pub backdrop: crate::backdrop::Backdrop,
    /// Who is told what the user answers, and what they are asked now.
    #[cfg(feature = "screen")]
    pub agent: Option<std::sync::mpsc::Sender<crate::agent::Answer>>,
    #[cfg(feature = "screen")]
    pub tray: Option<crate::tray::Tray>,
    #[cfg(feature = "screen")]
    pub asked: Option<crate::agent::Asked>,
    /// For the computer to do when Lemnis has ended.
    #[cfg(feature = "screen")]
    pub then: Option<&'static str>,
    pub dirty: bool,

    /// The lowest first.
    pub windows: Vec<Placed>,
    /// Over the windows while one is moved.
    pub marks: Vec<crate::arrange::Seen>,
    /// Those a box was drawn round.
    pub chosen: Vec<Window>,
    /// Their outlines are up.
    pub outlined: bool,
    /// The pointer is in a corner of the screen, and it has done its thing.
    pub cornered: bool,
    /// Where the view was before all windows were shown to pick one.
    /// Where windows were before they were spread out to pick one.
    pub perf: crate::perf::Perf,
    pub spread: Vec<(Window, smithay::utils::Point<i32, smithay::utils::Logical>)>,
    pub overview: Option<Camera>,
    /// Where it was before it last flew somewhere.
    pub previous: Option<Camera>,
    /// Where those last put in order were, and how large.
    pub undone: Vec<(Window, Spot<i32, Logical>, Size<i32, Logical>)>,
    pub focused: Option<Window>,
    pub camera: Camera,
    pub motion: Motion,
    pub last_step: Option<Instant>,
    /// The middle of the view when the canvas was empty.
    pub home: Option<Point>,
    children: Vec<std::process::Child>,
}

impl Lemnis {
    pub fn new(
        event_loop: &EventLoop<'static, Self>,
        display: Display<Self>,
        mut backend: Backend,
        output: Output,
        scene: Scene,
        dmabuf: (DmabufState, Option<DmabufGlobal>),
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let dh = display.handle();
        let formats = backend.renderer().shm_formats();
        let mut seats = SeatState::new();
        let mut seat = seats.new_wl_seat(&dh, "seat0");
        // The layout comes from XKB_DEFAULT_LAYOUT and the like.
        seat.add_keyboard(Default::default(), 300, 30)?;
        seat.add_pointer();
        let primary = PrimarySelectionState::new::<Self>(&dh);
        let control = smithay::wayland::selection::ext_data_control::DataControlState::new::<Self, _>(&dh, Some(&primary), |_| true);
        let control_wlr = smithay::wayland::selection::wlr_data_control::DataControlState::new::<Self, _>(&dh, Some(&primary), |_| true);
        let protocols = Protocols {
            compositor: CompositorState::new::<Self>(&dh),
            xdg_shell: XdgShellState::new::<Self>(&dh),
            shm: ShmState::new::<Self>(&dh, vec![]),
            data_device: DataDeviceState::new::<Self>(&dh),
            activation: XdgActivationState::new::<Self>(&dh),
            dmabuf: dmabuf.0,
            _dmabuf_global: dmabuf.1,
            _output: OutputManagerState::new_with_xdg_output::<Self>(&dh),
            _decoration: XdgDecorationState::new::<Self>(&dh),
            _viewporter: ViewporterState::new::<Self>(&dh),
            _scale: FractionalScaleManagerState::new::<Self>(&dh),
            _cursor: CursorShapeManagerState::new::<Self>(&dh),
            _pixel: SinglePixelBufferState::new::<Self>(&dh),
            _constraints: PointerConstraintsState::new::<Self>(&dh),
            _relative: RelativePointerManagerState::new::<Self>(&dh),
            primary,
            control,
            control_wlr,
            seats,
        };
        let socket = Self::listen(event_loop, display)?;
        let chosen = lemnis_settings::Settings::read();
        let mut state = Self {
            display: dh,
            socket,
            signal: event_loop.get_signal(),
            handle: event_loop.handle(),
            ending: None,
            start: Instant::now(),
            protocols,
            popups: PopupManager::default(),
            seat,
            input: Input::new(settings::window_key(&chosen, backend.windowed())),
            cursor: CursorImageStatus::default_named(),
            dnd_icon: None,
            backend,
            output,
            scene,
            theme: settings::theme(&chosen),
            settings: chosen,
            ui: Ui::default(),
            notices: Notices::default(),
            #[cfg(feature = "screen")]
            bus: None,
            #[cfg(feature = "screen")]
            lock: None,
            #[cfg(feature = "screen")]
            attempts: 0,
            #[cfg(feature = "screen")]
            hold: None,
            sound: None,
            shot: Shot::default(),
            x11: None,
            clips: Default::default(),
            backdrop: Default::default(),
            #[cfg(feature = "screen")]
            agent: None,
            #[cfg(feature = "screen")]
            tray: None,
            #[cfg(feature = "screen")]
            asked: None,
            #[cfg(feature = "screen")]
            then: None,
            dirty: true,
            windows: Vec::new(),
            marks: Vec::new(),
            chosen: Vec::new(),
            outlined: false,
            cornered: false,
            perf: Default::default(),
            spread: Vec::new(),
            overview: None,
            previous: None,
            undone: Vec::new(),
            focused: None,
            camera: Camera::default(),
            motion: Motion::default(),
            last_step: None,
            home: None,
            children: Vec::new(),
        };
        state.protocols.shm.update_formats(formats);
        state.input.pointer = state.area().centre();
        Ok(state)
    }

    fn listen(
        event_loop: &EventLoop<'static, Self>,
        display: Display<Self>,
    ) -> Result<OsString, Box<dyn std::error::Error>> {
        let source = ListeningSocketSource::new_auto()?;
        let name = source.socket_name().to_os_string();
        let handle = event_loop.handle();
        handle.insert_source(source, |stream, _, state| {
            if let Err(e) = state.display.insert_client(stream, Arc::new(ClientState::default())) {
                tracing::warn!("an app could not connect: {e}");
            }
        })?;
        handle.insert_source(
            Generic::new(display, Interest::READ, Mode::Level),
            |_, display, state| {
                // Safety: the display is not dropped while the loop holds it.
                unsafe { display.get_mut().dispatch_clients(state)? };
                Ok(PostAction::Continue)
            },
        )?;
        Ok(name)
    }

    /// Open an app on the canvas, not on the desktop Lemnis runs in.
    pub fn spawn<S: AsRef<OsStr>>(&mut self, command: &[S], folder: Option<&Path>) {
        self.children.retain_mut(|c| matches!(c.try_wait(), Ok(None)));
        let Some((program, args)) = command.split_first() else { return };
        let mut start = Command::new(program);
        if let Some(folder) = folder {
            start.current_dir(folder);
        }
        // Each in the newer way if it can.
        let (gtk, qt) = match &self.x11 {
            Some(x11) => {
                start.env("DISPLAY", &x11.display);
                ("wayland,x11", "wayland;xcb")
            }
            None => {
                start.env_remove("DISPLAY");
                ("wayland", "wayland")
            }
        };
        let child = start
            .args(args)
            .env("WAYLAND_DISPLAY", &self.socket)
            .envs(self.pointer_look().map(|(theme, size)| [("XCURSOR_THEME", theme), ("XCURSOR_SIZE", size.to_string())]).into_iter().flatten())
            .env("XDG_SESSION_TYPE", "wayland")
            .env("GDK_BACKEND", gtk)
            .env("QT_QPA_PLATFORM", qt)
            .env("ELECTRON_OZONE_PLATFORM_HINT", "wayland")
            .stdin(Stdio::null())
            .spawn();
        match child {
            Ok(child) => self.children.push(child),
            Err(e) => tracing::error!("{:?} did not start: {e}", program.as_ref()),
        }
    }

    /// A password is asked for; nothing else goes on meanwhile.
    pub fn asking(&self) -> bool {
        #[cfg(feature = "screen")]
        return self.asked.is_some();
        #[cfg(not(feature = "screen"))]
        false
    }

    pub fn locked(&self) -> bool {
        #[cfg(feature = "screen")]
        return self.lock.is_some();
        #[cfg(not(feature = "screen"))]
        false
    }

    // ---- the view -------------------------------------------------------

    /// The screen, in its own units.
    pub fn area(&self) -> Rect {
        let size = self.output.current_mode().map(|m| m.size).unwrap_or_default().to_f64();
        let scale = self.scale();
        Rect::new(0.0, 0.0, size.w / scale, size.h / scale)
    }

    /// What the dock leaves of it.
    pub fn room(&self) -> Rect {
        let area = self.area();
        let taken = (dock::taken(self.theme) * UNIT) as f64;
        Rect::new(0.0, 0.0, area.width, (area.height - taken).max(1.0))
    }

    /// What a window has to itself: over the dock too, if it asked for all.
    pub fn room_for(&self, window: &Window) -> Rect {
        let all = self.placed(window).is_some_and(|p| p.fullscreen);
        if all { self.area() } else { self.room() }
    }

    pub fn scale(&self) -> f64 {
        self.output.current_scale().fractional_scale()
    }

    /// What of the canvas is on the screen.
    pub fn view(&self) -> Rect {
        self.camera.rect_to_world(self.area())
    }

    pub fn fly(&mut self, to: Camera) {
        self.previous = Some(self.camera);
        self.motion.fly(self.camera, to);
        self.dirty = true;
    }

    pub fn show_all(&mut self) {
        let rects: Vec<Rect> = self.windows.iter().filter_map(Placed::rect).collect();
        if let Some(all) = Rect::around(&rects) {
            self.fly(Camera::fitting(all, self.room(), MARGIN));
        }
    }

    pub fn centre(&mut self, window: &Window) {
        if let Some(rect) = self.placed(window).and_then(Placed::rect) {
            self.fly(Camera::for_window(rect, self.room_for(window), 1.0));
        }
    }

    /// Move the camera one step, if it is on its way.
    pub fn step(&mut self) {
        if !self.motion.busy() {
            self.last_step = None;
            return;
        }
        let now = Instant::now();
        let dt = self.last_step.map_or(1.0 / 60.0, |t| (now - t).as_secs_f64());
        self.last_step = Some(now);
        self.camera = self.motion.step(self.camera, dt, self.area());
        self.dirty = true;
        // The canvas moved under the pointer.
        self.refresh_pointer();
    }

    // ---- windows --------------------------------------------------------

    pub fn placed(&self, window: &Window) -> Option<&Placed> {
        self.windows.iter().find(|p| p.window == *window)
    }

    pub fn placed_mut(&mut self, window: &Window) -> Option<&mut Placed> {
        self.windows.iter_mut().find(|p| p.window == *window)
    }

    pub fn window_of(&self, surface: &WlSurface) -> Option<Window> {
        self.windows.iter().find(|p| p.surface() == surface).map(|p| p.window.clone())
    }

    /// The window at a point of the canvas, what it shows there, and where
    /// that begins.
    pub fn under(&self, at: Point) -> Option<(Window, WlSurface, Spot<f64, Logical>)> {
        match self.hit(at)? {
            Hit::App(window, surface, origin) => Some((window, surface, origin)),
            Hit::Bar(..) => None,
        }
    }

    /// The topmost at a point of the canvas: an app, or the frame Lemnis drew.
    pub fn hit(&self, point: Point) -> Option<Hit> {
        let at = Spot::<f64, Logical>::from((point.x, point.y));
        self.windows.iter().rev().find_map(|p| {
            // From the frame to where the app's drawing begins, shadow and all.
            let origin = p.at? - p.window.geometry().loc;
            if let Some((surface, inside)) =
                p.window.surface_under(at - origin.to_f64(), WindowSurfaceType::ALL)
            {
                return Some(Hit::App(p.window.clone(), surface, (origin + inside).to_f64()));
            }
            Some(Hit::Bar(p.window.clone(), p.part_at(point, self.camera.zoom)?))
        })
    }

    pub fn focus(&mut self, window: Option<Window>) {
        if self.focused == window && window.is_some() {
            return;
        }
        if let Some(window) = &window {
            if let Some(i) = self.windows.iter().position(|p| p.window == *window) {
                let placed = self.windows.remove(i);
                self.windows.push(placed);
            }
        }
        for p in &self.windows {
            p.window.set_activated(Some(&p.window) == window.as_ref());
            if let Some(toplevel) = p.window.toplevel() {
                if toplevel.is_initial_configure_sent() {
                    toplevel.send_pending_configure();
                }
            }
        }
        let surface = window.as_ref().and_then(|w| w.toplevel()).map(|t| t.wl_surface().clone());
        self.focused = window;
        self.dirty = true;
        // Locked, the apps hear of it later.
        if self.locked() {
            return;
        }
        if let Some(keyboard) = self.seat.get_keyboard() {
            keyboard.set_focus(self, surface, SERIAL_COUNTER.next_serial());
        }
    }

    /// The first time a window has something to show: give it a place.
    pub fn arrive(&mut self, window: &Window) {
        let size = window.geometry().size;
        let Some(index) = self.windows.iter().position(|p| p.window == *window) else { return };
        if self.windows[index].at.is_some() || size.w <= 0 || size.h <= 0 {
            return;
        }
        let bar = self.windows[index].bar_height();
        let (width, height) = (size.w as f64, (size.h + bar) as f64);
        let parent = window
            .toplevel()
            .and_then(|t| t.parent())
            .and_then(|s| self.window_of(&s))
            .and_then(|w| self.placed(&w).and_then(Placed::rect));
        let at = if let Some(parent) = parent {
            let c = parent.centre();
            Point { x: c.x - width / 2.0, y: c.y - height / 2.0 }
        } else {
            let occupied: Vec<Rect> = self.windows.iter().filter_map(Placed::rect).collect();
            if occupied.is_empty() {
                let view = self.motion.destination(self.camera).rect_to_world(self.room());
                self.home = Some(view.centre());
            }
            let home = self.home.unwrap_or_default();
            let near = self.focused.as_ref().and_then(|w| self.placed(w)).and_then(Placed::rect);
            place::cluster_spot(&occupied, (width, height), home, near, GAP)
        };
        self.windows[index].at = Some((at.x.round() as i32, at.y.round() as i32 + bar).into());
        self.focus(Some(window.clone()));
        self.reveal(window);
        self.refresh_pointer();
    }

    /// Fly to a window that is not whole in view.
    pub fn reveal(&mut self, window: &Window) {
        let Some(rect) = self.placed(window).and_then(Placed::rect) else { return };
        let to = self.motion.destination(self.camera);
        let room = self.room_for(window);
        if camera::visible_share(to.rect_to_screen(rect), room) < 0.99 {
            self.fly(Camera::for_window(rect, room, to.zoom));
        }
    }

    pub fn leave(&mut self, surface: &WlSurface) {
        let Some(window) = self.window_of(surface) else { return };
        self.windows.retain(|p| p.window != window);
        self.input.forget(&window);
        self.save_clip();
        if self.focused.as_ref() == Some(&window) {
            self.focused = None;
            let next = self.windows.iter().rev().find(|p| p.at.is_some());
            self.focus(next.map(|p| p.window.clone()));
        }
        if self.windows.is_empty() {
            self.home = None;
        }
        self.dirty = true;
        self.refresh_pointer();
    }

    /// A side that is not being dragged stays where it is.
    pub fn keep_anchor(&mut self, window: &Window) {
        let size = window.geometry().size;
        let Some(p) = self.placed_mut(window) else { return };
        let (Some(anchor), Some(at)) = (p.anchor, p.at.as_mut()) else { return };
        if let Some(right) = anchor.right {
            at.x = right - size.w;
        }
        if let Some(bottom) = anchor.bottom {
            at.y = bottom - size.h;
        }
        if anchor.last {
            p.anchor = None;
        }
    }

    /// As big as the screen at 100%, and back.
    pub fn fill(&mut self, window: &Window, on: bool, state: xdg_toplevel::State) {
        let all = on && state == xdg_toplevel::State::Fullscreen;
        let area = if all { self.area() } else { self.room() };
        let Some(toplevel) = window.toplevel().cloned() else { return };
        let Some(p) = self.placed_mut(window) else { return };
        let current = p.at.map(|at| (at, p.window.geometry().size));
        p.fullscreen = all;
        // Before its first picture, what it asked for is all there is to go by.
        let asked = toplevel.with_pending_state(|s| s.decoration_mode) == Some(Decoration::ServerSide);
        let bar = if asked && !p.fullscreen { bar::height(p.theme) } else { 0 };
        let size = if on {
            p.restore = p.restore.or(current);
            Some((area.width as i32, area.height as i32 - bar).into())
        } else {
            let before = p.restore.take();
            if let Some((at, _)) = before {
                p.at = Some(at);
            }
            before.map(|(_, size)| size)
        };
        let at = p.at;
        toplevel.with_pending_state(|s| {
            s.size = size;
            if on {
                s.states.set(state);
            } else {
                s.states.unset(xdg_toplevel::State::Maximized);
                s.states.unset(xdg_toplevel::State::Fullscreen);
            }
        });
        // An app waits for an answer, also when nothing changes.
        if toplevel.is_initial_configure_sent() {
            toplevel.send_configure();
        }
        if let (Some(at), Some(size)) = (at, size) {
            let (y, height) = (at.y - bar, size.h + bar);
            let rect = Rect::new(at.x as f64, y as f64, size.w as f64, height as f64);
            self.fly(Camera::for_window(rect, area, 1.0));
        }
    }

    /// The dock is as high as the theme has it: those that fill what it leaves
    /// do so again.
    pub fn refit(&mut self) {
        let room = self.room();
        for p in self.windows.iter().filter(|p| p.restore.is_some() && !p.fullscreen) {
            let Some(toplevel) = p.window.toplevel() else { continue };
            let size = (room.width as i32, room.height as i32 - p.bar_height());
            toplevel.with_pending_state(|s| s.size = Some(size.into()));
            toplevel.send_pending_configure();
        }
    }

    pub fn close(&self, window: &Window) {
        if let Some(toplevel) = window.toplevel() {
            toplevel.send_close();
        }
    }

    /// After each round of events.
    pub fn after_events(&mut self) {
        self.windows.retain(|p| p.window.alive());
        self.popups.cleanup();
        self.end_if_empty();
        if (self.dirty || self.motion.busy()) && self.backend.ready() {
            self.draw();
        }
        if let Err(e) = self.display.flush_clients() {
            tracing::warn!("writing to the apps failed: {e}");
        }
    }

    /// Tell the apps it is time for their next picture: at once those that
    /// are seen, the others once a second.
    pub fn send_frames(&mut self) {
        let time = self.start.elapsed();
        let view = self.view();
        let output = self.output.clone();
        for p in &mut self.windows {
            let box_ = p.window.bbox_with_popups();
            let origin = p.at.unwrap_or_default() - p.window.geometry().loc + box_.loc;
            let seen = p.at.is_none()
                || (origin.x as f64) < view.x + view.width
                    && (origin.y as f64) < view.y + view.height
                    && (origin.x + box_.size.w) as f64 > view.x
                    && (origin.y + box_.size.h) as f64 > view.y;
            if !p.entered {
                p.entered = true;
                output.enter(p.surface());
            }
            p.window.send_frame(&output, time, Some(Duration::from_secs(1)), |_, _| {
                seen.then(|| output.clone())
            });
        }
    }
}

#[derive(Default)]
pub struct ClientState {
    pub compositor: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, _: ClientId) {}
    fn disconnected(&self, _: ClientId, _: DisconnectReason) {}
}
