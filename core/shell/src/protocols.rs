//! Lemnis's side of what apps say and ask over Wayland.

use smithay::{
    backend::{
        allocator::dmabuf::Dmabuf,
        renderer::{utils::on_commit_buffer_handler, ImportDma},
    },
    delegate_compositor, delegate_cursor_shape, delegate_data_device, delegate_dmabuf,
    delegate_fractional_scale, delegate_output, delegate_pointer_constraints,
    delegate_primary_selection, delegate_relative_pointer, delegate_seat,
    delegate_shm, delegate_single_pixel_buffer, delegate_viewporter, delegate_xdg_activation,
    delegate_xdg_decoration, delegate_xdg_shell,
    desktop::{
        find_popup_root_surface, get_popup_toplevel_coords, PopupKeyboardGrab, PopupKind,
        PopupPointerGrab, PopupUngrabStrategy, Window,
    },
    input::{
        pointer::{CursorImageStatus, Focus, PointerHandle},
        Seat, SeatHandler, SeatState,
    },
    reexports::{
        wayland_protocols::xdg::{
            decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode, shell::server::xdg_toplevel,
        },
        wayland_server::{
            protocol::{
                wl_buffer::WlBuffer, wl_data_source::WlDataSource, wl_output::WlOutput,
                wl_seat::WlSeat, wl_surface::WlSurface,
            },
            Client, Resource,
        },
    },
    utils::{Logical, Point, Rectangle, Serial},
    wayland::{
        buffer::BufferHandler,
        compositor::{
            get_parent, is_sync_subsurface, with_states, CompositorClientState, CompositorHandler,
            CompositorState,
        },
        dmabuf::{DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier},
        fractional_scale::{with_fractional_scale, FractionalScaleHandler},
        output::OutputHandler,
        pointer_constraints::PointerConstraintsHandler,
        selection::{
            data_device::{
                set_data_device_focus, ClientDndGrabHandler, DataDeviceHandler, DataDeviceState,
                ServerDndGrabHandler,
            },
            primary_selection::{
                set_primary_focus, PrimarySelectionHandler, PrimarySelectionState,
            },
            SelectionHandler, SelectionSource, SelectionTarget,
        },
        shell::xdg::{
            decoration::XdgDecorationHandler, PopupSurface, PositionerState, ToplevelSurface,
            XdgShellHandler, XdgShellState,
        },
        shm::{ShmHandler, ShmState},
        tablet_manager::TabletSeatHandler,
        xdg_activation::{
            XdgActivationHandler, XdgActivationState, XdgActivationToken, XdgActivationTokenData,
        },
    },
};

use crate::{
    input::Edges,
    state::{ClientState, Lemnis, Placed},
};

// ---- drawing ------------------------------------------------------------

impl CompositorHandler for Lemnis {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.protocols.compositor
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client.get_data::<ClientState>().expect("every client is given one").compositor
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        self.dirty = true;
        if !is_sync_subsurface(surface) {
            let mut root = surface.clone();
            while let Some(parent) = get_parent(&root) {
                root = parent;
            }
            if let Some(window) = self.window_of(&root) {
                window.on_commit();
                if root == *surface {
                    if let Some(toplevel) = window.toplevel() {
                        if !toplevel.is_initial_configure_sent() {
                            self.size_to_open(toplevel);
                            toplevel.send_configure();
                        }
                        let mode = toplevel.current_state().decoration_mode;
                        if let Some(p) = self.placed_mut(&window) {
                            p.barred = mode == Some(Mode::ServerSide);
                        }
                    }
                    self.arrive(&window);
                    self.keep_anchor(&window);
                }
            }
        }
        self.popups.commit(surface);
        if let Some(PopupKind::Xdg(popup)) = self.popups.find_popup(surface) {
            if !popup.is_initial_configure_sent() {
                if let Err(e) = popup.send_configure() {
                    tracing::warn!("a menu was not told its place: {e}");
                }
            }
        }
    }
}

impl BufferHandler for Lemnis {
    fn buffer_destroyed(&mut self, _: &WlBuffer) {}
}

impl ShmHandler for Lemnis {
    fn shm_state(&self) -> &ShmState {
        &self.protocols.shm
    }
}

