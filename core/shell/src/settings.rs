//! What the user chose, made so: at the start, and whenever the file with it
//! changes.

use lemnis_pixels::Theme;
use lemnis_settings::{Settings, Watch};
use smithay::{
    input::keyboard::XkbConfig,
    reexports::calloop::{generic::Generic, Interest, Mode, PostAction},
    wayland::{compositor::{with_surface_tree_downward, TraversalAction}, fractional_scale::with_fractional_scale},
};

use crate::{input::Modifier, state::Lemnis};

pub use lemnis_settings::keep;

pub fn theme(settings: &Settings) -> &'static Theme {
    lemnis_settings::theme(&settings.get("theme"))
}

/// LEMNIS_SCALE comes before what was chosen.
pub fn scale(settings: &Settings) -> f64 {
    let given = std::env::var("LEMNIS_SCALE").ok().and_then(|s| s.parse::<f64>().ok());
    given.filter(|s| (0.5..=4.0).contains(s)).unwrap_or_else(|| settings.number("scale", 0.5, 4.0))
}

/// LEMNIS_MOD too. In a window the desktop around keeps Super.
pub fn window_key(settings: &Settings, windowed: bool) -> Modifier {
    let given = std::env::var("LEMNIS_MOD").ok();
    match given.or_else(|| settings.chosen("window-key").filter(|_| !windowed)).as_deref() {
        Some("super") => Modifier::Super,
        Some("alt") => Modifier::Alt,
        _ if windowed => Modifier::Alt,
        _ => Modifier::Super,
    }
}

pub fn listen(state: &mut Lemnis) -> Result<(), Box<dyn std::error::Error>> {
    state.settle(None);
    let watch = match Watch::new() {
        Ok(watch) => watch,
        Err(e) => {
            tracing::warn!("changes of the settings are not heard: {e}");
            return Ok(());
        }
    };
    state.handle.insert_source(Generic::new(watch, Interest::READ, Mode::Level), |_, watch, state| {
        watch.heard();
        let before = std::mem::replace(&mut state.settings, Settings::read());
        if before != state.settings {
            state.settle(Some(before));
        } else if theme(&state.settings) != state.theme {
            // One of the user's own themes, changed in its file.
            state.put_on(theme(&state.settings));
        }
        Ok(PostAction::Continue)
    })?;
    Ok(())
}

impl Lemnis {
    /// Make it as it is chosen now. Before: what it was already; None: nothing.
    fn settle(&mut self, before: Option<Settings>) {
        let now = self.settings.clone();
        let other = |names: &[&str]| {
            before.as_ref().map_or(true, |b| names.iter().any(|n| b.chosen(n) != now.chosen(n)))
        };
        let windowed = self.backend.windowed();
        if theme(&now) != self.theme {
            self.put_on(theme(&now));
        }
        if before.is_some() && other(&["dock"]) {
            self.read_dock();
        }
        if other(&["window-key"]) {
            self.input.modifier = window_key(&now, windowed);
        }
        if other(&["keyboard", "keyboard-options"]) {
            self.set_keyboard(&now, before.is_some());
        }
        if other(&["repeat-delay", "repeat-rate"]) {
            if let Some(keyboard) = self.seat.get_keyboard() {
                let delay = now.number("repeat-delay", 100.0, 2000.0);
                keyboard.change_repeat_info(now.number("repeat-rate", 0.0, 100.0) as i32, delay as i32);
            }
        }
        if other(&["pointer-theme", "pointer-size"]) {
            self.forget_pointers();
        }
        #[cfg(feature = "screen")]
        if other(&["pointer-speed", "pointer-even", "left-handed", "natural-wheel", "natural-touchpad", "tap"]) {
            if let crate::backend::Backend::Screen(screen) = &mut self.backend {
                screen.set_mice(&now);
            }
        }
        #[cfg(feature = "screen")]
        if before.is_some() && other(&["monitor", "mode"]) && !windowed {
            self.relight();
        }
        if before.is_some() && other(&["scale"]) && !windowed {
            self.set_scale(scale(&now));
        }
        self.dirty = true;
    }

    /// "tr", or with a variant "us+dvorak". Not chosen, it is the one Lemnis
    /// was started with.
    fn set_keyboard(&mut self, now: &Settings, changed: bool) {
        let (chosen, options) = (now.get("keyboard"), now.get("keyboard-options"));
        if chosen.is_empty() && options.is_empty() && !changed {
            return;
        }
        let (layout, variant) = chosen.split_once('+').unwrap_or((&chosen, ""));
        let config = XkbConfig {
            layout: layout.trim(), variant: variant.trim(),
            options: Some(options).filter(|o| !o.is_empty()), ..Default::default()
        };
        let Some(keyboard) = self.seat.get_keyboard() else { return };
        if keyboard.set_xkb_config(self, config).is_err() {
            tracing::warn!("there is no keyboard {chosen:?}");
        }
    }

    fn set_scale(&mut self, scale: f64) {
        if (scale - self.scale()).abs() < 0.001 {
            return;
        }
        // What is in the middle of the view stays there.
        let middle = self.view().centre();
        let scale_ = smithay::output::Scale::Fractional(scale);
        self.output.change_current_state(None, None, Some(scale_), None);
        self.motion.stop();
        self.camera = lemnis_canvas::Camera::at(middle, self.camera.zoom, self.area());
        for p in &self.windows {
            with_surface_tree_downward(
                p.surface(),
                (),
                |_, _, _| TraversalAction::DoChildren(()),
                |_, states, _| with_fractional_scale(states, |f| f.set_preferred_scale(scale)),
                |_, _, _| true,
            );
        }
        self.forget_pointers();
        self.keep_pointer_in();
        self.refit();
        self.refresh_pointer();
    }
}
