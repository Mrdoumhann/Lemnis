// While a window is being moved, the wheel makes it wider or narrower, and with
// Alt held taller or shorter. A small box by the pointer says which size it is.
// Alt means something else only when a button goes down, which during a move
// none does.
//
// During a move GNOME holds the input on an actor of its own, so that is where
// the wheel is heard: the stage gets none of it.
import Clutter from 'gi://Clutter';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import * as Geo from './geometry.js';
import {keepInBox, stepHeight, stepWidth} from './sizes.js';

const OFFSET = 18; // of the box from the pointer
const PICTURE = {width: 40, height: 24, edge: 2}; // the screen, as drawn in it

export class WheelSize {
    // edgeSnap is told the size, for what it shows at the screen's edges.
    constructor(canvas, settings, edgeSnap, arranger) {
        this._arranger = arranger;
        this._canvas = canvas;
        this._settings = settings;
        this._edgeSnap = edgeSnap;
        this._drag = null; // {entry, from, grab, turned, side, size, frame}
        this._badge = null;
    }

    // A move with the pointer has begun.
    begin(entry) {
        this.cancel();
        if (!this._settings.get_boolean('drag-wheel-size') || !this._canvas.canSnap(entry))
            return;
        // from: where it was, and how big, before it was moved at all.
        this._drag = {
            entry, from: this._canvas.worldRect(entry), grab: null, turned: 0, size: null,
        };
        this._listen();
    }

    // Once per frame while it goes on.
    update() {
        if (!this._drag)
            return;
        this._listen();
        this._place();
    }

    // Whether the wheel gave the window a size during this move.
    get used() {
        return !!this._drag?.size;
    }

    _listen() {
        const drag = this._drag;
        if (drag.grab)
            return;
        drag.grab = global.stage.get_grab_actor();
        drag.grab?.connectObject(
            'captured-event', (_actor, event) => this._onEvent(event),
            'destroy', () => (drag.grab = null), this);
    }

    _onEvent(event) {
        if (!this._drag || event.type() !== Clutter.EventType.SCROLL)
            return Clutter.EVENT_PROPAGATE;
        // One turn comes twice, once made up from the other.
        if (event.get_flags() & Clutter.EventFlags.FLAG_POINTER_EMULATED)
            return Clutter.EVENT_STOP;
        const direction = event.get_scroll_direction();
        let down = 0;
        if (direction === Clutter.ScrollDirection.UP)
            down = -1;
        else if (direction === Clutter.ScrollDirection.DOWN)
            down = 1;
        else if (direction === Clutter.ScrollDirection.SMOOTH)
            [, down] = event.get_scroll_delta();
        // A fine wheel or two fingers send small parts of a turn.
        const drag = this._drag;
        // Where Alt is the window key it is down for the whole of such a move,
        // and says nothing: there the wheel has the width only.
        const alt = Clutter.ModifierType.MOD1_MASK;
        const side = event.get_state() & ~global.display.get_compositor_modifiers() & alt
            ? 'height' : 'width';
        // Part of a turn for one side does not count for the other.
        if (side !== drag.side)
            drag.turned = 0;
        drag.side = side;
        drag.turned += down;
        while (Math.abs(drag.turned) >= 1) {
            const step = Math.sign(drag.turned);
            drag.turned -= step;
            // Wheel up is more.
            this._step(side, -step);
        }
        return Clutter.EVENT_STOP;
    }

    // side: 'width' or 'height'; direction: 1 for more, -1 for less.
    _step(side, direction) {
        const drag = this._drag;
        const {entry} = drag;
        if (!this._canvas.has(entry) || !this._canvas.canSnap(entry))
            return;
        const f = entry.win.get_frame_rect();
        // Shares of the largest size on the monitor the pointer is on.
        const box = this._canvas.sizes.box(this._canvas.currentMonitor);
        if (!drag.size) {
            drag.frame = {width: f.width, height: f.height};
            // The app takes a moment, and may not take all it is given: the
            // pointer's place on the window follows what it does take.
            entry.win.connectObject('size-changed', () => this._resized(), this);
            // A size of one's own now: not one to take back.
            entry.snapped = null;
            entry.beforeFill = null;
        }
        // From the size last asked for: the window may not be there yet. The
        // side not turned keeps what it had: only Alt changes the height.
        const size = drag.size ? {...drag.size} : {
            width: Math.min(f.width, box.width),
            height: Math.min(f.height, box.height),
        };
        const stepped = side === 'width' ? stepWidth : stepHeight;
        size[side] = stepped(drag.size?.[side] ?? f[side], box[side], direction).size;
        drag.size = size;
        entry.win.move_resize_frame(true, f.x, f.y, size.width, size.height);
        this._edgeSnap.prefer(drag.size);
        this._show();
    }

