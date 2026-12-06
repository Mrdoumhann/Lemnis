// Mouse and touchpad. Windows get their input as usual; only the empty canvas
// (or the window key + wheel and pinch, anywhere) moves the camera.
import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import * as Geo from './geometry.js';

const SUPER = Clutter.ModifierType.MOD4_MASK | Clutter.ModifierType.SUPER_MASK;
const WHEEL_ZOOM = 1.18;
const SCROLL_PAN_PX = 14;   // per unit of touchpad scrolling
const VELOCITY_WINDOW = 0.1; // s
// While the camera moves, windows slide under a still pointer. A scroll that
// began on the canvas must stay with the canvas.
const WHEEL_LATCH = 0.3;     // s
const FINGER_LATCH = 0.5;    // s without events, in case the end gets lost
const LATCH_SLACK_PX = 8;

const now = () => GLib.get_monotonic_time() / 1e6;

// Speed of recent movement, for momentum. Samples are screen positions.
class Tracker {
    constructor() {
        this._samples = [];
    }

    add(x, y) {
        const t = now();
        this._samples.push({t, x, y});
        while (t - this._samples[0].t > VELOCITY_WINDOW)
            this._samples.shift();
    }

    velocity() {
        const last = this._samples.at(-1);
        const first = this._samples[0];
        // Resting before letting go means no momentum.
        if (!last || now() - last.t > 0.06 || last.t - first.t < 0.01)
            return [0, 0];
        const dt = last.t - first.t;
        return [(last.x - first.x) / dt, (last.y - first.y) / dt];
    }
}

export class Input {
    constructor(canvas, motion, selection, settings) {
        this._canvas = canvas;
        this._motion = motion;
        this._selection = selection;
        this._settings = settings;
        // onSelected(x, y): windows were chosen with a rectangle ending there.
        this.onSelected = null;
        this._drag = null;
        this._scroll = null;
        this._pinch = null;
        this._latch = null;
        this.lastWindowPress = 0;
        // When Super last moved the camera: letting go must not open a menu.
        this.lastSuperUse = 0;
        global.stage.connectObject(
            'captured-event', (_stage, event) => this._onEvent(event), this);
    }

    _windowActorAt(event) {
        for (let a = global.stage.get_event_actor(event); a; a = a.get_parent()) {
            if (a instanceof Meta.WindowActor)
                return a;
        }
        return null;
    }

    // True over the empty canvas, or over a desktop-icons window. A group
    // frame's handles take their own clicks, but scroll like the canvas,
    // unless they scroll by themselves (a long note).
    _isDesktop(event, forPress = false) {
        for (let a = global.stage.get_event_actor(event); a; a = a.get_parent()) {
            if (forPress && a.gnomeCanvasGrip)
                return false;
            // Something that scrolls by itself keeps the wheel.
            if (!forPress && a.gnomeCanvasScrolls?.())
                return false;
            if (a instanceof Meta.WindowActor)
                return a.meta_window.get_window_type() === Meta.WindowType.DESKTOP;
            if (a === global.window_group || a === Main.layoutManager._backgroundGroup)
                return true;
        }
        return false;
    }

    _onEvent(event) {
        if (this._drag) {
            if (event.get_state() & SUPER)
                this.lastSuperUse = now();
            return this._onDrag(event);
        }
        const type = event.type();
        if (Main.sessionMode.isLocked || Main.overview.visible || Main.modalCount > 0)
            return Clutter.EVENT_PROPAGATE;

        const superHeld = (event.get_state() & SUPER) !== 0;
        // Mutter lets the Shell see a scroll over a window only with its
        // window-move key held, so wheel zoom uses that key.
        const modifier = global.display.get_compositor_modifiers();
        const modHeld = !!modifier && (event.get_state() & modifier) === modifier;
        if (superHeld && (type === Clutter.EventType.SCROLL ||
            type === Clutter.EventType.BUTTON_PRESS || type === Clutter.EventType.TOUCHPAD_PINCH))
            this.lastSuperUse = now();
        switch (type) {
        case Clutter.EventType.BUTTON_PRESS: {
            if (this._windowActorAt(event))
                this.lastWindowPress = now();
            const button = event.get_button();
            if ((button === Clutter.BUTTON_PRIMARY || button === Clutter.BUTTON_MIDDLE) &&
                this._isDesktop(event, true)) {
                // The left button does one of the two; Shift swaps them.
                const shift = !!(event.get_state() & Clutter.ModifierType.SHIFT_MASK);
                // Selecting is for grouping and pinning alike.
                const select = button === Clutter.BUTTON_PRIMARY &&
                    (this._settings.get_string('left-drag') === 'select') !== shift;
                this._startDrag(event, button, select);
                return Clutter.EVENT_STOP;
            }
            break;
        }
        case Clutter.EventType.SCROLL:
            if (this._isLatched(event) || modHeld || this._isDesktop(event))
                return this._onScroll(event, modHeld);
            break;
        case Clutter.EventType.TOUCHPAD_PINCH:
            if (this._pinch !== null || modHeld || this._isDesktop(event))
                return this._onPinch(event);
            break;
        }
        return Clutter.EVENT_PROPAGATE;
    }

    _isLatched(event) {
        const l = this._latch;
        if (!l)
            return false;
        const [x, y] = event.get_coords();
        if (now() - l.time > (l.touchpad ? FINGER_LATCH : WHEEL_LATCH) ||
            Math.hypot(x - l.x, y - l.y) > LATCH_SLACK_PX) {
            this._latch = this._scroll = null;
            return false;
        }
        return true;
    }

