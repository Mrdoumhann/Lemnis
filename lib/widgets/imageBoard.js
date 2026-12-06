// The images widget's board: every picture of the folder laid out on a plane
// of its own, to move, size and zoom, kept per folder. Methods of Images
// (images.js), here so that each file holds one thing.

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';

import {isDouble} from './doubleClick.js';
import {bucket, pictureInfo, readPicture} from './pictures.js';

// A picture's width when it first goes on a board.
const BOARD_WIDTH = 320;
const BOARD_GAP = 24;
const BOARD_ZOOM = {min: 0.05, max: 20};
const HANDLE = 16;
const SAVE_BOARD_MS = 800;
// The board's pictures together hold at most so many pixels (four bytes
// each); those seen biggest first. Pictures out of view keep a small copy.
const BOARD_PIXELS = 64e6;
const BOARD_SMALL = 256;
// Read again sharper once zooming or moving the board has stopped this long.
const BOARD_LOAD_MS = 150;

// What is kept of a folder's board: the board's view, and each picture's place
// and width, by its name.
function boardFile(folder) {
    const hash = GLib.compute_checksum_for_string(GLib.ChecksumType.SHA256, folder, -1);
    return GLib.build_filenamev([GLib.get_user_data_dir(), 'gnome-canvas', 'boards',
        `${hash.slice(0, 32)}.json`]);
}

export function readBoard(folder) {
    try {
        const [, bytes] = GLib.file_get_contents(boardFile(folder));
        const data = JSON.parse(new TextDecoder().decode(bytes));
        const camera = data?.camera;
        const items = {};
        for (const [name, it] of Object.entries(data?.items ?? {})) {
            if ([it?.x, it?.y, it?.width, it?.z].every(Number.isFinite) && it.width > 0) {
                items[name] = {x: it.x, y: it.y, width: it.width, z: it.z,
                    ratio: Number.isFinite(it.ratio) && it.ratio > 0 ? it.ratio : 1};
            }
        }
        return {
            camera: [camera?.x, camera?.y, camera?.zoom].every(Number.isFinite) && camera.zoom > 0
                ? {x: camera.x, y: camera.y, zoom: camera.zoom} : null,
            items,
        };
    } catch {
        return {camera: null, items: {}};
    }
}

function writeBoard(folder, board) {
    const path = boardFile(folder);
    try {
        GLib.mkdir_with_parents(GLib.path_get_dirname(path), 0o700);
        GLib.file_set_contents(path, JSON.stringify(board));
    } catch (e) {
        console.warn(`gnome-canvas: the board could not be kept: ${e.message}`);
    }
}

export class ImageBoard {
    _showBoard() {
        this._board ??= readBoard(this._widget.folder);
        const viewport = new St.Widget({x_expand: true, y_expand: true, reactive: true,
            clip_to_allocation: true, style_class: 'gnome-canvas-images-board'});
        const plane = new Clutter.Actor();
        viewport.add_child(plane);
        this._stage.add_child(viewport);
        this._boardView = {viewport, plane, items: new Map()};
        const START = Clutter.ActorAlign.START, END = Clutter.ActorAlign.END;
        this._overlayButton('zoom-fit-best-symbolic', 'Show all', () => this._fitBoard(), END, END);
        this._overlay.reactive = false;

        viewport.connect('button-press-event', (_a, event) => {
            const button = event.get_button();
            if (button !== Clutter.BUTTON_PRIMARY && button !== Clutter.BUTTON_MIDDLE)
                return Clutter.EVENT_PROPAGATE;
            this._startBoardDrag(event, {kind: 'pan'});
            return Clutter.EVENT_STOP;
        });
        viewport.connect('scroll-event', (_a, event) => this._boardScroll(event));

        // Pictures not on the board yet go after the others.
        const placed = this._names.filter(n => this._board.items[n]);
        const fresh = this._names.filter(n => !this._board.items[n]);
        for (const name of placed)
            this._addBoardItem(name);
        if (!this._board.camera)
            this._fitBoard();
        this._placeFresh(fresh);
        this._applyCamera();
    }

