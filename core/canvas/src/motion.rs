//! How the camera moves over time: smooth zoom, flights and momentum. The
//! caller has the clock: it calls `step` once a frame while `busy`.

use crate::camera::{Camera, Point, Rect, MAX_ZOOM, MIN_ZOOM};

const ZOOM_TAU: f64 = 0.06; // s, how quickly zoom catches up with the wheel
const FLING_TAU: f64 = 0.32; // s, how long momentum lasts
const FLING_STOP: f64 = 30.0; // px/s
const FLIGHT_SECONDS: f64 = 0.32;

#[derive(Debug, Clone, Copy)]
enum Move {
    Zoom { target: f64, at: Point },
    Flight { from: Camera, to: Camera, time: f64 },
    Fling { vx: f64, vy: f64 },
}

#[derive(Debug, Default)]
pub struct Motion {
    current: Option<Move>,
}

impl Motion {
    pub fn busy(&self) -> bool {
        self.current.is_some()
    }

    pub fn stop(&mut self) {
        self.current = None;
    }

    /// Where the camera is going, or where it is.
    pub fn destination(&self, camera: Camera) -> Camera {
        match self.current {
            Some(Move::Flight { to, .. }) => to,
            _ => camera,
        }
    }

    pub fn fly(&mut self, from: Camera, to: Camera) {
        self.current = Some(Move::Flight { from, to: to.snapped(), time: 0.0 });
    }

    /// Steps in quick succession add up.
    pub fn zoom_by(&mut self, camera: Camera, factor: f64, at: Point) {
        let from = match self.current {
            Some(Move::Zoom { target, .. }) => target,
            _ => camera.zoom,
        };
        self.current = Some(Move::Zoom { target: (from * factor).clamp(MIN_ZOOM, MAX_ZOOM), at });
    }

    /// Keep going after a drag, at screen pixels per second.
    pub fn fling(&mut self, vx: f64, vy: f64) {
        self.current = (vx.hypot(vy) >= FLING_STOP * 4.0).then_some(Move::Fling { vx, vy });
    }

    /// The camera `dt` seconds on. `area`: the screen.
    pub fn step(&mut self, camera: Camera, dt: f64, area: Rect) -> Camera {
        let dt = dt.clamp(0.0, 0.05);
        let Some(mut current) = self.current else { return camera };
        let (next, done) = match &mut current {
            Move::Flight { from, to, time } => {
                *time += dt;
                let p = (*time / FLIGHT_SECONDS).min(1.0);
                if p >= 1.0 {
                    (*to, true)
                } else {
                    (Camera::mix(*from, *to, 1.0 - (1.0 - p).powi(3), area), false)
                }
            }
            Move::Zoom { target, at } => {
                let ratio = *target / camera.zoom;
                let zoom = camera.zoom * ratio.powf(1.0 - (-dt / ZOOM_TAU).exp());
                let done = (zoom / *target - 1.0).abs() < 0.003;
                (camera.zoomed_at(*at, if done { *target } else { zoom }), done)
            }
            Move::Fling { vx, vy } => {
                let next = camera.panned(-*vx * dt, -*vy * dt);
                let keep = (-dt / FLING_TAU).exp();
                *vx *= keep;
                *vy *= keep;
                (next, vx.hypot(*vy) < FLING_STOP)
            }
        };
        self.current = (!done).then_some(current);
        if done {
            next.snapped()
        } else {
            next
        }
    }
}
