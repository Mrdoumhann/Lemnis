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
import {parseColor} from '../color.js';
import {colourOf, currentTheme, THEME_KEYS} from '../themes.js';
import {showToast} from '../toast.js';
import {cleanWidgets, KINDS, MANY, MAX_WIDGETS, MIN_SIZE, newWidget} from './data.js';
import {Clipboard} from './clipboard.js';
import {Clock} from './clock.js';
import {Images} from './images.js';
import {Media} from './media.js';
import {Monitor} from './monitor.js';
import {HUES, Note, noteHue} from './note.js';
import {NoteStore} from './noteStore.js';
import {migrate} from './notesData.js';
import {NotesList} from './notesList.js';
import {destroyButtonNames, nameOnHover} from './buttonName.js';

const SUPER = Clutter.ModifierType.MOD4_MASK | Clutter.ModifierType.SUPER_MASK;
const ALT = Clutter.ModifierType.MOD1_MASK;
const BUTTONS = Clutter.ModifierType.BUTTON1_MASK | Clutter.ModifierType.BUTTON2_MASK |
    Clutter.ModifierType.BUTTON3_MASK;
// How often to look whether the buttons were let go.
const RESTACK_MS = 50;
const OTHERS = Clutter.ModifierType.SHIFT_MASK | Clutter.ModifierType.CONTROL_MASK | SUPER;
// The focus ring's own settings.
const RING_KEYS = ['focus-ring', 'focus-ring-color', 'focus-ring-width', 'focus-ring-opacity'];

const SAVE_MS = 500;
const GRIP = 18;
// Between a note and the one made next to it.
const NOTE_GAP = 20;
const KIND_CLASSES = {note: Note, notes: NotesList, clock: Clock, monitor: Monitor, media: Media,
    images: Images, clipboard: Clipboard};
