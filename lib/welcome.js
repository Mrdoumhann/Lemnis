// The screen after logging in: black, the icon and a button to the desktop, in
// the place of the overview GNOME starts in.
//
// It only lies on top. GNOME starts up as it always does, and the overview under
// the screen is closed when the user asks, once the start-up is over, as by a
// click of their own. The screen stays black until GNOME says the overview is
// gone, so that none of its closing is seen. Nothing here holds the input. It
// lies below GNOME's own dialogs, such as the one asking for the keyring's
// password.
//
// So that it can never keep anyone out: any key takes it away, as do a lock,
// the overview closing some other way and switching it off in the settings; and
// if it was not taken away last time, it is left out the next.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';

import * as Layout from 'resource:///org/gnome/shell/ui/layout.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const ICON_HEIGHT = 160;
const FADE_MS = 250;
// On the way in, the view flies into the icon as the screen fades.
const ZOOM = 6;
// A picture shrunk this far has ragged edges, so the icon is there twice: at its
// own size, and as large as it gets, which takes over from here.
const ZOOM_SWAP = 2;
const ZOOM_MS = 700;
const ZOOM_FADE_AFTER_MS = 200;
// Longer than any start-up: if GNOME's has not ended by then, the screen goes.
const GIVE_UP_MS = 30000;
// A few frames for the desktop to be drawn, once the overview is gone.
const SETTLE_MS = 100;
// Should the overview never say it is gone, the screen goes all the same.
const OVERVIEW_MS = 2000;

export class Welcome {
    // Made last, once all else of Lemnis is up.
    constructor(settings, path) {
        this._settings = settings;
        this._screen = null;
        this._timeoutId = 0;
        this._leaving = false; // asked for the desktop before start-up was over
        this._closing = false; // waiting for the overview to be gone
        this._waitId = 0;
        if (!Main.layoutManager._startingUp || !settings.get_boolean('welcome-screen') ||
            Main.sessionMode.isLocked)
            return;
        if (settings.get_boolean('welcome-pending')) {
            // It was still up when the last session ended, however that was.
            this._remember(false);
            return;
        }
        // On disk before anything can go wrong.
        this._remember(true);
        try {
            this._show(path);
        } catch (e) {
            console.error(e, 'gnome-canvas: no welcome screen');
            this.destroy();
        }
    }

    _remember(pending) {
        this._settings.set_boolean('welcome-pending', pending);
        Gio.Settings.sync();
    }

