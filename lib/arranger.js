// Everything that decides where windows or the camera should be: grid snapping,
// tidying, placing new windows, moving between windows by direction, and
// bookmarked views.
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import * as Arrange from './arrange.js';
import * as Geo from './geometry.js';
import {loadJson, saveJson} from './store.js';
import {showToast} from './toast.js';

// Time a resized window gets to take its new size.
const RESIZE_MS = 120;
// px: how far from the size asked a window may settle and still have it.
const SIZE_SLACK = 24;

export class Arranger {
    constructor(canvas, motion, settings) {
        this._canvas = canvas;
        this._motion = motion;
        this._settings = settings;
        this._undo = null;
        this._revealed = null; // where windows were before they were spread out
        this._resize = null;
        this._resizeId = 0;
        this._focus = []; // most recently focused first
    }

    // Snapping uses the grid as drawn at 100%.
    get _step() {
        return this._settings.get_int('grid-spacing');
    }

    focusChanged(entry) {
        if (entry)
            this._focus = [entry, ...this._focus.filter(e => e !== entry)].slice(0, 3);
    }

    // The view, in canvas coordinates.
    _view(monitor) {
        const {camera} = this._canvas;
        const area = this._canvas.areaFor(monitor);
        const [x, y] = Geo.screenToWorld(camera, area.x, area.y);
        return {x, y, width: area.width / camera.zoom, height: area.height / camera.zoom};
    }

    // ---- snapping, only once the mouse lets go --------------------------

    // A GNOME grab that is not a move may be a resize; grabEnded() finds out.
    resizeBegan(entry) {
        this._undo = null;
        // A widget's window keeps the shape of what it shows.
        if (!entry || this._canvas.isWidget?.(entry.win))
            this._resize = null;
        else if (!entry.pinned)
            this._resize = {entry, before: this._canvas.worldRect(entry)};
        else if (this.snapsPinned(entry))
            this._resize = {entry, before: this.pinnedRect(entry), pinned: true};
        else
            this._resize = null;
    }

    // A window pinned to the screen by the user lines up as the others do:
    // with the grid as it is seen, the camera where it is now. Not one that
    // fills the screen, nor a widget's.
    snapsPinned(entry) {
        const {win} = entry;
        return !!entry.pinned && !!entry.userPinned && !win.is_fullscreen() &&
            win.get_maximize_flags() === 0 && !this._canvas.isWidget?.(win);
    }

    // Where a window pinned to the screen is, as the canvas sees it now.
    pinnedRect(entry) {
        const f = entry.win.get_frame_rect();
        const {camera} = this._canvas;
        const [x, y] = Geo.screenToWorld(camera, f.x, f.y);
        return {x, y, width: f.width / camera.zoom, height: f.height / camera.zoom};
    }

    // A window pinned to the screen let go: onto the grid, if moves snap.
    pinnedMoved(entry) {
        if (!this._settings.get_boolean('snap-move') || !this.snapsPinned(entry))
            return;
        const to = Arrange.snapMove(this.pinnedRect(entry), this._step);
        const [x, y] = Geo.worldToScreen(this._canvas.camera, to.x, to.y);
        entry.win.move_frame(true, Math.round(x), Math.round(y));
    }

    // The place for a rect let go there: on the grid, if moves snap to it.
    placeFor(rect) {
        return this._settings.get_boolean('snap-move')
            ? Arrange.snapMove(rect, this._step) : {x: rect.x, y: rect.y};
    }

    moved(entry) {
        this._undo = null;
        if (!this._settings.get_boolean('snap-move') || !this._canvas.has(entry) || entry.pinned)
            return;
        const rect = this._canvas.worldRect(entry);
        this._motion.glide([{entry, ...Arrange.snapMove(rect, this._step)}]);
    }

