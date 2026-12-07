// The notes widget: every note, latest changed first, each a card of its
// colour with its date and first lines. A card brings its note onto the
// canvas, or into view if it is there; the + in its bar makes a new one; the
// bin on a card deletes it, once pressed again. Closing this list, or a
// note's own widget, keeps every note (noteStore.js).
import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {parseColor} from '../color.js';
import {nameOnHover} from './buttonName.js';
import {noteColours} from './note.js';
import {preview} from './notesData.js';
import {keepGrab, LOST} from './keepGrab.js';

// How long a bin pressed once waits for the second press.
const CONFIRM_MS = 4000;

function shownDate(ms) {
    const date = GLib.DateTime.new_from_unix_local(Math.floor(ms / 1000));
    const now = GLib.DateTime.new_now_local();
    const today = date.get_year() === now.get_year() && date.get_day_of_year() === now.get_day_of_year();
    return date.format(today ? '%H:%M' : '%Y-%m-%d') ?? '';
}

function seeThrough(hex, alpha) {
    const rgb = parseColor(hex).map(v => Math.round(v * 255)).join(', ');
    return `rgba(${rgb}, ${alpha})`;
}

export class NotesList {
    // context.notes: {store, open(id), create(), remove(id), isOpen(id)}.
    constructor(widget, context) {
        this._widget = widget;
        this._context = context;
        this._notes = context.notes;
        this._grab = null;
        this._captureId = 0;
        this._fillLater = 0;
        this._confirm = null;
        this._confirmId = 0;
        // Only by its bar: its cards take their own clicks.
        this.movable = false;

        this.actor = new St.BoxLayout({
            style_class: 'gnome-canvas-widget-body gnome-canvas-clipboard gnome-canvas-notes',
            orientation: Clutter.Orientation.VERTICAL, reactive: true,
        });
        this._search = new St.Entry({
            style_class: 'gnome-canvas-clipboard-search', hint_text: 'Search notes',
            x_expand: true, can_focus: true,
            primary_icon: context.icon('lemnis-search'),
        });
        this._search.clutter_text.connect('text-changed', () => this._fill());
        this._search.clutter_text.connect('activate', () => {
            const first = this._notes.store.list(this._search.text ?? '')[0];
            this._endSearch();
            if (first)
                this._notes.open(first.id);
        });
        this.actor.add_child(this._search);
        this._cards = new St.BoxLayout({orientation: Clutter.Orientation.VERTICAL, x_expand: true,
            style_class: 'gnome-canvas-notes-cards'});
        this._scroll = new St.ScrollView({
            style_class: 'gnome-canvas-clipboard-scroll',
            hscrollbar_policy: St.PolicyType.NEVER,
            vscrollbar_policy: St.PolicyType.AUTOMATIC,
            overlay_scrollbars: true, x_expand: true, y_expand: true,
            child: this._cards,
        });
        const adjustment = this._scroll.vadjustment;
        this._scroll.gnomeCanvasScrolls = () => adjustment.upper > adjustment.page_size + 1;
        this.actor.add_child(this._scroll);

        context.button('lemnis-add', 'New note', () => this._notes.create());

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
        this._unlisten = this._notes.store.listen(() => this._fillSoon());
        this._fill();
    }

    // ---- the cards ------------------------------------------------------

    _fillSoon() {
        if (this._fillLater)
            return;
        this._fillLater = global.compositor.get_laters().add(Meta.LaterType.BEFORE_REDRAW, () => {
            this._fillLater = 0;
            this._fill();
            return GLib.SOURCE_REMOVE;
        });
    }

    _fill() {
        if (!this._cards)
            return;
        this._cards.destroy_all_children();
        const store = this._notes.store;
        if (!store.ready) {
            this._empty('Reading the notes…');
            return;
        }
        const words = (this._search.text ?? '').trim();
        const shown = store.list(words);
        if (!shown.length) {
            this._empty(words ? 'No note has those words' : 'No notes yet: + makes one');
            return;
        }
        for (const note of shown)
            this._cards.add_child(this._card(note));
    }