    _show(path) {
        const screen = this._screen = new St.Widget({
            name: 'lemnisWelcome', style_class: 'gnome-canvas-welcome', reactive: true,
        });
        screen.add_constraint(new Clutter.BindConstraint({
            source: global.stage, coordinate: Clutter.BindCoordinate.ALL,
        }));
        const monitor = new St.Widget({layout_manager: new Clutter.BinLayout()});
        monitor.add_constraint(new Layout.MonitorConstraint({primary: true}));
        screen.add_child(monitor);
        const box = new St.BoxLayout({
            style_class: 'gnome-canvas-welcome-box',
            orientation: Clutter.Orientation.VERTICAL,
            x_expand: true, y_expand: true,
            x_align: Clutter.ActorAlign.CENTER, y_align: Clutter.ActorAlign.CENTER,
        });
        monitor.add_child(box);

        // As wide as its height makes it.
        const scale = St.ThemeContext.get_for_stage(global.stage).scale_factor;
        const file = Gio.File.new_for_path(`${path}/assets/appIcon.png`);
        const picture = detail => {
            const actor = St.TextureCache.get_default().load_file_async(
                file, -1, ICON_HEIGHT, scale, detail);
            actor.set({
                x_align: Clutter.ActorAlign.CENTER, y_align: Clutter.ActorAlign.CENTER,
            });
            return actor;
        };
        const icon = this._icon = new St.Widget({
            layout_manager: new Clutter.BinLayout(),
            x_align: Clutter.ActorAlign.CENTER,
        });
        icon.set_pivot_point(0.5, 0.5);
        const [own, large] = [picture(1), picture(ZOOM)];
        large.opacity = 0; // there all along, so that it is loaded in time
        icon.add_child(own);
        icon.add_child(large);
        icon.connect('notify::scale-x', () => {
            const close = icon.scale_x >= ZOOM_SWAP;
            own.opacity = close ? 0 : 255;
            large.opacity = close ? 255 : 0;
        });
        box.add_child(icon);
        const button = new St.Button({
            style_class: 'gnome-canvas-welcome-button', label: 'Enter the desktop',
            can_focus: true, x_align: Clutter.ActorAlign.CENTER,
        });
        button.connect('clicked', () => this._enter());
        this._button = button;
        box.add_child(button);

        // Over everything of Lemnis, under popups and GNOME's dialogs.
        Main.layoutManager.uiGroup.insert_child_below(screen, global.top_window_group);

        global.stage.connectObject('captured-event', (_stage, event) => {
            if (event.type() === Clutter.EventType.KEY_PRESS)
                this._enter();
            return Clutter.EVENT_PROPAGATE;
        }, this);
        // The lock screen lies lower than this.
        Main.sessionMode.connectObject('updated', () => {
            if (Main.sessionMode.isLocked)
                this._dismiss();
        }, this);
        // Closed some other way, by the Super key for one: the same wait.
        Main.overview.connectObject(
            'hiding', () => this._awaitOverview(),
            'hidden', () => this._after(SETTLE_MS), this);
        this._settings.connectObject('changed::welcome-screen', () => {
            if (!this._settings.get_boolean('welcome-screen'))
                this._dismiss();
        }, this);
        Main.layoutManager.connectObject(
            'startup-complete', () => this._started(), this);
        this._timeoutId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, GIVE_UP_MS, () => {
            this._timeoutId = 0;
            if (Main.layoutManager._startingUp)
                this._dismiss();
            return GLib.SOURCE_REMOVE;
        });
    }

    _enter() {
        if (!this._screen || this._closing)
            return;
        // GNOME's start-up is left to finish first.
        if (Main.layoutManager._startingUp)
            this._leaving = true;
        else
            this._leave();
    }

    _started() {
        Main.layoutManager.disconnectObject(this);
        if (this._leaving && this._screen)
            this._leave();
        this._leaving = false;
    }

    // To the desktop: the overview is closed under the screen, which goes once
    // that is over.
    _leave() {
        if (!Main.overview.visible || Main.sessionMode.isLocked) {
            this._dismiss(!Main.sessionMode.isLocked);
            return;
        }
        this._awaitOverview();
        try {
            Main.overview.hide();
        } catch (e) {
            console.error(e, 'gnome-canvas: the overview did not close');
            this._dismiss();
        }
    }

    _awaitOverview() {
        if (this._closing || !this._screen)
            return;
        this._closing = true;
        this._after(OVERVIEW_MS);
    }

    // The screen goes in `ms`, in place of any time set before.
    _after(ms) {
        if (!this._closing || !this._screen)
            return;
        this._stopWaiting();
        this._waitId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => {
            this._waitId = 0;
            this._dismiss(true);
            return GLib.SOURCE_REMOVE;
        });
    }

    _stopWaiting() {
        if (this._waitId)
            GLib.source_remove(this._waitId);
        this._waitId = 0;
    }

    // The screen goes, whatever else has happened. entering: to the desktop, as
    // the user asked, rather than out of the way of something else.
    _dismiss(entering = false) {
        const screen = this._screen;
        if (!screen)
            return;
        this._screen = null;
        this._unwatch();
        screen.reactive = false;
        this._button.reactive = false;
        if (entering) {
            this._button.ease({
                opacity: 0, duration: FADE_MS, mode: Clutter.AnimationMode.EASE_OUT_QUAD,
            });
            this._icon.ease({
                scale_x: ZOOM, scale_y: ZOOM,
                duration: ZOOM_MS, mode: Clutter.AnimationMode.EASE_IN_CUBIC,
            });
        }
        screen.ease({
            opacity: 0,
            delay: entering ? ZOOM_FADE_AFTER_MS : 0,
            duration: entering ? ZOOM_MS - ZOOM_FADE_AFTER_MS : FADE_MS,
            mode: entering
                ? Clutter.AnimationMode.EASE_IN_OUT_QUAD
                : Clutter.AnimationMode.EASE_OUT_QUAD,
            onStopped: () => screen.destroy(),
        });
        this._remember(false);
    }

    // All but the wait for the start-up to end, which may still be wanted.
    _unwatch() {
        global.stage.disconnectObject(this);
        Main.sessionMode.disconnectObject(this);
        Main.overview.disconnectObject(this);
        this._settings.disconnectObject(this);
        if (this._timeoutId)
            GLib.source_remove(this._timeoutId);
        this._timeoutId = 0;
        this._stopWaiting();
    }

    destroy() {
        Main.layoutManager.disconnectObject(this);
        this._unwatch();
        if (this._screen) {
            this._screen.destroy();
            this._screen = null;
            this._remember(false);
        }
    }
}
