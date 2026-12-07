// A note: a coloured sheet to write on. A click on it starts writing; Escape,
// or a click anywhere else, stops. While writing it has the keyboard: the
// window that had it gets it back afterwards, and a bar at its bottom makes
// what is chosen bold, italic, struck out or a heading, or the text bigger.
// A right click opens a menu to undo, cut, copy and paste, and to make the
// lines chosen a list; the keys for those work while writing. See
// noteText.js for how lists and the look are kept.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Pango from 'gi://Pango';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import {parseColor} from '../color.js';
import {mix} from '../themes.js';
import {nameOnHover} from './buttonName.js';
import {showToast} from '../toast.js';
import {MAX_TEXT} from './data.js';
import * as NoteText from './noteText.js';
import {keepGrab, LOST} from './keepGrab.js';

const SLOT = /^theme:([0-5])$/;
export const HUES = 6;

// Which of the theme's hues a note has: "theme:N".
export function noteHue({colour}) {
    return Number(SLOT.exec(colour)?.[1] ?? 3);
}

// A note's colours, from the theme: its cards' colour tinted with one of its
// hues, and its text, so that it is readable in every theme.
export function noteColours(widget, theme) {
    const hue = theme.series[noteHue(widget)];
    return {
        sheet: mix(theme.popup, hue, 0.24),
        bar: mix(theme.popup, hue, 0.4),
        ink: theme.text,
        weak: theme.textWeak,
        hue,
    };
}

// As see-through as every widget's body and bar (themeCss.js).
const BODY_ALPHA = 0.86;
const BAR_ALPHA = 0.92;

function seeThrough(hex, alpha) {
    const rgb = parseColor(hex).map(v => Math.round(v * 255)).join(', ');
    return `rgba(${rgb}, ${alpha})`;
}

export class Note {
    constructor(widget, context) {
        this._widget = widget;
        this._context = context;
        this._grab = null;
        // Only by its bar: a press on the sheet is for writing.
        this.movable = false;
        this.actor = new St.Widget({
            style_class: 'gnome-canvas-widget-body gnome-canvas-note',
            layout_manager: new Clutter.BinLayout(),
            reactive: true,
        });
        this._entry = new St.Entry({
            style_class: 'gnome-canvas-note-text',
            text: widget.text,
            hint_text: 'Click to write',
            // At the top, as tall as what is written: a press below it is the
            // note's, and starts writing all the same.
            x_expand: true, y_expand: true,
            y_align: Clutter.ActorAlign.START,
            can_focus: true,
        });
        const text = this._text = this._entry.clutter_text;
        text.set({single_line_mode: false, activatable: false, line_wrap: true,
            editable: false, cursor_visible: false, max_length: MAX_TEXT});
        text.line_wrap_mode = 2; // Pango.WrapMode.WORD_CHAR
        // Bold and the rest: [start, end, kind], kept beside the text.
        this._spans = NoteText.cleanSpans(widget.spans, widget.text.length);
        // How what is typed next looks, chosen with nothing chosen: {kind: on}.
        this._pending = {};
        this._pendingAt = -1;
        // A long text stays inside and scrolls.
        const page = new St.BoxLayout({orientation: Clutter.Orientation.VERTICAL, x_expand: true});
        page.add_child(this._entry);
        this._scroll = new St.ScrollView({
            style_class: 'gnome-canvas-note-scroll',
            hscrollbar_policy: St.PolicyType.NEVER,
            vscrollbar_policy: St.PolicyType.AUTOMATIC,
            overlay_scrollbars: true,
            x_expand: true, y_expand: true,
            child: page,
        });
        // The wheel scrolls it, not the canvas, when there is more to see.
        const adjustment = this._scroll.vadjustment;
        this._scroll.gnomeCanvasScrolls = () => adjustment.upper > adjustment.page_size + 1;
        const column = new St.BoxLayout({orientation: Clutter.Orientation.VERTICAL,
            x_expand: true, y_expand: true});
        column.add_child(new St.Bin({style_class: 'gnome-canvas-note-page',
            x_expand: true, y_expand: true, child: this._scroll}));
        column.add_child(this._makeTools());
        this.actor.add_child(column);
        this._history = new NoteText.History(widget.text, this._spans);
        text.connect('cursor-changed', () => {
            this._showCursorSoon();
            // The cursor moves before what is typed comes: whether it went
            // elsewhere is seen once it is in.
            this._settleSoon();
        });
        // The spans follow what is put in and taken out.
        this._shadow = widget.text;
        const buffer = text.get_buffer();
        buffer.connect('inserted-text', (_b, position, chars) => this._inserted(position, chars));
        buffer.connect('deleted-text', (_b, position, count) => this._deleted(position, count));
        // Kept once the spans have followed: the text tells first.
        text.connect('text-changed', () => {
            this._widget.text = text.get_text();
            this._settleSoon();
        });
        // The entry sets the text's look again when its style changes.
        this._entry.connect_after('style-changed', () => this._restyle());
        // After the entry's own keys (cut, copy, paste).
        text.connect('key-press-event', (_t, event) => this._onKey(event));
        // A press anywhere on it starts writing, the cursor where it was
        // pressed. Seen on the way down: the text takes the press for itself.
        this.actor.connect('captured-event', (_a, event) => {
            if (event.type() !== Clutter.EventType.BUTTON_PRESS)
                return Clutter.EVENT_PROPAGATE;
            // While writing it has every press: one that is not on it stops
            // writing, and still does what it was for.
            if (this._grab && !this._holds(event)) {
                this._pressElsewhere(event);
                return Clutter.EVENT_STOP;
            }
            const button = event.get_button();
            // A box at a line's start is ticked, written in or not; a link
            // opens with Ctrl held.
            if (button === Clutter.BUTTON_PRIMARY && this._clickText(event))
                return Clutter.EVENT_STOP;
            if (button === Clutter.BUTTON_PRIMARY)
                return this.pressAt(event);
            // Its own menu, not the canvas's.
            if (button === Clutter.BUTTON_SECONDARY) {
                this._openMenu(...event.get_coords());
                return Clutter.EVENT_STOP;
            }
            return Clutter.EVENT_PROPAGATE;
        });
        Main.overview.connectObject('showing', () => this._end(), this);
        Main.sessionMode.connectObject('updated', () => {
            if (Main.sessionMode.isLocked)
                this._end();
        }, this);
        this.paint();
    }

