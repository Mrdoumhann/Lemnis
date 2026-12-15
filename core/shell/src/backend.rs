//! Where the picture goes: a window of another desktop, or the screen itself.

use smithay::{
    backend::{
        renderer::{damage::OutputDamageTracker, gles::GlesRenderer},
        winit::WinitGraphicsBackend,
    },
    input::pointer::CursorIcon,
};

use crate::render::Element;
#[cfg(feature = "screen")]
use crate::screen::Screen;

pub const BEHIND: [f32; 4] = [0.07, 0.07, 0.09, 1.0];

pub enum Backend {
    Window(Box<WinitGraphicsBackend<GlesRenderer>>),
    #[cfg(feature = "screen")]
    Screen(Box<Screen>),
}

impl Backend {
    pub fn renderer(&mut self) -> &mut GlesRenderer {
        match self {
            Self::Window(window) => window.renderer(),
            #[cfg(feature = "screen")]
            Self::Screen(screen) => &mut screen.renderer,
        }
    }

    /// In a window: the desktop around it draws the pointer and has the keys
    /// that leave it.
    pub fn windowed(&self) -> bool {
        matches!(self, Self::Window(_))
    }

    /// Whether to draw at once. A window is told when to, later.
    pub fn ready(&self) -> bool {
        match self {
            Self::Window(window) => {
                window.window().request_redraw();
                false
            }
            #[cfg(feature = "screen")]
            Self::Screen(screen) => screen.ready(),
        }
    }

    /// The pointer as the desktop around draws it; None: not at all.
    pub fn set_cursor(&self, icon: Option<CursorIcon>) {
        match self {
            Self::Window(window) => {
                window.window().set_cursor_visible(icon.is_some());
                if let Some(icon) = icon {
                    window.window().set_cursor(icon);
                }
            }
            #[cfg(feature = "screen")]
            Self::Screen(_) => {}
        }
    }

    /// Draw the elements, the topmost first, and show them. `gather` is given
    /// the renderer they are made with.
    pub fn show(
        &mut self,
        tracker: &mut OutputDamageTracker,
        gather: impl FnOnce(&mut GlesRenderer) -> Vec<Element>,
    ) {
        match self {
            Self::Window(window) => {
                let age = window.buffer_age().unwrap_or(0);
                let drawn = {
                    let (renderer, mut target) = match window.bind() {
                        Ok(bound) => bound,
                        Err(e) => return tracing::error!("nothing to draw on: {e}"),
                    };
                    let elements = gather(renderer);
                    tracker
                        .render_output(renderer, &mut target, age, &elements, BEHIND)
                        .map(|r| r.damage.cloned())
                };
                match drawn {
                    Ok(Some(damage)) => {
                        if let Err(e) = window.submit(Some(&damage)) {
                            tracing::error!("a picture was not shown: {e}");
                        }
                    }
                    Ok(None) => {}
                    Err(e) => tracing::error!("drawing failed: {e}"),
                }
            }
            #[cfg(feature = "screen")]
            Self::Screen(screen) => {
                let elements = gather(&mut screen.renderer);
                screen.show(&elements);
            }
        }
    }
}
