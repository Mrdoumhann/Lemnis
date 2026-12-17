//! The endless canvas as plain numbers: where the camera is, where a new
//! window goes, how the view moves. Nothing here knows of a screen, of Wayland
//! or of GNOME. It does as the GNOME extension's lib/geometry.js, cluster.js
//! and motion.js do; tests/golden.rs holds the two together.

pub mod arrange;
pub mod camera;
pub mod motion;
pub mod place;
pub mod snap;

pub use camera::{Camera, Point, Rect};
pub use motion::Motion;

/// As JavaScript rounds: halves go up, also below zero.
pub(crate) fn round(v: f64) -> f64 {
    (v + 0.5).floor()
}
