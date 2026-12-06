// Named, coloured frames on the canvas, like ComfyUI's groups. Dragging a title
// bar moves the frame and the windows whose middle is inside it.
//
// Frames are drawn below all windows. Their title bars are laid out at 100% and
// scaled with the camera, like everything else on the canvas.
import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {ModalDialog} from 'resource:///org/gnome/shell/ui/modalDialog.js';

import * as Arrange from './arrange.js';
import {parseColor} from './color.js';
import * as Geo from './geometry.js';
import {ownIcon} from './menuTiles.js';
import {contrast, currentTheme, mix, THEME_KEYS} from './themes.js';
import {isRect, loadJson, saveJson} from './store.js';

// A group's colour is "#rrggbb", chosen for it, or "theme:N": the theme's Nth
// hue, whatever the theme.
const HUES = 6;
const SLOT = /^theme:([0-5])$/;
const TITLE_HEIGHT = 32;
const GRIP = 22;
const MIN_SIZE = {width: 240, height: 160};
const DEFAULT_SIZE = {width: 1200, height: 800};

export class Groups {
    constructor(canvas, motion, layer, settings, path) {
        this._canvas = canvas;
        this._path = path;
        this._motion = motion;
        this._layer = layer;
        this._settings = settings;
        this._views = [];
        this._drag = null;
        this._dialog = null;
        // The frames changed.
        this.onChanged = null;
        const saved = loadJson(settings, 'groups-data', []);
        this._data = Array.isArray(saved) ? saved.filter(isRect) : [];
        // Colours used to be saved as a number in the preset list.
        for (const group of this._data) {
            // Earlier ones stored a number.
            if (!parseColor(group.colour) && !SLOT.test(group.colour))
                group.colour = `theme:${(Number(group.colour) || 0) % HUES}`;
        }
        settings.connectObject('changed::groups-enabled', () => this._build(), this);
        for (const key of THEME_KEYS) {
            settings.connectObject(`changed::${key}`,
                () => this._views.forEach(view => this._paint(view)), this);
        }
        this._build();
    }

    get enabled() {
        return this._settings.get_boolean('groups-enabled');
    }

    get rects() {
        return this.enabled ? this._data : [];
    }

    // A frame as it is seen, its title on top included: what lines up.
    static outline({x, y, width, height}) {
        return {x, y: y - TITLE_HEIGHT, width, height: height + TITLE_HEIGHT};
    }

    // A new frame with its top left corner at a screen point.
    add(sx, sy) {
        const [x, y] = Geo.screenToWorld(this._canvas.camera, sx, sy);
        this._push({x: Math.round(x), y: Math.round(y), ...DEFAULT_SIZE});
    }

    // A new frame behind these windows.
    addAround(entries) {
        const rects = entries.filter(e => this._canvas.has(e))
            .map(e => this._canvas.worldRect(e));
        if (!this.enabled || !rects.length)
            return;
        const step = this._settings.get_int('grid-spacing');
        this._push(Arrange.frameAround(Geo.boundingBox(rects), step,
            this._settings.get_boolean('snap-resize') ? step : 1, MIN_SIZE, TITLE_HEIGHT));
    }

    _push(rect) {
        this._data.push({
            name: `Group ${this._data.length + 1}`,
            colour: `theme:${this._data.length % HUES}`,
            ...rect,
        });
        this._changed(true);
    }

    _changed(rebuild = false) {
        saveJson(this._settings, 'groups-data', this._data);
        if (rebuild)
            this._build();
        this.onChanged?.();
    }

    _clear() {
        if (this._drag)
            this._motion.follow(null);
        this._drag = null;
        for (const {body, title, grip} of this._views) {
            body.destroy();
            title.destroy();
            grip.destroy();
        }
        this._views = [];
    }

    _build() {
        this._clear();
        if (!this.enabled)
            return;
        for (const group of this._data)
            this._views.push(this._view(group));
        this.update();
    }