    // The bar at its bottom while writing: how what is chosen looks.
    _makeTools() {
        this._tools = new St.BoxLayout({style_class: 'gnome-canvas-widget-bar gnome-canvas-note-tools',
            x_expand: true, visible: false, reactive: true});
        this._toolButtons = {};
        const icon = name => name.startsWith('lemnis-')
            ? new St.Icon({gicon: Gio.FileIcon.new(Gio.File.new_for_path(
                `${this._context.path}/icons/${name}-symbolic.svg`))})
            : new St.Icon({icon_name: `${name}-symbolic`});
        for (const [name, label, action] of [
            ['format-text-bold', 'Bold (Ctrl+B)', 'bold'],
            ['format-text-italic', 'Italic (Ctrl+I)', 'italic'],
            ['format-text-strikethrough', 'Strikethrough (Ctrl+Shift+X)', 'strike'],
            ['lemnis-heading', 'Heading', 'heading'],
            ['lemnis-text-smaller', 'Smaller text (Ctrl+−)', 'smaller'],
            ['lemnis-text-larger', 'Larger text (Ctrl++)', 'larger'],
        ]) {
            const button = new St.Button({style_class: 'gnome-canvas-widget-button',
                child: icon(name), accessible_name: label, can_focus: false});
            button.connect('clicked', () => this._format(action));
            nameOnHover(button);
            this._tools.add_child(button);
            this._toolButtons[action] = button;
        }
        return this._tools;
    }

    // Lit up: what is chosen, or what is typed next, looks so.
    _syncTools() {
        if (!this._grab)
            return;
        const {text, from, to} = this._state();
        for (const kind of NoteText.KINDS) {
            const [a, b] = kind === 'heading' ? this._lines(text, from, to) : [from, to];
            const on = this._looks(kind, a, b);
            const button = this._toolButtons[kind];
            if (on)
                button.add_style_pseudo_class('checked');
            else
                button.remove_style_pseudo_class('checked');
        }
    }

