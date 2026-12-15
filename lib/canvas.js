// The camera and every window's place on the canvas.
//
// Real window positions never follow the camera. Each window actor gets a scale
// and a translation instead, so windows stay live and usable at any zoom. A
// window's canvas position is its real position plus its offset (dx, dy), so
// when GNOME or the app moves or resizes it, it moves the same way on the
// canvas without any bookkeeping.
import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import * as Geo from './geometry.js';
import {monitorOfRect, shownShare, spanArea} from './monitors.js';
import {isPopup} from './popups.js';
import {clampSize, openingSize} from './sizes.js';

const TITLE_BAR = 56; // how far down a window one holds it by its title bar
const EFFECT = 'gnome-canvas-no-culling';

// Debug fallback, off by default. An enabled effect makes Mutter leave an actor
// out of its visibility calculation, which can otherwise stop an unseen window
// from redrawing.
const NoCulling = GObject.registerClass(
class GnomeCanvasNoCulling extends Clutter.Effect {});

// These have no place of their own: they go where the window they belong to is.
const FOLLOWER_TYPES = [
    Meta.WindowType.MENU,
    Meta.WindowType.DROPDOWN_MENU,
    Meta.WindowType.POPUP_MENU,
    Meta.WindowType.TOOLTIP,
    Meta.WindowType.COMBO,
    Meta.WindowType.DND,
    Meta.WindowType.OVERRIDE_OTHER,
    Meta.WindowType.NOTIFICATION,
];

// The windows the user arranges.
const ARRANGEABLE_TYPES = [
    Meta.WindowType.NORMAL,
    Meta.WindowType.DIALOG,
    Meta.WindowType.MODAL_DIALOG,
    Meta.WindowType.UTILITY,
];

// How long a window that grew too big is left alone before it is made smaller,
// so that whatever is resizing it has finished.
const LIMIT_MS = 250;
// How long an app asked to open a window has to show it.
const EXPECT_MS = 10000;
// A window opened onto another's exact place is moved this far aside.
const CASCADE = 48;
// How long to wait for a new work area, and how long afterwards GNOME may
// still be moving windows because of it.
const AREA_WAIT_MS = 1000;
const AREA_SETTLE_MS = 700;
// Time an unmaximised window gets to take its old size back.
const UNMAXIMIZE_MS = 120;

// Part of the screen itself; never transformed.
const FIXED_TYPES = [Meta.WindowType.DESKTOP, Meta.WindowType.DOCK];

export class Canvas {
    constructor() {
        this.camera = {x: 0, y: 0, zoom: 1};
        this._entries = new Map(); // window actor -> entry
        this._suspended = false;
        this._noCulling = false;
        this._writing = false;
        this._reapplyId = 0;
        this._flushId = 0;
        this._timeouts = new Set();
        this._hold = null; // the window being dragged
        this.onCameraChanged = null;
        this.onWindowRemoved = null;
        // Windows were added, removed, moved or resized.
        this.onLayoutChanged = null;
        this.onDrawn = null; // a window's transform was updated
        this.onArrived = null; // a new window has its size and place
        // A window was pinned to the screen or let go, by the user.
        this.onPinChanged = null;
        // placer(entry, size) may choose a new window's canvas rect.
        this.placer = null;
        // Whether a window is a widget's (YouTube's): it keeps its own place,
        // and arranging, groups and the selection leave it alone.
        this.isWidget = null;
        this.onPlaced = null;
        // Answers how big windows may be and which size their app gets.
        this.sizes = null;
        // A window was maximised and now fills `box` once the view shows `rect`.
        this.onFilled = null;
        this.grabbed = false; // the pointer is moving or resizing a window
        // The work area changed: its middle moved (dx, dy) screen pixels, and the
        // view should move with it.
        this.onAreaChanged = null;
        this._held = null; // the area about to change, and places to keep
        this._anchors = null; // entry -> canvas rect it is being kept at
        this._expected = []; // apps whose next window goes in the middle
        this._focused = []; // the windows last focused, newest first
        global.display.connectObject(
            'notify::focus-window', () => this._noteFocus(),
            'workareas-changed', () => this._areaChanged(),
            'window-created', (_d, win) => this._watchTorn(win), this);

        global.window_manager.connectObject(
            'map', (_wm, actor) => this._add(actor, true), this);
        for (const actor of global.get_window_actors())
            this._add(actor, false);
        this._noteFocus();
    }

    _noteFocus() {
        const entry = this._entryOf(global.display.focus_window);
        if (entry && !entry.follower)
            this._focused = [entry, ...this._focused.filter(e => e !== entry)].slice(0, 4);
    }

    // The app's next new window opens in the middle of the view.
    expectWindow(appId) {
        this._expected.push({appId, until: GLib.get_monotonic_time() + EXPECT_MS * 1000});
    }

    _takeExpected(win) {
        const now = GLib.get_monotonic_time();
        this._expected = this._expected.filter(e => e.until > now);
        const id = Shell.WindowTracker.get_default().get_window_app(win)?.get_id();
        const index = this._expected.findIndex(e => e.appId === id);
        if (index < 0)
            return false;
        this._expected.splice(index, 1);
        return true;
    }

    // ---- monitors --------------------------------------------------------
    // One canvas and one camera lie across every monitor, arranged as GNOME has
    // them: screen coordinates are GNOME's own, so a monitor is one more part of
    // the view. Which is primary, and where each is, GNOME says.

