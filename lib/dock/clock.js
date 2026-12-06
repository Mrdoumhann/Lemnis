// A large clock with the date.
import Clutter from 'gi://Clutter';
import GnomeDesktop from 'gi://GnomeDesktop';
import GObject from 'gi://GObject';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {cardStyle} from './layout.js';

export class Clock {
    // A click opens GNOME's calendar and notifications.
    constructor(clicked) {
        this.actor = new St.Button({
            style_class: 'gnome-canvas-card gnome-canvas-clock',
            can_focus: true, accessible_name: 'Calendar and notifications',
        });
        this.actor.connect('clicked', () => clicked(this.actor));
        const content = new St.BoxLayout({
            orientation: Clutter.Orientation.VERTICAL, x_expand: true,
        });
        this.actor.set_child(content);
        this._time = new St.Label({
            style_class: 'gnome-canvas-clock-time', x_align: Clutter.ActorAlign.CENTER,
        });
        this._date = new St.Label({
            style_class: 'gnome-canvas-clock-date', x_align: Clutter.ActorAlign.CENTER,
        });
        content.add_child(this._time);
        content.add_child(this._date);
        // GNOME's dot for notifications not yet seen.
        this._dot = new St.Icon({
            icon_name: 'message-indicator-symbolic', icon_size: 12,
            x_align: Clutter.ActorAlign.CENTER, visible: false,
        });
        content.add_child(this._dot);
        this._binding = Main.panel.statusArea.dateMenu?._indicator?.bind_property(
            'visible', this._dot, 'visible', GObject.BindingFlags.SYNC_CREATE) ?? null;
        // The tick GNOME's own clock uses: once a minute, and right after sleep.
        this._wall = new GnomeDesktop.WallClock();
        this._wall.connectObject('notify::clock', () => this._update(), this);
        this._update();
    }

    // Narrow: hours over minutes, and a short date. In a strip along the top
    // or bottom there is width for the time on one line.
    setSize(_width, mode, metrics) {
        this._narrow = mode === 'narrow' || mode === 'strip';
        this._horizontal = mode === 'strip';
        this._date.visible = mode !== 'narrow';
        this.actor.style = cardStyle(metrics, mode, 13);
        this._dot.icon_size = Math.round(12 * metrics.scale);
        this._update();
    }

    _update() {
        const now = new Date();
        const time = now.toLocaleTimeString('en-GB', {hour: '2-digit', minute: '2-digit'});
        this._time.text = this._narrow && !this._horizontal
            ? time.replace(':', '\n') : time;
        this._date.text = now.toLocaleDateString('en-GB', this._narrow
            ? {day: 'numeric', month: 'short'}
            : {weekday: 'long', day: 'numeric', month: 'long'});
    }

    setActive(active) {
        if (active)
            this._update();
    }

    destroy() {
        this._binding?.unbind();
        this._binding = null;
        this._wall.disconnectObject(this);
        this._wall = null;
        this.actor.destroy();
    }
}
