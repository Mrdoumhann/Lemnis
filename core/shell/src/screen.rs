//! Lemnis on the screen itself: the graphics card, the monitor, the mouse and
//! the keyboard, lent by the login session (logind or seatd, through libseat).
//!
//! One monitor for now, driven by the card it is plugged into.
//!
//!   LEMNIS_CARD     /dev/dri/card1: that card, not the first with a monitor
//!   LEMNIS_OUTPUT   DP-1: that monitor, not the first found
//!   LEMNIS_SCALE    1.5: how large everything is

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use smithay::{
    backend::{
        allocator::{
            format::FormatSet,
            gbm::{GbmAllocator, GbmBufferFlags, GbmDevice},
            Fourcc, Modifier,
        },
        drm::{
            compositor::{DrmCompositor, FrameFlags, PrimaryPlaneElement},
            exporter::gbm::GbmFramebufferExporter,
            DrmDevice, DrmDeviceFd, DrmEvent, DrmNode,
        },
        egl::{context::ContextPriority, EGLContext, EGLDevice, EGLDisplay},
        input::InputEvent,
        libinput::{LibinputInputBackend, LibinputSessionInterface},
        renderer::{gles::GlesRenderer, ImportDma, ImportEgl},
        session::{libseat::LibSeatSession, Event as SessionEvent, Session},
        udev::{all_gpus, primary_gpu, UdevBackend, UdevEvent},
    },
    input::keyboard::LedState,
    output::{Mode, Output, PhysicalProperties, Scale},
    reexports::{
        calloop::{
            timer::{TimeoutAction, Timer},
            EventLoop, LoopHandle,
        },
        drm::control::{connector, crtc, Device, Mode as DrmMode, ModeFlags, ModeTypeFlags},
        input::{Device as InputDevice, DeviceCapability, Libinput},
        rustix::fs::OFlags,
        wayland_server::Display,
    },
    utils::{DeviceFd, Transform},
    wayland::dmabuf::{DmabufFeedbackBuilder, DmabufState},
};

use crate::{
    backend::{Backend, BEHIND},
    render::{Element, Scene},
    state::Lemnis,
};

type Error = Box<dyn std::error::Error>;
type Compositor = DrmCompositor<
    GbmAllocator<DrmDeviceFd>,
    GbmFramebufferExporter<DrmDeviceFd>,
    (),
    DrmDeviceFd,
>;

pub struct Screen {
    // Dropped in this order: what is drawn with before what it is drawn on.
    compositor: Option<Compositor>,
    pub renderer: GlesRenderer,
    gbm: GbmDevice<DrmDeviceFd>,
    drm: DrmDevice,
    node: DrmNode,
    /// The card has no driver of its own: the processor draws.
    software: bool,
    connector: Option<connector::Handle>,
    output: Output,
    session: LibSeatSession,
    keyboards: Vec<InputDevice>,
    mice: Vec<InputDevice>,
    /// A picture is on its way to the monitor, or it is too early for another.
    waiting: bool,
    handle: LoopHandle<'static, Lemnis>,
}

/// A monitor and what drives it.
struct Monitor {
    info: connector::Info,
    crtc: crtc::Handle,
    mode: DrmMode,
}

fn name_of(info: &connector::Info) -> String {
    format!("{}-{}", info.interface().as_str(), info.interface_id())
}

/// "1920x1080@60", or without the rate: that size, as smooth as it can be.
fn wanted_mode(info: &connector::Info, wanted: &str) -> Option<DrmMode> {
    let (size, rate) = match wanted.split_once('@') {
        Some((size, rate)) => (size, rate.trim().parse::<u32>().ok()),
        None => (wanted, None),
    };
    let (w, h) = size.split_once('x')?;
    let (w, h): (u16, u16) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
    let same = info.modes().iter().filter(|m| m.size() == (w, h) && !m.flags().contains(ModeFlags::INTERLACE));
    let mut same: Vec<&DrmMode> = same.collect();
    same.sort_by_key(|m| m.vrefresh());
    match rate {
        Some(rate) => same.iter().find(|m| m.vrefresh() == rate).or(same.last()).map(|m| **m),
        None => same.last().map(|m| **m),
    }
}