    // Whole lines, for a heading; none when the line is empty.
    _lines(text, from, to) {
        const {first, last} = NoteText.lineRange(text, from, to);
        return first === last ? [from, from] : [first, last];
    }

    _looks(kind, from, to) {
        if (from === to && this._pendingAt === from && kind in this._pending)
            return this._pending[kind];
        // An empty line is a heading when what is typed on it will be.
        return NoteText.hasKind(this._spans, from, to, kind);
    }

    _inserted(position, chars) {
        const text = this._text.get_text();
        this._shadow = text;
        if (this._restoring)
            return;
        const at = NoteText.fromChars(text, position);
        // A new line starts plain.
        if (chars.includes('\n'))
            this._pending = {};
        const pending = this._pendingAt === at ? this._pending : {};
        this._spans = NoteText.spansInserted(this._spans, at, chars,
            kind => pending[kind] ?? true);
        for (const [kind, on] of Object.entries(pending)) {
            this._spans = on
                ? NoteText.spansWith(this._spans, at, at + chars.length, kind)
                : NoteText.spansWithout(this._spans, at, at + chars.length, kind);
        }
        if (this._pendingAt === at)
            this._pendingAt = at + chars.length;
        // Typed at the end, Clutter can leave what was typed chosen, for the
        // next letter to replace: nothing typed stays chosen.
        if (!this._applying) {
            const t = this._text;
            if (t.selection_bound !== t.cursor_position) {
                const end = NoteText.toChars(text, text.length);
                const cursor = t.cursor_position < 0 ? end : t.cursor_position;
                t.set_selection(cursor, cursor);
            }
        }
    }

    _deleted(position, count) {
        const before = this._shadow;
        this._shadow = this._text.get_text();
        if (this._restoring)
            return;
        const from = NoteText.fromChars(before, position);
        const to = NoteText.fromChars(before, position + count);
        this._spans = NoteText.spansDeleted(this._spans, from, to);
    }

    // Kept, shown, and one step to undo, once whatever changed it is done.
    _settleSoon() {
        if (this._settleLater)
            return;
        const laters = global.compositor.get_laters();
        this._settleLater = laters.add(Meta.LaterType.BEFORE_REDRAW, () => {
            this._settleLater = 0;
            this._settle();
            return GLib.SOURCE_REMOVE;
        });
    }

    _settle() {
        if (this._settleLater)
            global.compositor.get_laters().remove(this._settleLater);
        this._settleLater = 0;
        if (this._pendingAt >= 0 && this._state().to !== this._pendingAt) {
            this._pending = {};
            this._pendingAt = -1;
        }
        const text = this._text.get_text();
        this._spans = NoteText.cleanSpans(this._spans, text.length);
        this._widget.text = text;
        if (this._spans.length)
            this._widget.spans = this._spans.map(s => [...s]);
        else
            delete this._widget.spans;
        this._history.record(text, this._spans.map(s => [...s]));
        this._restyle();
        this._syncTools();
        this._context.save();
    }

    // Its sheet is its frame, as see-through as every widget's.
    frameStyle() {
        const {sheet} = noteColours(this._widget, this._context.theme());
        return `background-color: ${seeThrough(sheet, BODY_ALPHA)};`;
    }

    paint() {
        const {ink, hue, bar} = noteColours(this._widget, this._context.theme());
        this.actor.style = `color: ${ink};`;
        this._tools.style = `background-color: ${seeThrough(bar, BAR_ALPHA)}; color: ${ink};`;
        const rgb = parseColor(hue).map(v => Math.round(v * 255)).join(', ');
        const size = this._widget.textSize ?? NoteText.TEXT_SIZE;
        this._entry.style = `color: ${ink}; caret-color: ${ink}; font-size: ${size}px; ` +
            `selection-background-color: rgba(${rgb}, 0.45); selected-color: ${ink};`;
        this._restyle();
    }

