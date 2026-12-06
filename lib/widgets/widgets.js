// Widgets on the canvas: a note, a clock, a system monitor, what is playing,
// pictures from a folder, what was copied. Like windows, each lies on the canvas and moves and
// zooms with it, or is pinned to the screen and stays where it is. They are
// drawn below every window, or, if asked, in front of them all; laid out at
// 100% and scaled with the camera. The YouTube widget is a window of its own:
// see youtube.js.
//
// Pointing at one shows a bar with its buttons: pin, in front, colour and a
// new note (a note's), remove. It is moved by that bar, or anywhere on it that does not take
// its own clicks.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import * as Arrange from '../arrange.js';
import * as Geo from '../geometry.js';
import {loadJson, saveJson} from '../store.js';
import {currentTheme, THEME_KEYS} from '../themes.js';
import {showToast} from '../toast.js';
import {cleanWidgets, KINDS, MANY, MAX_WIDGETS, MIN_SIZE, newWidget} from './data.js';
import {Clipboard} from './clipboard.js';
import {Clock} from './clock.js';
import {Images} from './images.js';
import {Media} from './media.js';
import {Monitor} from './monitor.js';
import {HUES, Note, noteHue} from './note.js';
import {destroyButtonNames, nameOnHover} from './buttonName.js';

const SUPER = Clutter.ModifierType.MOD4_MASK | Clutter.ModifierType.SUPER_MASK;

const SAVE_MS = 500;
const GRIP = 18;
// Between a note and the one made next to it.
const NOTE_GAP = 20;
const KIND_CLASSES = {note: Note, clock: Clock, monitor: Monitor, media: Media, images: Images,
    clipboard: Clipboard};

export class Widgets {
    constructor(canvas, motion, layer, settings, path) {
        this._canvas = canvas;
        this._motion = motion;
        this._layer = layer;
        this._settings = settings;
        this._path = path;
        const icon = name => Gio.FileIcon.new(Gio.File.new_for_path(
            `${path}/icons/lemnis-${name}-symbolic.svg`));
        this._pinIcon = icon('pin');
        this._aboveIcon = icon('above');
        this._views = [];
        this._youtube = null;
        // The YouTube widget is only in the copy from GitHub, not in the one
        // from extensions.gnome.org: loaded when it is there.
        this._youTubeHere = GLib.file_test(`${path}/lib/widgets/youtube.js`, GLib.FileTest.EXISTS) &&
            GLib.file_test(`${path}/apps/youtube.js`, GLib.FileTest.EXISTS);
        this._YouTube = null;
        if (this._youTubeHere) {
            import('./youtube.js').then(({YouTube}) => {
                if (this._destroyed)
                    return;
                this._YouTube = YouTube;
                const widget = this._data.find(w => w.kind === 'youtube');
                if (widget && !this._youtube)
                    this._openYouTube(widget);
            }).catch(e => console.error(e, 'gnome-canvas: the YouTube widget could not load'));
        }
        this._hidden = false;
        // Widgets in front of every window: above the windows, below the top
        // bar, the dock and menus. Not over a fullscreen window, nor in the
        // overview.
        this._topLayer = new St.Widget();
        Main.layoutManager.uiGroup.insert_child_above(this._topLayer, global.window_group);
        Main.overview.connectObject('showing', () => this._syncTop(),
            'hidden', () => this._syncTop(), this);
        global.display.connectObject('in-fullscreen-changed', () => this._syncTop(), this);
        this._drag = null;
        // Told where a widget being moved is, or null once it is let go.
        this.onMove = null;
        this._saveId = 0;
        this._data = cleanWidgets(loadJson(settings, 'widgets-data', []));
        // Changed from outside (gsettings, a settings backup put back).
        settings.connectObject('changed::widgets-data', () => {
            if (this._saving)
                return;
            // One that cannot be read changes nothing, and erases nothing: the
            // next save puts the widgets there are back.
            const read = loadJson(settings, 'widgets-data', null);
            if (!Array.isArray(read))
                return;
            const data = cleanWidgets(read);
            this._forgetGone(data);
            this._data = data;
            this._build();
        }, this);
        for (const key of THEME_KEYS)
            settings.connectObject(`changed::${key}`, () => this._repaint(), this);
        Main.layoutManager.connectObject('monitors-changed', () => this.update(), this);
        Main.sessionMode.connectObject('updated', () => this._syncActive(), this);
        this._build();
    }