    _onScroll(event, modHeld) {
        if (event.get_flags() & Clutter.EventFlags.FLAG_POINTER_EMULATED)
            return Clutter.EVENT_STOP;
        let dx = 0, dy = 0;
        switch (event.get_scroll_direction()) {
        case Clutter.ScrollDirection.UP:
            dy = -1;
            break;
        case Clutter.ScrollDirection.DOWN:
            dy = 1;
            break;
        case Clutter.ScrollDirection.LEFT:
            dx = -1;
            break;
        case Clutter.ScrollDirection.RIGHT:
            dx = 1;
            break;
        case Clutter.ScrollDirection.SMOOTH:
            [dx, dy] = event.get_scroll_delta();
            break;
        }
        const source = event.get_scroll_source();
        const touchpad = source === Clutter.ScrollSource.FINGER ||
            source === Clutter.ScrollSource.CONTINUOUS;
        const [x, y] = event.get_coords();
        this._latch = {x, y, touchpad, time: now()};

        if (touchpad && !modHeld) {
            // Two fingers pan, with momentum when they lift.
            this._scroll ??= {tracker: new Tracker(), x: 0, y: 0};
            const s = this._scroll;
            const finished = event.get_scroll_finish_flags() !== Clutter.ScrollFinishFlags.NONE;
            if (dx || dy) {
                this._motion.stop();
                s.x -= dx * SCROLL_PAN_PX;
                s.y -= dy * SCROLL_PAN_PX;
                s.tracker.add(s.x, s.y);
                this._canvas.requestCamera(Geo.panByScreen(
                    this._canvas.camera, dx * SCROLL_PAN_PX, dy * SCROLL_PAN_PX));
                this._motion.settleSoon();
            }
            if (finished) {
                this._motion.fling(...s.tracker.velocity());
                this._scroll = this._latch = null;
            }
        } else if (event.get_state() & Clutter.ModifierType.SHIFT_MASK) {
            // Shift + wheel moves sideways.
            this._motion.stop();
            this._canvas.requestCamera(Geo.panByScreen(this._canvas.camera, (dx + dy) * 90, 0));
            this._motion.settleSoon();
        } else if (dy) {
            this._motion.zoomBy(WHEEL_ZOOM ** -dy, x, y);
        }
        return Clutter.EVENT_STOP;
    }

    _onPinch(event) {
        const phase = event.get_gesture_phase();
        if (phase === Clutter.TouchpadGesturePhase.BEGIN) {
            this._motion.stop();
            this._pinch = this._canvas.camera.zoom;
        } else if (phase === Clutter.TouchpadGesturePhase.UPDATE && this._pinch !== null) {
            const [x, y] = event.get_coords();
            this._canvas.requestCamera(Geo.zoomAt(this._canvas.camera, x, y,
                this._pinch * event.get_gesture_pinch_scale()));
        } else {
            this._pinch = null;
            this._motion.settleSoon();
        }
        return Clutter.EVENT_STOP;
    }

    _startDrag(event, button, select) {
        const [x, y] = event.get_coords();
        this._selection.clear();
        this._motion.stop();
        const tracker = new Tracker();
        tracker.add(x, y);
        // A glide would move windows away from under their marks.
        if (select)
            this._motion.finishGlide();
        this._drag = {
            button, x, y, tracker, select, stretched: false,
            grab: Main.pushModal(global.stage, {actionMode: Shell.ActionMode.NONE}),
        };
    }

    _onDrag(event) {
        const drag = this._drag;
        const type = event.type();
        if (type === Clutter.EventType.MOTION) {
            // If the release got lost, do not keep the input grabbed. Mutter
            // gives the middle button the third button's mask, the X one the
            // second's: either counts.
            const mask = drag.button === Clutter.BUTTON_MIDDLE
                ? Clutter.ModifierType.BUTTON2_MASK | Clutter.ModifierType.BUTTON3_MASK
                : Clutter.ModifierType.BUTTON1_MASK;
            if (!(event.get_state() & mask)) {
                this.endDrag();
                return Clutter.EVENT_STOP;
            }
            const [x, y] = event.get_coords();
            if (drag.select) {
                // A click that trembles is not a rectangle.
                drag.stretched ||= Math.hypot(x - drag.x, y - drag.y) >=
                    St.Settings.get().drag_threshold;
                if (drag.stretched)
                    this._selection.stretch(drag.x, drag.y, x, y);
                return Clutter.EVENT_STOP;
            }
            // The canvas follows the pointer, so the camera moves the other way.
            this._canvas.requestCamera(
                Geo.panByScreen(this._canvas.camera, drag.x - x, drag.y - y));
            drag.x = x;
            drag.y = y;
            drag.tracker.add(x, y);
            return Clutter.EVENT_STOP;
        }
        if (type === Clutter.EventType.BUTTON_RELEASE && event.get_button() === drag.button) {
            const velocity = drag.tracker.velocity();
            if (drag.select) {
                this._selection.finish();
                this.endDrag(true);
                if (this._selection.entries.length)
                    this.onSelected?.(...event.get_coords());
            } else {
                this.endDrag();
                this._motion.fling(...velocity);
            }
            return Clutter.EVENT_STOP;
        }
        return Clutter.EVENT_PROPAGATE;
    }

    // `keepSelection`: the drag ended as it should; otherwise it was cut off.
    endDrag(keepSelection = false) {
        if (!this._drag)
            return;
        if (this._drag.select && !keepSelection)
            this._selection.clear();
        Main.popModal(this._drag.grab);
        this._drag = null;
        this._motion.settleSoon();
    }

    destroy() {
        this.onSelected = null;
        this.endDrag();
        this._selection.clear();
        global.stage.disconnectObject(this);
    }
}
