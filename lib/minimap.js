// A small map of the canvas in the corner: windows, group frames and the part
// on screen. Click or drag on it to look there.
import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import * as Arrange from './arrange.js';
import {parseColor} from './color.js';
import {colourOf, currentTheme, THEME_KEYS} from './themes.js';
import {shownState} from './dock/layout.js';
import * as Geo from './geometry.js';

const SETTINGS = ['minimap', 'dock-state', 'dock-position', 'dock-width',
    'dock-box-color', 'dock-box-opacity', 'dock-box-radius', ...THEME_KEYS];
const ASPECT = 0.62;
// On a short screen the dock needs the room.
const SHORT_ASPECT = 0.45;
const SHORT_SCREEN = 1000;
const PAD = 8;
// The map is drawn by the processor, so not on every frame.
const REDRAW_MS = 60;

export class Minimap {
    // groupRects() returns the group frames; the map is shown in `slot`, at the
    // bottom of the dock.
    // monitor(): the one its dock is on.
    constructor(canvas, motion, settings, groupRects, slot, monitor) {
        this._monitor = monitor;
        this._canvas = canvas;
        this._motion = motion;
        this._settings = settings;
        this._groupRects = groupRects;
        this._map = null;      // how canvas coordinates are drawn
        this._frozen = null;   // the shown extent while dragging on the map
        this._coolId = 0;
        this._stale = false;
        this._area = new St.DrawingArea({
            style_class: 'gnome-canvas-minimap', reactive: true, visible: false,
        });
        slot.set_child(this._area);
        // As the Shell shuts down it takes the dock apart without a word, while
        // windows still come and go.
        this._area.connect('destroy', () => (this._gone = true));

        this._area.connect('repaint', () => this._draw());
        this._area.connect('button-press-event', (_a, event) => {
            if (event.get_button() === Clutter.BUTTON_PRIMARY && this._map) {
                this._frozen = this._extent();
                this._jump(event);
            }
            return Clutter.EVENT_STOP;
        });
        this._area.connect('motion-event', (_a, event) => {
            if (this._frozen && (event.get_state() & Clutter.ModifierType.BUTTON1_MASK))
                this._jump(event);
            else
                this._unfreeze();
            return Clutter.EVENT_STOP;
        });
        this._area.connect('button-release-event', () => {
            this._unfreeze();
            return Clutter.EVENT_STOP;
        });
        for (const key of SETTINGS)
            settings.connectObject(`changed::${key}`, () => this._layout(), this);
        global.display.connectObject(
            'workareas-changed', () => this._layout(),
            'notify::focus-window', () => this.update(), this);
        this._layout();
    }

    _layout() {
        if (this._gone)
            return;
        const width = this._settings.get_int('dock-width');
        const aspect = this._canvas.areaFor(this._monitor()).height < SHORT_SCREEN
            ? SHORT_ASPECT : ASPECT;
        this._area.set_size(width, Math.round(width * aspect));
        this.update();
    }

    update() {
        if (this._gone)
            return;
        const visible = this._settings.get_boolean('minimap') &&
            shownState(this._settings.get_string('dock-state'),
                this._settings.get_string('dock-position')) === 'open' &&
            !Main.sessionMode.isLocked && !Main.overview.visible &&
            (this._canvas.placedWindows().length > 0 || this._groupRects().length > 0);
        if (this._area.visible !== visible)
            this._area.visible = visible;
        if (visible)
            this._redraw();
    }

    // At once, then at most every REDRAW_MS, always ending up to date.
    _redraw() {
        if (this._coolId) {
            this._stale = true;
            return;
        }
        this._area.queue_repaint();
        this._coolId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, REDRAW_MS, () => {
            this._coolId = 0;
            if (this._stale) {
                this._stale = false;
                this._redraw();
            }
            return GLib.SOURCE_REMOVE;
        });
    }

    // What each monitor shows, in canvas coordinates.
    get _views() {
        const {areas, camera} = this._canvas;
        return areas.map(area => {
            const [x, y] = Geo.screenToWorld(camera, area.x, area.y);
            return {x, y, width: area.width / camera.zoom,
                height: area.height / camera.zoom};
        });
    }

    _extent() {
        return Arrange.bounds([...this._views, ...this._groupRects(),
            ...this._canvas.placedWindows().map(e => this._canvas.worldRect(e))]);
    }

    _draw() {
        const cr = this._area.get_context();
        const [w, h] = this._area.get_surface_size();
        const map = this._map = Arrange.mapTransform(
            this._frozen ?? this._extent(), w, h, PAD);
        // The same box as the rest of the dock.
        const opacity = this._settings.get_int('dock-box-opacity') / 100;
        const colour = parseColor(colourOf(this._settings, 'dock-box-color'));
        const theme = currentTheme(this._settings);
        const ink = (hex, alpha) => [...parseColor(hex), alpha];
        const [text, accent] = [theme.text, theme.accent];
        const radius = Math.min(this._settings.get_int('dock-box-radius'), h / 2);
        cr.newSubPath();
        cr.arc(w - radius, radius, radius, -Math.PI / 2, 0);
        cr.arc(w - radius, h - radius, radius, 0, Math.PI / 2);
        cr.arc(radius, h - radius, radius, Math.PI / 2, Math.PI);
        cr.arc(radius, radius, radius, Math.PI, 3 * Math.PI / 2);
        cr.closePath();
        cr.setSourceRGBA(colour[0], colour[1], colour[2], opacity);
        cr.fillPreserve();
        cr.setSourceRGBA(...ink(text, opacity ? 0.1 : 0));
        cr.setLineWidth(1);
        cr.stroke();
        const outline = (rect, rgba, fill) => {
            const r = Arrange.toMap(map, rect);
            if (fill) {
                cr.setSourceRGBA(...fill);
                cr.rectangle(r.x, r.y, r.width, r.height);
                cr.fill();
            }
            cr.setSourceRGBA(...rgba);
            cr.rectangle(r.x + 0.5, r.y + 0.5, r.width - 1, r.height - 1);
            cr.stroke();
        };
        cr.setLineWidth(1);
        for (const group of this._groupRects())
            outline(group, ink(accent, 0.6), ink(accent, 0.12));
        const focus = global.display.focus_window;
        for (const entry of this._canvas.placedWindows()) {
            const focused = entry.win === focus;
            outline(this._canvas.worldRect(entry), ink(text, focused ? 0.95 : 0.45),
                focused ? ink(accent, 0.65) : ink(theme.textWeak, 0.35));
        }
        for (const view of this._views)
            outline(view, ink(theme.warn, 0.95), ink(theme.warn, 0.07));
        cr.$dispose();
    }

    _jump(event) {
        const [x, y] = event.get_coords();
        const [ax, ay] = this._area.get_transformed_position();
        const [wx, wy] = Arrange.fromMap(this._map, x - ax, y - ay);
        // Shown in the middle of the monitor whose map was clicked.
        const {camera} = this._canvas;
        const area = this._canvas.areaFor(this._monitor());
        this._motion.stop();
        this._canvas.requestCamera(Geo.cameraAt(wx, wy, camera.zoom, area));
        this._motion.settleSoon();
    }

    _unfreeze() {
        if (!this._frozen)
            return;
        this._frozen = null;
        this.update();
    }

    destroy() {
        if (this._coolId)
            GLib.source_remove(this._coolId);
        this._coolId = 0;
        this._settings.disconnectObject(this);
        global.display.disconnectObject(this);
        this._area.destroy();
        this._area = null;
    }
}