    async _placeFresh(names) {
        if (!names.length)
            return;
        // Their shapes first, then a row at a time below what is there.
        const shapes = await Promise.all(names.map(async name => {
            const info = await pictureInfo(this._path(name), this._cancellable);
            return info ? info.height / info.width : 1;
        }));
        if (!this._boardView)
            return;
        const items = Object.values(this._board.items);
        const bottom = items.length
            ? Math.max(...items.map(it => it.y + it.width * (it.ratio ?? 1))) + BOARD_GAP * 2 : 0;
        const left = items.length ? Math.min(...items.map(it => it.x)) : 0;
        const perRow = Math.max(1, Math.round(Math.sqrt(names.length * 1.6)));
        let x = left, y = bottom, rowHeight = 0, z = this._topZ();
        names.forEach((name, i) => {
            if (i > 0 && i % perRow === 0) {
                x = left;
                y += rowHeight + BOARD_GAP;
                rowHeight = 0;
            }
            const height = BOARD_WIDTH * shapes[i];
            this._board.items[name] = {x, y, width: BOARD_WIDTH, z: ++z, ratio: shapes[i]};
            x += BOARD_WIDTH + BOARD_GAP;
            rowHeight = Math.max(rowHeight, height);
            this._addBoardItem(name);
        });
        if (!this._board.camera)
            this._fitBoard();
        this._saveBoard();
    }

    _topZ() {
        return Math.max(0, ...Object.values(this._board.items).map(it => it.z ?? 0));
    }

    _addBoardItem(name) {
        const {plane, items} = this._boardView;
        const item = this._board.items[name];
        const actor = new St.Widget({reactive: true, track_hover: true,
            style_class: 'gnome-canvas-images-item',
            layout_manager: new Clutter.BinLayout()});
        const picture = new St.Widget({x_expand: true, y_expand: true,
            content_gravity: Clutter.ContentGravity.RESIZE_FILL});
        actor.add_child(picture);
        const handle = new St.Widget({reactive: true, opacity: 0,
            style_class: 'gnome-canvas-images-handle', width: HANDLE, height: HANDLE,
            x_expand: true, y_expand: true,
            x_align: Clutter.ActorAlign.END, y_align: Clutter.ActorAlign.END});
        actor.add_child(handle);
        actor.connect('notify::hover', () => {
            handle.remove_all_transitions();
            handle.ease({opacity: actor.hover ? 255 : 0, duration: 120});
        });
        actor.connect('button-press-event', (_a, event) => {
            if (event.get_button() !== Clutter.BUTTON_PRIMARY)
                return Clutter.EVENT_PROPAGATE;
            if (isDouble(event)) {
                this._openFull(this._names.indexOf(name));
                return Clutter.EVENT_STOP;
            }
            this._raise(name);
            const onHandle = global.stage.get_event_actor(event) === handle;
            this._startBoardDrag(event, {kind: onHandle ? 'size' : 'move', name});
            return Clutter.EVENT_STOP;
        });
        plane.add_child(actor);
        const entry = {actor, picture, size: 0, loading: 0, cancellable: null,
            ratio: item.ratio ?? null};
        items.set(name, entry);
        this._sortBoard();
        this._placeItem(name);
        this._loadBoardSoon();
    }

    _sortBoard() {
        const {plane, items} = this._boardView;
        [...items.entries()].sort(([a], [b]) => (this._board.items[a].z ?? 0) -
            (this._board.items[b].z ?? 0)).forEach(([, e]) => plane.set_child_above_sibling(e.actor, null));
    }

    _raise(name) {
        this._board.items[name].z = this._topZ() + 1;
        this._sortBoard();
    }

    // Where a picture is on the board.
    _placeItem(name) {
        const entry = this._boardView?.items.get(name);
        const item = this._board.items[name];
        if (!entry || !item)
            return;
        const ratio = entry.ratio ?? item.ratio ?? 1;
        entry.actor.set_position(item.x, item.y);
        entry.actor.set_size(item.width, item.width * ratio);
    }

