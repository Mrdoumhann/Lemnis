//! Lemnis without GNOME: a Wayland compositor whose desktop is an endless
//! canvas. For now it runs in a window of the desktop in use.
//!
//!   lemnis [command [argument ...]]     what to open first

mod control;
mod input;
mod protocols;
mod render;
mod state;
mod windowed;

use smithay::reexports::{calloop::EventLoop, wayland_server::Display};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                // EGL is asked how old a picture is before it draws, and calls
                // it an error when it does not know; all is drawn then.
                .unwrap_or_else(|_| "lemnis=info,smithay::backend::egl::ffi=off,warn".into()),
        )
        .init();

    let mut event_loop = EventLoop::try_new()?;
    let display = Display::new()?;
    let mut state = windowed::start(&event_loop, display)?;
    control::listen(&event_loop.handle(), &state.socket)?;
    tracing::info!(socket = ?state.socket, "ready");

    let command: Vec<_> = std::env::args_os().skip(1).collect();
    if !command.is_empty() {
        state.spawn(&command);
    }
    event_loop.run(None, &mut state, |state| state.after_events())?;
    Ok(())
}
