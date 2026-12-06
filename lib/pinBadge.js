// A pin on the corner of each window pinned to the canvas, kept just above that
// window, where it is on the screen. Clicked, it lets the window go.
import Gio from 'gi://Gio';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

// How far the pin's middle is inside the frame's corner.
const INSET = 4;

export class PinBadges {
    // unpin(entry) lets a window go.
    constructor(canvas, path, unpin) {
        this._canvas = canvas;
        this._unpin = unpin;
        this._icon = Gio.FileIcon.new(Gio.File.new_for_path(
            `${path}/icons/lemnis-pin-symbolic.svg`));
        this._badges = new Map(); // entry -> its pin
        global.display.connectObject('restacked', () => this.sync(), this);
        global.workspace_manager.connectObject(
            'active-workspace-changed', () => this.sync(), this);
        Main.sessionMode.connectObject('updated', () => this.sync(), this);
        this.sync();
    }

    sync() {
        const pinned = new Set(this._canvas.userPinnedWindows());
        for (const [entry, badge] of this._badges) {
            if (!pinned.has(entry) || !this._canvas.has(entry)) {
                badge.destroy();
                this._badges.delete(entry);
            }
        }
        for (const entry of pinned) {
            if (!this._badges.has(entry))
                this._badges.set(entry, this._make(entry));
            this.drawn(entry);
        }
    }

    _make(entry) {
        const badge = new St.Button({
            style_class: 'gnome-canvas-pin',
            child: new St.Icon({gicon: this._icon}),
            accessible_name: 'Unpin from canvas',
            can_focus: false,
        });
        // Its click is its own, not the canvas's.
        badge.gnomeCanvasGrip = true;
        badge.connect('clicked', () => this._unpin(entry));
        global.window_group.add_child(badge);
        entry.win.connectObject(
            'size-changed', () => this.drawn(entry),
            'notify::minimized', () => this.drawn(entry),
            'notify::fullscreen', () => this.drawn(entry),
            'workspace-changed', () => this.drawn(entry), badge);
        badge.connect('destroy', () => entry.win.disconnectObject(badge));
        return badge;
    }

    // A window was just drawn somewhere.
    drawn(entry) {
        const badge = this._badges.get(entry);
        if (!badge)
            return;
        const {actor, win} = entry;
        const workspace = global.workspace_manager.get_active_workspace();
        badge.visible = actor.visible && !win.minimized && !win.is_fullscreen() &&
            win.get_maximize_flags() === 0 && win.located_on_workspace(workspace) &&
            !Main.sessionMode.isLocked;
        if (!badge.visible)
            return;
        // Above its window, below any window that comes over it.
        // The focus ring may be between them.
        const below = badge.get_previous_sibling();
        if (actor.get_parent() === global.window_group && below !== actor &&
            !(below && !below.meta_window && below.get_previous_sibling() === actor))
            global.window_group.set_child_above_sibling(badge, actor);
        const f = win.get_frame_rect();
        badge.set_position(Math.round(f.x + INSET - badge.width / 2),
            Math.round(f.y + INSET - badge.height / 2));
    }

    destroy() {
        global.display.disconnectObject(this);
        global.workspace_manager.disconnectObject(this);
        Main.sessionMode.disconnectObject(this);
        for (const badge of this._badges.values())
            badge.destroy();
        this._badges.clear();
    }
}