    // The canvas rects of the widgets on the canvas, for showing everything.
    get rects() {
        return this._views.filter(v => !v.widget.pinned).map(v => this._worldRect(v));
    }

    // Where every widget shown is, those pinned to the screen too, as the
    // canvas sees them now; but those in `except` (a Set of their data).
    allRects(except) {
        return this._views.filter(v => !except.has(v.widget) && v.frame.visible)
            .map(v => this._worldRect(v));
    }

    // The YouTube widget's window, if it is open: it is a widget, not one of
    // the user's windows.
    isWidgetWindow(win) {
        return !!this._youtube?.owns(win) || this._views.some(v => v.content.owns?.(win));
    }

    // Kinds that can be added now: some are there only once.
    // Lemnis's own icons are named 'lemnis-name', from icons/; others are GNOME's.
    _icon(name) {
        if (!name.startsWith('lemnis-'))
            return new St.Icon({icon_name: name});
        return new St.Icon({gicon: Gio.FileIcon.new(Gio.File.new_for_path(
            `${this._path}/icons/${name}-symbolic.svg`))});
    }

    canAdd(kind) {
        return this.offers(kind) &&
            (MANY.includes(kind) || !this._data.some(w => w.kind === kind));
    }

    // Whether this copy has that kind of widget at all.
    offers(kind) {
        return kind !== 'youtube' || this._youTubeHere;
    }

    // Its window closed: the widget goes. Its sign-in stays for the next
    // one, until signed out in its window.
    closeYouTube() {
        this._youtube?.destroy();
        this._youtube = null;
        this._data = this._data.filter(w => w.kind !== 'youtube');
        this._save();
    }

    // Widgets that a change to the settings took away: what they kept goes
    // with them, as when they are removed here.
    _forgetGone(data) {
        const ids = new Set(data.map(w => w.id));
        for (const view of this._views) {
            if (!ids.has(view.widget.id))
                view.content.forget?.();
        }
        // The YouTube widget's sign-in stays: it goes when signed out.
        if (this._youtube && !data.some(w => w.kind === 'youtube')) {
            this._youtube.destroy();
            this._youtube = null;
        }
    }

    // A new widget with its top left corner at a screen point.
    add(kind, sx, sy) {
        if (!this.canAdd(kind))
            return;
        const [x, y] = Geo.screenToWorld(this._canvas.camera, sx, sy);
        const id = `${kind}-${GLib.uuid_string_random().slice(0, 8)}`;
        const widget = newWidget(kind, x, y, id);
        this._data.push(widget);
        if (kind === 'youtube')
            this._openYouTube(widget);
        else
            this._views.push(this._view(widget));
        this.update();
        this._syncActive();
        this._save();
    }

    // A new note next to a note, as big, of its colour and its text size, being written in.
    _noteBeside(view) {
        if (this._data.length >= MAX_WIDGETS) {
            showToast(`There can be ${MAX_WIDGETS} widgets`);
            return;
        }
        const from = view.widget;
        const id = `note-${GLib.uuid_string_random().slice(0, 8)}`;
        const note = {...newWidget('note', from.x, from.y, id), width: from.width,
            height: from.height, colour: from.colour, pinned: from.pinned, onTop: from.onTop};
        if (from.textSize)
            note.textSize = from.textSize;
        // To its right, past any widget there; pinned, below it when the screen
        // ends.
        const same = this._data.filter(w => w.pinned === from.pinned);
        const overlaps = (x, y) => same.some(w => {
            const height = w.height || 0;
            return x < w.x + w.width && x + note.width > w.x && y < w.y + height && y + note.height > w.y;
        });
        let x = from.x + from.width + NOTE_GAP;
        let y = from.y;
        for (let tries = 0; tries < 20 && overlaps(x, y); tries++)
            x += note.width + NOTE_GAP;
        if (from.pinned) {
            const monitor = Main.layoutManager.monitors.find(m =>
                from.x >= m.x && from.x < m.x + m.width && from.y >= m.y &&
                from.y < m.y + m.height) ?? Main.layoutManager.primaryMonitor;
            if (x + note.width > monitor.x + monitor.width) {
                x = from.x;
                y = from.y + from.height + NOTE_GAP;
            }
        }
        Object.assign(note, {x: Math.round(x), y: Math.round(y)});
        this._data.push(note);
        const created = this._view(note);
        this._views.push(created);
        this.update();
        this._syncActive();
        this._save();
        created.content.edit?.();
    }