    // Headings bigger, bold in bold and so on; a list's marks dimmer.
    _restyle() {
        const text = this._text.get_text();
        const bytes = NoteText.byteOffsets(text);
        const list = new Pango.AttrList();
        const put = (attr, start, end) => {
            attr.start_index = bytes[start];
            attr.end_index = bytes[end];
            list.insert(attr);
        };
        // Colours of their own: Pango's alpha turns the whole text black.
        // With one, the rest would be black: the ink is given too, first.
        const {sheet, weak, ink} = noteColours(this._widget, this._context.theme());
        const colour = value => {
            const [r, g, b] = parseColor(value).map(v => Math.round(v * 0xffff));
            return () => Pango.attr_foreground_new(r, g, b);
        };
        put(colour(ink)(), 0, text.length);
        const dim = colour(mix(weak, sheet, 0.25));
        const faded = colour(weak);
        for (const {start, end, kind} of NoteText.styles(text, this._spans)) {
            if (kind === 'heading') {
                put(Pango.attr_scale_new(1.4), start, end);
                put(Pango.attr_weight_new(Pango.Weight.BOLD), start, end);
            } else if (kind === 'bold') {
                put(Pango.attr_weight_new(Pango.Weight.BOLD), start, end);
            } else if (kind === 'italic') {
                put(Pango.attr_style_new(Pango.Style.ITALIC), start, end);
            } else if (kind === 'strike') {
                put(Pango.attr_strikethrough_new(true), start, end);
            } else if (kind === 'done') {
                put(Pango.attr_strikethrough_new(true), start, end);
                put(faded(), start, end);
            } else if (kind === 'mark') {
                put(dim(), start, end);
            } else if (kind === 'link') {
                put(Pango.attr_underline_new(Pango.Underline.SINGLE), start, end);
            }
        }
        this._text.set_attributes(list);
    }

    // "At the end" (-1) as a place: typed after, Clutter would choose what
    // was typed, and the next letter would take its place.
    _placeCursor() {
        const text = this._text;
        const end = NoteText.toChars(text.get_text(), text.get_text().length);
        const at = n => n < 0 ? end : n;
        if (text.cursor_position < 0 || text.selection_bound < 0)
            text.set_selection(at(text.selection_bound), at(text.cursor_position));
    }

    // What is written, and what is chosen, as string offsets.
    _state() {
        const text = this._text.get_text();
        const chars = n => n < 0 ? NoteText.toChars(text, text.length) : n;
        const a = NoteText.fromChars(text, chars(this._text.cursor_position));
        const b = NoteText.fromChars(text, chars(this._text.selection_bound));
        return {text, from: Math.min(a, b), to: Math.max(a, b)};
    }

    // To this text, changing only what differs, with [start, end) chosen
    // (the cursor at end); the spans follow.
    _apply(next, start, end = start) {
        const text = this._text.get_text();
        if (NoteText.toChars(next, next.length) > MAX_TEXT)
            return;
        let head = 0;
        while (head < text.length && head < next.length && text[head] === next[head])
            head++;
        let tail = 0;
        while (tail < text.length - head && tail < next.length - head &&
            text[text.length - 1 - tail] === next[next.length - 1 - tail])
            tail++;
        // Not inside a character that takes two.
        if (/[\udc00-\udfff]/.test(text[head] ?? '') && head > 0)
            head--;
        if (/[\udc00-\udfff]/.test(text[text.length - tail] ?? '') && tail > 0)
            tail--;
        const from = NoteText.toChars(text, head);
        this._applying = true;
        try {
            if (text.length - tail > head)
                this._text.delete_text(from, NoteText.toChars(text, text.length - tail));
            const put = next.slice(head, next.length - tail);
            if (put)
                this._text.insert_text(put, from);
        } finally {
            this._applying = false;
        }
        this._text.set_selection(NoteText.toChars(next, start), NoteText.toChars(next, end));
    }