    _view(group) {
        const body = new St.Widget();
        const title = new St.BoxLayout({
            style_class: 'gnome-canvas-group-title',
            reactive: true,
            clip_to_allocation: true,
        });
        const label = new St.Label({
            text: String(group.name ?? ''),
            x_expand: true,
            y_align: Clutter.ActorAlign.CENTER,
        });
        title.add_child(label);
        // Lemnis's own icons by their short name; GNOME's by their full one.
        const button = (icon, name, action) => {
            const b = new St.Button({
                style_class: 'gnome-canvas-group-button',
                child: new St.Icon({
                    ...(icon.endsWith('-symbolic') ? {icon_name: icon}
                        : {gicon: ownIcon(this._path, icon)}),
                    icon_size: 14,
                }),
                accessible_name: name,
                reactive: true,
                track_hover: true,
            });
            b.connect('clicked', action);
            title.add_child(b);
            return b;
        };
        button('edit', 'Rename',
            () => this._rename(group));
        button('colour', 'Next colour', () => this._nextColour(group));
        button('focus', 'Go to group', () => this._motion.flyTo(
            Geo.fitCamera(group, this._canvas.currentArea, 60)));
        // Only the frame goes; its windows stay.
        button('close', 'Delete group', () => this._later(() => {
            this._data = this._data.filter(g => g !== group);
            this._changed(true);
        }));
        const grip = new St.Widget({reactive: true});
        for (const actor of [title, grip])
            actor.gnomeCanvasGrip = true;
        this._handle(title, group, 'move');
        this._handle(grip, group, 'resize');
        this._layer.add_child(body);
        this._layer.add_child(title);
        this._layer.add_child(grip);
        const view = {group, body, title, grip};
        this._paint(view);
        return view;
    }

    _paint({group, body, title, grip}) {
        const hex = this._hex(group);
        const theme = currentTheme(this._settings);
        const channels = colour => parseColor(colour).map(v => Math.round(v * 255)).join(', ');
        // The name and buttons in the theme's text, as on every widget's bar:
        // the hue is taken towards the panel until that reads well, and the
        // whole frame with it, so that title and frame stay one.
        let edge = hex;
        for (let t = 0.05; t <= 1 && contrast(theme.text, edge) < 4.5; t += 0.05)
            edge = mix(hex, theme.panel, t);
        const rgb = channels(edge);
        body.style = `background-color: rgba(${channels(hex)}, 0.09); ` +
            `border: 2px solid rgba(${rgb}, 0.9); border-radius: 0 0 12px 12px;`;
        title.style = `background-color: rgba(${rgb}, 0.9); color: ${theme.text};`;
        grip.style = `background-color: rgba(${rgb}, 0.9); border-radius: 11px 0 11px 0;`;
    }

    _hex({colour}) {
        const theme = currentTheme(this._settings);
        const slot = SLOT.exec(colour);
        return slot ? theme.series[slot[1]]
            : parseColor(colour) ? colour : theme.series[0];
    }

    // A group goes through the theme's hues, as a note does; one with a colour
    // of its own (from before) starts again at the first.
    _nextColour(group) {
        const slot = SLOT.exec(group.colour);
        group.colour = `theme:${slot ? (Number(slot[1]) + 1) % HUES : 0}`;
        const view = this._views.find(v => v.group === group);
        if (view)
            this._paint(view);
        this._changed();
    }

    // Rebuilding destroys the button being clicked, so not from inside it.
    _later(callback) {
        global.compositor.get_laters().add(Meta.LaterType.BEFORE_REDRAW, () => {
            if (this._layer)
                callback();
            return GLib.SOURCE_REMOVE;
        });
    }

    _handle(actor, group, mode) {
        actor.connect('button-press-event', (_a, event) => {
            // A press on a title button must reach it: stopping it here would
            // cancel the button's click.
            for (let a = global.stage.get_event_actor(event); a && a !== actor;
                a = a.get_parent()) {
                if (a instanceof St.Button)
                    return Clutter.EVENT_PROPAGATE;
            }
            if (event.get_button() === Clutter.BUTTON_PRIMARY)
                this._startDrag(group, mode);
            return Clutter.EVENT_STOP;
        });
        actor.connect('button-release-event', () => {
            if (!this._drag)
                return Clutter.EVENT_PROPAGATE;
            this._endDrag();
            return Clutter.EVENT_STOP;
        });
    }

