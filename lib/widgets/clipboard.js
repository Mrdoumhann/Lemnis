// The clipboard widget: what was copied lately, texts and pictures, newest
// first. A click copies it again; a star keeps it at the top and through
// "Clear"; words in the search field find it. The pause button in its bar stops
// it keeping what is copied. What a password manager copies is never kept
// (it says so with the x-kde-passwordManagerHint type).
//
// Kept in ~/.local/share/gnome-canvas/clipboard, for this user only: the list
// in history.json, each picture as <id>.png. Removing the widget erases them.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {showToast} from '../toast.js';
import {addEntry, clearHistory, cleanHistory, expireHistory, filterHistory, MAX_IMAGE_BYTES, MAX_TEXT,
    ordered, preview} from './clipHistory.js';
import {readPicture} from './images.js';
import {pictureSize} from './pictureSize.js';
import {dataFolder, removeFolder} from './stores.js';
import {nameOnHover} from './buttonName.js';
import {keepGrab, LOST} from './keepGrab.js';

const CLIPBOARD = St.ClipboardType.CLIPBOARD;
const SECRET = 'x-kde-passwordManagerHint';
const TEXT_TYPES = ['text/plain;charset=utf-8', 'UTF8_STRING', 'text/plain', 'STRING', 'TEXT'];
const PNG = 'image/png';
// A picture with more pixels than this is not kept: a small PNG can hold one
// too big to open.
const MAX_PIXELS = 100e6;

// Whether a PNG says, in its header, that it is a size that can be opened.
function pngFits(bytes) {
    const size = pictureSize(bytes.toArray().subarray(0, 64));
    return !!size && size.width * size.height <= MAX_PIXELS;
}
// Copies come in bursts (a type at a time): read once they have settled.
const READ_MS = 150;
const SAVE_MS = 400;
// How often unstarred entries past their day are looked for.
const EXPIRE_S = 600;
const THUMB = 256;
const THUMB_HEIGHT = 96;
const SHOWN = 200;

const folder = () => dataFolder('clipboard');

export class Clipboard {
    constructor(widget, context) {
        this._widget = widget;
        this._context = context;
        this._list = [];
        this._thumbs = new Map();
        this._cancellable = new Gio.Cancellable();
        this._grab = null;
        this._readId = this._saveId = 0;
        this._loaded = false;
        // Only by its bar: its rows take their own clicks.
        this.movable = false;

        this.actor = new St.BoxLayout({
            style_class: 'gnome-canvas-widget-body gnome-canvas-clipboard',
            orientation: Clutter.Orientation.VERTICAL, reactive: true,
        });
        const top = new St.BoxLayout({style_class: 'gnome-canvas-clipboard-top'});
        this._search = new St.Entry({
            style_class: 'gnome-canvas-clipboard-search', hint_text: 'Search',
            x_expand: true, can_focus: true,
            primary_icon: context.icon('lemnis-search'),
        });
        this._search.clutter_text.connect('text-changed', () => this._fill());
        this._search.clutter_text.connect('activate', () => {
            const first = this._shown()[0];
            this._endSearch();
            if (first)
                this._copy(first);
        });
        top.add_child(this._search);
        const clear = new St.Button({
            style_class: 'gnome-canvas-clipboard-clear', can_focus: false,
            accessible_name: 'Clear all but the starred',
            child: context.icon('lemnis-clear'),
        });
        clear.connect('clicked', () => this._clear());
        nameOnHover(clear);
        top.add_child(clear);
        this.actor.add_child(top);
        this._note = new St.Label({style_class: 'gnome-canvas-dim gnome-canvas-clipboard-note',
            text: 'Paused: what is copied is not kept', visible: false});
        this.actor.add_child(this._note);

        this._rows = new St.BoxLayout({orientation: Clutter.Orientation.VERTICAL, x_expand: true,
            style_class: 'gnome-canvas-clipboard-rows'});
        this._scroll = new St.ScrollView({
            style_class: 'gnome-canvas-clipboard-scroll',
            hscrollbar_policy: St.PolicyType.NEVER,
            vscrollbar_policy: St.PolicyType.AUTOMATIC,
            overlay_scrollbars: true, x_expand: true, y_expand: true,
            child: this._rows,
        });
        const adjustment = this._scroll.vadjustment;
        this._scroll.gnomeCanvasScrolls = () => adjustment.upper > adjustment.page_size + 1;
        this.actor.add_child(this._scroll);

        this._pause = context.button('lemnis-pause', 'Pause',
            () => this._togglePause());

        // A press on the search field starts typing; one anywhere else, or
        // Escape, stops it.
        this.actor.connect('captured-event', (_a, event) => {
            if (event.type() !== Clutter.EventType.BUTTON_PRESS ||
                event.get_button() !== Clutter.BUTTON_PRIMARY || this._grab)
                return Clutter.EVENT_PROPAGATE;
            if (this._search.contains(global.stage.get_event_actor(event)))
                this._beginSearch();
            return Clutter.EVENT_PROPAGATE;
        });
        Main.overview.connectObject('showing', () => this._endSearch(), this);
        Main.sessionMode.connectObject('updated', () => {
            if (Main.sessionMode.isLocked)
                this._endSearch();
        }, this);

        global.display.get_selection().connectObject('owner-changed', (_s, type) => {
            if (type === Meta.SelectionType.SELECTION_CLIPBOARD)
                this._readSoon();
        }, this);
        this._showPause();
        this._fill();
        this._load();
    }