    _onKey(event) {
        const sym = event.get_key_symbol();
        const state = event.get_state();
        const ctrl = (state & Clutter.ModifierType.CONTROL_MASK) !== 0;
        const shift = (state & Clutter.ModifierType.SHIFT_MASK) !== 0;
        const key = (...keys) => keys.includes(sym);
        const {text, from, to} = this._state();
        const cut = text.slice(0, from) + text.slice(to);
        if (key(Clutter.KEY_Return, Clutter.KEY_KP_Enter, Clutter.KEY_ISO_Enter)) {
            if (ctrl)
                this._format('tick');
            else if (shift)
                this._apply(`${cut.slice(0, from)}\n${cut.slice(from)}`, from + 1);
            else
                this._put(NoteText.newLine(cut, from));
            return Clutter.EVENT_STOP;
        }
        if (key(Clutter.KEY_Tab, Clutter.KEY_ISO_Left_Tab, Clutter.KEY_KP_Tab) && !ctrl) {
            const r = NoteText.indent(text, from, to, shift || sym === Clutter.KEY_ISO_Left_Tab);
            this._apply(r.text, r.start, r.end);
            return Clutter.EVENT_STOP;
        }
        if (!ctrl)
            return Clutter.EVENT_PROPAGATE;
        const action = key(Clutter.KEY_z, Clutter.KEY_Z) ? (shift ? 'redo' : 'undo')
            : key(Clutter.KEY_y, Clutter.KEY_Y) ? 'redo'
            : key(Clutter.KEY_b, Clutter.KEY_B) ? 'bold'
            : key(Clutter.KEY_i, Clutter.KEY_I) ? 'italic'
            : key(Clutter.KEY_x, Clutter.KEY_X) && shift ? 'strike'
            : key(Clutter.KEY_plus, Clutter.KEY_equal, Clutter.KEY_KP_Add) ? 'larger'
            : key(Clutter.KEY_minus, Clutter.KEY_underscore, Clutter.KEY_KP_Subtract) ? 'smaller'
            : key(Clutter.KEY_0, Clutter.KEY_KP_0) ? 'size'
            : null;
        if (!action)
            return Clutter.EVENT_PROPAGATE;
        this._format(action);
        return Clutter.EVENT_STOP;
    }

    _put({text, cursor}) {
        this._apply(text, cursor);
    }

    // What the keys and the menu do.
    _format(action) {
        const {text, from, to} = this._state();
        switch (action) {
        case 'undo':
        case 'redo': {
            // What was just typed is a step of its own.
            if (this._settleLater)
                this._settle();
            const back = this._history[action]();
            if (!back)
                return;
            this._restoring = true;
            try {
                this._spans = back.spans.map(s => [...s]);
                if (back.text !== text)
                    this._text.set_text(back.text);
            } finally {
                this._restoring = false;
            }
            this._pending = {};
            if (back.cursor !== null) {
                const at = NoteText.toChars(back.text, back.cursor);
                this._text.set_selection(at, at);
            }
            this._placeCursor();
            this._settle();
            return;
        }
        case 'bold':
        case 'italic':
        case 'strike':
        case 'heading': {
            const [a, b] = action === 'heading' ? this._lines(text, from, to) : [from, to];
            const on = !this._looks(action, a, b);
            if (a === b) {
                // For what is typed next.
                if (this._pendingAt !== a)
                    this._pending = {};
                this._pending[action] = on;
                this._pendingAt = a;
                // Not to be taken for the cursor having moved.
                if (this._settleLater)
                    this._settle();
                this._syncTools();
                return;
            }
            this._spans = on ? NoteText.spansWith(this._spans, a, b, action)
                : NoteText.spansWithout(this._spans, a, b, action);
            this._settle();
            return;
        }
        case 'bullet':
        case 'number':
        case 'box': {
            const r = NoteText.toggleLines(text, from, to, action);
            this._apply(r.text, r.start, r.end);
            return;
        }
        case 'tick':
            this._put(NoteText.toggleBox(text, to));
            return;
        case 'larger':
        case 'smaller':
        case 'size':
            this._resize(action === 'size' ? 0 : action === 'larger' ? 1 : -1);
        }
    }

    // The text a step bigger or smaller, or back as it was.
    _resize(step) {
        const sizes = NoteText.TEXT_SIZES;
        const now = sizes.indexOf(this._widget.textSize ?? NoteText.TEXT_SIZE);
        const size = step ? sizes[Math.min(Math.max(now + step, 0), sizes.length - 1)]
            : NoteText.TEXT_SIZE;
        if (size === NoteText.TEXT_SIZE)
            delete this._widget.textSize;
        else
            this._widget.textSize = size;
        this.paint();
        this._context.save();
    }

