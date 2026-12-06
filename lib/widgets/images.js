// Pictures from a folder, not its subfolders. Three ways to see them:
// - one at a time, fitted, with buttons for the one before and after;
// - on a board of their own, laid out freely: moved, made bigger or smaller,
//   side by side, and the board itself moved and zoomed as the canvas is;
// - one after another, each for so many seconds.
// A double click (or the button in the corner) shows one as big as the screen.
//
// Pictures are read in the background, no bigger than they are shown. Where
// each lies on a board is kept per folder in a file of its own, not in the
// settings, as it changes with every move.
import Clutter from 'gi://Clutter';
import GdkPixbuf from 'gi://GdkPixbuf';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {markOwn} from '../ownWindows.js';
import {INTERVAL} from './data.js';
import {isDouble} from './doubleClick.js';
import {ImageBoard} from './imageBoard.js';
import {bucket, readPicture} from './pictures.js';
import {nameOnHover} from './buttonName.js';

export {readPicture};

// How long to wait for the folder chooser's window to be on the canvas.
const CHOOSER_TRIES = 60;
const CHOOSER_MS = 50;
// The folder chooser's title, by which its window is known.
const CHOOSER_TITLE = 'Folder of pictures';
const CHOOSER_SIZE = {width: 760, height: 540};

// How long a slide takes to fade into the next.
const FADE_MS = 450;
// After the folder changes, how long to wait for it to settle.
const RELIST_MS = 500;
// Seconds a slide can stay for.
const STEPS = [1, 2, 3, 4, 5, 6, 8, 10, 12, 15, 20, 25, 30, 45, 60, 90, 120, 180, 240,
    300, 600, 900, 1200, 1800, 3600];
const MAX_PICTURES = 2000;

// The endings of the files GdkPixbuf can read.
let endings = null;
function readable(name) {
    endings ??= new Set(GdkPixbuf.Pixbuf.get_formats()
        .flatMap(f => f.get_extensions()).map(e => e.toLowerCase()));
    const dot = name.lastIndexOf('.');
    return dot > 0 && endings.has(name.slice(dot + 1).toLowerCase());
}

export class Images {
    constructor(widget, context) {
        this._widget = widget;
        this._context = context;
        this._names = [];
        this._active = false;
        this._cancellable = new Gio.Cancellable();
        this._monitor = null;
        this._relistId = 0;
        this._slideId = 0;
        this._saveBoardId = 0;
        this._board = null;
        this._full = null;
        this._chooser = this._chooserWin = null;
        this._timers = new Set();

        this.actor = new St.Widget({
            style_class: 'gnome-canvas-images',
            layout_manager: new Clutter.BinLayout(),
            clip_to_allocation: true, reactive: true, track_hover: true,
        });
        // The board takes the wheel and the mouse; elsewhere a press moves
        // the widget, as on any other.
        this.actor.gnomeCanvasScrolls = () => this._widget.mode === 'board' && this._names.length > 0;
        this._stage = new St.Widget({x_expand: true, y_expand: true,
            layout_manager: new Clutter.BinLayout()});
        this.actor.add_child(this._stage);
        this._overlay = new St.Widget({x_expand: true, y_expand: true,
            layout_manager: new Clutter.BinLayout(), opacity: 0});
        this.actor.add_child(this._overlay);
        this.actor.connect('notify::hover', () => this._showOverlay());

        // Its buttons in the widget's bar.
        context.button('lemnis-folder', 'Choose folder', () => this._choose());
        this._modeButtons = [
            ['single', 'lemnis-single', 'One at a time'],
            ['board', 'lemnis-board', 'Board'],
            ['slides', 'lemnis-slides', 'Slideshow'],
        ].map(([mode, icon, label]) => [mode,
            context.button(icon, label, () => this._setMode(mode))]);

        this.actor.connect('destroy', () => this._stop());
        this._openFolder();
    }

    get movable() {
        return this._widget.mode !== 'board' || this._names.length === 0;
    }