    _loadBoardSoon() {
        if (this._loadId)
            GLib.source_remove(this._loadId);
        this._loadId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, BOARD_LOAD_MS, () => {
            this._loadId = 0;
            this._loadBoard();
            return GLib.SOURCE_REMOVE;
        });
    }

    // A sharp enough copy of each picture in view for its size there, the
    // biggest first while the board's budget lasts; a small one of the others.
    // Copies much sharper than needed now are read again smaller.
    _loadBoard() {
        const view = this._boardView;
        if (!view)
            return;
        const camera = this._board.camera ?? {x: 0, y: 0, zoom: 1};
        const {width, height} = this._widget;
        const seen = {left: camera.x, top: camera.y,
            right: camera.x + width / camera.zoom, bottom: camera.y + height / camera.zoom};
        const scale = camera.zoom * this._zoom() * this.actor.get_resource_scale();
        const wants = [];
        for (const [name, entry] of view.items) {
            const item = this._board.items[name];
            if (!item)
                continue;
            const ratio = entry.ratio ?? item.ratio ?? 1;
            const inView = item.x < seen.right && item.x + item.width > seen.left &&
                item.y < seen.bottom && item.y + item.width * ratio > seen.top;
            // Its longer side, in pixels on the screen.
            const shown = Math.max(1, item.width * scale) * Math.max(1, 1 / ratio, ratio);
            wants.push({name, entry, ratio, inView, shown});
        }
        // A copy of size s holds about s² / (long / short side) pixels, and
        // never more than the picture has.
        const pixels = (size, want) => {
            const side = Math.min(size, want.entry.long ?? size);
            return side * side / Math.max(want.ratio, 1 / want.ratio);
        };
        // The pictures in view have at least half of it, however many there are.
        let left = BOARD_PIXELS;
        for (const want of wants)
            left -= pixels(BOARD_SMALL, want);
        left = Math.max(left, BOARD_PIXELS / 2);
        wants.sort((a, b) => b.inView - a.inView || b.shown - a.shown);
        for (const want of wants) {
            let size = BOARD_SMALL;
            if (want.inView) {
                size = Math.max(BOARD_SMALL, bucket(want.shown));
                while (size > BOARD_SMALL &&
                    pixels(size, want) - pixels(BOARD_SMALL, want) > left)
                    size /= 2;
                left -= pixels(size, want) - pixels(BOARD_SMALL, want);
            }
            this._loadItem(want.name, want.entry, size);
        }
    }

    // Read again if sharper is needed, or if what it has is four times what
    // it needs; what is shown stays until the new copy is there.
    _loadItem(name, entry, size) {
        const has = entry.loading || entry.size;
        if (entry.unreadable || has === size || (has > size && has < size * 4))
            return;
        entry.cancellable?.cancel();
        const cancellable = entry.cancellable = new Gio.Cancellable();
        entry.loading = size;
        readPicture(this._path(name), size, cancellable).then(read => {
            if (entry.cancellable !== cancellable)
                return;
            entry.cancellable = null;
            entry.loading = 0;
            const item = this._board.items[name];
            // Not a picture that can be shown: not tried again.
            if (!read && !cancellable.is_cancelled())
                entry.unreadable = true;
            if (!read || this._boardView?.items.get(name) !== entry || !item)
                return;
            entry.size = size;
            entry.long = Math.max(read.width, read.height);
            entry.picture.content = read.content;
            const real = read.height / read.width;
            if (Math.abs(real - (entry.ratio ?? item.ratio ?? 1)) > 0.001) {
                entry.ratio = real;
                item.ratio = real;
                entry.actor.set_size(item.width, item.width * real);
            }
        });
    }

    // The board's reading stopped, when it goes.
    _dropBoard() {
        if (this._loadId)
            GLib.source_remove(this._loadId);
        this._loadId = 0;
        for (const entry of this._boardView?.items.values() ?? [])
            entry.cancellable?.cancel();
        this._boardView = null;
    }

    _applyCamera() {
        const view = this._boardView;
        const camera = this._board.camera ?? {x: 0, y: 0, zoom: 1};
        if (!view)
            return;
        view.plane.set_scale(camera.zoom, camera.zoom);
        view.plane.set_position(-camera.x * camera.zoom, -camera.y * camera.zoom);
        this._loadBoardSoon();
    }

    _fitBoard() {
        const view = this._boardView;
        const items = Object.entries(this._board.items).filter(([n]) => view?.items.has(n))
            .map(([, it]) => it);
        if (!view || !items.length)
            return;
        // The board fills the widget; before it is laid out, its own width
        // would be all the pictures'.
        const {width, height} = this._widget;
        const left = Math.min(...items.map(it => it.x));
        const top = Math.min(...items.map(it => it.y));
        const right = Math.max(...items.map(it => it.x + it.width));
        const bottom = Math.max(...items.map(it => it.y + it.width * (it.ratio ?? 1)));
        const margin = 16;
        const zoom = Math.min(Math.max(Math.min(
            (width - margin * 2) / Math.max(1, right - left),
            (height - margin * 2) / Math.max(1, bottom - top)),
        BOARD_ZOOM.min), BOARD_ZOOM.max);
        this._board.camera = {
            zoom,
            x: (left + right) / 2 - width / 2 / zoom,
            y: (top + bottom) / 2 - height / 2 / zoom,
        };
        this._applyCamera();
        this._saveBoard();
    }

    // Where a point of the stage is, on the board.
    _boardPoint(x, y) {
        const [, lx, ly] = this._boardView.viewport.transform_stage_point(x, y);
        const camera = this._board.camera ?? {x: 0, y: 0, zoom: 1};
        return {lx, ly, x: camera.x + lx / camera.zoom, y: camera.y + ly / camera.zoom};
    }

    _boardScroll(event) {
        if (!this._boardView)
            return Clutter.EVENT_PROPAGATE;
        let steps = 0;
        switch (event.get_scroll_direction()) {
        case Clutter.ScrollDirection.UP:
            steps = 1;
            break;
        case Clutter.ScrollDirection.DOWN:
            steps = -1;
            break;
        case Clutter.ScrollDirection.SMOOTH:
            steps = -event.get_scroll_delta()[1];
            break;
        default:
            return Clutter.EVENT_STOP;
        }
        const [sx, sy] = event.get_coords();
        const at = this._boardPoint(sx, sy);
        const camera = this._board.camera ?? {x: 0, y: 0, zoom: 1};
        const zoom = Math.min(Math.max(camera.zoom * 1.15 ** steps, BOARD_ZOOM.min), BOARD_ZOOM.max);
        // The point under the pointer stays under it.
        this._board.camera = {zoom, x: at.x - at.lx / zoom, y: at.y - at.ly / zoom};
        this._applyCamera();
        this._saveBoard();
        return Clutter.EVENT_STOP;
    }

    _startBoardDrag(event, what) {
        const view = this._boardView;
        const [sx, sy] = event.get_coords();
        const camera = {...this._board.camera ?? {x: 0, y: 0, zoom: 1}};
        const item = what.name ? {...this._board.items[what.name]} : null;
        const start = this._boardPoint(sx, sy);
        const grab = global.stage.grab(view.viewport);
        const id = view.viewport.connect('captured-event', (_a, e) => {
            const type = e.type();
            if (type === Clutter.EventType.MOTION || type === Clutter.EventType.BUTTON_RELEASE) {
                const [x, y] = e.get_coords();
                const [, lx, ly] = view.viewport.transform_stage_point(x, y);
                if (what.kind === 'pan') {
                    this._board.camera = {zoom: camera.zoom,
                        x: camera.x - (lx - start.lx) / camera.zoom,
                        y: camera.y - (ly - start.ly) / camera.zoom};
                    this._applyCamera();
                } else {
                    const dx = (lx - start.lx) / camera.zoom;
                    const dy = (ly - start.ly) / camera.zoom;
                    const it = this._board.items[what.name];
                    if (what.kind === 'move') {
                        it.x = Math.round(item.x + dx);
                        it.y = Math.round(item.y + dy);
                    } else {
                        // Bigger or smaller, keeping its shape: by whichever
                        // way the pointer went further.
                        const ratio = it.ratio ?? 1;
                        const grow = Math.max(dx, dy / ratio);
                        it.width = Math.max(24, Math.round(item.width + grow));
                    }
                    this._placeItem(what.name);
                    this._loadBoardSoon();
                }
                if (type === Clutter.EventType.BUTTON_RELEASE) {
                    view.viewport.disconnect(id);
                    grab.dismiss();
                    this._saveBoard();
                }
                return Clutter.EVENT_STOP;
            }
            return Clutter.EVENT_PROPAGATE;
        });
    }

    _saveBoard() {
        if (this._saveBoardId)
            return;
        this._saveBoardId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, SAVE_BOARD_MS, () => {
            this._saveBoardId = 0;
            this._saveBoardNow();
            return GLib.SOURCE_REMOVE;
        });
    }

    _saveBoardNow() {
        if (this._saveBoardId) {
            GLib.source_remove(this._saveBoardId);
            this._saveBoardId = 0;
        }
        if (!this._board || !this._widget.folder)
            return;
        // Only pictures still in the folder.
        const names = new Set(this._names);
        const items = {};
        for (const [name, it] of Object.entries(this._board.items)) {
            if (names.has(name))
                items[name] = it;
        }
        writeBoard(this._widget.folder, {camera: this._board.camera, items});
    }
}