    areaFor(monitor) {
        return Main.layoutManager.getWorkAreaForMonitor(monitor);
    }

    get areas() {
        return Main.layoutManager.monitors.map((_m, i) => this.areaFor(i));
    }

    // The primary monitor's work area.
    get area() {
        return this.areaFor(Main.layoutManager.primaryIndex);
    }

    // The monitor the user is at: the pointer's, by GNOME.
    get currentMonitor() {
        const i = global.display.get_current_monitor();
        return i >= 0 && i < Main.layoutManager.monitors.length
            ? i : Main.layoutManager.primaryIndex;
    }

    get currentArea() {
        return this.areaFor(this.currentMonitor);
    }

    // Where "show all" shows everything.
    get overviewArea() {
        return spanArea(Main.layoutManager.monitors, this.areas,
            Main.layoutManager.primaryIndex);
    }

    // The monitor most of a screen rect is on, or -1.
    monitorAt(rect) {
        return monitorOfRect(rect, Main.layoutManager.monitors);
    }

    // The monitor a window is seen on, or the user's if it is on none.
    monitorOf(entry) {
        const i = this.monitorAt(this.screenRect(entry));
        return i < 0 ? this.currentMonitor : i;
    }

    // Share of a screen rect that is in view, on all monitors together.
    shownShare(rect) {
        return shownShare(rect, this.areas);
    }

    get isHome() {
        const {x, y, zoom} = this.camera;
        return x === 0 && y === 0 && zoom === 1;
    }

    // ---- windows --------------------------------------------------------

    // A tab pulled out of a browser becomes a window while it is being dragged.
    // Mutter shows that one without an animation, and so without 'map': it is
    // known by being shown while the canvas does not have it.
    _watchTorn(win) {
        win.connectObject('shown', () => {
            const actor = win.get_compositor_private();
            if (actor && !this._entries.has(actor))
                this._add(actor, true, true);
        }, this);
    }

    // `torn`: out of another window, and already in the user's hand.
    _add(actor, isNew, torn = false) {
        const win = actor.meta_window;
        if (!win || this._entries.has(actor) || FIXED_TYPES.includes(win.get_window_type()))
            return;
        const follower = win.is_override_redirect() || win.is_attached_dialog() ||
            FOLLOWER_TYPES.includes(win.get_window_type());
        const entry = {actor, win, follower, dx: 0, dy: 0, pinned: this._isPinned(win),
            popup: !follower && isPopup(win)};
        this._entries.set(actor, entry);
        // The size it came with, to go back to. A new window may not have it
        // yet: _arrive() reads it again.
        const first = win.get_frame_rect();
        entry.natural = {width: first.width, height: first.height};

        if (!follower && isNew) {
            const parent = this._entryOf(win.get_transient_for());
            if (parent) {
                const owner = this._owner(parent);
                entry.dx = owner?.dx ?? 0;
                entry.dy = owner?.dy ?? 0;
            } else if (torn) {
                this._placeInHand(entry);
            } else {
                // Show it where GNOME placed it on the screen.
                this._placeInView(entry);
            }
        }

        actor.connectObject(
            'notify::x', () => this._apply(entry),
            'notify::y', () => this._apply(entry),
            // GNOME Shell's animations write these too.
            'notify::translation-x', () => this._onForeignChange(),
            'notify::translation-y', () => this._onForeignChange(),
            'notify::scale-x', () => this._onForeignChange(),
            'destroy', () => this._remove(actor),
            this);
        win.connectObject(
            'notify::fullscreen', () => this._onPinChanged(entry),
            'notify::maximized-horizontally', () => this._onPinChanged(entry),
            'notify::maximized-vertically', () => this._onPinChanged(entry),
            'position-changed', () => {
                this._keepPlace(entry);
                this._layoutChanged();
            },
            'size-changed', () => {
                this._keepPlace(entry);
                this.limitSoon(entry);
                this._layoutChanged();
            },
            // Desktop-icons extensions turn a window into the desktop only
            // after it has appeared.
            'notify::window-type', () => {
                this._apply(entry);
                this.onLayoutChanged?.();
            },
            actor);

        this._syncEffect(entry);
        this._apply(entry);
        if (torn) {
            // The user is putting it somewhere: no place or size is chosen
            // for it, only the largest size holds.
            this.limitSoon(entry);
        } else if (isNew && entry.popup) {
            // The window it came from, or the one in use if it does not say.
            const parent = this._entryOf(win.get_transient_for());
            const owner = parent ? this._owner(parent)
                : this._focused.find(e => e !== entry && this.has(e));
            entry.arriving = true;
            this._timeout(0, () => this._centreOver(entry, owner));
        } else if (isNew && this._isNewAppWindow(entry)) {
            // Until it has its place, where it is means nothing.
            entry.arriving = true;
            this._openModestly(entry);
        }
        this.onLayoutChanged?.();
    }

    _isNewAppWindow({win, follower, popup}) {
        return !follower && !popup && win.get_window_type() === Meta.WindowType.NORMAL &&
            !win.get_transient_for();
    }