    _startDrag(group, mode) {
        this._motion.stop();
        this._motion.finishGlide();
        const [px, py] = global.get_pointer();
        const members = mode !== 'move' ? [] : this._canvas.placedWindows()
            .map(entry => ({entry, rect: this._canvas.worldRect(entry)}))
            .filter(({rect}) => Arrange.contains(group,
                rect.x + rect.width / 2, rect.y + rect.height / 2));
        this._drag = {group, mode, px, py, start: {...group}, members, dx: 0, dy: 0};
        // Once per frame, however often the mouse reports.
        this._motion.follow(() => this._stepDrag());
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
        const drag = this._drag;
        const {group, mode, px, py, start, members} = drag;
        const dx = Math.round((x - px) / this._canvas.camera.zoom);
        const dy = Math.round((y - py) / this._canvas.camera.zoom);
        if (dx === drag.dx && dy === drag.dy)
            return;
        drag.dx = dx;
        drag.dy = dy;
        if (mode === 'move') {
            group.x = start.x + dx;
            group.y = start.y + dy;
            this._canvas.moveEntries(members.map(
                ({entry, rect}) => ({entry, x: rect.x + dx, y: rect.y + dy})));
        } else {
            group.width = Math.max(start.width + dx, MIN_SIZE.width);
            group.height = Math.max(start.height + dy, MIN_SIZE.height);
        }
        this.update();
        // It lines up with the rest, as a window does.
        if (mode === 'move') {
            this.onMove?.(Groups.outline(group), group, members.map(m => m.entry));
        }
    }

    _endDrag() {
        if (!this._drag)
            return;
        const [x, y] = global.get_pointer();
        this._dragTo(x, y);
        const {group, mode, start, members} = this._drag;
        this._drag = null;
        this._motion.follow(null);
        this.onMove?.(null, null);
        const step = this._settings.get_int('grid-spacing');
        if (mode === 'move' && this._settings.get_boolean('snap-move') &&
            (group.x !== start.x || group.y !== start.y)) {
            // By its title's top, as it is seen: what windows line up with.
            const top = Arrange.snapMove(Groups.outline(group), step);
            Object.assign(group, {x: top.x, y: top.y + TITLE_HEIGHT});
            this._motion.glide(members.map(({entry, rect}) => ({
                entry, x: rect.x + group.x - start.x, y: rect.y + group.y - start.y,
            })));
        } else if (mode === 'resize' && this._settings.get_boolean('snap-resize')) {
            const snapped = Arrange.snapResize(start, group, step);
            Object.assign(group, {width: snapped.width, height: snapped.height});
        }
        this.update();
        this._changed();
        this._motion.settleSoon();
    }

    update() {
        const {camera} = this._canvas;
        for (const view of this._views) {
            const {group, body, title, grip} = view;
            const [x, y] = Geo.worldToScreen(camera, group.x, group.y).map(Math.round);
            const width = Math.round(group.width * camera.zoom);
            const height = Math.round(group.height * camera.zoom);
            body.set_position(x, y);
            body.set_size(width, height);
            // Sizing relayouts, so only when the frame itself changes.
            if (view.titleWidth !== group.width) {
                view.titleWidth = group.width;
                title.set_size(group.width, TITLE_HEIGHT);
            }
            title.set_scale(camera.zoom, camera.zoom);
            title.set_position(x, y - Math.round(TITLE_HEIGHT * camera.zoom));
            grip.set_position(x + width - GRIP, y + height - GRIP);
            grip.set_size(GRIP, GRIP);
        }
    }

    _rename(group) {
        if (this._dialog || Main.sessionMode.isLocked)
            return;
        const dialog = this._dialog = new ModalDialog({destroyOnClose: true});
        dialog.connect('destroy', () => {
            if (this._dialog === dialog)
                this._dialog = null;
        });
        dialog.contentLayout.add_child(new St.Label({text: 'Group name'}));
        const entry = new St.Entry({
            style_class: 'gnome-canvas-launcher-search',
            text: String(group.name ?? ''),
            can_focus: true,
            width: 360,
        });
        dialog.contentLayout.add_child(entry);
        const accept = () => {
            group.name = entry.get_text().trim().slice(0, 60) || group.name;
            dialog.close();
            this._changed(true);
        };
        // The text field takes Enter itself and reports it as `activate`.
        entry.clutter_text.connect('activate', accept);
        dialog.setButtons([
            {label: 'Cancel', action: () => dialog.close(), key: Clutter.KEY_Escape},
            {label: 'OK', action: accept, default: true},
        ]);
        dialog.setInitialKeyFocus(entry.clutter_text);
        dialog.open();
    }

    destroy() {
        this.onChanged = null;
        this._settings.disconnectObject(this);
        this._dialog?.destroy();
        this._clear();
        this._layer = this._dialog = null;
    }
}