/// What the monitors can show, for Settings to read: one line to a mode,
/// the one in use marked.
fn publish_modes(info: &connector::Info, current: &DrmMode) {
    let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR") else { return };
    let mut modes: Vec<(u16, u16, u32)> = info.modes().iter()
        .filter(|m| !m.flags().contains(ModeFlags::INTERLACE))
        .map(|m| (m.size().0, m.size().1, m.vrefresh()))
        .collect();
    modes.sort_by(|a, b| b.cmp(a));
    modes.dedup();
    let now = (current.size().0, current.size().1, current.vrefresh());
    let text: String = modes.iter()
        .map(|m| format!("{}{} {}x{}@{}\n", if *m == now { "* " } else { "" }, name_of(info), m.0, m.1, m.2))
        .collect();
    let _ = std::fs::write(std::path::Path::new(&runtime).join("lemnis-monitors"), text);
}

fn find_monitor(drm: &DrmDevice) -> Result<Option<Monitor>, Error> {
    let chosen = || lemnis_settings::Settings::read().chosen("monitor").filter(|m| !m.is_empty());
    let wanted = std::env::var("LEMNIS_OUTPUT").ok().or_else(chosen);
    let resources = drm.resource_handles()?;
    let mut found: Option<Monitor> = None;
    for handle in resources.connectors() {
        // Asked of the monitor itself, not as last seen.
        let Ok(info) = drm.get_connector(*handle, true) else { continue };
        if info.state() != connector::State::Connected {
            continue;
        }
        let preferred = info.modes().iter().find(|m| m.mode_type().contains(ModeTypeFlags::PREFERRED));
        let Some(mode) = preferred.or(info.modes().first()) else { continue };
        // As sharp as the monitor wants, and as smooth as it can be.
        let same = info.modes().iter().filter(|m| m.size() == mode.size());
        let smooth = same.filter(|m| !m.flags().contains(ModeFlags::INTERLACE));
        let mode = *smooth.max_by_key(|m| m.vrefresh()).unwrap_or(mode);
        let asked = lemnis_settings::Settings::read().chosen("mode").filter(|m| !m.is_empty());
        let mode = asked.and_then(|m| wanted_mode(&info, &m)).unwrap_or(mode);
        let crtc = info.encoders().iter().find_map(|encoder| {
            let encoder = drm.get_encoder(*encoder).ok()?;
            resources.filter_crtcs(encoder.possible_crtcs()).first().copied()
        });
        let Some(crtc) = crtc else { continue };
        let name = name_of(&info);
        tracing::info!("monitor {name}: {}x{} at {} Hz", mode.size().0, mode.size().1, mode.vrefresh());
        let is_wanted = wanted.as_ref() == Some(&name);
        if is_wanted || found.is_none() {
            found = Some(Monitor { info, crtc, mode });
        }
        if is_wanted {
            break;
        }
    }
    Ok(found)
}

struct Card {
    drm: DrmDevice,
    notifier: smithay::backend::drm::DrmDeviceNotifier,
    fd: DrmDeviceFd,
    monitor: Monitor,
}

/// The card to use: the one asked for, or the first that has a monitor,
/// beginning with the one the computer started on.
fn find_card(session: &mut LibSeatSession) -> Result<Card, Error> {
    let seat = session.seat();
    let paths: Vec<PathBuf> = match std::env::var_os("LEMNIS_CARD") {
        Some(path) => vec![path.into()],
        None => {
            let first = primary_gpu(&seat)?;
            let others = all_gpus(&seat)?.into_iter().filter(|p| Some(p) != first.as_ref());
            first.iter().cloned().chain(others).collect()
        }
    };
    for path in &paths {
        match open_card(session, path) {
            Ok(Some(card)) => {
                tracing::info!("card {}", path.display());
                return Ok(card);
            }
            Ok(None) => tracing::info!("card {} has no monitor", path.display()),
            Err(e) => tracing::warn!("card {} cannot be used: {e}", path.display()),
        }
    }
    Err(format!("no card with a monitor among {paths:?}").into())
}

