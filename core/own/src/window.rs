//! One window, what is drawn in it, and what the user does there. An app of
//! Lemnis only says what its page looks like and what its parts do.

use std::{
    io::{Read, Write},
    sync::Arc,
    time::Duration,
};

use lemnis_pixels::{Image, Theme, UNIT};
use lemnis_settings::{Settings, Watch};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    data_device_manager::{
        data_device::{DataDevice, DataDeviceHandler},
        data_offer::{DataOfferHandler, DragOffer},
        data_source::{CopyPasteSource, DataSourceHandler, DragSource},
        DataDeviceManagerState, ReadPipe, WritePipe,
    },
    delegate_compositor, delegate_data_device, delegate_keyboard, delegate_output, delegate_pointer, delegate_registry,
    delegate_seat, delegate_shm, delegate_xdg_shell, delegate_xdg_window,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::{
            channel::{self, Sender},
            generic::Generic,
            timer::{TimeoutAction, Timer},
            EventLoop, Interest, LoopHandle, Mode, PostAction,
        },
        calloop_wayland_source::WaylandSource,
        client::{
            delegate_noop,
            globals::registry_queue_init,
            protocol::{
                wl_data_device::WlDataDevice, wl_data_device_manager::DndAction, wl_data_source::WlDataSource,
                wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface,
            },
            Connection, Dispatch, QueueHandle,
        },
        protocols::wp::{
            fractional_scale::v1::client::{
                wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
                wp_fractional_scale_v1::{Event as ScaleEvent, WpFractionalScaleV1},
            },
            viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
        },
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers},
        pointer::{CursorIcon, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec, ThemedPointer},
        Capability, SeatHandler, SeatState,
    },
    shell::{
        xdg::{
            window::{Window, WindowConfigure, WindowDecorations, WindowHandler},
            XdgShell,
        },
        WaylandSurface,
    },
    shm::{slot::SlotPool, Shm, ShmHandler},
};

use crate::page::{Area, Page, Spot};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Key {
    Letter(char),
    Enter,
    Escape,
    Back,
    Delete,
    Tab,
    Left,
    Right,
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    F2,
    F5,
    F9,
    F10,
}