    _empty(text) {
        this._cards.add_child(new St.Label({
            style_class: 'gnome-canvas-dim gnome-canvas-clipboard-empty', text,
        }));
    }

    _card(note) {
        const {sheet, ink, weak} = noteColours(note, this._context.theme());
        const card = new St.Button({
            style_class: 'gnome-canvas-notes-card', can_focus: false, x_expand: true,
            accessible_name: 'Open note',
            style: `background-color: ${seeThrough(sheet, 0.95)}; color: ${ink};`,
        });
        if (this._notes.isOpen(note.id))
            card.add_style_pseudo_class('checked');
        const column = new St.BoxLayout({orientation: Clutter.Orientation.VERTICAL, x_expand: true});
        const head = new St.BoxLayout({style_class: 'gnome-canvas-notes-head'});
        head.add_child(new St.Label({
            style_class: 'gnome-canvas-notes-date', text: shownDate(note.updated),
            x_expand: true, x_align: Clutter.ActorAlign.END, y_align: Clutter.ActorAlign.CENTER,
            style: `color: ${weak};`,
        }));
        const bin = new St.Button({
            style_class: 'gnome-canvas-notes-delete', can_focus: false,
            accessible_name: 'Delete note',
            child: this._context.icon('lemnis-delete'),
        });
        bin.connect('clicked', () => this._delete(note, bin));
        nameOnHover(bin);
        // Asking still, after the cards were drawn again.
        if (this._confirm === note.id)
            this._asking(bin);
        head.add_child(bin);
        column.add_child(head);
        const text = note.text.trim() ? preview(note.text) : 'Empty note';
        const label = new St.Label({
            style_class: 'gnome-canvas-notes-text', text, x_expand: true,
            x_align: Clutter.ActorAlign.START,
            style: note.text.trim() ? null : `color: ${weak};`,
        });
        label.clutter_text.set({line_wrap: true, ellipsize: 3});
        label.clutter_text.line_wrap_mode = 2; // Pango.WrapMode.WORD_CHAR
        column.add_child(label);
        card.set_child(column);
        card.connect('clicked', () => this._notes.open(note.id));
        return card;
    }

    // Pressed once, the bin asks; pressed again in time, the note goes.
    _delete(note, bin) {
        if (this._confirm === note.id) {
            this._stopConfirm();
            this._notes.remove(note.id);
            return;
        }
        this._stopConfirm();
        this._confirm = note.id;
        this._asking(bin);
        this._confirmId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, CONFIRM_MS, () => {
            this._confirmId = 0;
            this._confirm = null;
            this._fill();
            return GLib.SOURCE_REMOVE;
        });
    }

    _asking(bin) {
        bin.add_style_class_name('gnome-canvas-notes-confirm');
        bin.set_child(new St.Label({text: 'Delete', y_align: Clutter.ActorAlign.CENTER}));
        bin.accessible_name = 'Press again to delete';
    }

    _stopConfirm() {
        if (this._confirmId)
            GLib.source_remove(this._confirmId);
        this._confirmId = 0;
        this._confirm = null;
    }

    paint() {
        this._fillSoon();
    }

    // ---- searching ------------------------------------------------------

    _beginSearch() {
        if (this._grab || Main.sessionMode.isLocked || Main.overview.visible)
            return;
        try {
            this._grab = Main.pushModal(this.actor, {actionMode: Shell.ActionMode.POPUP});
        } catch (e) {
            console.error(e, 'gnome-canvas: the notes could not take the keyboard');
            this._grab = null;
            return;
        }
        this._search.grab_key_focus();
        this._captureId = this.actor.connect('captured-event', (_a, event) => {
            const type = event.type();
            if (type === Clutter.EventType.MOTION)
                this._context.pointerMoved?.();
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

    destroy() {
        this._endSearch();
        this._stopConfirm();
        this._unlisten?.();
        this._unlisten = null;
        if (this._fillLater)
            global.compositor.get_laters().remove(this._fillLater);
        this._fillLater = 0;
        Main.overview.disconnectObject(this);
        Main.sessionMode.disconnectObject(this);
        this._cards = null;
    }
}
