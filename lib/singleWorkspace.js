// One workspace: the canvas takes their place. GNOME is told to keep exactly
// one, and the workspace button at the left of the top bar is hidden.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

// In this order: a fixed number first, then the number.
const OVERRIDDEN = [
    {schema: 'org.gnome.mutter', key: 'dynamic-workspaces', value: () => new GLib.Variant('b', false)},
    {schema: 'org.gnome.desktop.wm.preferences', key: 'num-workspaces', value: () => new GLib.Variant('i', 1)},
];

export class SingleWorkspace {
    constructor(settings) {
        this._settings = settings;
        this._active = false;
        settings.connectObject('changed::single-workspace', () => this._sync(), this);
        // GNOME shows its top bar items again when the session mode changes.
        Main.sessionMode.connectObject('updated', () => this._syncButton(), this);
        this._sync();
    }

    _sync() {
        const wanted = this._settings.get_boolean('single-workspace');
        if (wanted)
            this._override();
        else
            this._restore();
        this._active = wanted;
        this._syncButton();
    }

    _syncButton() {
        const button = Main.panel.statusArea.activities?.container;
        if (!button)
            return;
        if (this._active)
            button.hide();
        else if (this._hidden && !Main.sessionMode.isLocked)
            button.show();
        this._hidden = this._active;
    }

    // The user's own values are kept in our settings, which survive a crash or
    // logout that skips disable(); a value is only saved when none is saved yet.
    _override() {
        for (const {schema, key, value} of OVERRIDDEN) {
            const target = new Gio.Settings({schema_id: schema});
            if (this._settings.get_string(`saved-${key}`) === '') {
                const own = target.get_user_value(key);
                this._settings.set_string(`saved-${key}`, own ? own.print(true) : 'default');
            }
            target.set_value(key, value());
        }
    }

    _restore() {
        for (const {schema, key} of OVERRIDDEN) {
            const saved = this._settings.get_string(`saved-${key}`);
            if (saved === '')
                continue;
            const target = new Gio.Settings({schema_id: schema});
            if (saved === 'default')
                target.reset(key);
            else
                target.set_value(key, GLib.Variant.parse(null, saved, null, null));
            this._settings.reset(`saved-${key}`);
        }
    }

    destroy() {
        this._settings.disconnectObject(this);
        Main.sessionMode.disconnectObject(this);
        this._restore();
        this._active = false;
        this._syncButton();
    }
}