// What the notes need before they can be shown.
const NOTE_KINDS = ['note', 'notes'];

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
        // The widget last pressed has the focus ring, as a window does,
        // until a window has the focus again.
        this._focused = null;
        this._restackId = 0;
        // Where new widgets go, by what else is there (the arranger; set by
        // Lemnis): spotNear(rect, size?), spot(size, monitor).
        this.placer = null;
        this._ring = new St.Widget({visible: false});
        global.display.connectObject('notify::focus-window', () => {
            if (global.display.focus_window)
                this._focus(null);
        }, this);
        for (const key of [...RING_KEYS, ...THEME_KEYS])
            settings.connectObject(`changed::${key}`, () => this._placeRing(), this);
        this._drag = null;
        // Told where a widget being moved is, or null once it is let go.
        this.onMove = null;
        this._saveId = 0;
        this._data = cleanWidgets(loadJson(settings, 'widgets-data', []));
        // The notes are read first: their widgets show once they are.
        this._notes = new NoteStore();
        this._notes.load().then(() => this._notesRead()).catch(e => {
            if (!e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED))
                console.error(e, 'gnome-canvas: the notes could not be read');
        });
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
        // A note is one of the notes: made there, shown here.
        if (kind === 'note') {
            this._newNoteAt(sx, sy);
            return;
        }
        const [x, y] = Geo.screenToWorld(this._canvas.camera, sx, sy);
        const id = `${kind}-${GLib.uuid_string_random().slice(0, 8)}`;
        const widget = newWidget(kind, x, y, id);
        this._data.push(widget);
        if (kind === 'youtube') {
            this._openYouTube(widget);
        } else {
            const view = this._view(widget);
            // Under the pointer; over something there, the nearest free spot.
            this._putNear(view, {x: widget.x, y: widget.y, ...this._size(view)});
            this._views.push(view);
            this._revealNew(view);
        }
        this.update();
        this._syncActive();
        this._save();
    }

    async _newNoteAt(sx, sy) {
        if (!this._notes.ready || this._notes.full)
            return;
        const note = await this._notes.add({});
        if (this._destroyed)
            return;
        const [x, y] = Geo.screenToWorld(this._canvas.camera, sx, sy);
        const [, , width, height] = KINDS.find(k => k[0] === 'note');
        const at = {x: Math.round(x), y: Math.round(y), width, height};
        Object.assign(at, this.placer?.spotNear(at) ?? {});
        this.openNote(note.id, null, {...at, pinned: false, onTop: false});
    }

    // A new note next to a note, as big, of its colour and its text size, being written in.
    _noteBeside(view) {
        const fields = {colour: view.note.colour};
        if (view.note.textSize)
            fields.textSize = view.note.textSize;
        this.newNote(view, fields);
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
        this._focus(null);
        this._youtube?.destroy();
        this._youtube = null;
    }

    _build() {
        this._clear();
        this._dropGoneNotes();
        for (const widget of this._data) {
            if (NOTE_KINDS.includes(widget.kind) && !this._notes.ready)
                continue;
            this._show(widget);
        }
        this.update();
        this._syncActive();
    }

    _show(widget) {
        try {
            if (widget.kind === 'youtube')
                this._openYouTube(widget);
            else
                this._views.push(this._view(widget));
        } catch (e) {
            console.error(e, `gnome-canvas: the ${widget.kind} widget failed`);
        }
    }

    // ---- notes ------------------------------------------------------------

    // The notes are read: those still in note widgets of before are moved
    // into notes of their own, and the notes' widgets shown.
    async _notesRead() {
        if (this._destroyed)
            return;
        const store = this._notes;
        const {notes, widgets} = migrate(this._data, new Set(store.list().map(n => n.id)));
        if (notes.length) {
            const done = await Promise.allSettled(notes.map(note => store.add(note)));
            if (this._destroyed)
                return;
            const failed = new Set(notes.filter((_n, i) => done[i].status === 'rejected').map(n => n.id));
            done.filter(d => d.status === 'rejected').forEach(d =>
                console.error(d.reason, 'gnome-canvas: a note could not be kept apart'));
            // Those not written stay as they were, to be moved next time.
            this._data = widgets.map((w, i) => failed.has(w.noteId) ? this._data[i] : w);
            this._save();
        }
        this._dropGoneNotes();
        for (const widget of this._data) {
            if (NOTE_KINDS.includes(widget.kind) && !this._views.some(v => v.widget === widget))
                this._show(widget);
        }
        this.update();
        this._syncActive();
    }

    // Note widgets whose note was deleted.
    _dropGoneNotes() {
        if (!this._notes.ready)
            return;
        // Not those whose note could not be read: it is still there.
        const kept = this._data.filter(w => w.kind !== 'note' || !w.noteId || this._notes.has(w.noteId));
        if (kept.length !== this._data.length) {
            this._data = kept;
            this._save();
        }
    }

    _noteView(id) {
        return this._views.find(v => v.note?.id === id) ?? null;
    }

    // What the list of notes does.
    get _notesApi() {
        return {
            store: this._notes,
            open: id => this._later(() => this.openNote(id)),
            create: () => this._later(() => this.newNote(this._views.find(v => v.widget.kind === 'notes'))),
            remove: id => this._later(() => this.deleteNote(id)),
            isOpen: id => !!this._noteView(id),
        };
    }

    // A note brought onto the canvas, where it was last; already there, into
    // view. Without a place of its own, beside `near` (a view), or in the
    // middle of the screen.
    openNote(id, near = this._views.find(v => v.widget.kind === 'notes'), at = null) {
        const note = this._notes.get(id);
        if (!note)
            return null;
        const open = this._noteView(id);
        if (open) {
            this._bringIntoView(open);
            return open;
        }
        if (this._data.length >= MAX_WIDGETS) {
            showToast(`There can be ${MAX_WIDGETS} widgets`);
            return null;
        }
        const widget = {...newWidget('note', 0, 0, `note-${GLib.uuid_string_random().slice(0, 8)}`),
            noteId: id};
        // Beside the list (or with the rest), as big as it was last: not
        // where it was, which may be far from everything now.
        if (at) {
            Object.assign(widget, at);
        } else if (note.place) {
            const {width, height} = note.place;
            Object.assign(widget, this._placeBeside(near, {...widget, width, height}),
                {width, height});
        } else {
            Object.assign(widget, this._placeBeside(near, widget));
        }
        this._data.push(widget);
        const view = this._view(widget);
        this._views.push(view);
        this.update();
        this._syncActive();
        this._save();
        this._revealNew(view);
        return view;
    }

    // A new note, beside `near` (a view) if there is one, being written in.
    async newNote(near = null, fields = {}) {
        if (!this._notes.ready)
            return;
        if (this._notes.full) {
            showToast('There are too many notes: delete some first');
            return;
        }
        let note;
        try {
            note = await this._notes.add(fields);
        } catch (e) {
            console.error(e, 'gnome-canvas: a note could not be made');
            showToast('The note could not be kept');
            return;
        }
        if (this._destroyed)
            return;
        const view = this.openNote(note.id, near);
        view?.content.edit?.();
    }

    deleteNote(id) {
        const view = this._noteView(id);
        if (view)
            this._closeView(view);
        this._notes.remove(id);
    }

    // Where a new note goes: to the right of `near`, past any widget there;
    // pinned, below it when the screen ends. Without one, in the middle of
    // the screen.
    _placeBeside(near, note) {
        const width = near?.widget.kind === 'note' ? near.widget.width : note.width;
        const height = near?.widget.kind === 'note' ? near.widget.height : note.height;
        // On the canvas: beside it, or beside what is in the way; without
        // it, with the rest, around home.
        if (this.placer && !near?.widget.pinned) {
            const spot = near ? this.placer.spotNear(this._worldRect(near), {width, height})
                : this.placer.spot({width, height}, this._canvas.currentMonitor);
            return {...spot, width, height, pinned: false, onTop: near?.widget.onTop ?? false};
        }
        if (!near) {
            const monitor = Main.layoutManager.primaryMonitor;
            const [x, y] = Geo.screenToWorld(this._canvas.camera,
                monitor.x + (monitor.width - width) / 2, monitor.y + (monitor.height - height) / 2);
            return {x: Math.round(x), y: Math.round(y), width, height, pinned: false, onTop: false};
        }
        const from = near.widget;
        const fromHeight = from.height || this._size(near).height;
        const same = this._data.filter(w => w.pinned === from.pinned);
        const overlaps = (x, y) => same.some(w => {
            const h = w.height || 0;
            return x < w.x + w.width && x + width > w.x && y < w.y + h && y + height > w.y;
        });
        let x = from.x + from.width + NOTE_GAP;
        let y = from.y;
        for (let tries = 0; tries < 20 && overlaps(x, y); tries++)
            x += width + NOTE_GAP;
        if (from.pinned) {
            const monitor = Main.layoutManager.monitors.find(m =>
                from.x >= m.x && from.x < m.x + m.width && from.y >= m.y &&
                from.y < m.y + m.height) ?? Main.layoutManager.primaryMonitor;
            if (x + width > monitor.x + monitor.width) {
                x = from.x;
                y = from.y + fromHeight + NOTE_GAP;
            }
        }
        return {x: Math.round(x), y: Math.round(y), width, height,
            pinned: from.pinned, onTop: from.onTop};
    }

    // Put at `rect` (canvas), or the nearest free spot.
    _putNear(view, rect) {
        if (!this.placer || view.widget.pinned)
            return;
        Object.assign(view.widget, this.placer.spotNear(rect));
    }

    // Something new out of sight: the camera goes to it.
    _revealNew(view) {
        if (view.widget.pinned)
            return;
        const rect = this._worldRect(view);
        const [x, y] = Geo.worldToScreen(this._canvas.camera, rect.x, rect.y);
        const zoom = this._canvas.camera.zoom;
        const seen = this._canvas.shownShare({x, y, width: rect.width * zoom, height: rect.height * zoom});
        if (seen < 0.99)
            this._bringIntoView(view);
    }

    // On the canvas, the camera goes to it; pinned, it is always in view.
    _bringIntoView(view) {
        if (view.widget.pinned)
            return;
        const rect = this._worldRect(view);
        const area = this._canvas.area;
        this._motion.flyTo(Geo.cameraForWindow(rect, area, this._canvas.camera.zoom), area);
    }

    // A widget taken off the canvas: a note's widget only; the note stays,
    // with where it was, for the next time it is opened.
    _closeView(view) {
        const {widget} = view;
        if (this._focused === view)
            this._focus(null);
        if (view.note) {
            view.note.place = {x: widget.x, y: widget.y, width: widget.width,
                height: widget.height, pinned: widget.pinned, onTop: widget.onTop};
            this._notes.changed(view.note, {edited: false});
        } else {
            view.content.forget?.();
        }
        this._data = this._data.filter(w => w !== widget);
        const index = this._views.indexOf(view);
        if (index >= 0)
            this._views.splice(index, 1);
        view.content.destroy?.();
        view.frame.destroy();
        this._save();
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
            writingChanged: () => this._showBars(),
            // The pointer moved while it has every press.
            pointerMoved: () => this._showBars(),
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
        let note = null;
        if (widget.kind === 'note') {
            note = this._notes.get(widget.noteId);
            if (!note)
                throw new Error(`no note ${widget.noteId}`);
            // What it writes is the note's, kept with the notes.
            context.save = () => this._notes.changed(note);
        }
        if (widget.kind === 'notes')
            context.notes = this._notesApi;
        const content = widget.kind === 'note' ? new Note(note, context)
            : new KIND_CLASSES[widget.kind](widget, context);
        content.actor.x_expand = content.actor.y_expand = true;
        frame.add_child(content.actor);
        const pin = button(this._pinIcon, '', () => this._later(() => this._togglePin(view)));
        const above = button(this._aboveIcon, '', () => this._later(() => this._toggleTop(view)));
        button('lemnis-close', widget.kind === 'note' ? 'Close note (it stays in Notes)'
            : 'Remove widget', () => this._later(() => this._closeView(view)));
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
        const view = {widget, frame, content, bar, pin, above, grip, note};
        frame.connect('notify::hover', () => this._showBar(view));
        this._handle(bar, () => view, 'move');
        // Pressed, it has the focus, as a window would. With Super held, like
        // a window, it moves from anywhere on it; with Alt, the camera goes
        // to it, as to a window.
        frame.connect('captured-event', (_a, event) => {
            if (event.type() !== Clutter.EventType.BUTTON_PRESS)
                return Clutter.EVENT_PROPAGATE;
            this._focus(view);
            const state = event.get_state();
            if (event.get_button() !== Clutter.BUTTON_PRIMARY)
                return Clutter.EVENT_PROPAGATE;
            if (state & SUPER) {
                this._startDrag(view, 'move');
                return Clutter.EVENT_STOP;
            }
            if (state & ALT && !(state & OTHERS)) {
                this._centre(view);
                return Clutter.EVENT_STOP;
            }
            return Clutter.EVENT_PROPAGATE;
        });
        frame.connect('notify::allocation', () => {
            if (this._focused === view)
                this._placeRing();
        });
        // The body moves it too, but not where it takes its own clicks.
        this._handle(frame, () => view, 'move', () => content.movable !== false);
        this._layerFor(view).add_child(frame);
        this._paint(view);
        return view;
    }

    // ---- focus ------------------------------------------------------------

    // `view` has the focus (null: none). The window that had it lets it go,
    // as when the empty canvas is clicked.
    // It comes in front of the windows, as a window clicked would, and goes
    // back behind them once a window has the focus again.
    _focus(view) {
        if (this._focused === view)
            return;
        const old = this._focused;
        this._focused = view;
        if (old)
            old.raised = false;
        if (view)
            view.raised = true;
        if (view && global.display.focus_window)
            global.display.unset_input_focus(global.get_current_time());
        this._restackWhenFree();
        this._placeRing();
    }

    // Not in the middle of a press: taken off the stage for a moment, what
    // was pressed would never hear the button let go.
    _restackWhenFree() {
        if (this._restackId)
            return;
        this._restackId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, RESTACK_MS, () => {
            const [, , mods] = global.get_pointer();
            if (mods & BUTTONS || this._drag)
                return GLib.SOURCE_CONTINUE;
            this._restackId = 0;
            this._views.forEach(v => this._restack(v));
            this._placeRing();
            return GLib.SOURCE_REMOVE;
        });
    }

    _layerFor(view) {
        return view.widget.onTop || view.raised ? this._topLayer : this._layer;
    }

    _restack(view) {
        const {frame} = view;
        const layer = this._layerFor(view);
        if (frame.get_parent() === layer)
            return;
        const move = () => {
            frame.get_parent()?.remove_child(frame);
            layer.add_child(frame);
        };
        // One holding the keyboard lets it go meanwhile.
        if (view.content.whileMoved)
            view.content.whileMoved(move);
        else
            move();
    }

    // The camera to it, at full size, as Alt and a click do for a window.
    _centre(view) {
        if (view.widget.pinned || !this._settings.get_boolean('click-center'))
            return;
        const area = this._canvas.areaFor(this._canvas.currentMonitor);
        this._motion.flyTo(Geo.cameraForWindow(this._worldRect(view), area), area);
    }

    // The ring, just above the focused widget, as wide at every zoom.
    _placeRing() {
        const view = this._focused;
        const ring = this._ring;
        const on = !!view && this._views.includes(view) && view.frame.visible &&
            this._settings.get_boolean('focus-ring') && !Main.sessionMode.isLocked;
        if (!on) {
            ring.visible = false;
            return;
        }
        const {frame} = view;
        const parent = frame.get_parent();
        if (ring.get_parent() !== parent) {
            ring.get_parent()?.remove_child(ring);
            parent.add_child(ring);
        }
        if (ring.get_previous_sibling() !== frame)
            parent.set_child_above_sibling(ring, frame);
        const width = this._settings.get_int('focus-ring-width');
        const rgb = parseColor(colourOf(this._settings, 'focus-ring-color'))
            .map(v => Math.round(v * 255));
        const alpha = this._settings.get_int('focus-ring-opacity') / 100;
        const scale = frame.scale_x;
        // Round as the widget is.
        const radius = Math.round(frame.get_theme_node().get_border_radius(St.Corner.TOPLEFT) * scale);
        ring.style = `border: ${width}px solid rgba(${rgb.join(', ')}, ${alpha}); ` +
            `border-radius: ${radius + width}px;`;
        ring.set_position(Math.round(frame.x) - width, Math.round(frame.y) - width);
        ring.set_size(Math.round(frame.width * scale) + 2 * width,
            Math.round(frame.height * scale) + 2 * width);
        ring.visible = true;
    }

    // ---- the bar ----------------------------------------------------------

    // While a note is written in, it has every press and the pointer, so
    // the widgets know only where the pointer is.
    _pointerOver(view) {
        const [x, y] = global.get_pointer();
        const [fx, fy] = view.frame.get_transformed_position();
        const [fw, fh] = view.frame.get_transformed_size();
        return x >= fx && x < fx + fw && y >= fy && y < fy + fh;
    }

    _showBars() {
        this._views.forEach(view => this._showBar(view));
    }

    _showBar(view) {
        const shown = view.frame.hover || this._drag?.view === view || !!view.content.writing ||
            (Main.modalCount > 0 && this._pointerOver(view));
        if (view.barShown === shown)
            return;
        view.barShown = shown;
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
        if (this._focused)
            this._placeRing();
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
        const {widget} = view;
        widget.onTop = !widget.onTop;
        this._restack(view);
        this._placeRing();
        this._paint(view);
        this._save();
    }

    // A note goes through the theme's hues.
    _nextColour(view) {
        view.note.colour = `theme:${(noteHue(view.note) + 1) % HUES}`;
        this._paint(view);
        this._notes.changed(view.note);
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
            this._layerFor(view).visible));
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
        // After the notes' widgets, which tell it what they last wrote.
        this._notes.destroy();
        this._notes = null;
        if (this._restackId)
            GLib.source_remove(this._restackId);
        this._restackId = 0;
        this._ring.destroy();
        this._ring = this._focused = null;
        this._topLayer.destroy();
        this._topLayer = null;
        this._layer.visible = true;
        this._layer = null;
    }
}