    // The character under the pointer, as a string offset, or -1.
    _charAt(event) {
        const text = this._text;
        const [ok, x, y] = text.transform_stage_point(...event.get_coords());
        if (!ok)
            return -1;
        const chars = text.coords_to_position(x, y);
        const string = text.get_text();
        const count = NoteText.toChars(string, string.length);
        for (const c of [chars, chars - 1]) {
            if (c < 0 || c >= count)
                continue;
            const [, x0, y0, height] = text.position_to_coords(c);
            let [, x1, y1] = text.position_to_coords(c + 1);
            if (y1 !== y0 || x1 <= x0)
                x1 = x0 + height;
            if (x >= x0 && x < x1 && y >= y0 && y < y0 + height)
                return NoteText.fromChars(string, c);
        }
        return -1;
    }

    _clickText(event) {
        const at = this._charAt(event);
        if (at < 0)
            return false;
        const text = this._text.get_text();
        const box = NoteText.boxAt(text, at);
        if (box === at) {
            const r = NoteText.toggleBox(text, box);
            // Where the cursor was, when writing.
            const {from, to} = this._state();
            this._apply(r.text, from, to);
            if (!this._grab)
                this._text.set_selection(0, 0);
            return true;
        }
        const ctrl = (event.get_state() & Clutter.ModifierType.CONTROL_MASK) !== 0;
        const link = ctrl && NoteText.linkAt(text, at);
        if (!link)
            return false;
        this._end();
        try {
            Gio.AppInfo.launch_default_for_uri(link, global.create_app_launch_context(0, -1));
        } catch (e) {
            console.error(e, 'gnome-canvas: a note could not open a link');
        }
        return true;
    }

    // While writing, what is typed stays in sight.
    _showCursorSoon() {
        if (!this._grab || this._cursorLater)
            return;
        const laters = global.compositor.get_laters();
        this._cursorLater = laters.add(Meta.LaterType.BEFORE_REDRAW, () => {
            this._cursorLater = 0;
            this._showCursor();
            return GLib.SOURCE_REMOVE;
        });
    }

    _showCursor() {
        if (!this._grab)
            return;
        const text = this._text;
        const [ok, , y, line] = text.position_to_coords(text.cursor_position);
        if (!ok)
            return;
        // From the text to the page that scrolls.
        const top = this._entry.y + text.y + y;
        const bottom = top + line;
        const adjustment = this._scroll.vadjustment;
        if (top < adjustment.value)
            adjustment.value = top;
        else if (bottom > adjustment.value + adjustment.page_size)
            adjustment.value = bottom - adjustment.page_size;
    }

    // Its bar is the note's, a shade stronger.
    barStyle() {
        const {bar, ink} = noteColours(this._widget, this._context.theme());
        return `background-color: ${seeThrough(bar, BAR_ALPHA)}; color: ${ink};`;
    }

