// Dragging a window against an edge of the screen, as GNOME's own tiling does,
// but with the sizes set for windows: a box shows where it will go and how big
// it will be. Dragged away again, it gets the size it had before.
//
// The window gets its size on the canvas; the box is how that is seen from where
// the camera is, so zoomed out it is smaller. The view stays as it is.
import Clutter from 'gi://Clutter';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import * as Geo from './geometry.js';
import {snapSeen, snapSide, snapSlot} from './sizes.js';

const PREVIEW_MS = 150;

export class EdgeSnap {
    constructor(canvas, settings) {
        this._canvas = canvas;
        this._settings = settings;
        this._drag = null; // {entry, x, y, moved, side, slot, zoom, size, shownFor}
        this._preview = null;
    }

    // A move with the pointer has begun.
    begin(entry) {
        const [x, y] = global.get_pointer();
        this._drag = {entry, x, y, moved: false, side: null, slot: null, zoom: null,
            size: null, shownFor: null, monitor: null};
    }

    // The window is held at an edge, with the box showing.
    get active() {
        return !!this._drag?.slot;
    }

    // A size chosen during the move, which the sides then give.
    prefer(size) {
        if (this._drag)
            this._drag.size = size;
    }

    // Once per frame while it goes on.
    update() {
        const drag = this._drag;
        if (!drag || !this._canvas.has(drag.entry))
            return;
        const [x, y] = global.get_pointer();
        // A click on a title bar at the edge moves nothing.
        drag.moved ||= Math.hypot(x - drag.x, y - drag.y) >=
            St.Settings.get().drag_threshold;
        if (!drag.moved)
            return;
        this._unsnap(drag.entry);
        // The edges of the monitor the pointer is on, as GNOME's own tiling.
        const monitor = this._canvas.currentMonitor;
        const side = this._settings.get_boolean('edge-snap') && !Main.overview.visible &&
            this._canvas.canSnap(drag.entry)
            ? snapSide(x, y, this._canvas.areaFor(monitor)) : null;
        // A key may change the zoom while the window is held at the edge.
        const {zoom} = this._canvas.camera;
        if (side === drag.side && zoom === drag.zoom && drag.size === drag.shownFor &&
            monitor === drag.monitor)
            return;
        drag.monitor = monitor;
        drag.side = side;
        drag.zoom = zoom;
        drag.shownFor = drag.size;
        drag.slot = side && snapSlot(side,
            drag.size ?? this._canvas.defaultSize(drag.entry, monitor),
            this._canvas.sizes.box(monitor));
        if (drag.slot)
            this._show(drag.entry, this._seen(side, drag.slot, monitor));
        else
            this._hide();
    }

    _seen(side, slot, monitor) {
        return snapSeen(side, slot, this._canvas.sizes.box(monitor),
            this._canvas.camera.zoom);
    }

    // Off the edge it was snapped to: the size from before, if it has not been
    // given another one since.
    _unsnap(entry) {
        const snap = entry.snapped;
        if (!snap)
            return;
        entry.snapped = null;
        const f = entry.win.get_frame_rect();
        // An app may take a little less than asked: whole rows of a terminal.
        if (Math.abs(f.width - snap.to.width) > 24 ||
            Math.abs(f.height - snap.to.height) > 24 || !entry.win.allows_resize())
            return;
        entry.win.move_resize_frame(true, f.x, f.y, snap.from.width, snap.from.height);
        this._canvas.regrab(snap.from.width / f.width);
    }

    // The move is over. True if the window was given the box's size and place.
    end() {
        const drag = this._drag;
        this._drag = null;
        this._hide();
        if (!drag?.slot || !this._canvas.has(drag.entry) || !this._canvas.canSnap(drag.entry))
            return false;
        // Still held down: the move was given up with Escape.
        const [, , mods] = global.get_pointer();
        if (mods & Clutter.ModifierType.BUTTON1_MASK)
            return false;
        const {entry, side, slot, monitor} = drag;
        const seen = this._seen(side, slot, monitor);
        const [x, y] = Geo.screenToWorld(this._canvas.camera, seen.x, seen.y);
        const now = entry.win.get_frame_rect();
        entry.snapped = {
            from: {width: now.width, height: now.height},
            to: {width: slot.width, height: slot.height},
        };
        entry.beforeFill = null;
        this._canvas.reshape(entry, {
            x: Math.round(x), y: Math.round(y), width: slot.width, height: slot.height,
        });
        return true;
    }

    cancel() {
        this._drag = null;
        this._hide();
    }

    // GNOME's own look, under the window being dragged.
    _show(entry, {x, y, width, height}) {
        const fresh = !this._preview;
        if (fresh) {
            this._preview = new St.Widget({style_class: 'tile-preview gnome-canvas-snap-preview'});
            global.window_group.add_child(this._preview);
            const f = this._canvas.screenRect(entry);
            this._preview.set_position(Math.round(f.x), Math.round(f.y));
            this._preview.set_size(Math.round(f.width), Math.round(f.height));
            this._preview.opacity = 0;
        }
        global.window_group.set_child_below_sibling(this._preview, entry.actor);
        this._preview.ease({
            x, y, width, height, opacity: 255,
            duration: PREVIEW_MS, mode: Clutter.AnimationMode.EASE_OUT_QUAD,
        });
    }

    _hide() {
        this._preview?.destroy();
        this._preview = null;
    }

    destroy() {
        this.cancel();
    }
}