    // ---- the folder ------------------------------------------------------

    // One folder chooser at a time, over the widget. Asked again while it is
    // open, it comes forward.
    _choose() {
        if (this._chooser) {
            if (this._chooserWin) {
                this._placeChooser(CHOOSER_TRIES);
                Main.activateWindow(this._chooserWin);
            }
            return;
        }
        const script = GLib.build_filenamev([this._context.path, 'apps', 'chooseFolder.js']);
        let process;
        try {
            process = Gio.Subprocess.new(['gjs', '-m', script, CHOOSER_TITLE,
                this._widget.folder || GLib.get_home_dir()],
            Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_SILENCE);
        } catch (e) {
            console.error(e, 'gnome-canvas: no folder chooser');
            return;
        }
        this._chooser = process;
        // GNOME shows the dialog, in a program of its own (Files): it is
        // known by its title.
        const token = this._chooserToken = {};
        const take = win => {
            if (this._chooserWin || this._chooser !== process || win.get_title() !== CHOOSER_TITLE)
                return false;
            this._chooserWin = win;
            markOwn(win);
            win.connectObject('unmanaged', () => {
                markOwn(win, false);
                if (this._chooserWin === win)
                    this._chooserWin = null;
            }, token);
            this._placeChooser(0);
            return true;
        };
        global.display.connectObject('window-created', (_d, win) => {
            if (take(win))
                return;
            const id = win.connect('notify::title', () => {
                if (take(win) || this._chooser !== process)
                    win.disconnect(id);
            });
            win.connectObject('unmanaged', () => win.disconnect(id), token);
        }, token);
        process.communicate_utf8_async(null, null, (_p, result) => {
            global.display.disconnectObject(token);
            this._chooserWin?.disconnectObject(token);
            if (this._chooserWin)
                markOwn(this._chooserWin, false);
            if (this._chooser === process)
                this._chooser = this._chooserWin = null;
            try {
                const [, out] = process.communicate_utf8_finish(result);
                const folder = out?.trim();
                if (!folder || !folder.startsWith('/') || this._gone)
                    return;
                this._saveBoardNow();
                this._widget.folder = folder;
                this._widget.index = 0;
                this._context.save();
                this._openFolder();
            } catch (e) {
                console.error(e, 'gnome-canvas: choosing a folder');
            }
        });
    }

    // Whether a window is this widget's folder chooser.
    owns(win) {
        return !!win && win === this._chooserWin;
    }

    // Once the canvas has it: in the middle of the widget, pinned to the
    // screen, so that it is at its own size at any zoom.
    _placeChooser(tries) {
        const win = this._chooserWin;
        const canvas = this._context.canvas;
        if (!win || this._gone || !canvas)
            return;
        const entry = canvas.entryFor(win);
        if ((!entry || entry.arriving) && tries < CHOOSER_TRIES) {
            const id = GLib.timeout_add(GLib.PRIORITY_DEFAULT, CHOOSER_MS, () => {
                this._timers.delete(id);
                this._placeChooser(tries + 1);
                return GLib.SOURCE_REMOVE;
            });
            this._timers.add(id);
            return;
        }
        const [ax, ay] = this.actor.get_transformed_position();
        const [aw, ah] = this.actor.get_transformed_size();
        let index = Main.layoutManager.findIndexForActor(this.actor);
        if (index < 0)
            index = Main.layoutManager.primaryIndex;
        const area = Main.layoutManager.getWorkAreaForMonitor(index);
        const frame = win.get_frame_rect();
        // Room to see a folder's folders.
        const f = {width: Math.min(Math.max(frame.width, CHOOSER_SIZE.width), area.width),
            height: Math.min(Math.max(frame.height, CHOOSER_SIZE.height), area.height)};
        const clamp = (v, lo, size, room) => Math.round(Math.min(Math.max(v, lo),
            lo + Math.max(room - size, 0)));
        const x = clamp(ax + aw / 2 - f.width / 2, area.x, f.width, area.width);
        const y = clamp(ay + ah / 2 - f.height / 2, area.y, f.height, area.height);
        if (entry && !entry.userPinned && canvas.canPin(entry))
            canvas.pin(entry, {x, y, width: f.width, height: f.height});
        else
            win.move_resize_frame(true, x, y, f.width, f.height);
        if (this._widget.onTop)
            win.make_above();
    }