    // Writing starts first, so that what is pasted has a place to go.
    _openMenu(x, y) {
        if (!this._grab)
            this._begin();
        if (!this._grab)
            return;
        if (!this._menu) {
            this._menu = new PopupMenu.PopupMenu(Main.layoutManager.dummyCursor, 0, St.Side.TOP);
            this._menu.actor.add_style_class_name('background-menu');
            Main.uiGroup.add_child(this._menu.actor);
            this._menu.actor.hide();
            this._menuManager = new PopupMenu.PopupMenuManager(this.actor);
            this._menuManager.addMenu(this._menu);
            // With its key on the right.
            const item = (label, keys, action, menu = this._menu) => {
                const added = menu.addAction(label, action);
                if (keys) {
                    added.add_child(new St.Label({text: keys, x_expand: true,
                        x_align: Clutter.ActorAlign.END, style_class: 'gnome-canvas-menu-keys'}));
                }
                return added;
            };
            this._undo = item('Undo', 'Ctrl+Z', () => this._format('undo'));
            this._redo = item('Redo', 'Ctrl+Shift+Z', () => this._format('redo'));
            this._menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
            this._cut = item('Cut', 'Ctrl+X', () => this._copy(true));
            this._copyItem = item('Copy', 'Ctrl+C', () => this._copy(false));
            this._paste = item('Paste', 'Ctrl+V', () => this._pasteText());
            item('Select All', 'Ctrl+A', () => this._text.set_selection(0, -1));
            this._menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
            // The lines chosen made a list, or text again.
            this._lists = [
                ['bullet', 'Convert to bulleted list', 'Remove bullets'],
                ['number', 'Convert to numbered list', 'Remove numbers'],
                ['box', 'Convert to checklist', 'Remove checklist'],
            ].map(([kind, make, undo]) => ({kind, make, undo,
                item: item(make, kind === 'box' ? 'Ctrl+Enter' : '', () => this._format(kind))}));
            this._menu.connect('open-state-changed', (_m, open) => {
                if (!open && this._grab)
                    this._entry.grab_key_focus();
            });
        }
        const selected = !!this._text.get_selection();
        const {text, from, to} = this._state();
        for (const {kind, make, undo, item} of this._lists)
            item.label.text = NoteText.isList(text, from, to, kind) ? undo : make;
        this._undo.setSensitive(this._history.canUndo);
        this._redo.setSensitive(this._history.canRedo);
        this._cut.setSensitive(selected);
        this._copyItem.setSensitive(selected);
        this._paste.setSensitive(false);
        St.Clipboard.get_default().get_text(St.ClipboardType.CLIPBOARD,
            (_c, text) => this._paste?.setSensitive(!!text));
        Main.layoutManager.setDummyCursorGeometry(x, y, 0, 0);
        this._menu.open(true);
    }

    _copy(cut) {
        const selected = this._text.get_selection();
        if (!selected)
            return;
        St.Clipboard.get_default().set_text(St.ClipboardType.CLIPBOARD, selected);
        if (cut) {
            const {text, from, to} = this._state();
            this._apply(text.slice(0, from) + text.slice(to), from);
        }
    }

    _pasteText() {
        St.Clipboard.get_default().get_text(St.ClipboardType.CLIPBOARD, (_c, text) => {
            if (!text || !this._grab)
                return;
            const {text: now, from, to} = this._state();
            text = this._fitting(text, NoteText.toChars(now, now.length) -
                NoteText.toChars(now, to) + NoteText.toChars(now, from));
            this._apply(now.slice(0, from) + text + now.slice(to), from + text.length);
        });
    }

    // What of `text` fits beside `kept` characters, and a word if not all.
    _fitting(text, kept) {
        const room = Math.max(MAX_TEXT - kept, 0);
        if (NoteText.toChars(text, text.length) <= room)
            return text;
        showToast(`A note holds ${MAX_TEXT.toLocaleString('en')} characters: the rest was left out`);
        let end = 0;
        for (let n = 0; end < text.length && n < room; n++)
            end += /[\ud800-\udbff]/.test(text[end]) ? 2 : 1;
        return text.slice(0, end);
    }

    // Start writing in it.
    edit() {
        this._begin();
    }

    get writing() {
        return !!this._grab;
    }

    _begin() {
        if (this._grab || Main.sessionMode.isLocked || Main.overview.visible)
            return;
        try {
            this._grab = Main.pushModal(this.actor, {actionMode: Shell.ActionMode.POPUP});
        } catch (e) {
            console.error(e, 'gnome-canvas: a note could not take the keyboard');
            this._grab = null;
            return;
        }
        this._text.editable = true;
        this._text.cursor_visible = true;
        this._placeCursor();
        this._entry.grab_key_focus();
        this.actor.add_style_pseudo_class('focus');
        this._tools.show();
        this._syncTools();
        this._context.writingChanged?.();
        // While writing, a press anywhere else stops it; so does Escape.
        this._captureId = this.actor.connect('captured-event', (_a, event) => {
            const type = event.type();
            if (type === Clutter.EventType.KEY_PRESS &&
                event.get_key_symbol() === Clutter.KEY_Escape) {
                this._end();
                return Clutter.EVENT_STOP;
            }
            if (type === Clutter.EventType.MOTION)
                this._context.pointerMoved?.();
            // Ctrl and the wheel size the text.
            if (type === Clutter.EventType.SCROLL &&
                (event.get_state() & Clutter.ModifierType.CONTROL_MASK)) {
                this._wheel(event);
                return Clutter.EVENT_STOP;
            }
            return Clutter.EVENT_PROPAGATE;
        });
    }