    // ---- what is kept ---------------------------------------------------

    _path(name) {
        return GLib.build_filenamev([folder(), name]);
    }

    _load() {
        const file = Gio.File.new_for_path(this._path('history.json'));
        file.load_contents_async(this._cancellable, (_f, result) => {
            let list = [];
            try {
                const [, bytes] = file.load_contents_finish(result);
                list = cleanHistory(JSON.parse(new TextDecoder().decode(bytes)));
            } catch (e) {
                if (e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED))
                    return;
                // None yet, or broken: a new one.
            }
            this._loaded = true;
            // What was copied while it loaded comes first.
            const copied = this._list;
            this._list = list;
            for (const entry of [...copied].reverse())
                this._add(entry, false);
            this._expire();
            this._fill();
        });
        // Unstarred ones go a day after they were copied, seen or not.
        this._expireId = GLib.timeout_add_seconds(GLib.PRIORITY_LOW, EXPIRE_S, () => {
            this._expire();
            return GLib.SOURCE_CONTINUE;
        });
    }

    _expire() {
        if (!this._loaded)
            return;
        const {list, dropped} = expireHistory(this._list, Date.now());
        if (!dropped.length)
            return;
        this._list = list;
        this._dropFiles(dropped);
        this._fill();
        this._saveSoon();
    }

    _saveSoon() {
        if (this._saveId)
            return;
        this._saveId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, SAVE_MS, () => {
            this._saveId = 0;
            this._save();
            return GLib.SOURCE_REMOVE;
        });
    }

    _save() {
        if (!this._loaded)
            return;
        if (GLib.mkdir_with_parents(folder(), 0o700) !== 0)
            return;
        const bytes = new TextEncoder().encode(JSON.stringify(this._list));
        Gio.File.new_for_path(this._path('history.json')).replace_contents_bytes_async(
            new GLib.Bytes(bytes), null, false, Gio.FileCreateFlags.PRIVATE, this._cancellable,
            (file, result) => {
                try {
                    file.replace_contents_finish(result);
                } catch (e) {
                    if (!e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED))
                        console.warn(`gnome-canvas: the clipboard list was not saved: ${e.message}`);
                }
            });
    }

    _dropFiles(entries) {
        for (const entry of entries) {
            this._thumbs.delete(entry.id);
            if (entry.kind === 'image') {
                Gio.File.new_for_path(this._path(`${entry.id}.png`))
                    .delete_async(GLib.PRIORITY_DEFAULT, null, (file, result) => {
                        try {
                            file.delete_finish(result);
                        } catch {
                            // Gone already.
                        }
                    });
            }
        }
    }

    _add(entry, save = true) {
        const {list, dropped} = addEntry(this._list, entry);
        // The same picture again: its file is the one kept already.
        if (entry.kind === 'image' && !list.includes(entry))
            this._dropFiles([entry]);
        this._list = list;
        this._dropFiles(dropped);
        if (save) {
            this._fill();
            this._saveSoon();
        }
    }

    // ---- reading what is copied ------------------------------------------

    _readSoon() {
        if (this._widget.paused)
            return;
        if (this._readId)
            GLib.source_remove(this._readId);
        this._readId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, READ_MS, () => {
            this._readId = 0;
            this._read();
            return GLib.SOURCE_REMOVE;
        });
    }

    _read() {
        const types = global.display.get_selection()
            .get_mimetypes(Meta.SelectionType.SELECTION_CLIPBOARD);
        if (!types.length || types.includes(SECRET) || this._widget.paused)
            return;
        const text = TEXT_TYPES.find(t => types.includes(t)) ??
            types.find(t => t.startsWith('text/plain'));
        if (text) {
            // A character is at most four bytes in UTF-8.
            this._take(text, MAX_TEXT * 4, bytes => {
                try {
                    this._keepText(new TextDecoder('utf-8', {fatal: true}).decode(bytes.toArray()));
                } catch {
                    // Not text after all.
                }
            });
        } else if (types.includes(PNG)) {
            this._take(PNG, MAX_IMAGE_BYTES, bytes => this._keepImage(bytes));
        }
    }

    // What is copied, read only up to a size: one byte more than that says it
    // is too big, and no more of it is read into the Shell.
    _take(type, most, keep) {
        const out = Gio.MemoryOutputStream.new_resizable();
        global.display.get_selection().transfer_async(Meta.SelectionType.SELECTION_CLIPBOARD,
            type, most + 1, out, this._cancellable, (selection, result) => {
                try {
                    selection.transfer_finish(result);
                    out.close(null);
                } catch {
                    return;
                }
                const bytes = out.steal_as_bytes();
                if (!this._gone && bytes.get_size() <= most)
                    keep(bytes);
            });
    }

    _entry(kind, hash) {
        return {id: `${kind}-${GLib.uuid_string_random().slice(0, 13)}`, kind, hash,
            pinned: false, time: Date.now()};
    }

    _keepText(text) {
        if (this._gone || !text || !text.trim() || text.length > MAX_TEXT)
            return;
        const hash = GLib.compute_checksum_for_string(GLib.ChecksumType.SHA256, text, -1);
        this._add({...this._entry('text', hash), text});
    }

    _keepImage(bytes) {
        const size = bytes?.get_size() ?? 0;
        if (this._gone || !size || size > MAX_IMAGE_BYTES || !pngFits(bytes))
            return;
        const hash = GLib.compute_checksum_for_bytes(GLib.ChecksumType.SHA256, bytes);
        const known = this._list.find(e => e.kind === 'image' && e.hash === hash);
        if (known) {
            this._add({...known, time: Date.now()});
            return;
        }
        if (GLib.mkdir_with_parents(folder(), 0o700) !== 0)
            return;
        const entry = this._entry('image', hash);
        Gio.File.new_for_path(this._path(`${entry.id}.png`)).replace_contents_bytes_async(
            bytes, null, false, Gio.FileCreateFlags.PRIVATE, this._cancellable,
            (file, result) => {
                try {
                    file.replace_contents_finish(result);
                } catch {
                    return;
                }
                if (!this._gone)
                    this._add(entry);
            });
    }

    // ---- copying again --------------------------------------------------

    _copy(entry) {
        const clipboard = St.Clipboard.get_default();
        if (entry.kind === 'text') {
            clipboard.set_text(CLIPBOARD, entry.text);
            showToast('Copied');
            return;
        }
        const file = Gio.File.new_for_path(this._path(`${entry.id}.png`));
        file.load_contents_async(this._cancellable, (_f, result) => {
            try {
                const [, bytes] = file.load_contents_finish(result);
                clipboard.set_content(CLIPBOARD, PNG, new GLib.Bytes(bytes));
                showToast('Copied');
            } catch (e) {
                if (!e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED))
                    showToast('That picture is gone');
            }
        });
    }

    _star(entry) {
        entry.pinned = !entry.pinned;
        this._fill();
        this._saveSoon();
    }

    _remove(entry) {
        this._list = this._list.filter(e => e !== entry);
        this._dropFiles([entry]);
        this._fill();
        this._saveSoon();
    }

    _clear() {
        const {list, dropped} = clearHistory(this._list);
        this._list = list;
        this._dropFiles(dropped);
        this._fill();
        this._saveSoon();
    }

    _togglePause() {
        this._widget.paused = !this._widget.paused;
        this._showPause();
        this._context.save();
    }

    _showPause() {
        const paused = this._widget.paused;
        this._note.visible = paused;
        this._pause.accessible_name = paused ? 'Keep what is copied' : 'Pause';
        if (paused)
            this._pause.add_style_pseudo_class('checked');
        else
            this._pause.remove_style_pseudo_class('checked');
    }

    // ---- the list ---------------------------------------------------------

    _shown() {
        return ordered(filterHistory(this._list, this._search.text ?? '')).slice(0, SHOWN);
    }

    _fill() {
        if (this._gone)
            return;
        this._rows.destroy_all_children();
        const shown = this._shown();
        if (!shown.length) {
            const words = (this._search.text ?? '').trim();
            this._rows.add_child(new St.Label({
                style_class: 'gnome-canvas-dim gnome-canvas-clipboard-empty',
                text: words ? 'Nothing copied has those words'
                    : 'What you copy shows here',
            }));
            return;
        }
        for (const entry of shown)
            this._rows.add_child(this._row(entry));
    }

    _row(entry) {
        const row = new St.BoxLayout({style_class: 'gnome-canvas-clipboard-row'});
        if (entry.pinned)
            row.add_style_class_name('gnome-canvas-clipboard-starred');
        const copy = new St.Button({
            style_class: 'gnome-canvas-clipboard-item', can_focus: false, x_expand: true,
            accessible_name: 'Copy again',
        });
        if (entry.kind === 'text') {
            const label = new St.Label({text: preview(entry.text), x_expand: true,
                x_align: Clutter.ActorAlign.START});
            label.clutter_text.set({line_wrap: true, ellipsize: 3});
            label.clutter_text.line_wrap_mode = 2; // Pango.WrapMode.WORD_CHAR
            copy.set_child(label);
        } else {
            copy.set_child(this._picture(entry));
        }
        copy.connect('clicked', () => this._copy(entry));
        row.add_child(copy);
        const side = new St.BoxLayout({orientation: Clutter.Orientation.VERTICAL,
            style_class: 'gnome-canvas-clipboard-side'});
        const small = (icon, name, action) => {
            const b = new St.Button({style_class: 'gnome-canvas-clipboard-small',
                can_focus: false, accessible_name: name, child: new St.Icon({icon_name: icon})});
            b.connect('clicked', action);
            nameOnHover(b);
            side.add_child(b);
            return b;
        };
        small(entry.pinned ? 'starred-symbolic' : 'non-starred-symbolic',
            entry.pinned ? 'Unstar' : 'Star', () => this._star(entry));
        small('window-close-symbolic', 'Remove', () => this._remove(entry));
        row.add_child(side);
        return row;
    }

    // A picture's small copy, read once.
    _picture(entry) {
        const box = new St.Widget({style_class: 'gnome-canvas-clipboard-picture',
            height: THUMB_HEIGHT, width: THUMB_HEIGHT, x_align: Clutter.ActorAlign.START});
        const show = read => {
            if (!read || box.is_finalized?.())
                return;
            box.content = read.content;
            box.content_gravity = Clutter.ContentGravity.RESIZE_ASPECT;
            const width = Math.round(THUMB_HEIGHT * Math.min(read.width / read.height, 2.5));
            box.width = Math.max(24, width);
        };
        let thumb = this._thumbs.get(entry.id);
        if (!thumb) {
            thumb = readPicture(this._path(`${entry.id}.png`), THUMB, this._cancellable);
            this._thumbs.set(entry.id, thumb);
        }
        let alive = true;
        box.connect('destroy', () => {
            alive = false;
        });
        thumb.then(read => alive && !this._gone && show(read));
        return box;
    }

    // ---- searching ---------------------------------------------------------

    _beginSearch() {
        if (this._grab || Main.sessionMode.isLocked || Main.overview.visible)
            return;
        try {
            this._grab = Main.pushModal(this.actor, {actionMode: Shell.ActionMode.POPUP});
        } catch (e) {
            console.error(e, 'gnome-canvas: the clipboard could not take the keyboard');
            this._grab = null;
            return;
        }
        this._search.grab_key_focus();
        this._captureId = this.actor.connect('captured-event', (_a, event) => {
            const type = event.type();
            if (type === Clutter.EventType.KEY_PRESS &&
                event.get_key_symbol() === Clutter.KEY_Escape) {
                this._search.text = '';
                this._endSearch();
                return Clutter.EVENT_STOP;
            }
            if (type === Clutter.EventType.BUTTON_PRESS && !this._inside(event)) {
                this._endSearch();
                return Clutter.EVENT_STOP;
            }
            return Clutter.EVENT_PROPAGATE;
        });
    }

    _inside(event) {
        const [x, y] = event.get_coords();
        const [ax, ay] = this.actor.get_transformed_position();
        const [w, h] = this.actor.get_transformed_size();
        return x >= ax && x < ax + w && y >= ay && y < ay + h;
    }

    // Moved between layers while it holds the keyboard.
    whileMoved(move) {
        keepGrab(this, this._search, move);
    }

    grabLost() {
        this._endSearch();
    }

    _endSearch() {
        if (!this._grab)
            return;
        const grab = this._grab;
        this._grab = null;
        if (this._captureId)
            this.actor.disconnect(this._captureId);
        this._captureId = 0;
        global.stage.set_key_focus(null);
        if (grab !== LOST)
            Main.popModal(grab);
    }

    // The widget is removed: what it kept goes with it. Nothing more is
    // written: what is being written now is stopped first.
    forget() {
        this._list = [];
        this._loaded = false;
        this._gone = true;
        this._cancellable.cancel();
        return forgetClipboard();
    }

    destroy() {
        this._gone = true;
        if (this._expireId)
            GLib.source_remove(this._expireId);
        this._expireId = 0;
        this._endSearch();
        this._cancellable.cancel();
        if (this._readId)
            GLib.source_remove(this._readId);
        if (this._saveId) {
            GLib.source_remove(this._saveId);
            this._save();
        }
        this._readId = this._saveId = 0;
        global.display.get_selection().disconnectObject(this);
        Main.overview.disconnectObject(this);
        Main.sessionMode.disconnectObject(this);
        this._thumbs.clear();
    }
}

// What the clipboard widget kept, gone: when it is removed, here or by a
// change to the settings.
export function forgetClipboard() {
    return removeFolder(folder());
}