    grabEnded() {
        const resize = this._resize;
        this._resize = null;
        if (!resize || !this._settings.get_boolean('snap-resize'))
            return;
        if (this._resizeId)
            GLib.source_remove(this._resizeId);
        this._resizeId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, RESIZE_MS, () => {
            this._resizeId = 0;
            this._snapSize(resize);
            return GLib.SOURCE_REMOVE;
        });
    }

    _snapSize({entry, before, pinned}) {
        const canvas = this._canvas;
        if (pinned) {
            if (!this.snapsPinned(entry) || !entry.win.allows_resize())
                return;
            const after = this.pinnedRect(entry);
            if (after.width === before.width && after.height === before.height)
                return;
            const target = Arrange.snapResize(before, after, this._step);
            const {camera} = canvas;
            const [x, y] = Geo.worldToScreen(camera, target.x, target.y);
            entry.win.move_resize_frame(true, Math.round(x), Math.round(y),
                Math.round(target.width * camera.zoom), Math.round(target.height * camera.zoom));
            return;
        }
        if (!canvas.has(entry) || entry.pinned || !entry.win.allows_resize())
            return;
        const after = canvas.worldRect(entry);
        if (after.width === before.width && after.height === before.height)
            return;
        const target = Arrange.snapResize(before, after, this._step);
        const frame = entry.win.get_frame_rect();
        // The app may settle for a different size: minimum sizes, or a
        // terminal's whole rows and columns.
        entry.win.move_resize_frame(true, frame.x, frame.y, target.width, target.height);
        canvas.moveEntry(entry, target.x, target.y);
        this._motion.settleSoon();
    }

    // ---- tidying --------------------------------------------------------

    // `chosen`: only these, as far as they can be arranged; else all of them.
    _tidyable(chosen = null) {
        const all = this._canvas.placedWindows().filter(e => !e.win.get_transient_for());
        return chosen ? all.filter(e => chosen.includes(e)) : all;
    }

    get canUndo() {
        return !!this._undo?.some(({entry}) => this._canvas.has(entry));
    }

    tidy(chosen = null) {
        this._arrange(Arrange.tidy, chosen);
    }

    // One row, from left to right.
    lineUp(chosen = null) {
        this._arrange(Arrange.lineUp, chosen);
    }

    // One column, from top to bottom.
    stack(chosen = null) {
        this._arrange(Arrange.stack, chosen);
    }

    _arrange(layout, chosen) {
        this._motion.finishGlide();
        const entries = this._tidyable(chosen);
        if (entries.length < 2)
            return;
        const rects = entries.map(e => this._canvas.worldRect(e));
        const places = layout(rects, this._settings.get_int('tidy-gap'));
        this._undo = entries.map((entry, i) => ({entry, ...rects[i]}));
        this._motion.glide(entries.map((entry, i) => ({entry, ...places[i]})));
    }

    // side: 'width' or 'height'. Every window (or every chosen one) that can be resized gets that
    // share of the largest size there is on the screen in use; the other side
    // and its top left corner stay.
    sizeAll(side, share, chosen = null) {
        this._motion.finishGlide();
        const entries = this._tidyable(chosen).filter(e => e.win.allows_resize());
        if (!entries.length)
            return;
        const size = Math.floor(this._box()[side] * share);
        this._undo = entries.map(entry => ({entry, ...this._canvas.worldRect(entry)}));
        for (const {entry, ...rect} of this._undo) {
            // A size of its own now: not one to take back.
            entry.snapped = null;
            entry.beforeFill = null;
            this._canvas.reshape(entry, {...rect, [side]: size});
        }
    }

    // Whether every window (or every chosen one) that can be resized already
    // has that share. Apps that settle on whole rows or columns are let off by
    // a little.
    hasSize(side, share, chosen = null) {
        const entries = this._tidyable(chosen).filter(e => e.win.allows_resize());
        if (!entries.length)
            return false;
        const box = this._box();
        const size = Math.floor(box[side] * share);
        return entries.every(e =>
            Math.abs(this._canvas.worldRect(e)[side] - size) <= SIZE_SLACK);
    }

    canResize(chosen = null) {
        return this._tidyable(chosen).some(e => e.win.allows_resize());
    }

    _box() {
        const monitor = this._canvas.currentMonitor;
        return this._canvas.sizes?.box(monitor) ?? this._canvas.areaFor(monitor);
    }

    // The chosen windows back to the size set for their app in the settings.
    canResetSizes(chosen) {
        return this._tidyable(chosen).some(e => this._canvas.canResetSize(e.win));
    }

    resetSizes(chosen) {
        this._motion.finishGlide();
        const entries = this._tidyable(chosen).filter(e => this._canvas.canResetSize(e.win));
        if (!entries.length)
            return;
        this._undo = entries.map(entry => ({entry, ...this._canvas.worldRect(entry)}));
        for (const entry of entries) {
            entry.snapped = null;
            this._canvas.resetSize(entry.win);
        }
    }

    // Back to where, and how big, the windows were before the last tidy, line
    // up or resize of them all.
    undoTidy() {
        if (!this.canUndo)
            return;
        this._motion.finishGlide();
        const undo = this._undo.filter(({entry}) => this._canvas.has(entry));
        this._undo = null;
        for (const {entry, ...rect} of undo) {
            const now = this._canvas.worldRect(entry);
            if (now.width !== rect.width || now.height !== rect.height)
                this._canvas.reshape(entry, rect);
        }
        this._motion.glide(undo);
    }

    // ---- revealing ------------------------------------------------------

    // Every window spread out where it is, so that none covers another, sizes
    // as they are: for a while, to pick one. Returns the box they are in
    // then, or null with none.
    reveal() {
        this._motion.finishGlide();
        this.unreveal(false);
        const entries = this._tidyable();
        if (!entries.length)
            return null;
        const rects = entries.map(e => this._canvas.worldRect(e));
        const area = this._canvas.overviewArea;
        const places = Arrange.spread(rects, this._settings.get_int('tidy-gap'),
            area.width / area.height);
        this._revealed = entries.map((entry, i) => ({entry, ...rects[i]}));
        this._motion.glide(entries.map((entry, i) => ({entry, ...places[i]})));
        return Geo.boundingBox(places.map((p, i) => ({...rects[i], ...p})));
    }

    // Where a window was before it was spread out, or null.
    revealedFrom(entry) {
        const was = this._revealed?.find(r => r.entry === entry);
        return was ? {x: was.x, y: was.y, width: was.width, height: was.height} : null;
    }

    // Every window back where it was. glide: slid back, else at once.
    unreveal(glide = true) {
        const back = this._revealed?.filter(({entry}) => this._canvas.has(entry));
        this._revealed = null;
        if (!back?.length)
            return;
        if (glide) {
            this._motion.glide(back);
        } else {
            this._motion.finishGlide();
            this._canvas.moveEntries(back);
        }
    }

    // ---- new windows ----------------------------------------------------

    // A free spot beside the window being worked on, or null.
    place(entry, size, monitor) {
        if (!this._settings.get_boolean('smart-placement'))
            return null;
        const others = this._canvas.placedWindows().filter(e => e !== entry);
        if (!others.length)
            return null;
        const view = this._view(monitor);
        // Beside the last used window if it is on screen, else in the view.
        const anchor = this._focus.find(e => e !== entry && others.includes(e));
        let near = anchor && this._canvas.worldRect(anchor);
        if (!near || !Arrange.overlaps(near, view))
            near = view;
        return Arrange.findFreeSpot(others.map(e => this._canvas.worldRect(e)),
            size, near, this._settings.get_int('tidy-gap'));
    }

    // A remembered place, if it is near the windows already there and the
    // view (home, on an empty canvas at the start); else the same size, put
    // where a new window would go. The memory then keeps the new place.
    recall(entry, slot, monitor) {
        if (!slot || slot.pinned)
            return slot;
        const view = this._view(monitor);
        const others = this._canvas.placedWindows().filter(e => e !== entry)
            .map(e => this._canvas.worldRect(e));
        const area = this._canvas.areaFor(monitor);
        const margin = Math.round(Math.min(area.width, area.height) / 2 / this._canvas.camera.zoom);
        if (Arrange.recalled(slot, [view, ...others], margin))
            return slot;
        const size = {width: slot.width, height: slot.height};
        const spot = this.place(entry, size, monitor) ?? {
            x: Math.round(view.x + (view.width - size.width) / 2),
            y: Math.round(view.y + (view.height - size.height) / 2),
        };
        return {...spot, ...size};
    }

    // ---- getting around -------------------------------------------------

    // Fly so that every window and the given extra rects are visible.
    frameAll(extra = []) {
        const rects = [...this._canvas.placedWindows().map(e => this._canvas.worldRect(e)),
            ...extra];
        if (rects.length)
            this._motion.flyTo(
                Geo.fitCamera(Geo.boundingBox(rects), this._canvas.overviewArea));
    }

    navigate(direction) {
        if (!this._settings.get_boolean('keyboard-nav'))
            return;
        const current = this._canvas.entryFor(global.display.focus_window);
        const entries = this._canvas.placedWindows().filter(e => e !== current);
        const monitor = current && !current.pinned
            ? this._canvas.monitorOf(current) : this._canvas.currentMonitor;
        const from = current && !current.pinned
            ? this._canvas.worldRect(current) : this._view(monitor);
        const rects = entries.map(e => this._canvas.worldRect(e));
        const i = Arrange.neighbor(rects, from, direction);
        if (i < 0)
            return;
        Main.activateWindow(entries[i].win);
        // To the monitor the user was looking at.
        const area = this._canvas.areaFor(monitor);
        this._motion.flyTo(Geo.cameraForWindow(rects[i], area), area);
    }

    saveBookmark(n) {
        if (!this._settings.get_boolean('bookmarks'))
            return;
        const saved = loadJson(this._settings, 'bookmarks-data', {});
        saved[n] = {...this._canvas.camera};
        saveJson(this._settings, 'bookmarks-data', saved);
        showToast(`Bookmark ${n} saved`);
    }

    goBookmark(n) {
        if (!this._settings.get_boolean('bookmarks'))
            return;
        const view = loadJson(this._settings, 'bookmarks-data', {})[n];
        if (![view?.x, view?.y, view?.zoom].every(Number.isFinite)) {
            showToast(`Bookmark ${n} is empty. Save it first with its “save” shortcut`);
            return;
        }
        this._motion.flyTo({
            x: view.x, y: view.y,
            zoom: Geo.clamp(view.zoom, Geo.MIN_ZOOM, Geo.MAX_ZOOM),
        });
    }

    destroy() {
        this.unreveal(false);
        if (this._resizeId)
            GLib.source_remove(this._resizeId);
        this._resizeId = 0;
        this._undo = this._resize = null;
        this._focus = [];
    }
}
