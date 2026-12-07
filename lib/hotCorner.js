// The corners of the screen. Each can do one thing: push the pointer into it,
// or let it rest there. "Show every window" shows them all at once; click the
// window to go to. The corner again, Escape or a click beside the windows goes
// back. They stand in for GNOME's own hot corner.
//
// While every window is shown a layer over the windows takes the input: the
// Shell gets no clicks over Wayland windows, and they must not reach the apps.
import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';

import {PressureBarrier} from 'resource:///org/gnome/shell/ui/layout.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {cornerKey, CORNERS, SENSITIVITY} from './corners.js';
import * as Geo from './geometry.js';
import {cornerMonitors} from './monitors.js';

const TIMEOUT = 1000; // ms to push within, as GNOME's
const SIZE = 32; // how far along each edge from the corner
// The patch in the corner that hears the pointer over windows: one pixel, as
// GNOME's own corner, so that it takes no clicks meant for what is under it.
const NEAR = 1;
// How often to look whether the mouse buttons were let go after a click.
const RELEASE_MS = 16;
// The most it waits: a button that seems held for ever does not keep it open.
const RELEASE_TRIES = 20;
const BUTTONS = Clutter.ModifierType.BUTTON1_MASK | Clutter.ModifierType.BUTTON2_MASK |
    Clutter.ModifierType.BUTTON3_MASK;

export class HotCorner {
    // show(): bring every window into view. pick(entry): go to a window.
    // act(action): do any other corner's action. reveal: {start() (spreads
    // the windows out and returns the box they are in, or null), end() (puts
    // them back), pick(entry) (puts them back and goes to the one picked)}.
    constructor(canvas, motion, settings, show, pick, act, reveal) {
        this._canvas = canvas;
        this._motion = motion;
        this._settings = settings;
        this._show = show;
        this._pick = pick;
        this._act = act;
        this._reveal = reveal;
        this._corners = []; // {corner, action, pressure, barriers, zones, spent, restId}
        this._replacing = false; // GNOME's corner
        this._open = null; // {layer, grab, from, mark, entry}
        this._releaseId = 0;
        for (const key of [...CORNERS.map(cornerKey), 'hot-corner-sensitivity',
            'hot-corner-fullscreen'])
            settings.connectObject(`changed::${key}`, () => this._build(), this);
        Main.layoutManager.connectObject(
            'monitors-changed', () => this._build(),
            // GNOME makes its corners anew now and then.
            'hot-corners-changed', () => {
                if (this._replacing)
                    Main.layoutManager._destroyHotCorners?.();
            }, this);
        Main.overview.connectObject('showing', () => this.close(false), this);
        Main.sessionMode.connectObject('updated', () => {
            if (Main.sessionMode.isLocked)
                this.close(false);
        }, this);
        this._build();
    }

    get isOpen() {
        return !!this._open;
    }

    // The action of a corner, or 'none'.
    actionOf(corner) {
        return this._settings.get_string(cornerKey(corner));
    }

    // On each monitor that GNOME would give that corner: the primary, and any
    // other with nothing beyond that corner.
    _build() {
        this._removeBarriers();
        const {monitors, primaryIndex} = Main.layoutManager;
        const used = CORNERS.filter(c => this.actionOf(c) !== 'none');
        this._replaceGnomes(used.length > 0);
        if (!monitors[primaryIndex])
            return;
        const {pressure, rest} = SENSITIVITY[
            this._settings.get_string('hot-corner-sensitivity')] ?? SENSITIVITY.normal;
        this._rest = rest;
        const overFullscreen = this._settings.get_boolean('hot-corner-fullscreen');
        for (const corner of used) {
            const action = this.actionOf(corner);
            const left = corner.endsWith('left');
            const top = corner.startsWith('top');
            // The overview's own corner must also close it.
            let modes = Shell.ActionMode.NORMAL | Shell.ActionMode.POPUP;
            if (action === 'overview')
                modes |= Shell.ActionMode.OVERVIEW;
            const state = {corner, action, barriers: [], zones: [], spent: false, restId: 0,
                pressure: new PressureBarrier(pressure, TIMEOUT, modes)};
            state.pressure.connect('trigger', () => this._pushed(state));
            for (const i of cornerMonitors(monitors, primaryIndex, corner)) {
                const monitor = monitors[i];
                const x = left ? monitor.x : monitor.x + monitor.width;
                const y = top ? monitor.y : monitor.y + monitor.height;
                this._addZone(state, i, left ? x : x - NEAR, top ? y : y - NEAR,
                    !overFullscreen);
                const lines = [
                    [x, x, ...[y, top ? y + SIZE : y - SIZE].sort((a, b) => a - b),
                        left ? Meta.BarrierDirection.POSITIVE_X
                            : Meta.BarrierDirection.NEGATIVE_X],
                    [...[x, left ? x + SIZE : x - SIZE].sort((a, b) => a - b), y, y,
                        top ? Meta.BarrierDirection.POSITIVE_Y
                            : Meta.BarrierDirection.NEGATIVE_Y],
                ];
                for (const [x1, x2, y1, y2, directions] of lines) {
                    const barrier = new Meta.Barrier(
                        {backend: global.backend, x1, x2, y1, y2, directions});
                    state.pressure.addBarrier(barrier);
                    state.barriers.push(barrier);
                }
            }
            // A pointer that is there already has not come to the corner.
            state.spent = !!this._zoneAt(state);
            this._corners.push(state);
        }
    }

