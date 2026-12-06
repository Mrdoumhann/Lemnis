// Gives the Shell the theme's colour rules, and gives them again when the theme
// changes.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';

import {themeCss} from './themeCss.js';
import {currentTheme, THEME_KEYS} from './themes.js';

// While a colour is being picked it changes many times a second, and each
// change restyles everything on screen.
const DELAY = 80; // ms

export class ThemeStyle {
    constructor(settings) {
        this._settings = settings;
        this._file = null; // the one that is loaded
        this._css = null;
        this._waitId = 0;
        this._folder = GLib.build_filenamev([GLib.get_user_cache_dir(), 'gnome-canvas']);
        for (const key of THEME_KEYS)
            settings.connectObject(`changed::${key}`, () => this._soon(), this);
        this._apply();
    }

    _soon() {
        this._waitId ||= GLib.timeout_add(GLib.PRIORITY_DEFAULT, DELAY, () => {
            this._waitId = 0;
            try {
                this._apply();
            } catch (e) {
                console.error(e, 'gnome-canvas: the theme could not be applied');
            }
            return GLib.SOURCE_REMOVE;
        });
    }

    // The Shell's theme of the moment. GNOME makes it anew now and then, and
    // takes the sheets added to the old one along.
    get _theme() {
        return St.ThemeContext.get_for_stage(global.stage).get_theme();
    }

    _apply() {
        const css = themeCss(currentTheme(this._settings));
        if (css === this._css)
            return;
        GLib.mkdir_with_parents(this._folder, 0o700);
        const file = Gio.File.new_for_path(
            GLib.build_filenamev([this._folder, 'theme.css']));
        this._unload();
        file.replace_contents(new TextEncoder().encode(css), null, false,
            Gio.FileCreateFlags.REPLACE_DESTINATION, null);
        this._theme.load_stylesheet(file);
        this._file = file;
        this._css = css;
    }

    _unload() {
        if (this._file)
            this._theme.unload_stylesheet(this._file);
        this._file = this._css = null;
    }

    destroy() {
        this._settings.disconnectObject(this);
        if (this._waitId)
            GLib.source_remove(this._waitId);
        this._waitId = 0;
        // Left loaded, it would stay until the Shell restarts.
        this._unload();
    }
}
