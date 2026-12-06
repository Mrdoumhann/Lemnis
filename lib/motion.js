// Everything that moves over time, driven by the stage's frame clock: smooth
// zoom, camera flights, momentum, and windows being dragged by GNOME.
import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';

import * as Geo from './geometry.js';

const ZOOM_TAU = 0.06;      // s, how quickly zoom catches up with the wheel
const FLING_TAU = 0.32;     // s, how long momentum lasts
const FLING_STOP = 30;      // px/s
const FLIGHT_SECONDS = 0.32;
const GLIDE_SECONDS = 0.18;
const SETTLE_MS = 250;

const now = () => GLib.get_monotonic_time() / 1e6;

export class Motion {
    constructor(canvas) {
        this._canvas = canvas;
        this._zoom = null;
        this._flight = null;
        this._fling = null;
        this._follow = null;
        this._glide = null;
        this._settleId = 0;
        this._timeline = Clutter.Timeline.new_for_actor(global.stage, 1000);
        this._timeline.set_repeat_count(-1);
        this._timeline.connect('new-frame', () => this._tick());
    }

    // Stop the camera where it is.
    stop() {
        this._zoom = this._flight = this._fling = null;
    }

    // Where the camera is going, or where it is.
    get destination() {
        return this._flight?.to ?? this._canvas.camera;
    }

    // area: the work area the flight's end is looked at in, if not the primary's.
    flyTo(camera, area = null) {
        this.stop();
        this._flight = {from: {...this._canvas.camera}, to: camera, area, start: now()};
        this._run();
    }

    // Zoom by a factor around a screen point; steps in quick succession add up.
    zoomBy(factor, sx, sy) {
        this.zoomTo((this._zoom?.target ?? this._canvas.camera.zoom) * factor, sx, sy);
    }

    zoomTo(zoom, sx, sy) {
        this._flight = this._fling = null;
        this._zoom = {target: Geo.clamp(zoom, Geo.MIN_ZOOM, Geo.MAX_ZOOM), sx, sy};
        this._run();
    }

    // Keep panning after a drag, at (vx, vy) screen pixels per second.
    fling(vx, vy) {
        this.stop();
        if (Math.hypot(vx, vy) < FLING_STOP * 4) {
            this.settleSoon();
            return;
        }
        this._fling = {vx, vy};
        this._run();
    }

    // Slide windows to canvas positions: [{entry, x, y}].
    glide(moves) {
        this.finishGlide();
        this._glide = {
            start: now(),
            moves: moves.map(({entry, x, y}) =>
                ({entry, from: this._canvas.worldRect(entry), x, y})),
        };
        this._run();
    }

    finishGlide() {
        if (this._glide)
            this._stepGlide(1);
    }

    _stepGlide(p) {
        const eased = 1 - (1 - p) ** 3;
        const {moves} = this._glide;
        if (p === 1)
            this._glide = null;
        this._canvas.moveEntries(moves.map(({entry, from, x, y}) => ({
            entry,
            x: Math.round(from.x + (x - from.x) * eased),
            y: Math.round(from.y + (y - from.y) * eased),
        })));
        if (p === 1)
            this.settleSoon();
    }

    // Call `callback` on every frame until it is replaced by null.
    follow(callback) {
        this._follow = callback;
        if (callback)
            this._run();
    }

    // Move real windows into place once nothing has happened for a moment.
    settleSoon() {
        if (this._settleId)
            GLib.source_remove(this._settleId);
        this._settleId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, SETTLE_MS, () => {
            const [, , mods] = global.get_pointer();
            const held = mods & (Clutter.ModifierType.BUTTON1_MASK |
                Clutter.ModifierType.BUTTON2_MASK | Clutter.ModifierType.BUTTON3_MASK);
            if (held || this._busy)
                return GLib.SOURCE_CONTINUE;
            this._settleId = 0;
            this._canvas.settle();
            return GLib.SOURCE_REMOVE;
        });
    }

    get _busy() {
        return !!(this._zoom || this._flight || this._fling || this._follow || this._glide);
    }

    _run() {
        if (!this._timeline.is_playing()) {
            this._last = now();
            this._timeline.start();
        }
    }

    _tick() {
        const time = now();
        const dt = Math.min(time - this._last, 0.05);
        this._last = time;
        const canvas = this._canvas;
        const cameraMoved = !!(this._zoom || this._flight || this._fling);

        if (this._flight) {
            const {from, to, area, start} = this._flight;
            const p = Math.min((time - start) / FLIGHT_SECONDS, 1);
            if (p === 1) {
                this._flight = null;
                canvas.setCamera(to);
            } else {
                canvas.setCamera(
                    Geo.mixCamera(from, to, 1 - (1 - p) ** 3, area ?? canvas.area));
            }
        }
        if (this._zoom) {
            const {target, sx, sy} = this._zoom;
            const current = canvas.camera.zoom;
            let zoom = current * (target / current) ** (1 - Math.exp(-dt / ZOOM_TAU));
            if (Math.abs(zoom / target - 1) < 0.003) {
                zoom = target;
                this._zoom = null;
            }
            canvas.setCamera(Geo.zoomAt(canvas.camera, sx, sy, zoom));
        }
        if (this._fling) {
            const f = this._fling;
            canvas.setCamera(Geo.panByScreen(canvas.camera, -f.vx * dt, -f.vy * dt));
            const keep = Math.exp(-dt / FLING_TAU);
            f.vx *= keep;
            f.vy *= keep;
            if (Math.hypot(f.vx, f.vy) < FLING_STOP)
                this._fling = null;
        }
        this._follow?.();
        if (this._glide)
            this._stepGlide(Math.min((time - this._glide.start) / GLIDE_SECONDS, 1));

        if (!this._busy) {
            this._timeline.stop();
            if (cameraMoved)
                this.settleSoon();
        }
    }

    destroy() {
        this.finishGlide();
        this.stop();
        this._follow = null;
        this._timeline.stop();
        if (this._settleId)
            GLib.source_remove(this._settleId);
        this._settleId = 0;
    }
}