    // Show a pop-up in the middle of its owner, or of the view without one.
    _centreOver(entry, owner) {
        entry.arriving = false;
        if (!this.has(entry) || entry.pinned)
            return;
        let centre;
        if (owner && this.has(owner) && !owner.win.minimized) {
            // A maximised owner is where its real window is.
            const r = owner.pinned ? this.screenRect(owner) : this.worldRect(owner);
            centre = [r.x + r.width / 2, r.y + r.height / 2];
            if (owner.pinned)
                centre = Geo.screenToWorld(this.camera, ...centre);
        } else {
            centre = this._viewCentre(entry.win.get_monitor());
        }
        const f = entry.win.get_frame_rect();
        entry.natural = {width: f.width, height: f.height};
        let {width, height} = f;
        if (this.sizes && entry.win.allows_resize()) {
            // The largest size on the monitor it will be seen on.
            const [sx, sy] = Geo.worldToScreen(this.camera, ...centre);
            const on = this.monitorAt({x: sx - 1, y: sy - 1, width: 2, height: 2});
            ({width, height} = clampSize(f,
                this.sizes.box(on < 0 ? entry.win.get_monitor() : on)));
            if (width !== f.width || height !== f.height)
                entry.win.move_resize_frame(true, f.x, f.y, width, height);
        }
        entry.dx = Math.round(centre[0] - width / 2) - f.x;
        entry.dy = Math.round(centre[1] - height / 2) - f.y;
        this.applyAll();
        this.onLayoutChanged?.();
        this.onPlaced?.(entry);
    }

    _viewCentre(monitor) {
        const area = this.areaFor(monitor);
        return Geo.screenToWorld(this.camera,
            area.x + area.width / 2, area.y + area.height / 2);
    }

    // The middle of the view, beside any window already opened exactly there.
    _middleSpot(entry, width, height, monitor) {
        const [cx, cy] = this._viewCentre(monitor);
        const spot = {x: Math.round(cx - width / 2), y: Math.round(cy - height / 2)};
        const taken = this.placedWindows().filter(e => e !== entry && !e.arriving)
            .map(e => this.worldRect(e));
        while (taken.some(r => Math.abs(r.x - spot.x) < 8 && Math.abs(r.y - spot.y) < 8)) {
            spot.x += CASCADE;
            spot.y += CASCADE;
        }
        return spot;
    }

    // Only when a window first appears: maximising it later is the user's call.
    // Fullscreen windows (games, video players) are left alone.
    _openModestly(entry) {
        this._timeout(0, () => {
            const {win} = entry;
            if (this._entries.get(entry.actor) !== entry || win.is_fullscreen()) {
                entry.arriving = false;
                return;
            }
            if (win.get_maximize_flags()) {
                win.unmaximize();
                this._timeout(UNMAXIMIZE_MS, () => this._arrive(entry, true));
            } else {
                this._arrive(entry, false);
            }
        });
    }

    // A new window's size and place. `placer` may put it somewhere on the
    // canvas, and knows the size it had before.
    _arrive(entry, wasMaximized) {
        try {
            this._placeArrival(entry, wasMaximized);
        } finally {
            // Whatever came of it, it is no longer on its way.
            this.onArrived?.(entry);
        }
    }

    _placeArrival(entry, wasMaximized) {
        entry.arriving = false;
        const {win} = entry;
        if (this._entries.get(entry.actor) !== entry || win.is_fullscreen() ||
            !this._isNewAppWindow(entry))
            return;
        const f = win.get_frame_rect();
        // Before it is given another one.
        entry.natural = {width: f.width, height: f.height};
        const resizable = win.allows_resize();
        const centred = this._takeExpected(win);
        // As GNOME does it: on the monitor GNOME opened it on. One asked for
        // from the dock comes to where the user is.
        const monitor = centred ? this.currentMonitor : win.get_monitor();
        const area = this.areaFor(monitor);
        const {width, height} = resizable ? openingSize({
            natural: f,
            rule: this.sizes?.rule(win, monitor) ?? null,
            fallback: this.sizes?.fallback(monitor) ?? null,
            box: this.sizes?.box(monitor) ?? this.areaFor(monitor),
        }) : {width: f.width, height: f.height};

        let spot = null;
        try {
            // One asked for from the dock keeps with the rest too, on the
            // user's monitor.
            if (!this._isWidget(entry))
                spot = this.placer?.(entry, {width, height}, monitor) ?? null;
        } catch (e) {
            console.error(e, 'gnome-canvas: placing a window failed');
        }
        const resized = wasMaximized || width !== f.width || height !== f.height;
        const moved = monitor !== win.get_monitor();
        if (!spot && !resized && !centred)
            return;

        let {x, y} = f;
        if (resized || moved) {
            x = area.x + Math.round((area.width - width) / 2);
            y = area.y + Math.round((area.height - height) / 2);
            win.move_resize_frame(true, x, y, width, height);
        }
        // Without a chosen spot: the middle of what is on screen, at any zoom.
        spot ??= this._middleSpot(entry, width, height, monitor);
        entry.dx = Math.round(spot.x - x);
        entry.dy = Math.round(spot.y - y);
        this.applyAll();
        this.onLayoutChanged?.();
        this.onPlaced?.(entry);
    }

    // ---- a new work area -------------------------------------------------
    // Room reserved at the screen's edge makes GNOME move real windows out of
    // it. That must not move them on the canvas.

