//! Lemnis in a window of another desktop.

use smithay::{
    backend::{
        egl::EGLDevice,
        renderer::{gles::GlesRenderer, ImportDma, ImportEgl, ImportMemWl},
        winit::{self, WinitEvent},
    },
    output::{Mode, Output, PhysicalProperties, Scale, Subpixel},
    reexports::{
        calloop::EventLoop,
        wayland_server::Display,
        winit::{dpi::LogicalSize, window::Window},
    },
    utils::Transform,
    wayland::dmabuf::{DmabufFeedbackBuilder, DmabufState},
};

use crate::{render::Scene, state::Lemnis};

pub fn start(
    event_loop: &EventLoop<'static, Lemnis>,
    display: Display<Lemnis>,
) -> Result<Lemnis, Box<dyn std::error::Error>> {
    let attributes = Window::default_attributes()
        .with_title("Lemnis")
        .with_inner_size(LogicalSize::new(1600.0, 900.0));
    let (mut backend, events) = winit::init_from_attributes::<GlesRenderer>(attributes)?;
    let dh = display.handle();

    let output = Output::new(
        "lemnis".into(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "Lemnis".into(),
            model: "Window".into(),
        },
    );
    output.create_global::<Lemnis>(&dh);
    let mode = Mode { size: backend.window_size(), refresh: 60_000 };
    output.change_current_state(
        Some(mode),
        Some(Transform::Flipped180),
        Some(Scale::Fractional(backend.scale_factor())),
        Some((0, 0).into()),
    );
    output.set_preferred(mode);

    // Apps draw on the graphics card; their pictures are taken as they are.
    let formats = backend.renderer().dmabuf_formats();
    let mut dmabuf = DmabufState::new();
    let node = EGLDevice::device_for_display(backend.renderer().egl_context().display())
        .ok()
        .and_then(|device| device.try_get_render_node().ok().flatten());
    let feedback = node.and_then(|node| DmabufFeedbackBuilder::new(node.dev_id(), formats.clone()).build().ok());
    let global = match feedback {
        Some(feedback) => dmabuf.create_global_with_default_feedback::<Lemnis>(&dh, &feedback),
        None => dmabuf.create_global::<Lemnis>(&dh, formats),
    };
    if let Err(e) = backend.renderer().bind_wl_display(&dh) {
        tracing::debug!("no wl_drm for older apps: {e}");
    }

    let scene = Scene::new(backend.renderer(), &output)?;
    let mut state = Lemnis::new(event_loop, display, backend, output, scene, (dmabuf, global))?;
    let formats = state.backend.renderer().shm_formats();
    state.protocols.shm.update_formats(formats);

    event_loop.handle().insert_source(events, |event, _, state| match event {
        WinitEvent::Resized { size, scale_factor } => {
            let mode = Mode { size, refresh: 60_000 };
            let scale = Scale::Fractional(scale_factor);
            state.output.change_current_state(Some(mode), None, Some(scale), None);
            state.output.set_preferred(mode);
            state.dirty = true;
        }
        WinitEvent::Input(event) => state.handle_input(event),
        WinitEvent::Redraw => state.draw(),
        WinitEvent::CloseRequested => state.signal.stop(),
        WinitEvent::Focus(_) => {}
    })?;
    Ok(state)
}