    _resized() {
        const drag = this._drag;
        const f = drag.entry.win.get_frame_rect();
        this._canvas.regrab(f.width / drag.frame.width, f.height / drag.frame.height);
        drag.frame = {width: f.width, height: f.height};
    }

    _show() {
        if (!this._badge) {
            const box = new St.BoxLayout({style_class: 'gnome-canvas-size-badge'});
            const screen = new St.Widget({
                style_class: 'gnome-canvas-size-screen',
                width: PICTURE.width, height: PICTURE.height,
                y_align: Clutter.ActorAlign.CENTER,
            });
            box.part = new St.Widget({style_class: 'gnome-canvas-size-part'});
            screen.add_child(box.part);
            box.label = new St.Label({y_align: Clutter.ActorAlign.CENTER});
            box.add_child(screen);
            box.add_child(box.label);
            this._badge = box;
            Main.layoutManager.uiGroup.add_child(box);
        }
        const area = this._canvas.sizes.box(this._canvas.currentMonitor);
        const {size} = this._drag;
        const shares = {
            width: size.width / area.width, height: size.height / area.height,
        };
        // The window on the screen, in the middle of the little picture.
        const part = side => Math.round((PICTURE[side] - 2 * PICTURE.edge) * shares[side]);
        const [width, height] = [part('width'), part('height')];
        this._badge.part.set_size(width, height);
        this._badge.part.set_position(Math.round((PICTURE.width - width) / 2),
            Math.round((PICTURE.height - height) / 2));
        const percent = share => `${Math.round(share * 100)}%`;
        this._badge.label.text = `${percent(shares.width)} × ${percent(shares.height)}`;
        this._place();
    }

    // Below and right of the pointer, or on its other side at the screen's end.
    _place() {
        const badge = this._badge;
        const monitor = Main.layoutManager.monitors[this._canvas.currentMonitor];
        if (!badge || !monitor)
            return;
        const [x, y] = global.get_pointer();
        const [, width] = badge.get_preferred_width(-1);
        const [, height] = badge.get_preferred_height(-1);
        const at = (pointer, size, end) => (pointer + OFFSET + size <= end
            ? pointer + OFFSET : pointer - OFFSET - size);
        badge.set_position(Math.round(at(x, width, monitor.x + monitor.width)),
            Math.round(at(y, height, monitor.y + monitor.height)));
    }

    // The move is over. True if the wheel's size was kept and the window put in
    // its place. snapped: an edge has already done that.
    end(snapped) {
        const drag = this._drag;
        const world = drag?.size && this._canvas.has(drag.entry)
            ? this._canvas.worldRect(drag.entry) : null;
        this.cancel();
        if (!world || snapped)
            return false;
        const {entry, size, from} = drag;
        // Still held down: the move was given up with Escape.
        const [, , mods] = global.get_pointer();
        if (mods & Clutter.ModifierType.BUTTON1_MASK) {
            this._canvas.reshape(entry, {
                x: Math.round(from.x), y: Math.round(from.y),
                width: from.width, height: from.height,
            });
            return true;
        }
        // A tall window sticks out of the screen from most places: brought
        // up or down to the nearest where all of it is in view.
        const {camera, currentMonitor} = this._canvas;
        const place = this._arranger.placeFor(world);
        const [sx, sy] = Geo.worldToScreen(camera, place.x, place.y);
        const [x, y] = Geo.screenToWorld(camera,
            sx, keepInBox(sy, size.height, this._canvas.sizes.box(currentMonitor),
                camera.zoom));
        this._canvas.reshape(entry, {x: Math.round(x), y: Math.round(y), ...size});
        return true;
    }

    cancel() {
        const drag = this._drag;
        this._drag = null;
        drag?.grab?.disconnectObject(this);
        drag?.entry.win.disconnectObject(this);
        this._badge?.destroy();
        this._badge = null;
    }

    destroy() {
        this.cancel();
    }
}