impl DmabufHandler for Lemnis {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.protocols.dmabuf
    }

    fn dmabuf_imported(&mut self, _: &DmabufGlobal, dmabuf: Dmabuf, notifier: ImportNotifier) {
        if self.backend.renderer().import_dmabuf(&dmabuf, None).is_ok() {
            let _ = notifier.successful::<Self>();
        } else {
            notifier.failed();
        }
    }
}

impl FractionalScaleHandler for Lemnis {
    fn new_fractional_scale(&mut self, surface: WlSurface) {
        let scale = self.scale();
        with_states(&surface, |states| {
            with_fractional_scale(states, |f| f.set_preferred_scale(scale));
        });
    }
}

impl OutputHandler for Lemnis {}

// ---- windows ------------------------------------------------------------

impl Lemnis {
    /// Before its first answer: how large a window is to be. Not a dialog, nor
    /// one that has one size only.
    fn size_to_open(&self, toplevel: &ToplevelSurface) {
        if toplevel.parent().is_some() {
            return;
        }
        let (app, fixed) = with_states(toplevel.wl_surface(), |states| {
            let data = states.data_map.get::<smithay::wayland::shell::xdg::XdgToplevelSurfaceData>().and_then(|d| d.lock().ok());
            let app = data.and_then(|d| d.app_id.clone()).unwrap_or_default();
            let mut kept = states.cached_state.get::<smithay::wayland::shell::xdg::SurfaceCachedState>();
            let now = kept.current();
            (app, now.min_size.w > 0 && now.min_size == now.max_size)
        });
        if fixed {
            return;
        }
        let barred = toplevel.with_pending_state(|s| s.decoration_mode == Some(Mode::ServerSide));
        let bar = if barred { crate::bar::height(self.theme) } else { 0 };
        let (width, height) = self.opening_size(&app, bar);
        if width.is_none() && height.is_none() {
            return;
        }
        // Nothing for a side is the app's own.
        toplevel.with_pending_state(|s| s.size = Some((width.unwrap_or(0), height.unwrap_or(0)).into()));
    }
}

impl XdgShellHandler for Lemnis {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.protocols.xdg_shell
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        let area = self.room();
        surface.with_pending_state(|s| {
            // The app chooses its size; this is how big makes sense.
            s.bounds = Some((area.width as i32, area.height as i32).into());
        });
        self.windows.push(Placed {
            window: Window::new_wayland_window(surface),
            at: None,
            restore: None,
            anchor: None,
            entered: false,
            barred: false,
            theme: self.theme,
            snapped: None,
            fullscreen: false,
            bar: None,
            lines: std::array::from_fn(|_| smithay::backend::renderer::element::Id::new()),
        });
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        self.leave(surface.wl_surface());
    }

    fn move_request(&mut self, surface: ToplevelSurface, _: WlSeat, serial: Serial) {
        if self.holds(surface.wl_surface(), serial) {
            if let Some(window) = self.window_of(surface.wl_surface()) {
                let pressed = self.take_from_app(serial);
                self.begin_move(window, pressed);
            }
        }
    }

    fn resize_request(
        &mut self,
        surface: ToplevelSurface,
        _: WlSeat,
        serial: Serial,
        edges: xdg_toplevel::ResizeEdge,
    ) {
        if self.holds(surface.wl_surface(), serial) {
            if let Some(window) = self.window_of(surface.wl_surface()) {
                let pressed = self.take_from_app(serial);
                self.begin_resize(window, Edges::from(edges), pressed);
            }
        }
    }

    fn title_changed(&mut self, _: ToplevelSurface) {
        self.dirty = true;
    }

    fn maximize_request(&mut self, surface: ToplevelSurface) {
        if let Some(window) = self.window_of(surface.wl_surface()) {
            self.fill(&window, true, xdg_toplevel::State::Maximized);
        }
    }

    fn unmaximize_request(&mut self, surface: ToplevelSurface) {
        if let Some(window) = self.window_of(surface.wl_surface()) {
            self.fill(&window, false, xdg_toplevel::State::Maximized);
        }
    }

    fn fullscreen_request(&mut self, surface: ToplevelSurface, _: Option<WlOutput>) {
        if let Some(window) = self.window_of(surface.wl_surface()) {
            self.fill(&window, true, xdg_toplevel::State::Fullscreen);
        }
    }

    fn unfullscreen_request(&mut self, surface: ToplevelSurface) {
        if let Some(window) = self.window_of(surface.wl_surface()) {
            self.fill(&window, false, xdg_toplevel::State::Fullscreen);
        }
    }

    fn new_popup(&mut self, surface: PopupSurface, _: PositionerState) {
        self.keep_in_view(&surface);
        if let Err(e) = self.popups.track_popup(PopupKind::Xdg(surface)) {
            tracing::warn!("a menu is not followed: {e}");
        }
    }

    fn reposition_request(&mut self, surface: PopupSurface, positioner: PositionerState, token: u32) {
        surface.with_pending_state(|s| {
            s.geometry = positioner.get_geometry();
            s.positioner = positioner;
        });
        self.keep_in_view(&surface);
        surface.send_repositioned(token);
    }

    fn grab(&mut self, surface: PopupSurface, seat: WlSeat, serial: Serial) {
        let Some(seat) = Seat::<Self>::from_resource(&seat) else { return };
        let kind = PopupKind::Xdg(surface);
        let Ok(root) = find_popup_root_surface(&kind) else { return };
        if self.locked() {
            let _ = smithay::desktop::PopupManager::dismiss_popup(&root, &kind);
            return;
        }
        let Ok(mut grab) = self.popups.grab_popup(root, kind, &seat, serial) else { return };
        let before = grab.previous_serial().unwrap_or(serial);
        if let Some(keyboard) = seat.get_keyboard() {
            if keyboard.is_grabbed() && !(keyboard.has_grab(serial) || keyboard.has_grab(before)) {
                grab.ungrab(PopupUngrabStrategy::All);
                return;
            }
            keyboard.set_focus(self, grab.current_grab(), serial);
            keyboard.set_grab(self, PopupKeyboardGrab::new(&grab), serial);
        }
        if let Some(pointer) = seat.get_pointer() {
            if pointer.is_grabbed() && !(pointer.has_grab(serial) || pointer.has_grab(before)) {
                grab.ungrab(PopupUngrabStrategy::All);
                return;
            }
            pointer.set_grab(self, PopupPointerGrab::new(&grab), serial, Focus::Keep);
        }
    }
}