impl Key {
    fn from(event: &KeyEvent) -> Option<Self> {
        Some(match event.keysym {
            Keysym::Return | Keysym::KP_Enter => Self::Enter,
            Keysym::Escape => Self::Escape,
            Keysym::BackSpace => Self::Back,
            Keysym::Delete | Keysym::KP_Delete => Self::Delete,
            Keysym::Tab | Keysym::ISO_Left_Tab => Self::Tab,
            Keysym::Left => Self::Left,
            Keysym::Right => Self::Right,
            Keysym::Up => Self::Up,
            Keysym::Down => Self::Down,
            Keysym::Page_Up => Self::PageUp,
            Keysym::Page_Down => Self::PageDown,
            Keysym::Home => Self::Home,
            Keysym::End => Self::End,
            Keysym::F2 => Self::F2,
            Keysym::F5 => Self::F5,
            Keysym::F9 => Self::F9,
            Keysym::F10 => Self::F10,
            sym => Self::Letter(sym.key_char().filter(|c| !c.is_control())?),
        })
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Held {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Button {
    Left,
    Middle,
    Right,
    /// The mouse's own back and forward.
    Back,
    Forward,
}

/// A press on a part of the page.
#[derive(Debug, Clone, Copy)]
pub struct Press {
    pub spot: Spot,
    pub button: Button,
    /// The second of two, soon after each other.
    pub double: bool,
    /// How far along the part, from 0 to 1.
    pub along: f64,
    /// Where on the page.
    pub at: (i32, i32),
    pub held: Held,
}

/// The same thing in several kinds, the best first.
pub type Given = Vec<(&'static str, Vec<u8>)>;

/// What an app asks of the window it is in.
pub enum Want {
    Copy(Given),
    Paste,
    /// The mouse takes it along, to any window: it looks like this.
    Drag(Given, Image),
    /// The window is done.
    Close,
}

enum Heard {
    Thread,
    /// What was copied or let go here: of which kind, and where.
    Given(&'static str, Vec<u8>, Option<(i32, i32)>),
}

/// For threads: what they found is there to be taken.
#[derive(Clone)]
pub struct Wake(Sender<Heard>);

#[cfg(test)]
impl Wake {
    pub fn for_test() -> Self {
        Self(channel::channel().0)
    }
}

impl Wake {
    pub fn wake(&self) {
        let _ = self.0.send(Heard::Thread);
    }
}

/// The kinds of written text, for `takes`.
pub const TEXT: &[&str] = &["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];

pub trait App {
    /// The name of its desktop file.
    fn id(&self) -> &'static str;
    fn title(&self) -> String;
    /// In Lemnis pixels, to begin with, and at least.
    fn size(&self) -> ((i32, i32), (i32, i32));
    fn draw(&mut self, page: &mut Page);
    fn press(&mut self, press: Press);
    /// The left button is held on a part, and the pointer moved along it.
    fn drag(&mut self, _spot: Spot, _along: f64, _by: (f64, f64)) {}
    fn typed(&mut self, _key: Key, _held: Held) {}
    /// Down is more than 0.
    fn wheel(&mut self, _steps: f64, _at: (i32, i32), _held: Held) {}
    /// The left button is let go, after a press on that part.
    fn released(&mut self, _spot: Spot) {}
    /// A thread has something, the settings changed, or it is time again.
    /// Whether there is something new to see.
    fn heard(&mut self) -> bool {
        true
    }
    /// Since it was last asked.
    fn wants(&mut self) -> Vec<Want> {
        Vec::new()
    }
    /// The kinds it can be given, the best first; whether also by the mouse.
    fn takes(&self) -> (&'static [&'static str], bool) {
        (&[], false)
    }
    /// Pasted, or let go at a place.
    /// The keys held as something is dropped, told just before `given`.
    fn keys_held(&mut self, _held: Held) {}
    fn given(&mut self, _kind: &'static str, _data: Vec<u8>, _at: Option<(i32, i32)>) {}
    /// To be woken again and again.
    fn every(&self) -> Option<Duration> {
        None
    }
    fn is_done(&self) -> bool {
        false
    }
}

struct Host {
    app: Box<dyn App>,
    registry: RegistryState,
    seats: SeatState,
    outputs: OutputState,
    shm: Shm,
    compositor: CompositorState,
    pool: SlotPool,
    window: Window,
    viewport: Option<WpViewport>,
    loop_handle: LoopHandle<'static, Host>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<ThemedPointer>,
    held: Held,
    /// Of the last key or press, which Lemnis wants to see before it gives
    /// the keyboard's or the mouse's things.
    serial: u32,
    hear: Sender<Heard>,
    copying: Option<DataDeviceManagerState>,
    device: Option<DataDevice>,
    copied: Option<(CopyPasteSource, Arc<Given>)>,
    dragged: Option<(DragSource, Arc<Given>, wl_surface::WlSurface)>,
    dropped: Option<DragOffer>,
    /// In the canvas's units.
    size: (u32, u32),
    /// Of 120.
    scale: u32,
    theme: &'static Theme,
    title: String,
    hover: Option<(f64, f64)>,
    /// What can be pressed on the page as it was drawn last.
    spots: Vec<(Area, Spot)>,
    armed: Option<(Area, Spot)>,
    last_press: Option<(Spot, u32)>,
    configured: bool,
    /// The last picture is not shown yet.
    waiting: bool,
    dirty: bool,
    done: bool,
}

fn theme() -> &'static Theme {
    lemnis_settings::theme(&Settings::read().get("theme"))
}

pub fn run(make: impl FnOnce(Wake) -> Box<dyn App>) -> Result<(), Box<dyn std::error::Error>> {
    let connection = Connection::connect_to_env()?;
    let (globals, queue) = registry_queue_init::<Host>(&connection)?;
    let qh = queue.handle();
    let mut event_loop: EventLoop<Host> = EventLoop::try_new()?;
    let handle = event_loop.handle();
    WaylandSource::new(connection, queue).insert(handle.clone()).map_err(|e| e.to_string())?;

    let (wake, woken) = channel::channel();
    let hear = wake.clone();
    let app = make(Wake(wake));
    handle.insert_source(woken, |event, _, host: &mut Host| match event {
        channel::Event::Msg(Heard::Given(kind, data, at)) => {
            if let Some(offer) = host.dropped.take().filter(|_| at.is_some()) {
                offer.finish();
                offer.destroy();
            }
            host.app.keys_held(host.held);
            host.app.given(kind, data, at);
            host.dirty = true;
        }
        _ => host.dirty |= host.app.heard(),
    })?;
    match Watch::new() {
        Ok(watch) => {
            handle.insert_source(Generic::new(watch, Interest::READ, Mode::Level), |_, watch, host: &mut Host| {
                watch.heard();
                host.theme = theme();
                host.app.heard();
                host.dirty = true;
                Ok(PostAction::Continue)
            })?;
        }
        Err(e) => eprintln!("changes of the settings are not heard: {e}"),
    }
    if let Some(time) = app.every() {
        handle.insert_source(Timer::from_duration(time), move |_, _, host: &mut Host| {
            host.dirty |= host.app.heard();
            // It may want to be asked sooner, or later, than before.
            TimeoutAction::ToDuration(host.app.every().unwrap_or(time))
        })?;
    }

    let compositor = CompositorState::bind(&globals, &qh)?;
    let shell = XdgShell::bind(&globals, &qh)?;
    let shm = Shm::bind(&globals, &qh)?;
    let window = shell.create_window(compositor.create_surface(&qh), WindowDecorations::RequestServer, &qh);
    let (usual, least) = app.size();
    let units = |(w, h): (i32, i32)| ((w * UNIT) as u32, (h * UNIT) as u32);
    window.set_app_id(app.id());
    window.set_min_size(Some(units(least)));
    let viewporter: Option<WpViewporter> = globals.bind(&qh, 1..=1, ()).ok();
    let scales: Option<WpFractionalScaleManagerV1> = globals.bind(&qh, 1..=1, ()).ok();
    let viewport = viewporter.map(|v| v.get_viewport(window.wl_surface(), &qh, ()));
    if let Some(scales) = scales.filter(|_| viewport.is_some()) {
        scales.get_fractional_scale(window.wl_surface(), &qh, ());
    }
    let size = units(usual);
    let mut host = Host {
        title: app.title(),
        app,
        registry: RegistryState::new(&globals),
        seats: SeatState::new(&globals, &qh),
        outputs: OutputState::new(&globals, &qh),
        pool: SlotPool::new((size.0 * size.1 * 4) as usize, &shm)?,
        shm,
        compositor,
        window,
        viewport,
        loop_handle: handle,
        keyboard: None,
        pointer: None,
        held: Held::default(),
        serial: 0,
        hear,
        copying: DataDeviceManagerState::bind(&globals, &qh).ok(),
        device: None,
        copied: None,
        dragged: None,
        dropped: None,
        size,
        scale: 120,
        theme: theme(),
        hover: None,
        spots: Vec::new(),
        armed: None,
        last_press: None,
        configured: false,
        waiting: false,
        dirty: true,
        done: false,
    };
    host.window.set_title(host.title.clone());
    host.window.commit();
    while !host.done && !host.app.is_done() {
        event_loop.dispatch(None, &mut host)?;
        for want in host.app.wants() {
            host.give(want, &qh);
        }
        if host.dirty && host.configured && !host.waiting {
            host.paint(&qh);
        }
    }
    Ok(())
}

impl Host {
    fn at(&self) -> Option<(i32, i32)> {
        self.hover.map(|(x, y)| ((x / UNIT as f64).floor() as i32, (y / UNIT as f64).floor() as i32))
    }

    fn paint(&mut self, qh: &QueueHandle<Self>) {
        self.dirty = false;
        let (wide, high) = self.size;
        let unit = |v: u32| (v as i32 + UNIT - 1) / UNIT;
        let scale = self.scale as f64 / 120.0;
        let density = UNIT as f64 * scale;
        let mut page = lemnis_pixels::at_density(density, || Page::new(self.theme, unit(wide), unit(high), self.at()));
        page.unit = density;
        lemnis_pixels::at_density(density, || self.app.draw(&mut page));
        let title = self.app.title();
        if title != self.title {
            self.window.set_title(title.clone());
            self.title = title;
        }
        let px = |v: u32| ((v as f64 * scale).round() as i32).max(1);
        let (width, height) = (px(wide), px(high));
        let made = self.pool.create_buffer(width, height, width * 4, wl_shm::Format::Xrgb8888);
        let Ok((buffer, canvas)) = made else {
            eprintln!("there is no memory for a picture");
            return;
        };
        crate::page::WORDS.with(|words| page.put_on(canvas, (width, height), &mut words.borrow_mut()));
        self.spots = page.spots;
        let surface = self.window.wl_surface();
        if let Some(viewport) = &self.viewport {
            viewport.set_destination(wide as i32, high as i32);
        }
        surface.damage_buffer(0, 0, width, height);
        surface.frame(qh, surface.clone());
        if buffer.attach_to(surface).is_ok() {
            self.waiting = true;
        }
        self.window.commit();
    }

    fn key(&mut self, event: &KeyEvent) {
        if let Some(key) = Key::from(event) {
            self.app.typed(key, self.held);
            self.dirty = true;
        }
    }

    fn give(&mut self, want: Want, qh: &QueueHandle<Self>) {
        if matches!(want, Want::Close) {
            self.done = true;
            return;
        }
        let (Some(copying), Some(device)) = (&self.copying, &self.device) else { return };
        let kinds = |given: &Given| given.iter().map(|(kind, _)| *kind).collect::<Vec<_>>();
        match want {
            Want::Copy(given) => {
                let source = copying.create_copy_paste_source(qh, kinds(&given));
                source.set_selection(device, self.serial);
                self.copied = Some((source, Arc::new(given)));
            }
            Want::Close => {}
            Want::Paste => {
                let Some(offer) = device.data().selection_offer() else { return };
                let Some(kind) = self.best(|all| offer.with_mime_types(all)) else { return };
                if let Ok(pipe) = offer.receive(kind.into()) {
                    self.read(kind, pipe, None);
                }
            }
            Want::Drag(given, picture) => {
                let source = copying.create_drag_and_drop_source(qh, kinds(&given), DndAction::Copy);
                let icon = self.compositor.create_surface(qh);
                source.start_drag(device, self.window.wl_surface(), Some(&icon), self.serial);
                let (w, h) = (picture.width * UNIT, picture.height * UNIT);
                if let Ok((buffer, canvas)) = self.pool.create_buffer(w, h, w * 4, wl_shm::Format::Argb8888) {
                    for (i, out) in canvas.chunks_exact_mut(4).enumerate() {
                        let (x, y) = (i as i32 % w / UNIT, i as i32 / w / UNIT);
                        out.copy_from_slice(&picture.at(x, y).to_le_bytes());
                    }
                    let _ = buffer.attach_to(&icon);
                    icon.damage_buffer(0, 0, w, h);
                }
                icon.commit();
                self.armed = None;
                if let Some((_, _, icon)) = self.dragged.replace((source, Arc::new(given), icon)) {
                    icon.destroy();
                }
            }
        }
    }

    fn best(&self, has: impl Fn(&dyn Fn(&[String]) -> Option<&'static str>) -> Option<&'static str>) -> Option<&'static str> {
        let wanted = self.app.takes().0;
        has(&|all| wanted.iter().find(|w| all.iter().any(|a| a == *w)).copied())
    }

    fn read(&self, kind: &'static str, pipe: ReadPipe, at: Option<(i32, i32)>) {
        let hear = self.hear.clone();
        std::thread::spawn(move || {
            let mut data = Vec::new();
            let _ = pipe.take(16 << 20).read_to_end(&mut data);
            let _ = hear.send(Heard::Given(kind, data, at));
        });
    }

    fn end_drag(&mut self) {
        if let Some((_, _, icon)) = self.dragged.take() {
            icon.destroy();
        }
    }

    fn under(&self) -> Option<(Area, Spot)> {
        let at = self.at()?;
        self.spots.iter().rev().find(|(area, _)| area.has(at)).copied()
    }

    /// How far along a part the pointer is.
    fn along(&self, area: Area) -> f64 {
        let x = self.hover.map_or(0.0, |(x, _)| x / UNIT as f64);
        ((x - area.x as f64) / area.width.max(1) as f64).clamp(0.0, 1.0)
    }
}

impl PointerHandler for Host {
    fn pointer_frame(&mut self, c: &Connection, _: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        for event in events {
            let before = self.hover;
            match event.kind {
                PointerEventKind::Enter { .. } => {
                    self.hover = Some(event.position);
                    if let Some(pointer) = &self.pointer {
                        let _ = pointer.set_cursor(c, CursorIcon::Default);
                    }
                }
                PointerEventKind::Leave { .. } => {
                    self.hover = None;
                    self.armed = None;
                }
                PointerEventKind::Motion { .. } => {
                    self.hover = Some(event.position);
                    if let Some((area, spot)) = self.armed {
                        let by = before.map_or((0.0, 0.0), |(x, y)| (event.position.0 - x, event.position.1 - y));
                        self.app.drag(spot, self.along(area), by);
                    }
                }
                PointerEventKind::Press { button, time, serial } => {
                    self.serial = serial;
                    self.hover = Some(event.position);
                    let button = match button {
                        0x110 => Button::Left,
                        0x111 => Button::Right,
                        0x112 => Button::Middle,
                        0x113 => Button::Back,
                        0x114 => Button::Forward,
                        _ => continue,
                    };
                    let Some((area, spot)) = self.under() else { continue };
                    let double = button == Button::Left
                        && self.last_press.take().is_some_and(|(s, t)| s == spot && time.wrapping_sub(t) < 400);
                    if button == Button::Left {
                        self.armed = Some((area, spot));
                        self.last_press = Some((spot, time)).filter(|_| !double);
                    }
                    let press = Press {
                        spot, button, double, along: self.along(area), at: self.at().unwrap_or_default(), held: self.held,
                    };
                    self.app.press(press);
                }
                PointerEventKind::Release { button, .. } => {
                    if let Some((_, spot)) = self.armed.take_if(|_| button == 0x110) {
                        self.app.released(spot);
                    }
                }
                PointerEventKind::Axis { vertical, .. } => {
                    let steps = if vertical.discrete != 0 { vertical.discrete as f64 } else { vertical.absolute / 15.0 };
                    if steps != 0.0 {
                        self.app.wheel(steps, self.at().unwrap_or_default(), self.held);
                    }
                }
            }
            self.dirty = true;
        }
    }
}

impl KeyboardHandler for Host {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32, _: &[u32], _: &[Keysym]) {}

    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32) {
        self.held = Held::default();
    }

    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, serial: u32, event: KeyEvent) {
        self.serial = serial;
        self.key(&event);
    }

    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: KeyEvent) {}

    fn update_modifiers(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, m: Modifiers, _: u32) {
        self.held = Held { ctrl: m.ctrl, shift: m.shift, alt: m.alt };
    }
}

impl WindowHandler for Host {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window) {
        self.done = true;
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window, configure: WindowConfigure, _: u32) {
        if let (Some(w), Some(h)) = configure.new_size {
            self.size = (w.get(), h.get());
        }
        self.configured = true;
        // It waits for a picture of that size, not for the next time.
        self.waiting = false;
        self.dirty = true;
    }
}