    _openFolder() {
        this._monitor?.cancel();
        this._monitor = null;
        this._board = null;
        const {folder} = this._widget;
        if (!folder) {
            this._names = [];
            this._show();
            return;
        }
        const dir = Gio.File.new_for_path(folder);
        try {
            this._monitor = dir.monitor_directory(Gio.FileMonitorFlags.WATCH_MOVES, null);
            this._monitor.connect('changed', () => this._relistSoon());
        } catch {
            this._monitor = null;
        }
        this._list();
    }

    _relistSoon() {
        if (this._relistId)
            GLib.source_remove(this._relistId);
        this._relistId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, RELIST_MS, () => {
            this._relistId = 0;
            this._list();
            return GLib.SOURCE_REMOVE;
        });
    }

    // The pictures in the folder, in the order a file manager shows them.
    _list() {
        const folder = this._widget.folder;
        const dir = Gio.File.new_for_path(folder);
        const names = [];
        const done = ok => {
            if (this._widget.folder !== folder || this._gone)
                return;
            this._missing = !ok;
            const collator = new Intl.Collator(undefined, {numeric: true, sensitivity: 'base'});
            this._names = names.sort(collator.compare).slice(0, MAX_PICTURES);
            this._show();
        };
        dir.enumerate_children_async('standard::name,standard::type,standard::is-hidden',
            Gio.FileQueryInfoFlags.NONE, GLib.PRIORITY_LOW, this._cancellable, (_d, result) => {
                let children;
                try {
                    children = dir.enumerate_children_finish(result);
                } catch {
                    done(false);
                    return;
                }
                const next = () => children.next_files_async(100, GLib.PRIORITY_LOW,
                    this._cancellable, (_c, r) => {
                        let infos;
                        try {
                            infos = children.next_files_finish(r);
                        } catch {
                            done(false);
                            return;
                        }
                        if (infos.length === 0) {
                            children.close_async(GLib.PRIORITY_LOW, null, null);
                            done(true);
                            return;
                        }
                        for (const info of infos) {
                            if (info.get_file_type() === Gio.FileType.REGULAR &&
                                !info.get_is_hidden() && readable(info.get_name()))
                                names.push(info.get_name());
                        }
                        next();
                    });
                next();
            });
    }

    _path(name) {
        return GLib.build_filenamev([this._widget.folder, name]);
    }

    // ---- showing ---------------------------------------------------------

    _setMode(mode) {
        if (this._widget.mode === mode)
            return;
        if (this._widget.mode === 'board')
            this._saveBoardNow();
        this._widget.mode = mode;
        this._context.save();
        this._show();
    }

    // Everything drawn again, for the mode and the pictures there are.
    _show() {
        this._stopSlides();
        this._dropBoard();
        this._stage.destroy_all_children();
        this._overlay.destroy_all_children();
        this._pictures = null;
        for (const [mode, button] of this._modeButtons) {
            if (mode === this._widget.mode)
                button.add_style_pseudo_class('checked');
            else
                button.remove_style_pseudo_class('checked');
        }
        const {folder} = this._widget;
        if (!folder || this._missing || this._names.length === 0) {
            this._empty(!folder ? 'Pictures from a folder'
                : this._missing ? 'This folder cannot be read'
                    : 'No pictures in this folder');
            return;
        }
        this._widget.index = Math.min(this._widget.index, this._names.length - 1);
        if (this._widget.mode === 'board')
            this._showBoard();
        else
            this._showOne();
        this._showOverlay();
    }

    _empty(text) {
        const box = new St.BoxLayout({
            orientation: Clutter.Orientation.VERTICAL,
            x_align: Clutter.ActorAlign.CENTER, y_align: Clutter.ActorAlign.CENTER,
            style_class: 'gnome-canvas-images-empty',
        });
        box.add_child(new St.Label({text, style_class: 'gnome-canvas-dim',
            x_align: Clutter.ActorAlign.CENTER}));
        const choose = new St.Button({label: 'Choose folder…', can_focus: false,
            style_class: 'button gnome-canvas-images-choose', x_align: Clutter.ActorAlign.CENTER});
        choose.connect('clicked', () => this._choose());
        box.add_child(choose);
        this._stage.add_child(box);
    }

    _overlayButton(icon, label, action, xAlign, yAlign) {
        const button = new St.Button({
            style_class: 'gnome-canvas-images-button',
            child: new St.Icon({icon_name: icon}), accessible_name: label, can_focus: false,
            x_expand: true, y_expand: true, x_align: xAlign, y_align: yAlign,
        });
        button.connect('clicked', action);
        nameOnHover(button);
        this._overlay.add_child(button);
        return button;
    }

    _showOverlay() {
        this._overlay.remove_all_transitions();
        this._overlay.ease({opacity: this.actor.hover ? 255 : 0, duration: 150,
            mode: Clutter.AnimationMode.EASE_OUT_QUAD});
    }

    // ---- one at a time, and slides ----------------------------------------

    _showOne() {
        const slides = this._widget.mode === 'slides';
        // Two, so that a slide can fade into the next.
        this._pictures = [0, 1].map(() => {
            const picture = new St.Widget({x_expand: true, y_expand: true, opacity: 0,
                content_gravity: Clutter.ContentGravity.RESIZE_ASPECT, reactive: true});
            picture.connect('button-press-event', (_a, event) => {
                if (event.get_button() !== Clutter.BUTTON_PRIMARY || !isDouble(event))
                    return Clutter.EVENT_PROPAGATE;
                this._openFull(this._widget.index);
                return Clutter.EVENT_STOP;
            });
            this._stage.add_child(picture);
            return picture;
        });
        this._front = 0;
        const START = Clutter.ActorAlign.START, END = Clutter.ActorAlign.END;
        const CENTER = Clutter.ActorAlign.CENTER;
        this._overlayButton('go-previous-symbolic', 'Previous picture', () => this._step(-1),
            START, CENTER);
        this._overlayButton('go-next-symbolic', 'Next picture', () => this._step(1),
            END, CENTER);
        this._overlayButton('view-fullscreen-symbolic', 'Show big',
            () => this._openFull(this._widget.index), END, END);
        this._counter = new St.Label({style_class: 'gnome-canvas-images-counter',
            x_expand: true, y_expand: true, x_align: START, y_align: END});
        this._overlay.add_child(this._counter);
        if (slides)
            this._addInterval();
        this._load(false);
        if (slides)
            this._startSlides();
    }

    _addInterval() {
        const box = new St.BoxLayout({style_class: 'gnome-canvas-images-interval',
            x_expand: true, y_expand: true,
            x_align: Clutter.ActorAlign.CENTER, y_align: Clutter.ActorAlign.END, reactive: true});
        const label = new St.Label({y_align: Clutter.ActorAlign.CENTER,
            style_class: 'gnome-canvas-images-seconds'});
        const show = () => {
            const s = this._widget.interval;
            label.text = s < 60 ? `${s} s` : s % 60 ? `${Math.floor(s / 60)} min ${s % 60} s`
                : `${s / 60} min`;
        };
        const change = by => {
            const now = this._widget.interval;
            const at = by > 0 ? STEPS.find(s => s > now) : STEPS.findLast(s => s < now);
            this._widget.interval = Math.min(Math.max(at ?? now, INTERVAL.min), INTERVAL.max);
            show();
            this._context.save();
            this._startSlides();
        };
        const button = (icon, label_, by) => {
            const b = new St.Button({style_class: 'gnome-canvas-images-button',
                child: new St.Icon({icon_name: icon}), accessible_name: label_, can_focus: false});
            b.connect('clicked', () => change(by));
            nameOnHover(b);
            box.add_child(b);
        };
        button('list-remove-symbolic', 'Shorter', -1);
        box.add_child(label);
        button('list-add-symbolic', 'Longer', 1);
        // The wheel over it changes it too, rather than zooming the canvas.
        box.gnomeCanvasScrolls = () => true;
        box.connect('scroll-event', (_a, event) => {
            const direction = event.get_scroll_direction();
            if (direction === Clutter.ScrollDirection.UP)
                change(1);
            else if (direction === Clutter.ScrollDirection.DOWN)
                change(-1);
            return Clutter.EVENT_STOP;
        });
        show();
        this._overlay.add_child(box);
    }

    // The picture before or after, without waiting for the next slide. A
    // slide that comes by itself is saved later, not each time.
    _step(by, save = true) {
        const count = this._names.length;
        if (!count)
            return;
        this._widget.index = (this._widget.index + by + count) % count;
        if (save)
            this._context.save();
        else
            this._unsaved = true;
        this._load(true);
        if (this._widget.mode === 'slides')
            this._startSlides();
    }

    async _load(fade) {
        const index = this._widget.index;
        const name = this._names[index];
        if (this._counter)
            this._counter.text = `${index + 1} / ${this._names.length}`;
        // Read at the size it is shown at, for a sharp picture when the
        // canvas is zoomed in a little.
        const scale = this.actor.get_resource_scale() * Math.max(1, this._zoom());
        const size = bucket(Math.max(this._widget.width, this._widget.height ?? 0) * scale);
        const read = await readPicture(this._path(name), size, this._cancellable);
        if (!read || !this._pictures || this._widget.index !== index)
            return;
        const [a, b] = this._front === 0 ? this._pictures : [...this._pictures].reverse();
        const next = fade ? b : a;
        next.content = read.content;
        this._stage.set_child_above_sibling(next, null);
        next.remove_all_transitions();
        if (fade) {
            next.opacity = 0;
            next.ease({opacity: 255, duration: FADE_MS, mode: Clutter.AnimationMode.EASE_IN_OUT_QUAD,
                onComplete: () => {
                    const old = next === b ? a : b;
                    if (old && this._pictures)
                        old.opacity = 0;
                }});
            this._front = 1 - this._front;
        } else {
            next.opacity = 255;
        }
    }

    // How much the widget is zoomed on the screen.
    _zoom() {
        const [scaleX] = this.actor.get_parent()?.get_scale() ?? [1];
        return scaleX || 1;
    }

    _startSlides() {
        this._stopSlides();
        if (!this._active || this._widget.mode !== 'slides' || this._names.length < 2)
            return;
        this._slideId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, this._widget.interval, () => {
            this._step(1, false);
            return GLib.SOURCE_REMOVE;
        });
    }

    _stopSlides() {
        if (this._slideId)
            GLib.source_remove(this._slideId);
        this._slideId = 0;
    }

    // ---- the board -------------------------------------------------------

    // ---- as big as the screen ----------------------------------------------

    _openFull(index) {
        if (this._full || index < 0 || !this._names.length || Main.overview.visible ||
            Main.sessionMode.isLocked)
            return;
        const monitor = Main.layoutManager.monitors[
            Main.layoutManager.findIndexForActor(this.actor)] ?? Main.layoutManager.primaryMonitor;
        const shade = new St.Widget({style_class: 'gnome-canvas-images-full', reactive: true,
            x: monitor.x, y: monitor.y, width: monitor.width, height: monitor.height,
            layout_manager: new Clutter.BinLayout(), opacity: 0});
        const picture = new St.Widget({x_expand: true, y_expand: true,
            content_gravity: Clutter.ContentGravity.RESIZE_ASPECT,
            style_class: 'gnome-canvas-images-full-picture'});
        shade.add_child(picture);
        const label = new St.Label({style_class: 'gnome-canvas-images-full-name',
            x_expand: true, y_expand: true,
            x_align: Clutter.ActorAlign.CENTER, y_align: Clutter.ActorAlign.END});
        shade.add_child(label);
        Main.layoutManager.uiGroup.add_child(shade);
        let grab;
        try {
            grab = Main.pushModal(shade, {actionMode: Shell.ActionMode.POPUP});
        } catch (e) {
            console.error(e, 'gnome-canvas: the picture could not be shown big');
            shade.destroy();
            return;
        }
        const full = {shade, picture, label, grab, index, size: 0};
        this._full = full;
        const show = async () => {
            const name = this._names[full.index];
            label.text = `${name}   ${full.index + 1} / ${this._names.length}`;
            const size = bucket(Math.max(monitor.width, monitor.height) *
                shade.get_resource_scale());
            const at = full.index;
            const read = await readPicture(this._path(name), size, this._cancellable);
            if (read && this._full === full && full.index === at)
                picture.content = read.content;
        };
        const go = by => {
            const count = this._names.length;
            full.index = (full.index + by + count) % count;
            show();
        };
        shade.connect('key-press-event', (_a, event) => {
            switch (event.get_key_symbol()) {
            case Clutter.KEY_Escape:
            case Clutter.KEY_q:
                this._closeFull();
                break;
            case Clutter.KEY_Left:
            case Clutter.KEY_Page_Up:
            case Clutter.KEY_BackSpace:
                go(-1);
                break;
            case Clutter.KEY_Right:
            case Clutter.KEY_Page_Down:
            case Clutter.KEY_space:
                go(1);
                break;
            }
            return Clutter.EVENT_STOP;
        });
        shade.connect('scroll-event', (_a, event) => {
            const direction = event.get_scroll_direction();
            if (direction === Clutter.ScrollDirection.UP)
                go(-1);
            else if (direction === Clutter.ScrollDirection.DOWN)
                go(1);
            return Clutter.EVENT_STOP;
        });
        // A click closes it; not the release of the one that opened it.
        shade.connect('button-press-event', () => {
            this._closeFull();
            return Clutter.EVENT_STOP;
        });
        Main.overview.connectObject('showing', () => this._closeFull(), this);
        shade.grab_key_focus();
        shade.ease({opacity: 255, duration: 150, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
        show();
    }

    _closeFull() {
        const full = this._full;
        if (!full)
            return;
        this._full = null;
        Main.overview.disconnectObject(this);
        Main.popModal(full.grab);
        full.shade.ease({opacity: 0, duration: 120, mode: Clutter.AnimationMode.EASE_OUT_QUAD,
            onComplete: () => full.shade.destroy()});
    }

    // ---- life ------------------------------------------------------------

    // Slides go on only while they can be seen.
    setActive(active) {
        this._active = active;
        if (active)
            this._startSlides();
        else
            this._stopSlides();
    }

    _stop() {
        if (this._gone)
            return;
        this._gone = true;
        this._stopSlides();
        if (this._unsaved)
            this._context.save();
        if (this._relistId)
            GLib.source_remove(this._relistId);
        this._relistId = 0;
        this._saveBoardNow();
        this._dropBoard();
        this._cancellable.cancel();
        this._monitor?.cancel();
        this._monitor = null;
        this._closeFull();
        for (const id of this._timers)
            GLib.source_remove(id);
        this._timers.clear();
        if (this._chooserToken) {
            global.display.disconnectObject(this._chooserToken);
            this._chooserWin?.disconnectObject(this._chooserToken);
            if (this._chooserWin)
                markOwn(this._chooserWin, false);
        }
        this._chooser?.force_exit();
        this._chooser = this._chooserWin = null;
    }

    destroy() {
        this._stop();
    }
}

// The board's methods are in imageBoard.js.
for (const name of Object.getOwnPropertyNames(ImageBoard.prototype)) {
    if (name !== 'constructor') {
        Object.defineProperty(Images.prototype, name,
            Object.getOwnPropertyDescriptor(ImageBoard.prototype, name));
    }
}