    // Call before the work area changes. followView: keep what is in the
    // middle of the view in the middle.
    // resize: full-size windows take the new full size.
    holdPlaces(followView, resize = true) {
        if (this._held) {
            this._held.followView ||= followView;
            this._held.resize &&= resize;
            return;
        }
        const places = new Map([...this._entries.values()]
            .filter(e => this._isArrangeable(e) && !e.pinned)
            .map(e => [e, this.worldRect(e)]));
        // Each window's largest size now, by the monitor it is seen on.
        const monitors = new Map([...places.keys()].map(e => [e, this.monitorOf(e)]));
        const boxes = this._boxes();
        const held = this._held = {
            area: this.area, areas: this.areas, monitors, boxes, places, followView,
            resize,
        };
        this._timeout(AREA_WAIT_MS, () => {
            if (this._held === held)
                this._held = null;
        });
    }

    _keepPlace(entry) {
        const place = (this._held?.places ?? this._anchors)?.get(entry);
        if (!place || this._hold?.entry === entry || entry.pinned || !this.has(entry))
            return;
        const f = entry.win.get_frame_rect();
        entry.dx = Math.round(place.x - f.x);
        entry.dy = Math.round(place.y - f.y);
        this._applyOwned(entry);
    }

    // The largest size on each monitor.
    _boxes() {
        return this.sizes
            ? Main.layoutManager.monitors.map((_m, i) => this.sizes.box(i)) : [];
    }

    _areaChanged() {
        const held = this._held;
        if (!held)
            return;
        const {area, areas} = this;
        const same = (a, b) => ['x', 'y', 'width', 'height']
            .every(key => a[key] === b?.[key]);
        if (areas.length === held.areas.length &&
            areas.every((a, i) => same(a, held.areas[i])))
            return;
        this._held = null;
        const anchors = this._anchors = held.places;
        const boxes = this._boxes();
        for (const [entry, rect] of anchors) {
            if (!this.has(entry) || entry.pinned)
                continue;
            const monitor = held.monitors.get(entry);
            const [box, before] = [boxes[monitor], held.boxes[monitor]];
            // A full width or height stays full, and nothing stays past the
            // limit. The window keeps its middle.
            const fit = side => Math.abs(rect[side] - before[side]) <= 2 ||
                // Past the new limit, unless it was past the old one already,
                // as one moved here from a larger monitor may be.
                (rect[side] > box[side] &&
                    (areas.length === 1 || rect[side] <= before[side] + 2))
                ? box[side] : rect[side];
            const size = held.resize && box && before && entry.win.allows_resize()
                ? {width: fit('width'), height: fit('height')} : rect;
            if (size.width !== rect.width || size.height !== rect.height) {
                const target = {
                    x: Math.round(rect.x + (rect.width - size.width) / 2),
                    y: Math.round(rect.y + (rect.height - size.height) / 2),
                    ...size,
                };
                anchors.set(entry, target);
                this.reshape(entry, target);
            } else {
                this._keepPlace(entry);
            }
        }
        this._timeout(AREA_SETTLE_MS, () => {
            if (this._anchors === anchors)
                this._anchors = null;
        });
        if (held.followView) {
            this.onAreaChanged?.(
                area.x + area.width / 2 - held.area.x - held.area.width / 2,
                area.y + area.height / 2 - held.area.y - held.area.height / 2);
        }
    }

    // ---- the largest size ------------------------------------------------

    // Whether a window on the canvas is seen at least as big as the largest
    // size, in its place: a maximised one at 100%.
    isFilled(monitor) {
        const box = this.sizes?.box(monitor);
        return !!box && this.placedWindows().some(entry => {
            const r = this.screenRect(entry);
            return !entry.arriving && r.x <= box.x + 2 && r.y <= box.y + 2 &&
                r.x + r.width >= box.x + box.width - 2 &&
                r.y + r.height >= box.y + box.height - 2;
        });
    }

    limitSoon(entry) {
        if (entry.limitPending || entry.follower)
            return;
        entry.limitPending = true;
        this._timeout(LIMIT_MS, () => {
            entry.limitPending = false;
            this._limit(entry);
        });
    }

    // Make a window that grew too big smaller. While the pointer resizes it,
    // GNOME would only undo that, so this waits for it to let go.
    _limit(entry) {
        if (!this.sizes || this.grabbed || !this.has(entry) || entry.pinned ||
            entry.arriving || entry.filling || !this._isArrangeable(entry))
            return;
        const {resizedFrom: from, resizedTo: to} = entry;
        entry.resizedFrom = entry.resizedTo = null;
        const {win} = entry;
        const f = win.get_frame_rect();
        // A resize by hand keeps to the monitor it is seen on. Otherwise only
        // what no monitor has room for is too big: moving a window to a
        // smaller one leaves its size, as in GNOME.
        const box = to ? this.sizes.box(this.monitorOf(entry)) : this.sizes.largestBox();
        if (f.width <= box.width && f.height <= box.height) {
            entry.refused = null; // it can be small enough after all
            return;
        }
        if (!win.allows_resize())
            return;
        // An app that will not be smaller is asked only once for each size.
        const size = `${f.width}x${f.height} ${box.width}x${box.height}`;
        if (entry.refused === size)
            return;
        entry.refused = size;
        // After a resize by hand, go by the rect at the moment of letting go:
        // GNOME then moves a very large real window about on its own.
        const world = to ? {...to} : this.worldRect(entry);
        const {width, height} = clampSize(world, box);
        // The edge that was not dragged stays where it is.
        if (from && world.x < from.x)
            world.x += world.width - width;
        if (from && world.y < from.y)
            world.y += world.height - height;
        this.reshape(entry, {x: world.x, y: world.y, width, height});
    }