    setHidden(hidden) {
        this._hidden = hidden;
        this._layer.visible = !hidden;
        this._youtube?.setHidden(hidden);
        this._syncTop();
    }

    _syncTop() {
        const fullscreen = Main.layoutManager.monitors.some(m => m.inFullscreen);
        this._topLayer.visible = !this._hidden && !Main.overview.visible && !fullscreen;
        this._syncActive();
    }

    // Once its code is loaded; then it opens by itself.
    _openYouTube(widget) {
        if (!this._YouTube)
            return;
        const context = {
            canvas: this._canvas, settings: this._settings, path: this._path,
            save: () => this._save(),
            theme: () => currentTheme(this._settings),
            close: () => this._later(() => this.closeYouTube()),
        };
        this._youtube = new this._YouTube(widget, context);
    }

    // ---- views ----------------------------------------------------------

    _clear() {
        if (this._drag) {
            this._motion.follow(null);
            this.onMove?.(null);
        }
        this._drag = null;
        for (const view of this._views) {
            view.content.destroy?.();
            view.frame.destroy();
        }
        this._views = [];
        this._youtube?.destroy();
        this._youtube = null;
    }

    _build() {
        this._clear();
        for (const widget of this._data) {
            try {
                if (widget.kind === 'youtube')
                    this._openYouTube(widget);
                else
                    this._views.push(this._view(widget));
            } catch (e) {
                console.error(e, `gnome-canvas: the ${widget.kind} widget failed`);
            }
        }
        this.update();
        this._syncActive();
    }

    _view(widget) {
        const name = KINDS.find(k => k[0] === widget.kind)[1];
        const frame = new St.Widget({
            style_class: `gnome-canvas-widget gnome-canvas-widget-${widget.kind}`,
            layout_manager: new Clutter.BinLayout(),
            reactive: true, track_hover: true,
        });
        // Its clicks are its own, not the canvas's; the wheel still zooms.
        frame.gnomeCanvasGrip = true;
        const context = {
            canvas: this._canvas,
            settings: this._settings,
            save: () => this._save(),
            theme: () => currentTheme(this._settings),
            path: this._path,
            // One of Lemnis's icons ('lemnis-name') or GNOME's.
            icon: name => this._icon(name),
            // Buttons of its own, in its bar, before the pin.
            button: (icon, label, action) => button(icon, label, action),
            // Its bar shows again, after it changed what it holds.
            refreshBar: () => this._paint(view),
            // Its bar stays in sight while a note is written in.
            writingChanged: () => this._showBar(view),
            // A press that stopped a note's writing, on what was under it.
            pressed: (actor, event) => this._pressedWhileWriting(actor, event),
        };
        const bar = new St.BoxLayout({
            style_class: 'gnome-canvas-widget-bar',
            // Expanding, so that the layout goes by its alignment: only as
            // tall as itself, at the top.
            x_expand: true, y_expand: true,
            y_align: Clutter.ActorAlign.START, opacity: 0, reactive: true,
        });
        bar.add_child(new St.Label({
            text: name, x_expand: true, y_align: Clutter.ActorAlign.CENTER,
            style_class: 'gnome-canvas-widget-name',
        }));
        const button = (icon, label, action) => {
            const b = new St.Button({
                style_class: 'gnome-canvas-widget-button',
                child: typeof icon === 'string'
                    ? this._icon(icon) : new St.Icon({gicon: icon}),
                accessible_name: label, can_focus: false,
            });
            b.connect('clicked', action);
            nameOnHover(b);
            bar.add_child(b);
            return b;
        };
        if (widget.kind === 'note') {
            button('lemnis-add', 'New note', () => this._later(() => this._noteBeside(view)));
            button('lemnis-colour', 'Next colour', () => this._nextColour(view));
        }
        const content = new KIND_CLASSES[widget.kind](widget, context);
        content.actor.x_expand = content.actor.y_expand = true;
        frame.add_child(content.actor);
        const pin = button(this._pinIcon, '', () => this._later(() => this._togglePin(view)));
        const above = button(this._aboveIcon, '', () => this._later(() => this._toggleTop(view)));
        button('lemnis-close', 'Remove widget', () => this._later(() => {
            view.content.forget?.();
            this._data = this._data.filter(w => w !== widget);
            const index = this._views.indexOf(view);
            if (index >= 0)
                this._views.splice(index, 1);
            view.content.destroy?.();
            view.frame.destroy();
            this._save();
        }));
        frame.add_child(bar);

        let grip = null;
        if (MIN_SIZE[widget.kind]) {
            grip = new St.Widget({
                style_class: 'gnome-canvas-widget-grip', reactive: true,
                width: GRIP, height: GRIP, opacity: 0,
                x_expand: true, y_expand: true,
                x_align: Clutter.ActorAlign.END, y_align: Clutter.ActorAlign.END,
            });
            frame.add_child(grip);
            this._handle(grip, () => view, 'resize');
        }
        const view = {widget, frame, content, bar, pin, above, grip};
        frame.connect('notify::hover', () => this._showBar(view));
        this._handle(bar, () => view, 'move');
        // With Super held, like a window, it moves from anywhere on it.
        frame.connect('captured-event', (_a, event) => {
            if (event.type() !== Clutter.EventType.BUTTON_PRESS ||
                event.get_button() !== Clutter.BUTTON_PRIMARY ||
                !(event.get_state() & SUPER))
                return Clutter.EVENT_PROPAGATE;
            this._startDrag(view, 'move');
            return Clutter.EVENT_STOP;
        });
        // The body moves it too, but not where it takes its own clicks.
        this._handle(frame, () => view, 'move', () => content.movable !== false);
        (widget.onTop ? this._topLayer : this._layer).add_child(frame);
        this._paint(view);
        return view;
    }