    // A small patch in the corner: over windows the Shell hears of the pointer
    // only on something of its own.
    _addZone(state, monitor, x, y, trackFullscreen) {
        const actor = new St.Widget({reactive: true, x, y, width: NEAR, height: NEAR});
        Main.layoutManager.addTopChrome(actor, {trackFullscreen});
        for (const signal of ['enter-event', 'motion-event', 'leave-event']) {
            actor.connect(signal, () => {
                this._track();
                return Clutter.EVENT_PROPAGATE;
            });
        }
        state.zones.push({actor, monitor, x, y, width: NEAR, height: NEAR});
    }

    // The zone of a corner that the pointer is in, or null.
    _zoneAt(state) {
        const [x, y] = global.get_pointer();
        return state.zones.find(zone => x >= zone.x && x <= zone.x + zone.width &&
            y >= zone.y && y <= zone.y + zone.height) ?? null;
    }

    // Start or stop waiting in each corner, by where the pointer is now.
    _track() {
        for (const state of this._corners) {
            if (!this._zoneAt(state)) {
                this._stopResting(state);
                state.spent = false;
            } else if (!state.spent && !state.restId) {
                state.restId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, this._rest, () => {
                    state.restId = 0;
                    const zone = this._zoneAt(state);
                    if (zone) {
                        state.spent = true;
                        this._fire(state, zone.monitor);
                    }
                    return GLib.SOURCE_REMOVE;
                });
            }
        }
    }

    _stopResting(state) {
        if (state.restId)
            GLib.source_remove(state.restId);
        state.restId = 0;
    }

    // One visit to the corner acts once, whether by pushing or resting.
    _pushed(state) {
        const zone = this._zoneAt(state);
        if (zone && state.spent)
            return;
        this._stopResting(state);
        state.spent = !!zone;
        const monitor = zone?.monitor ?? global.display.get_current_monitor();
        this._fire(state, monitor);
    }

    _fire({action}, monitor) {
        // A corner while every window is shown only goes back.
        if (this._open) {
            this.close(true);
            return;
        }
        if (Main.layoutManager.monitors[monitor]?.inFullscreen &&
            !this._settings.get_boolean('hot-corner-fullscreen'))
            return;
        if (Main.sessionMode.isLocked)
            return;
        if (action === 'show-all' || action === 'reveal') {
            this.open(action === 'reveal');
            return;
        }
        try {
            this._act(action);
        } catch (e) {
            console.error(e, `gnome-canvas: the corner's ${action} failed`);
        }
    }

    _removeBarriers() {
        for (const state of this._corners) {
            this._stopResting(state);
            for (const {actor} of state.zones) {
                Main.layoutManager.removeChrome(actor);
                actor.destroy();
            }
            state.pressure.destroy();
            state.barriers.forEach(barrier => barrier.destroy());
        }
        this._corners = [];
    }

    _replaceGnomes(replace) {
        if (replace === this._replacing)
            return;
        this._replacing = replace;
        // GNOME's own, unexported: without them its corner stays as well.
        const layout = Main.layoutManager;
        if (replace)
            layout._destroyHotCorners?.();
        else
            layout._updateHotCorners?.();
    }

    toggle() {
        if (this._open)
            this.close(true);
        else
            this.open();
    }

    // reveal: the windows spread out so that none covers another, until one
    // is picked or it closes.
    open(reveal = false) {
        // Not over a menu or a dialog, a window being moved, or a fullscreen
        // window.
        if (this._open || Main.sessionMode.isLocked || Main.overview.visible ||
            Main.modalCount > 0 || this._canvas.grabbed ||
            Main.layoutManager.monitors[this._canvas.currentMonitor]?.inFullscreen ||
            !this._canvas.placedWindows().length)
            return;
        const from = {...this._motion.destination};
        const layer = new St.Widget({
            reactive: true, can_focus: true,
            width: global.stage.width, height: global.stage.height,
        });
        // Above the windows; the dock stays in sight above it.
        Main.layoutManager.uiGroup.insert_child_above(layer, global.window_group);
        let grab = null;
        try {
            grab = Main.pushModal(layer, {actionMode: Shell.ActionMode.POPUP});
        } catch (e) {
            console.error(e, 'gnome-canvas: the hot corner got no input');
            layer.destroy();
            return;
        }
        this._open = {layer, grab, from, mark: null, entry: null, pressed: false, reveal: false};
        // The input is held from here on: whatever fails must let go of it.
        try {
            // While it is open, the corner is heard of from here.
            layer.connect('motion-event', () => this._guard(() => {
                this._track();
                this.refresh();
            }));
            layer.connect('button-press-event', () => {
                if (this._open)
                    this._open.pressed = true;
                return Clutter.EVENT_STOP;
            });
            layer.connect('button-release-event', (_a, event) =>
                this._guard(() => this._click(event)));
            layer.connect('key-press-event', (_a, event) => {
                if (event.get_key_symbol() === Clutter.KEY_Escape)
                    this.close(true);
                return Clutter.EVENT_STOP;
            });
            layer.grab_key_focus();
            const box = reveal ? this._reveal.start() : null;
            if (box) {
                this._open.reveal = true;
                this._motion.flyTo(Geo.fitCamera(box, this._canvas.overviewArea));
            } else {
                this._show();
            }
        } catch (e) {
            console.error(e, 'gnome-canvas: the hot corner failed');
            this.close(false);
        }
    }

    _guard(action) {
        try {
            action();
        } catch (e) {
            console.error(e, 'gnome-canvas: the hot corner failed');
            this.close(false);
        }
        return Clutter.EVENT_STOP;
    }

    // The window on top at a screen point.
    _entryAt(x, y) {
        const entries = this._canvas.placedWindows();
        const order = global.display.sort_windows_by_stacking(entries.map(e => e.win));
        for (const win of order.reverse()) {
            const entry = entries.find(e => e.win === win);
            const r = this._canvas.screenRect(entry);
            if (x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height)
                return entry;
        }
        return null;
    }

    // Frame the window under the pointer. Also as the view or a window moves.
    refresh() {
        const open = this._open;
        if (!open)
            return;
        if (!this._canvas.placedWindows().length) {
            this.close(true);
            return;
        }
        const [x, y] = global.get_pointer();
        const entry = this._entryAt(x, y);
        open.entry = entry;
        if (!entry) {
            open.mark?.hide();
            return;
        }
        if (!open.mark) {
            open.mark = new St.Widget({style_class: 'gnome-canvas-selected'});
            open.layer.add_child(open.mark);
        }
        const r = this._canvas.screenRect(entry);
        open.mark.set_position(Math.round(r.x), Math.round(r.y));
        open.mark.set_size(Math.round(r.width), Math.round(r.height));
        open.mark.show();
    }

    _click(event) {
        const open = this._open;
        // The release of a click that began before it was open does not count.
        if (!open?.pressed || open.done)
            return;
        open.pressed = false;
        open.done = true;
        const entry = event.get_button() === Clutter.BUTTON_PRIMARY
            ? this._entryAt(...event.get_coords()) : null;
        // Not in the middle of the release: the window picked would get the
        // pointer and the keyboard with the button still down, and an app
        // may take that for a drag (Files, on GTK 4, then crashes). The
        // layer keeps every press until the buttons are up.
        this._afterRelease(() => {
            if (this._open !== open)
                return;
            if (!entry) {
                this.close(true);
                return;
            }
            const revealed = open.reveal;
            open.reveal = false;
            this.close(false);
            if (revealed)
                this._reveal.pick(entry);
            else
                this._pick(entry);
        });
    }

    _afterRelease(action) {
        if (this._releaseId)
            GLib.source_remove(this._releaseId);
        let tries = 0;
        this._releaseId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, RELEASE_MS, () => {
            const [, , mods] = global.get_pointer();
            if (mods & BUTTONS && ++tries < RELEASE_TRIES)
                return GLib.SOURCE_CONTINUE;
            this._releaseId = 0;
            this._guard(action);
            return GLib.SOURCE_REMOVE;
        });
    }

    // back: fly back to where the view was.
    close(back) {
        const open = this._open;
        if (!open)
            return;
        this._open = null;
        if (this._releaseId)
            GLib.source_remove(this._releaseId);
        this._releaseId = 0;
        Main.popModal(open.grab);
        open.layer.destroy();
        if (open.reveal)
            this._reveal.end();
        if (back)
            this._motion.flyTo(open.from);
    }

    destroy() {
        this.close(false);
        this._settings.disconnectObject(this);
        Main.layoutManager.disconnectObject(this);
        Main.overview.disconnectObject(this);
        Main.sessionMode.disconnectObject(this);
        this._removeBarriers();
        this._replaceGnomes(false);
    }
}