fn open_card(session: &mut LibSeatSession, path: &Path) -> Result<Option<Card>, Error> {
    let flags = OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK;
    let fd = DrmDeviceFd::new(DeviceFd::from(session.open(path, flags)?));
    let (drm, notifier) = DrmDevice::new(fd.clone(), true)?;
    Ok(find_monitor(&drm)?.map(|monitor| Card { drm, notifier, fd, monitor }))
}

pub fn start(
    event_loop: &EventLoop<'static, Lemnis>,
    display: Display<Lemnis>,
) -> Result<Lemnis, Error> {
    let handle = event_loop.handle();
    let (mut session, session_events) = LibSeatSession::new()?;
    let seat = session.seat();
    let Card { drm, notifier, fd, monitor } = find_card(&mut session)?;

    let node = DrmNode::from_file(&fd)?;
    let gbm = GbmDevice::new(fd)?;
    // Safety: the display is not used after the device it is made from.
    let egl = unsafe { EGLDisplay::new(gbm.clone())? };
    let device = EGLDevice::device_for_display(&egl)?;
    let render_node = device.try_get_render_node().ok().flatten();
    let software = device.is_software() || render_node.is_none();
    if software {
        tracing::warn!("the graphics card has no 3D driver: drawing with the processor");
    }
    let context = EGLContext::new_with_priority(&egl, ContextPriority::High)?;
    // Safety: the context is this thread's alone.
    let mut renderer = unsafe { GlesRenderer::new(context)? };

    let (width, height) = monitor.info.size().unwrap_or((0, 0));
    let output = Output::new(
        name_of(&monitor.info),
        PhysicalProperties {
            size: (width as i32, height as i32).into(),
            subpixel: monitor.info.subpixel().into(),
            make: "Unknown".into(),
            model: "Unknown".into(),
        },
    );
    let scale = crate::settings::scale(&lemnis_settings::Settings::read());
    output.change_current_state(
        None,
        Some(Transform::Normal),
        Some(Scale::Fractional(scale)),
        Some((0, 0).into()),
    );

    // Apps draw on the card too, where there is one to draw on.
    let dh = display.handle();
    let mut dmabuf = DmabufState::new();
    let mut global = None;
    if let Some(render_node) = render_node.filter(|_| !software) {
        let formats = renderer.dmabuf_formats();
        let feedback = DmabufFeedbackBuilder::new(render_node.dev_id(), formats).build()?;
        global = Some(dmabuf.create_global_with_default_feedback::<Lemnis>(&dh, &feedback));
        if let Err(e) = renderer.bind_wl_display(&dh) {
            tracing::debug!("no wl_drm for older apps: {e}");
        }
    }

    let scene = Scene::new(&mut renderer, &output)?;
    let mut screen = Screen {
        compositor: None,
        renderer,
        gbm,
        drm,
        node,
        software,
        connector: None,
        output: output.clone(),
        session: session.clone(),
        keyboards: Vec::new(),
        mice: Vec::new(),
        waiting: false,
        handle: handle.clone(),
    };
    screen.light(monitor)?;
    output.create_global::<Lemnis>(&dh);

    let backend = Backend::Screen(Box::new(screen));
    let state = Lemnis::new(event_loop, display, backend, output, scene, (dmabuf, global))?;

    // ---- what comes in from here on ----
    handle.insert_source(notifier, |event, _, state| {
        let Backend::Screen(screen) = &mut state.backend else { return };
        match event {
            DrmEvent::VBlank(_) => screen.shown(),
            DrmEvent::Error(e) => tracing::error!("the card reports: {e}"),
        }
    })?;

    let mut input = Libinput::new_with_udev(LibinputSessionInterface::from(session));
    if input.udev_assign_seat(&seat).is_err() {
        return Err(format!("no mouse or keyboard of seat {seat}").into());
    }
    handle.insert_source(LibinputInputBackend::new(input.clone()), |event, _, state| match event {
        InputEvent::DeviceAdded { device } => state.device_added(device),
        InputEvent::DeviceRemoved { device } => {
            if let Backend::Screen(screen) = &mut state.backend {
                screen.keyboards.retain(|k| *k != device);
                screen.mice.retain(|m| *m != device);
            }
        }
        event => state.handle_input(event),
    })?;

    handle.insert_source(session_events, move |event, _, state| {
        let Backend::Screen(screen) = &mut state.backend else { return };
        match event {
            SessionEvent::PauseSession => {
                tracing::info!("left for another session");
                input.suspend();
                screen.drm.pause();
            }
            SessionEvent::ActivateSession => {
                tracing::info!("back");
                if input.resume().is_err() {
                    tracing::error!("the mouse and the keyboard did not come back");
                }
                screen.wake();
                state.dirty = true;
            }
        }
    })?;

    handle.insert_source(UdevBackend::new(&seat)?, |event, _, state| {
        if let UdevEvent::Changed { device_id } = event {
            state.monitors_changed(device_id);
        }
    })?;
    Ok(state)
}