    _showBar(view) {
        const shown = view.frame.hover || this._drag?.view === view || !!view.content.writing;
        for (const actor of [view.bar, view.grip]) {
            if (!actor)
                continue;
            actor.remove_all_transitions();
            actor.ease({opacity: shown ? 255 : 0, duration: 150,
                mode: Clutter.AnimationMode.EASE_OUT_QUAD});
        }
    }

    // What a press would have done had a note not had every press: true
    // when it was on a widget.
    _pressedWhileWriting(actor, event) {
        const view = this._views.find(v => v.frame.contains(actor));
        if (!view)
            return false;
        if (event.get_button() !== Clutter.BUTTON_PRIMARY)
            return true;
        for (let a = actor; a && a !== view.frame; a = a.get_parent()) {
            if (a instanceof St.Button) {
                a.emit('clicked', Clutter.BUTTON_PRIMARY);
                return true;
            }
        }
        if (view.grip?.contains(actor))
            this._startDrag(view, 'resize');
        else if (view.bar.contains(actor) || view.content.movable !== false)
            this._startDrag(view, 'move');
        else
            view.content.pressAt?.(event);
        return true;
    }

    _paint(view) {
        const {widget, pin, above} = view;
        pin.accessible_name = widget.pinned ? 'Unpin from canvas' : 'Pin to canvas';
        above.accessible_name = widget.onTop ? 'Back behind windows' : 'In front of windows';
        for (const [button, on] of [[pin, widget.pinned], [above, widget.onTop]]) {
            if (on)
                button.add_style_pseudo_class('checked');
            else
                button.remove_style_pseudo_class('checked');
        }
        view.content.paint?.();
        view.bar.style = view.content.barStyle?.() ?? null;
        view.frame.style = view.content.frameStyle?.() ?? null;
    }

    _repaint() {
        this._views.forEach(view => this._paint(view));
    }

    // Rebuilding destroys the button being clicked, so not from inside it.
    _later(callback) {
        global.compositor.get_laters().add(Meta.LaterType.BEFORE_REDRAW, () => {
            if (this._layer)
                callback();
            return GLib.SOURCE_REMOVE;
        });
    }

    _size(view) {
        const {widget, frame} = view;
        if (widget.height)
            return {width: widget.width, height: widget.height};
        // As tall as its content needs.
        const [, natural] = frame.get_preferred_height(widget.width);
        return {width: widget.width, height: Math.ceil(natural)};
    }

    _worldRect(view) {
        const {widget} = view;
        const size = this._size(view);
        if (!widget.pinned)
            return {x: widget.x, y: widget.y, ...size};
        const [x, y] = Geo.screenToWorld(this._canvas.camera, widget.x, widget.y);
        const zoom = this._canvas.camera.zoom;
        return {x, y, width: size.width / zoom, height: size.height / zoom};
    }