    // Give a window a size and a place on the canvas.
    reshape(entry, {x, y, width, height}) {
        // The real window goes to the monitor it will be seen on.
        const [sx, sy] = Geo.worldToScreen(this.camera, x, y);
        const seen = this.monitorAt({x: sx, y: sy,
            width: width * this.camera.zoom, height: height * this.camera.zoom});
        const area = this.areaFor(seen < 0 ? entry.win.get_monitor() : seen);
        const f = entry.win.get_frame_rect();
        // Its real window stays on the screen, as far as it fits there.
        const realX = Geo.clamp(f.x, area.x, Math.max(area.x + area.width - width, area.x));
        const realY = Geo.clamp(f.y, area.y, Math.max(area.y + area.height - height, area.y));
        entry.win.move_resize_frame(true, realX, realY, width, height);
        entry.dx = Math.round(x - realX);
        entry.dy = Math.round(y - realY);
        this.applyAll();
        this.onLayoutChanged?.();
    }

    // ---- the default size ------------------------------------------------

    canResetSize(win) {
        const entry = this._entryOf(win);
        return !!this.sizes && !!entry && !entry.follower && this._isArrangeable(entry) &&
            !win.is_fullscreen() &&
            (win.allows_resize() || win.get_maximize_flags() !== 0);
    }

    // The size set for a window: its app's, or the one for every app, or else
    // the one it came with, within the largest there is.
    defaultSize(entry, monitor = this.monitorOf(entry)) {
        // Pop-ups and dialogs have no size but their own.
        const app = this._isNewAppWindow(entry) && !entry.popup;
        return openingSize({
            natural: entry.natural, box: this.sizes.box(monitor),
            rule: app ? this.sizes.rule(entry.win, monitor) : null,
            fallback: app ? this.sizes.fallback(monitor) : null,
        });
    }

    // Whether dragging it to an edge may give it a size and a place.
    canSnap(entry) {
        return !!this.sizes && this.has(entry) && !entry.pinned && !entry.popup &&
            this._isNewAppWindow(entry) && entry.win.allows_resize();
    }

    // The window being dragged has changed size: the pointer keeps its share of
    // the way across it. Down it, a title bar stays where it is under the
    // pointer; held lower, the pointer keeps its share of the way down too.
    regrab(across, down = 1) {
        if (!this._hold)
            return;
        this._hold.offsetX *= across;
        const {offsetY} = this._hold;
        if (offsetY > TITLE_BAR)
            this._hold.offsetY = Math.max(offsetY * down, TITLE_BAR);
    }

    // Back to the size set for it: its app's, or the one for every app, or else
    // the one it came with. It keeps its middle.
    resetSize(win) {
        if (!this.canResetSize(win))
            return;
        const entry = this._entryOf(win);
        const apply = () => {
            if (!this.has(entry) || entry.pinned || !win.allows_resize())
                return;
            const {width, height} = this.defaultSize(entry);
            const now = this.worldRect(entry);
            entry.beforeFill = null;
            this.reshape(entry, {
                x: Math.round(now.x + (now.width - width) / 2),
                y: Math.round(now.y + (now.height - height) / 2),
                width, height,
            });
        };
        if (win.get_maximize_flags()) {
            win.unmaximize();
            this._timeout(UNMAXIMIZE_MS, apply);
        } else {
            apply();
        }
    }

    // ---- maximising ------------------------------------------------------
    // Maximising makes a window the largest size on the canvas instead of
    // gluing it to the screen. Doing it again gives back the size it had.

    _fills(entry) {
        const {win} = entry;
        // One pinned by the user is maximised as GNOME does it, on the screen.
        return !!this.sizes && !this._suspended && !entry.follower && !entry.arriving &&
            !entry.userPinned && !win.is_fullscreen() && win.get_maximize_flags() === Meta.MaximizeFlags.BOTH &&
            win.get_window_type() === Meta.WindowType.NORMAL;
    }

    _fill(entry) {
        // Read now, while the window still has its old size: giving back a very
        // large one, GNOME makes it smaller by itself.
        const now = this.worldRect(entry);
        const monitor = this.monitorOf(entry);
        entry.filling = true;
        entry.win.unmaximize();
        this._timeout(UNMAXIMIZE_MS, () => {
            entry.filling = false;
            if (!this.has(entry))
                return;
            // Still maximised or fullscreen: treated like any such window.
            if (this._isPinned(entry.win)) {
                entry.pinned = true;
                this.applyAll();
                this.onLayoutChanged?.();
                return;
            }
            const box = this.sizes.box(monitor);
            const full = entry.beforeFill &&
                Math.abs(now.width - box.width) <= 2 && Math.abs(now.height - box.height) <= 2;
            if (full) {
                // Around where it is now: it may have been moved since.
                const {width, height} = entry.beforeFill;
                this.reshape(entry, {
                    x: Math.round(now.x + (now.width - width) / 2),
                    y: Math.round(now.y + (now.height - height) / 2),
                    width, height,
                });
                entry.beforeFill = null;
                return;
            }
            entry.beforeFill = now;
            const rect = {
                x: Math.round(now.x + (now.width - box.width) / 2),
                y: Math.round(now.y + (now.height - box.height) / 2),
                width: box.width, height: box.height,
            };
            this.reshape(entry, rect);
            this.onFilled?.(rect, box);
        });
    }