impl Screen {
    /// Begin to draw on a monitor.
    fn light(&mut self, monitor: Monitor) -> Result<(), Error> {
        self.compositor = None;
        self.connector = None;
        let mode = Mode::from(monitor.mode);
        let surface = self.drm.create_surface(monitor.crtc, monitor.mode, &[monitor.info.handle()])?;
        self.output.change_current_state(Some(mode), None, None, None);
        self.output.set_preferred(mode);
        let allocator = GbmAllocator::new(
            self.gbm.clone(),
            GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT,
        );
        let formats: FormatSet = self
            .renderer
            .egl_context()
            .dmabuf_render_formats()
            .iter()
            // Without a driver of its own, a card reads plain rows only.
            .filter(|f| !self.software || f.modifier == Modifier::Linear)
            .copied()
            .collect();
        let compositor = DrmCompositor::new(
            &self.output,
            surface,
            None,
            allocator,
            GbmFramebufferExporter::new(self.gbm.clone(), Some(self.node)),
            [Fourcc::Xrgb8888, Fourcc::Xbgr8888, Fourcc::Argb8888, Fourcc::Abgr8888],
            formats,
            self.drm.cursor_size(),
            Some(self.gbm.clone()),
        )?;
        tracing::info!("drawing on {} as {:?}", name_of(&monitor.info), compositor.format());
        publish_modes(&monitor.info, &monitor.mode);
        self.compositor = Some(compositor);
        self.connector = Some(monitor.info.handle());
        self.waiting = false;
        Ok(())
    }

    pub fn ready(&self) -> bool {
        !self.waiting && self.compositor.is_some() && self.drm.is_active()
    }

    pub fn show(&mut self, elements: &[Element]) {
        let Some(compositor) = &mut self.compositor else { return };
        let frame = Duration::from_secs_f64(
            1000.0 / self.output.current_mode().map_or(60_000, |m| m.refresh.max(1000)) as f64,
        );
        let flags = FrameFlags::ALLOW_CURSOR_PLANE_SCANOUT;
        let drawn = compositor.render_frame(&mut self.renderer, elements, BEHIND, flags).map(|r| {
            if r.needs_sync() {
                if let PrimaryPlaneElement::Swapchain(picture) = &r.primary_element {
                    if picture.sync.wait().is_err() {
                        tracing::debug!("a picture was not waited for");
                    }
                }
            }
            !r.is_empty
        });
        match drawn {
            Ok(true) => match compositor.queue_frame(()) {
                // The monitor says when it is shown.
                Ok(()) => self.waiting = true,
                Err(e) => {
                    tracing::error!("a picture was not shown: {e}");
                    self.wait(Duration::from_millis(500), true);
                }
            },
            // Nothing changed, so the monitor will say nothing: keep its time,
            // or an app that asks again and again would be answered at once.
            Ok(false) => self.wait(frame, false),
            Err(e) => {
                tracing::error!("drawing failed: {e}");
                self.wait(Duration::from_millis(500), true);
            }
        }
    }

    fn wait(&mut self, time: Duration, again: bool) {
        self.waiting = true;
        let timer = Timer::from_duration(time);
        let set = self.handle.insert_source(timer, move |_, _, state| {
            if let Backend::Screen(screen) = &mut state.backend {
                screen.waiting = false;
            }
            state.dirty |= again;
            TimeoutAction::Drop
        });
        if set.is_err() {
            self.waiting = false;
        }
    }

    fn shown(&mut self) {
        self.waiting = false;
        if let Some(compositor) = &mut self.compositor {
            if let Err(e) = compositor.frame_submitted() {
                tracing::warn!("a picture went missing: {e}");
            }
        }
    }

