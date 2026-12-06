// A coloured line around the focused window. It is an actor of its own, kept
// just above that window and placed where the window is drawn on screen, so the
// line has the same width at every zoom.
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {parseColor} from './color.js';
import {colourOf, THEME_KEYS} from './themes.js';

const SETTINGS = ['focus-ring', 'focus-ring-color', 'focus-ring-width',
    'focus-ring-radius', 'focus-ring-opacity', ...THEME_KEYS];

export class FocusRing {
    constructor(canvas, settings) {
        this._canvas = canvas;
        this._settings = settings;
        this._style = null;
        this._watched = null;
        this.actor = new St.Widget({visible: false});
        global.window_group.add_child(this.actor);
        for (const key of SETTINGS)
            settings.connectObject(`changed::${key}`, () => this.sync(), this);
        global.display.connectObject(
            'notify::focus-window', () => this.sync(),
            'restacked', () => this.sync(), this);
        Main.sessionMode.connectObject('updated', () => this.sync(), this);
        this.sync();
    }

    // The window to outline. Maximised and fullscreen ones go without; so
    // does a widget's (the YouTube one), drawn as every widget is.
    _target() {
        const win = global.display.focus_window;
        if (!win || win.minimized || !this._settings.get_boolean('focus-ring') ||
            Main.sessionMode.isLocked)
            return null;
        const entry = this._canvas.entryFor(win);
        const workspace = global.workspace_manager.get_active_workspace();
        // One pinned to the screen by the user has it, unless it fills it.
        const glued = entry?.pinned && !(entry.userPinned && !win.is_fullscreen() &&
            win.get_maximize_flags() === 0);
        if (this._canvas.isWidget?.(win))
            return null;
        return entry && !glued && !entry.arriving &&
            entry.win.located_on_workspace(workspace) ? entry : null;
    }

    // A window was just drawn somewhere.
    drawn(entry) {
        if (entry === this._entry)
            this._place(entry);
    }

    // The window outlined changes size or place on its own (a new one
    // settling in, an app resizing itself): the line follows.
    _watch(win) {
        if (this._watched === win)
            return;
        this._watched?.disconnectObject(this);
        this._watched = win;
        win?.connectObject(
            'size-changed', () => this.sync(),
            'position-changed', () => this.sync(),
            'unmanaged', () => this._watch(null), this);
    }

    sync() {
        this._watch(global.display.focus_window);
        const entry = this._entry = this._target();
        if (!entry || !entry.actor.visible) {
            this.actor.visible = false;
            return;
        }
        // Restacking redraws, so only when something came in between.
        if (entry.actor.get_parent() === global.window_group &&
            this.actor.get_previous_sibling() !== entry.actor)
            global.window_group.set_child_above_sibling(this.actor, entry.actor);
        this._place(entry);
    }

    _place({actor, win, transformed}) {
        const frame = win.get_frame_rect();
        // One the canvas leaves as it is sits where its frame is. Its actor may
        // be in GNOME's opening animation, growing from small: not followed.
        const scale = transformed ? actor.scale_x : 1;
        // From the actor's corner, which includes the shadow, to the frame's.
        const x = transformed
            ? actor.x + actor.translation_x + (frame.x - actor.x) * scale : frame.x;
        const y = transformed
            ? actor.y + actor.translation_y + (frame.y - actor.y) * scale : frame.y;
        const width = this._settings.get_int('focus-ring-width');
        const rgb = parseColor(colourOf(this._settings, 'focus-ring-color'))
            .map(v => Math.round(v * 255));
        const alpha = this._settings.get_int('focus-ring-opacity') / 100;
        // The corners shrink with the window.
        const radius = Math.round(this._settings.get_int('focus-ring-radius') * scale);
        const style = `border: ${width}px solid rgba(${rgb.join(', ')}, ${alpha}); ` +
            `border-radius: ${radius ? radius + width : 0}px;`;
        if (style !== this._style)
            this.actor.style = this._style = style;
        this.actor.set_position(Math.round(x) - width, Math.round(y) - width);
        this.actor.set_size(Math.round(frame.width * scale) + 2 * width,
            Math.round(frame.height * scale) + 2 * width);
        this.actor.visible = true;
    }

    destroy() {
        this._watch(null);
        this._settings.disconnectObject(this);
        global.display.disconnectObject(this);
        Main.sessionMode.disconnectObject(this);
        this.actor.destroy();
        this.actor = this._entry = null;
    }
}