    _wheel(event) {
        const direction = event.get_scroll_direction();
        let step = 0;
        if (direction === Clutter.ScrollDirection.UP)
            step = 1;
        else if (direction === Clutter.ScrollDirection.DOWN)
            step = -1;
        else if (direction === Clutter.ScrollDirection.SMOOTH) {
            // A touchpad: a step for each whole turn of the wheel.
            this._wheelSum = (this._wheelSum ?? 0) - event.get_scroll_delta()[1];
            step = Math.trunc(this._wheelSum);
            this._wheelSum -= step;
        }
        if (step)
            this._resize(Math.sign(step));
    }

    // Writing from a press on it. On the text, the text places the cursor
    // (and chooses, when dragged); elsewhere on the sheet, the cursor goes
    // where the text is nearest, its end below it.
    pressAt(event) {
        if (!this._grab)
            this._begin();
        if (!this._grab)
            return Clutter.EVENT_STOP;
        const target = global.stage.get_event_actor(event);
        if (target === this._text || this._tools.contains(target))
            return Clutter.EVENT_PROPAGATE;
        const text = this._text;
        const string = text.get_text();
        const end = NoteText.toChars(string, string.length);
        const [ok, x, y] = text.transform_stage_point(...event.get_coords());
        let at = end;
        if (ok && y < text.height) {
            at = text.coords_to_position(Math.min(Math.max(x, 0), text.width - 1),
                Math.max(y, 0));
        }
        text.set_selection(at, at);
        return Clutter.EVENT_STOP;
    }

    // True when what is under a press is in the note: not its bar on top,
    // not anything else.
    _holds(event) {
        const [x, y] = event.get_coords();
        const under = global.stage.get_actor_at_pos(Clutter.PickMode.REACTIVE, x, y);
        return !!under && this.actor.contains(under);
    }

    // Writing stops; a press on its bar moves it, on a button presses it, on
    // another note writes there, and on a window brings that window forward.
    _pressElsewhere(event) {
        const [x, y] = event.get_coords();
        const under = global.stage.get_actor_at_pos(Clutter.PickMode.REACTIVE, x, y);
        this._end();
        if (!under || this._context.pressed?.(under, event))
            return;
        for (let a = under; a; a = a.get_parent()) {
            if (a instanceof Meta.WindowActor) {
                const win = a.meta_window;
                if (win.get_window_type() !== Meta.WindowType.DESKTOP)
                    Main.activateWindow(win);
                return;
            }
        }
    }

    // Moved between layers while it holds the keyboard.
    whileMoved(move) {
        keepGrab(this, this._entry, move);
    }

    grabLost() {
        this._end();
    }

    _end() {
        if (!this._grab)
            return;
        this._menu?.close(false);
        const grab = this._grab;
        this._grab = null;
        if (this._captureId)
            this.actor.disconnect(this._captureId);
        this._captureId = 0;
        this._text.editable = false;
        this._text.cursor_visible = false;
        this._text.set_selection(0, 0);
        this._pending = {};
        this._pendingAt = -1;
        this._tools.hide();
        if (this._settleLater)
            this._settle();
        this._context.writingChanged?.();
        this.actor.remove_style_pseudo_class('focus');
        global.stage.set_key_focus(null);
        if (grab !== LOST)
            Main.popModal(grab);
        this._context.save();
    }

    destroy() {
        this._end();
        if (this._cursorLater)
            global.compositor.get_laters().remove(this._cursorLater);
        // What it looks like is kept, without saving now.
        if (this._settleLater)
            global.compositor.get_laters().remove(this._settleLater);
        this._settleLater = this._cursorLater = 0;
        if (this._spans.length)
            this._widget.spans = this._spans;
        this._menu?.destroy();
        this._menu = this._menuManager = this._paste = this._undo = this._redo = null;
        Main.overview.disconnectObject(this);
        Main.sessionMode.disconnectObject(this);
    }
}