    /// Back from another session, which may have left the card in any state.
    fn wake(&mut self) {
        if let Err(e) = self.drm.activate(false) {
            tracing::error!("the card did not come back: {e}");
        }
        if let Some(compositor) = &mut self.compositor {
            if let Err(e) = compositor.reset_state() {
                tracing::warn!("the monitor was left in an unknown state: {e}");
            }
            compositor.reset_buffers();
        }
        self.waiting = false;
    }

    pub fn change_vt(&mut self, vt: i32) {
        if let Err(e) = self.session.change_vt(vt) {
            tracing::warn!("no way to terminal {vt}: {e}");
        }
    }

    pub fn set_leds(&mut self, leds: LedState) {
        for keyboard in &mut self.keyboards {
            keyboard.led_update(leds.into());
        }
    }
}

/// As the user wants them; what one does not know of, it says no to.
fn set_mouse(device: &mut InputDevice, settings: &lemnis_settings::Settings) {
    use smithay::reexports::input::AccelProfile;
    // Only touchpads know of taps.
    let touchpad = device.config_tap_finger_count() > 0;
    if touchpad {
        let _ = device.config_tap_set_enabled(settings.is_on("tap"));
    }
    let natural = settings.is_on(if touchpad { "natural-touchpad" } else { "natural-wheel" });
    let _ = device.config_scroll_set_natural_scroll_enabled(natural);
    let _ = device.config_accel_set_speed(settings.number("pointer-speed", -1.0, 1.0));
    let even = settings.is_on("pointer-even");
    let _ = device.config_accel_set_profile(if even { AccelProfile::Flat } else { AccelProfile::Adaptive });
    let _ = device.config_left_handed_set(settings.is_on("left-handed"));
}

impl Screen {
    pub fn set_mice(&mut self, settings: &lemnis_settings::Settings) {
        self.mice.iter_mut().for_each(|m| set_mouse(m, settings));
    }
}

impl Lemnis {
    fn device_added(&mut self, mut device: InputDevice) {
        if device.has_capability(DeviceCapability::Pointer) {
            set_mouse(&mut device, &self.settings);
            if let Backend::Screen(screen) = &mut self.backend {
                screen.mice.push(device.clone());
            }
        }
        if device.has_capability(DeviceCapability::Keyboard) {
            if let Some(keyboard) = self.seat.get_keyboard() {
                device.led_update(keyboard.led_state().into());
            }
            if let Backend::Screen(screen) = &mut self.backend {
                screen.keyboards.push(device);
            }
        }
    }

    /// A monitor was plugged in or out, or the card was reset.
    fn monitors_changed(&mut self, device: u64) {
        let Backend::Screen(screen) = &mut self.backend else { return };
        if device != screen.drm.device_id() || !screen.drm.is_active() {
            return;
        }
        let still = screen
            .connector
            .and_then(|c| screen.drm.get_connector(c, false).ok())
            .is_some_and(|c| c.state() == connector::State::Connected);
        if still {
            return;
        }
        self.relight();
    }

    /// Begin again on the monitor, as the settings say now: another size, or
    /// another monitor. What is in the middle of the view stays there.
    pub fn relight(&mut self) {
        let middle = self.view().centre();
        let Backend::Screen(screen) = &mut self.backend else { return };
        screen.compositor = None;
        screen.connector = None;
        match find_monitor(&screen.drm) {
            Ok(Some(monitor)) => {
                if let Err(e) = screen.light(monitor) {
                    tracing::error!("the monitor stays dark: {e}");
                    // Not to be left with nothing: what was asked is let go.
                    let _ = lemnis_settings::keep("mode", "");
                    if let Ok(Some(monitor)) = find_monitor(&screen.drm) {
                        if let Err(e) = screen.light(monitor) {
                            tracing::error!("and it stays dark: {e}");
                        }
                    }
                }
            }
            Ok(None) => tracing::info!("no monitor; waiting for one"),
            Err(e) => tracing::error!("the monitors cannot be listed: {e}"),
        }
        self.camera = lemnis_canvas::Camera::at(middle, self.camera.zoom, self.area());
        self.refit();
        self.keep_pointer_in();
        self.dirty = true;
    }
}
