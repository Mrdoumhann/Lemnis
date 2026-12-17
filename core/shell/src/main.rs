//! Lemnis without GNOME: a Wayland compositor whose desktop is an endless
//! canvas. In a window of the desktop in use; or, when there is none and it is
//! built with the `screen` feature, on the screen itself.
//!
//!   lemnis [command [argument ...]]     what to open first

#[cfg(feature = "screen")]
mod agent;
mod arrange;
#[cfg(feature = "screen")]
mod auth;
mod backdrop;
mod backend;
mod bar;
#[cfg(feature = "screen")]
mod bus;
mod clips;
mod clock;
mod control;
mod corners;
mod ending;
mod input;
#[cfg(feature = "screen")]
mod lock;
#[cfg(feature = "screen")]
mod media;
mod menu;
mod notices;
mod perf;
mod picture;
mod protocols;
mod render;
mod round;
#[cfg(feature = "screen")]
mod screen;
mod settings;
mod shot;
mod sound;
mod state;
#[cfg(feature = "screen")]
mod system;
#[cfg(feature = "screen")]
mod tray;
mod ui;
mod windowed;
mod x11;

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
    #[cfg(feature = "screen")]
    let start = match ["WAYLAND_DISPLAY", "DISPLAY"].iter().any(|v| std::env::var_os(v).is_some()) {
        true => windowed::start,
        false => screen::start,
    };
    #[cfg(not(feature = "screen"))]
    let start = windowed::start;
    let mut state = start(&event_loop, display)?;
    control::listen(&event_loop.handle(), &state.socket)?;
    ending::listen(&event_loop.handle())?;
    settings::listen(&mut state)?;
    ui::listen(&mut state)?;
    sound::listen(&mut state)?;
    shot::listen(&mut state)?;
    x11::listen(&mut state)?;
    clips::listen(&mut state)?;
    backdrop::listen(&mut state)?;
    // In a window, the desktop around has what apps say.
    #[cfg(feature = "screen")]
    if !state.backend.windowed() {
        bus::listen(&mut state)?;
        system::listen(&mut state)?;
        agent::listen(&mut state)?;
        tray::listen(&mut state)?;
    }
    tracing::info!(socket = ?state.socket, "ready");

    let command: Vec<_> = std::env::args_os().skip(1).collect();
    if !command.is_empty() {
        state.spawn(&command, None);
    }
    perf::watch(&state.handle)?;
    state::Lemnis::keep_raining(&state.handle)?;
    event_loop.run(None, &mut state, |state| state.after_events())?;
    #[cfg(feature = "screen")]
    if let Some(what) = state.then {
        menu::system(what);
    }
    Ok(())
}