impl CompositorHandler for Host {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: i32) {}
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}

    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {
        self.waiting = false;
    }

    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl SeatHandler for Host {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, capability: Capability) {
        if self.device.is_none() {
            self.device = self.copying.as_ref().map(|c| c.get_data_device(qh, &seat));
        }
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            let again = Box::new(|host: &mut Host, _: &wl_keyboard::WlKeyboard, event: KeyEvent| host.key(&event));
            self.keyboard =
                self.seats.get_keyboard_with_repeat(qh, &seat, None, self.loop_handle.clone(), again).ok();
        }
        if capability == Capability::Pointer && self.pointer.is_none() {
            let surface = self.compositor.create_surface(qh);
            self.pointer =
                self.seats.get_pointer_with_theme(qh, &seat, self.shm.wl_shm(), surface, ThemeSpec::System).ok();
        }
    }

    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, capability: Capability) {
        match capability {
            Capability::Keyboard => drop(self.keyboard.take().map(|k| k.release())),
            Capability::Pointer => drop(self.pointer.take()),
            _ => {}
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl Host {
    /// Something is held over the window: what of it can be taken.
    fn offered(&mut self, at: (f64, f64)) {
        self.hover = Some(at);
        self.dirty = true;
        let Some(offer) = self.device.as_ref().and_then(|d| d.data().drag_offer()) else { return };
        let kind = self.best(|all| offer.with_mime_types(all)).filter(|_| self.app.takes().1);
        let action = if kind.is_some() { DndAction::Copy } else { DndAction::None };
        offer.set_actions(action, action);
        offer.accept_mime_type(offer.serial, kind.map(String::from));
    }
}

impl DataDeviceHandler for Host {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, x: f64, y: f64, _: &wl_surface::WlSurface) {
        self.offered((x, y));
    }

    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
        self.hover = None;
        self.dirty = true;
    }

    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, x: f64, y: f64) {
        self.offered((x, y));
    }

    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}

    fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
        let Some(offer) = self.device.as_ref().and_then(|d| d.data().drag_offer()) else { return };
        let kind = self.best(|all| offer.with_mime_types(all)).filter(|_| self.app.takes().1);
        if let Some((kind, pipe)) = kind.and_then(|k| Some((k, offer.receive(k.into()).ok()?))) {
            self.read(kind, pipe, Some(self.at().unwrap_or_default()));
            self.dropped = Some(offer);
        }
    }
}