    _timeout(ms, callback) {
        const id = GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => {
            this._timeouts.delete(id);
            callback();
            return GLib.SOURCE_REMOVE;
        });
        this._timeouts.add(id);
    }

    // ---- dragging -------------------------------------------------------
    // GNOME moves the real window, with resistance and snapping at edges. What
    // is seen is computed from the pointer alone, so none of that shows.

    hold(entry) {
        const [px, py] = global.get_pointer();
        const [wx, wy] = Geo.screenToWorld(this.camera, px, py);
        const world = this.worldRect(entry);
        const frame = entry.win.get_frame_rect();
        this._hold = {
            entry,
            // Where on the window it was grabbed, in canvas units.
            offsetX: wx - world.x,
            offsetY: wy - world.y,
            // From the window's frame to its actor, which includes the shadow.
            borderX: entry.actor.x - frame.x,
            borderY: entry.actor.y - frame.y,
            x: world.x,
            y: world.y,
        };
    }

    _followPointer() {
        const hold = this._hold;
        const [px, py] = global.get_pointer();
        const [wx, wy] = Geo.screenToWorld(this.camera, px, py);
        hold.x = wx - hold.offsetX;
        hold.y = wy - hold.offsetY;
        const frame = hold.entry.win.get_frame_rect();
        hold.entry.dx = hold.x - frame.x;
        hold.entry.dy = hold.y - frame.y;
    }

    // Once per frame while dragging; only the dragged window and its menus.
    updateHold() {
        if (this._hold)
            this._applyOwned(this._hold.entry);
    }

    // A window and whatever follows it.
    _applyOwned(owner) {
        for (const entry of this._entries.values()) {
            if (this._owner(entry) === owner)
                this._apply(entry);
        }
    }

    has(entry) {
        return this._entries.get(entry.actor) === entry;
    }

    // Move a window to a canvas position.
    moveEntry(entry, x, y) {
        this.moveEntries([{entry, x, y}]);
    }

    // Move several at once: one pass over the windows, one notification.
    moveEntries(moves) {
        const moved = new Set();
        for (const {entry, x, y} of moves) {
            if (!this.has(entry) || entry.pinned || this._hold?.entry === entry)
                continue;
            const f = entry.win.get_frame_rect();
            if (entry.dx === x - f.x && entry.dy === y - f.y)
                continue;
            entry.dx = x - f.x;
            entry.dy = y - f.y;
            moved.add(entry);
        }
        if (!moved.size)
            return;
        for (const entry of this._entries.values()) {
            if (moved.has(this._owner(entry)))
                this._apply(entry);
        }
        this.onLayoutChanged?.();
    }

    release() {
        if (!this._hold)
            return;
        this._followPointer();
        const {entry} = this._hold;
        entry.dx = Math.round(entry.dx);
        entry.dy = Math.round(entry.dy);
        this._hold = null;
        this.applyAll();
        this.onLayoutChanged?.();
        return entry;
    }

    _remove(actor) {
        const entry = this._entries.get(actor);
        if (!entry)
            return;
        this._entries.delete(actor);
        if (this._hold?.entry === entry)
            this._hold = null;
        this.onWindowRemoved?.(entry);
        this.onLayoutChanged?.();
    }

    _entryOf(win) {
        const actor = win?.get_compositor_private();
        return actor ? this._entries.get(actor) ?? null : null;
    }

    entryFor(win) {
        const entry = this._entryOf(win);
        return entry ? this._owner(entry) : null;
    }

    // The entry whose canvas position this one uses.
    _owner(entry) {
        if (!entry?.follower)
            return entry ?? null;
        const seen = new Set();
        while (entry?.follower && !seen.has(entry)) {
            seen.add(entry);
            // X11 menus have no parent: they belong to the focused window.
            const parent = entry.win.get_transient_for() ?? global.display.focus_window;
            entry = this._entryOf(parent);
        }
        return entry?.follower ? null : entry;
    }

    // Maximised, tiled and fullscreen windows stay glued to the screen.
    _isPinned(win) {
        return win.is_fullscreen() || win.get_maximize_flags() !== 0;
    }

    _onPinChanged(entry) {
        if (entry.filling)
            return;
        if (this._fills(entry)) {
            this._fill(entry);
            return;
        }
        const pinned = entry.userPinned || this._isPinned(entry.win);
        if (pinned === entry.pinned)
            return;
        entry.pinned = pinned;
        // Released into the part of the canvas that is on screen now.
        if (!pinned && !entry.follower)
            this._placeInView(entry);
        this.applyAll();
        this.onLayoutChanged?.();
    }

    // ---- pinned by the user ---------------------------------------------
    // A window pinned to the canvas stays where it is on the screen, at its
    // own size, while the view moves: as a maximised one does, but in its
    // place. Let go, it goes back onto the canvas where it is then seen.

    canPin(entry) {
        return this.has(entry) && this._isArrangeable(entry) && !entry.arriving;
    }

    // rect: where on the screen it goes; else where it is seen now, at its
    // own size around the same middle.
    pin(entry, rect = null) {
        if (!this.canPin(entry) || entry.userPinned)
            return;
        const seen = this.screenRect(entry);
        // Before it moves, so that nothing keeps it at its canvas place.
        entry.userPinned = true;
        entry.beforeFill = null;
        const {win} = entry;
        if (!entry.pinned) {
            entry.pinned = true;
            const f = win.get_frame_rect();
            const size = rect && win.allows_resize() ? rect : f;
            const target = rect ?? {
                x: Math.round(seen.x + (seen.width - f.width) / 2),
                y: Math.round(seen.y + (seen.height - f.height) / 2),
            };
            const on = this.monitorAt({x: target.x, y: target.y,
                width: size.width, height: size.height});
            const area = this.areaFor(on < 0 ? win.get_monitor() : on);
            const {x, y} = Geo.clampIntoArea({...target, width: size.width,
                height: size.height}, area);
            if (size !== f)
                win.move_resize_frame(true, x, y, size.width, size.height);
            else
                win.move_frame(true, x, y);
        }
        this.applyAll();
        this.onLayoutChanged?.();
        this.onPinChanged?.(entry);
    }

    unpin(entry) {
        if (!this.has(entry) || !entry.userPinned)
            return;
        entry.userPinned = false;
        entry.pinned = this._isPinned(entry.win);
        if (!entry.pinned) {
            // At its own size, around the middle it has on the screen.
            const f = entry.win.get_frame_rect();
            const [cx, cy] = Geo.screenToWorld(this.camera,
                f.x + f.width / 2, f.y + f.height / 2);
            entry.dx = Math.round(cx - f.width / 2 - f.x);
            entry.dy = Math.round(cy - f.height / 2 - f.y);
        }
        this.applyAll();
        this.onLayoutChanged?.();
        this.onPinChanged?.(entry);
    }

    // The windows pinned by the user; a widget's is its widget's business.
    userPinnedWindows() {
        return [...this._entries.values()].filter(e => e.userPinned && !this._isWidget(e));
    }

    // What a rectangle on the screen may pick: what is on the canvas, and what
    // is pinned to it, on the active workspace.
    selectableWindows() {
        const workspace = global.workspace_manager.get_active_workspace();
        return [...this.placedWindows(), ...this.userPinnedWindows().filter(e =>
            !e.win.minimized && e.win.located_on_workspace(workspace))];
    }

    // Give a window the canvas position that appears where its real one is.
    _placeInView(entry) {
        const f = entry.win.get_frame_rect();
        const [x, y] = Geo.screenToWorld(this.camera, f.x, f.y);
        entry.dx = Math.round(x - f.x);
        entry.dy = Math.round(y - f.y);
    }

    // The same, but held at the point of the window the pointer is at on the
    // real one: zoomed out, what is seen is smaller and would slip away from it.
    _placeInHand(entry) {
        const f = entry.win.get_frame_rect();
        const [px, py] = global.get_pointer();
        if (px < f.x || py < f.y || px > f.x + f.width || py > f.y + f.height) {
            this._placeInView(entry);
            return;
        }
        const [wx, wy] = Geo.screenToWorld(this.camera, px, py);
        entry.dx = Math.round(wx - px);
        entry.dy = Math.round(wy - py);
    }

    // Windows the user can arrange, on the active workspace.
    placedWindows() {
        const workspace = global.workspace_manager.get_active_workspace();
        return [...this._entries.values()].filter(e =>
            this._isArrangeable(e) && !e.pinned && !e.win.minimized && !this._isWidget(e) &&
            e.win.located_on_workspace(workspace));
    }

    // Windows with a place of their own, on every workspace.
    arrangedWindows() {
        return [...this._entries.values()].filter(e => this._isArrangeable(e) &&
            !e.pinned && !e.arriving && !e.win.minimized && !this._isWidget(e));
    }

    _isWidget(entry) {
        return !!this.isWidget?.(entry.win);
    }

    _isArrangeable(entry) {
        return !entry.follower && ARRANGEABLE_TYPES.includes(entry.win.get_window_type());
    }

    // Where a window is on the canvas.
    worldRect(entry) {
        const f = entry.win.get_frame_rect();
        return {x: f.x + entry.dx, y: f.y + entry.dy, width: f.width, height: f.height};
    }

    // Where it appears on the screen.
    screenRect(entry) {
        const f = entry.win.get_frame_rect();
        if (entry.pinned)
            return f;
        const r = this.worldRect(entry);
        const [x, y] = Geo.worldToScreen(this.camera, r.x, r.y);
        return {x, y, width: r.width * this.camera.zoom, height: r.height * this.camera.zoom};
    }

    // ---- drawing --------------------------------------------------------

    _transformFor(entry) {
        const owner = this._owner(entry);
        if (this._suspended || !owner || owner.pinned ||
            FIXED_TYPES.includes(entry.win.get_window_type()))
            return {x: 0, y: 0, scale: 1};
        const {actor} = entry;
        let {dx, dy} = owner;
        // The dragged window itself is drawn where the pointer says, even if
        // its real position has not caught up or has snapped to an edge.
        const hold = this._hold;
        if (hold && entry === hold.entry) {
            dx = hold.x + hold.borderX - actor.x;
            dy = hold.y + hold.borderY - actor.y;
        }
        return Geo.actorTransform(this.camera, actor.x, actor.y, dx, dy);
    }

    _apply(entry) {
        // Fresh on every draw, including the ones Mutter's own moves cause.
        if (this._hold && this._owner(entry) === this._hold.entry)
            this._followPointer();
        const t = this._transformFor(entry);
        const {actor} = entry;
        const native = t.x === 0 && t.y === 0 && t.scale === 1;
        // An untouched window is left alone, so GNOME can animate it.
        if (native && !entry.transformed) {
            this.onDrawn?.(entry);
            return;
        }
        this._writing = true;
        if (!entry.transformed)
            actor.set_pivot_point(0, 0);
        if (actor.scale_x !== t.scale || actor.scale_y !== t.scale)
            actor.set_scale(t.scale, t.scale);
        if (actor.translation_x !== t.x)
            actor.translation_x = t.x;
        if (actor.translation_y !== t.y)
            actor.translation_y = t.y;
        this._writing = false;
        entry.transformed = !native;
        entry.written = t;
        this.onDrawn?.(entry);
    }

    applyAll() {
        for (const entry of this._entries.values())
            this._apply(entry);
    }

    // True while GNOME Shell must not animate this actor, as its animations
    // would overwrite the canvas transform.
    suppressesAnimation(actor) {
        if (this._suspended)
            return false;
        return !this.isHome || !!this._entries.get(actor)?.transformed;
    }

    _onForeignChange() {
        if (this._writing || this._reapplyId)
            return;
        const laters = global.compositor.get_laters();
        this._reapplyId = laters.add(Meta.LaterType.BEFORE_REDRAW, () => {
            this._reapplyId = 0;
            for (const entry of this._entries.values()) {
                const t = entry.written;
                const a = entry.actor;
                if (entry.transformed && (a.translation_x !== t.x ||
                    a.translation_y !== t.y || a.scale_x !== t.scale))
                    this._apply(entry);
            }
            return GLib.SOURCE_REMOVE;
        });
    }

    setCamera(camera) {
        this.camera = Geo.snapCamera(camera);
        this._flush();
    }

    // For input events, which can arrive many times per frame: remember the
    // camera now, draw it once before the next frame.
    requestCamera(camera) {
        this.camera = Geo.snapCamera(camera);
        if (this._flushId)
            return;
        this._flushId = global.compositor.get_laters().add(
            Meta.LaterType.BEFORE_REDRAW, () => {
                this._flushId = 0;
                this._flush();
                return GLib.SOURCE_REMOVE;
            });
    }

    _flush() {
        this.applyAll();
        this.onCameraChanged?.();
    }

    // Draw plain GNOME for a while, e.g. behind its overview.
    setSuspended(suspended) {
        this._suspended = suspended;
        for (const entry of this._entries.values())
            this._syncEffect(entry);
        this.applyAll();
    }

    toggleNoCulling() {
        this._noCulling = !this._noCulling;
        for (const entry of this._entries.values())
            this._syncEffect(entry);
        global.stage.queue_redraw();
        return this._noCulling;
    }

    _syncEffect(entry) {
        const wanted = this._noCulling && !this._suspended;
        const has = !!entry.actor.get_effect(EFFECT);
        if (wanted && !has)
            entry.actor.add_effect_with_name(EFFECT, new NoCulling());
        else if (!wanted && has)
            entry.actor.remove_effect_by_name(EFFECT);
    }

    // At 100% the real window can be moved to where it appears. Then it needs
    // no transform at all, and GNOME places its menus correctly.
    settle() {
        if (this._suspended || this.camera.zoom !== 1)
            return;
        // Each window moved says so: told once, after them all.
        this._batching = true;
        try {
            this._settle();
        } finally {
            this._batching = false;
            if (this._batchChanged) {
                this._batchChanged = false;
                this.onLayoutChanged?.();
            }
        }
    }

    _layoutChanged() {
        if (this._batching)
            this._batchChanged = true;
        else
            this.onLayoutChanged?.();
    }

    _settle() {
        const {areas} = this;
        for (const entry of this._entries.values()) {
            if (!this._isArrangeable(entry) || entry.pinned || entry.win.minimized)
                continue;
            if (entry.dx === this.camera.x && entry.dy === this.camera.y)
                continue;
            const target = this.screenRect(entry);
            // Whole on one monitor; across two it stays as it is drawn.
            if (!areas.some(area => Geo.fitsInside(target, area)))
                continue;
            const world = this.worldRect(entry);
            entry.win.move_frame(true, target.x, target.y);
            const f = entry.win.get_frame_rect();
            entry.dx = world.x - f.x;
            entry.dy = world.y - f.y;
            this._apply(entry);
        }
    }

    // Plain GNOME again, with every window on the screen.
    destroy() {
        this.onCameraChanged = this.onWindowRemoved = this.onLayoutChanged = null;
        this.placer = this.onPlaced = this.onDrawn = this.onArrived = this.isWidget = null;
        this.sizes = this.onFilled = this.onAreaChanged = null;
        this._held = this._anchors = null;
        global.window_manager.disconnectObject(this);
        global.display.disconnectObject(this);
        for (const win of global.display.list_all_windows())
            win.disconnectObject(this);
        this._expected = [];
        this._focused = [];
        for (const id of [this._reapplyId, this._flushId]) {
            if (id)
                global.compositor.get_laters().remove(id);
        }
        for (const id of this._timeouts)
            GLib.source_remove(id);
        this._timeouts.clear();
        this._hold = null;
        this._noCulling = false;
        this._suspended = true;
        this.applyAll();
        for (const entry of this._entries.values()) {
            const {actor, win} = entry;
            actor.disconnectObject(this);
            win.disconnectObject(actor);
            this._syncEffect(entry);
            if (entry.follower || entry.pinned)
                continue;
            const f = win.get_frame_rect();
            const pos = Geo.clampIntoArea(f, this.areaFor(win.get_monitor()));
            if (pos.x !== f.x || pos.y !== f.y)
                win.move_frame(true, pos.x, pos.y);
        }
        this._entries.clear();
    }
}