    // Where each is seen, after the camera or a widget moved.
    update() {
        const {camera} = this._canvas;
        for (const view of this._views) {
            const {widget, frame} = view;
            // Without a height of its own it grows with what it shows.
            if (view.width !== widget.width || view.height !== widget.height) {
                view.width = widget.width;
                view.height = widget.height;
                frame.set_size(widget.width, widget.height || -1);
            }
            if (widget.pinned) {
                frame.set_scale(1, 1);
                frame.set_position(widget.x, widget.y);
            } else {
                const [x, y] = Geo.worldToScreen(camera, widget.x, widget.y).map(Math.round);
                frame.set_scale(camera.zoom, camera.zoom);
                frame.set_position(x, y);
            }
        }
    }

    // Pinned it keeps its middle, at its own size; let go, the same.
    _togglePin(view) {
        const {widget} = view;
        const {camera} = this._canvas;
        const {width, height} = this._size(view);
        if (widget.pinned) {
            const [cx, cy] = Geo.screenToWorld(camera,
                widget.x + width / 2, widget.y + height / 2);
            widget.x = Math.round(cx - width / 2);
            widget.y = Math.round(cy - height / 2);
            widget.pinned = false;
        } else {
            const [sx, sy] = Geo.worldToScreen(camera, widget.x, widget.y);
            const cx = sx + width * camera.zoom / 2;
            const cy = sy + height * camera.zoom / 2;
            const at = {x: Math.round(cx - width / 2), y: Math.round(cy - height / 2),
                width, height};
            const on = this._canvas.monitorAt(at);
            Object.assign(widget, Geo.clampIntoArea(at,
                this._canvas.areaFor(on < 0 ? this._canvas.currentMonitor : on)));
            widget.pinned = true;
        }
        this._paint(view);
        this.update();
        this._save();
    }

    // In front of every window, or back among the other widgets.
    _toggleTop(view) {
        const {widget, frame} = view;
        widget.onTop = !widget.onTop;
        frame.get_parent()?.remove_child(frame);
        (widget.onTop ? this._topLayer : this._layer).add_child(frame);
        this._paint(view);
        this._save();
    }

    // A note goes through the theme's hues.
    _nextColour(view) {
        view.widget.colour = `theme:${(noteHue(view.widget) + 1) % HUES}`;
        this._paint(view);
        this._save();
    }

    // ---- moving and resizing ---------------------------------------------

    // when(): whether it moves the widget just now.
    _handle(actor, getView, mode, when = () => true) {
        actor.connect('button-press-event', (_a, event) => {
            if (event.get_button() !== Clutter.BUTTON_PRIMARY || !when())
                return Clutter.EVENT_PROPAGATE;
            // A button or a text in it takes its own press.
            for (let a = global.stage.get_event_actor(event); a && a !== actor;
                a = a.get_parent()) {
                if (a instanceof St.Button || a.gnomeCanvasOwnPress)
                    return Clutter.EVENT_PROPAGATE;
            }
            this._startDrag(getView(), mode);
            return Clutter.EVENT_STOP;
        });
        actor.connect('button-release-event', () => {
            if (!this._drag)
                return Clutter.EVENT_PROPAGATE;
            this._endDrag();
            return Clutter.EVENT_STOP;
        });
    }

    _startDrag(view, mode) {
        this._motion.stop();
        this._motion.finishGlide();
        const [px, py] = global.get_pointer();
        const {widget} = view;
        this._drag = {view, mode, px, py,
            start: {x: widget.x, y: widget.y, width: widget.width, height: widget.height}};
        this._motion.follow(this._dragStep = () => this._stepDrag());
    }

    _stepDrag() {
        if (!this._drag)
            return;
        const [x, y, mods] = global.get_pointer();
        this._dragTo(x, y);
        // The release can get lost.
        if (!(mods & Clutter.ModifierType.BUTTON1_MASK))
            this._endDrag();
    }