impl Lemnis {
    /// Whether the app is asking about the press the pointer is holding on it.
    fn holds(&self, surface: &WlSurface, serial: Serial) -> bool {
        self.seat
            .get_pointer()
            .filter(|p| p.has_grab(serial))
            .and_then(|p| p.grab_start_data())
            .and_then(|d| d.focus)
            .is_some_and(|(s, _)| s.id().same_client_as(&surface.id()))
    }

    /// Menus keep to what is seen of the canvas, above the dock.
    fn keep_in_view(&self, popup: &PopupSurface) {
        let kind = PopupKind::Xdg(popup.clone());
        let root = find_popup_root_surface(&kind).ok();
        let Some(window) = root.and_then(|root| self.window_of(&root)) else { return };
        let Some(at) = self.placed(&window).and_then(|p| p.at) else { return };
        let view = self.camera.rect_to_world(self.room_for(&window));
        let mut target = Rectangle::new(
            (view.x.ceil() as i32, view.y.ceil() as i32).into(),
            (view.width as i32, view.height as i32).into(),
        );
        target.loc -= at + get_popup_toplevel_coords(&kind);
        popup.with_pending_state(|s| {
            s.geometry = s.positioner.get_unconstrained_geometry(target);
        });
    }
}

impl XdgDecorationHandler for Lemnis {
    // An app that asks who draws the title bar is given one, unless it would
    // rather draw its own.
    fn new_decoration(&mut self, toplevel: ToplevelSurface) {
        toplevel.with_pending_state(|s| s.decoration_mode = Some(Mode::ServerSide));
    }

    fn request_mode(&mut self, toplevel: ToplevelSurface, mode: Mode) {
        toplevel.with_pending_state(|s| s.decoration_mode = Some(mode));
        if toplevel.is_initial_configure_sent() {
            toplevel.send_configure();
        }
    }

    fn unset_mode(&mut self, toplevel: ToplevelSurface) {
        self.request_mode(toplevel, Mode::ServerSide);
    }
}

impl XdgActivationHandler for Lemnis {
    fn activation_state(&mut self) -> &mut XdgActivationState {
        &mut self.protocols.activation
    }