impl DataOfferHandler for Host {
    fn source_actions(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
    fn selected_action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
}

impl DataSourceHandler for Host {
    fn accept_mime(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: Option<String>) {}

    fn send_request(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource, kind: String, mut pipe: WritePipe) {
        let copied = self.copied.iter().find(|(s, _)| s.inner() == source).map(|(_, given)| given);
        let dragged = || self.dragged.iter().find(|(s, ..)| s.inner() == source).map(|(_, given, _)| given);
        let Some(given) = copied.or_else(dragged).cloned() else { return };
        std::thread::spawn(move || {
            if let Some((_, data)) = given.iter().find(|(k, _)| *k == kind) {
                let _ = pipe.write_all(data);
            }
        });
    }

    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource) {
        self.copied.take_if(|(s, _)| s.inner() == source);
        if self.dragged.as_ref().is_some_and(|(s, ..)| s.inner() == source) {
            self.end_drag();
        }
    }

    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}

    fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {
        self.end_drag();
    }

    fn action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: DndAction) {}
}

impl OutputHandler for Host {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl ShmHandler for Host {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for Host {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

impl Dispatch<WpFractionalScaleV1, ()> for Host {
    fn event(host: &mut Self, _: &WpFractionalScaleV1, event: ScaleEvent, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let ScaleEvent::PreferredScale { scale } = event {
            host.scale = scale.clamp(30, 960);
            host.dirty = true;
        }
    }
}

delegate_noop!(Host: WpViewporter);
delegate_noop!(Host: WpViewport);
delegate_noop!(Host: WpFractionalScaleManagerV1);
delegate_compositor!(Host);
delegate_output!(Host);
delegate_shm!(Host);
delegate_seat!(Host);
delegate_data_device!(Host);
delegate_keyboard!(Host);
delegate_pointer!(Host);
delegate_xdg_shell!(Host);
delegate_xdg_window!(Host);
delegate_registry!(Host);