    _dragTo(x, y) {
        const {view, mode, px, py, start} = this._drag;
        const {widget} = view;
        // Pinned, it moves by screen pixels; on the canvas, by canvas ones.
        const zoom = widget.pinned ? 1 : this._canvas.camera.zoom;
        const dx = Math.round((x - px) / zoom);
        const dy = Math.round((y - py) / zoom);
        if (mode === 'move') {
            widget.x = start.x + dx;
            widget.y = start.y + dy;
        } else {
            const min = MIN_SIZE[widget.kind];
            widget.width = Math.max(start.width + dx, min.width);
            widget.height = Math.max(start.height + dy, min.height);
        }
        this.update();
        // Pinned to the screen too, it lines up with what is seen.
        if (mode === 'move')
            this.onMove?.(this._worldRect(view), widget);
    }

    // Let go: onto the grid, as windows are, if they snap to it. One pinned to
    // the screen goes onto the grid as it is seen, the camera where it is now.
    _snap(view, mode, start) {
        const {widget} = view;
        if (widget.pinned) {
            this._snapPinned(view, mode, start);
            return;
        }
        const step = this._settings.get_int('grid-spacing');
        if (mode === 'move' && this._settings.get_boolean('snap-move')) {
            Object.assign(widget, Arrange.snapMove(widget, step));
        } else if (mode !== 'move' && this._settings.get_boolean('snap-resize')) {
            const size = this._size(view);
            const now = {x: widget.x, y: widget.y, ...size};
            const was = {x: start.x, y: start.y, width: start.width,
                height: start.height || size.height};
            const snapped = Arrange.snapResize(was, now, step);
            const min = MIN_SIZE[widget.kind];
            widget.width = Math.max(snapped.width, min.width);
            if (widget.height)
                widget.height = Math.max(snapped.height, min.height);
        }
        this.update();
    }

    _snapPinned(view, mode, start) {
        const {widget} = view;
        const step = this._settings.get_int('grid-spacing');
        const {camera} = this._canvas;
        const toWorld = (x, y) => Geo.screenToWorld(camera, x, y);
        if (mode === 'move' && this._settings.get_boolean('snap-move')) {
            const to = Arrange.snapMove(this._worldRect(view), step);
            [widget.x, widget.y] = Geo.worldToScreen(camera, to.x, to.y).map(Math.round);
        } else if (mode !== 'move' && this._settings.get_boolean('snap-resize')) {
            const size = this._size(view);
            const [x, y] = toWorld(widget.x, widget.y);
            const z = camera.zoom;
            const now = {x, y, width: size.width / z, height: size.height / z};
            const was = {x, y, width: start.width / z, height: (start.height || size.height) / z};
            const snapped = Arrange.snapResize(was, now, step);
            const min = MIN_SIZE[widget.kind];
            widget.width = Math.max(Math.round(snapped.width * z), min.width);
            if (widget.height)
                widget.height = Math.max(Math.round(snapped.height * z), min.height);
        }
        this.update();
    }

    _endDrag() {
        if (!this._drag)
            return;
        const [x, y] = global.get_pointer();
        this._dragTo(x, y);
        const {view, mode, start} = this._drag;
        this._drag = null;
        this._motion.follow(null);
        this.onMove?.(null);
        this._snap(view, mode, start);
        this._showBar(view);
        this._save();
    }

    // ---- keeping ---------------------------------------------------------

    _save() {
        if (this._saveId)
            return;
        this._saveId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, SAVE_MS, () => {
            this._saveId = 0;
            this._saveNow();
            return GLib.SOURCE_REMOVE;
        });
    }

    _saveNow() {
        this._saving = true;
        saveJson(this._settings, 'widgets-data', this._data);
        this._saving = false;
    }

    // Clocks tick and monitors read only while they can be seen.
    _syncActive() {
        const locked = Main.sessionMode.isLocked;
        this._views.forEach(view => view.content.setActive?.(!locked &&
            (view.widget.onTop ? this._topLayer : this._layer).visible));
    }

    destroy() {
        this._destroyed = true;
        destroyButtonNames();
        this._settings.disconnectObject(this);
        Main.layoutManager.disconnectObject(this);
        Main.sessionMode.disconnectObject(this);
        Main.overview.disconnectObject(this);
        global.display.disconnectObject(this);
        // Widgets save what they kept only in memory as they go (a slideshow
        // its picture), so they go before the last save.
        this._clear();
        if (this._saveId) {
            GLib.source_remove(this._saveId);
            this._saveId = 0;
            this._saveNow();
        }
        this._topLayer.destroy();
        this._topLayer = null;
        this._layer.visible = true;
        this._layer = null;
    }
}