    fn request_activation(
        &mut self,
        token: XdgActivationToken,
        data: XdgActivationTokenData,
        surface: WlSurface,
    ) {
        // Only for what the user just did, not for an app that wants attention.
        let fresh = data.serial.is_some() && data.timestamp.elapsed().as_secs() < 10;
        if let Some(window) = self.window_of(&surface).filter(|_| fresh) {
            self.focus(Some(window.clone()));
            self.reveal(&window);
        }
        self.protocols.activation.remove_token(&token);
    }
}

// ---- keyboard, pointer and what is copied ---------------------------------

impl SeatHandler for Lemnis {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.protocols.seats
    }

    fn cursor_image(&mut self, _: &Seat<Self>, image: CursorImageStatus) {
        if !self.locked() {
            self.show_cursor(image);
        }
    }

    #[cfg(feature = "screen")]
    fn led_state_changed(&mut self, _: &Seat<Self>, leds: smithay::input::keyboard::LedState) {
        if let crate::backend::Backend::Screen(screen) = &mut self.backend {
            screen.set_leds(leds);
        }
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&WlSurface>) {
        let client = focused.and_then(|s| self.display.get_client(s.id()).ok());
        set_data_device_focus(&self.display, seat, client.clone());
        set_primary_focus(&self.display, seat, client);
    }
}

impl TabletSeatHandler for Lemnis {}

/// Games hold the pointer, to look around with it.
impl PointerConstraintsHandler for Lemnis {
    fn new_constraint(&mut self, _: &WlSurface, _: &PointerHandle<Self>) {
        self.refresh_pointer();
    }

    fn cursor_position_hint(
        &mut self,
        surface: &WlSurface,
        _: &PointerHandle<Self>,
        location: Point<f64, Logical>,
    ) {
        self.place_held_pointer(surface, location);
    }
}

impl SelectionHandler for Lemnis {
    /// What was copied before, or a picture of the screen.
    type SelectionUserData = std::sync::Arc<Vec<u8>>;

    fn new_selection(&mut self, target: SelectionTarget, source: Option<SelectionSource>, _: Seat<Self>) {
        if target == SelectionTarget::Clipboard {
            self.copied(source.map(|s| s.mime_types()));
        }
    }

    fn send_selection(
        &mut self,
        _: SelectionTarget,
        _: String,
        to: std::os::fd::OwnedFd,
        _: Seat<Self>,
        png: &Self::SelectionUserData,
    ) {
        crate::shot::hand(png, to);
    }
}

impl DataDeviceHandler for Lemnis {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.protocols.data_device
    }
}

impl smithay::wayland::selection::ext_data_control::DataControlHandler for Lemnis {
    fn data_control_state(&self) -> &smithay::wayland::selection::ext_data_control::DataControlState {
        &self.protocols.control
    }
}

impl smithay::wayland::selection::wlr_data_control::DataControlHandler for Lemnis {
    fn data_control_state(&self) -> &smithay::wayland::selection::wlr_data_control::DataControlState {
        &self.protocols.control_wlr
    }
}

smithay::delegate_ext_data_control!(Lemnis);
smithay::delegate_data_control!(Lemnis);

impl PrimarySelectionHandler for Lemnis {
    fn primary_selection_state(&self) -> &PrimarySelectionState {
        &self.protocols.primary
    }
}

impl ClientDndGrabHandler for Lemnis {
    fn started(&mut self, _: Option<WlDataSource>, icon: Option<WlSurface>, _: Seat<Self>) {
        self.dnd_icon = icon;
    }

    fn dropped(&mut self, _: Option<WlSurface>, _: bool, _: Seat<Self>) {
        self.dnd_icon = None;
        self.dirty = true;
    }
}

impl ServerDndGrabHandler for Lemnis {}

delegate_compositor!(Lemnis);
delegate_shm!(Lemnis);
delegate_dmabuf!(Lemnis);
delegate_fractional_scale!(Lemnis);
delegate_viewporter!(Lemnis);
delegate_single_pixel_buffer!(Lemnis);
delegate_output!(Lemnis);
delegate_xdg_shell!(Lemnis);
delegate_xdg_decoration!(Lemnis);
delegate_xdg_activation!(Lemnis);
delegate_seat!(Lemnis);
delegate_cursor_shape!(Lemnis);
delegate_pointer_constraints!(Lemnis);
delegate_relative_pointer!(Lemnis);
delegate_data_device!(Lemnis);
delegate_primary_selection!(Lemnis);
