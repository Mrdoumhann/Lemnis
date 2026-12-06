// GNOME's menus in the theme's colours: a second sheet beside the theme's,
// made from GNOME's own stylesheet.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {menuCss} from './menuCss.js';
import {currentTheme, luminance, THEME_KEYS} from './themes.js';

const DELAY = 80; // ms, as for the theme's own sheet

export class MenuStyle {
    constructor(settings) {
        this._settings = settings;
        this._file = null; // the one that is loaded
        this._made = null; // what it was made from
        this._waitId = 0;
        this._folder = GLib.build_filenamev([GLib.get_user_cache_dir(), 'gnome-canvas']);
        for (const key of [...THEME_KEYS, 'theme-gnome-menus'])
            settings.connectObject(`changed::${key}`, () => this._soon(), this);
        // GNOME's sheet changes with light and dark and with high contrast.
        // Also told of every sheet loaded, ours among them: _apply sees that
        // nothing it goes by has changed.
        St.ThemeContext.get_for_stage(global.stage).connectObject(
            'changed', () => this._soon(), this);
        Main.sessionMode.connectObject('updated', () => this._soon(), this);
        this._apply();
    }

    _soon() {
        this._waitId ||= GLib.timeout_add(GLib.PRIORITY_DEFAULT, DELAY, () => {
            this._waitId = 0;
            try {
                this._apply();
            } catch (e) {
                console.error(e, 'gnome-canvas: GNOME’s menus could not be themed');
            }
            return GLib.SOURCE_REMOVE;
        });
    }

    get _theme() {
        return St.ThemeContext.get_for_stage(global.stage).get_theme();
    }

    // The sheet to recolour for a theme, or null if the menus are to be left
    // alone: when switched off, on the lock screen, and with high contrast,
    // which is there to be seen.
    _source(theme) {
        if (!this._settings.get_boolean('theme-gnome-menus') || Main.sessionMode.isLocked ||
            St.Settings.get().high_contrast)
            return null;
        const used = this._theme.default_stylesheet;
        if (!used)
            return null;
        // GNOME's dark and light sheets raise things in different ways: the
        // theme decides which suits it, whichever the Shell wears.
        const wanted = luminance(theme.popup) > luminance(theme.text) ? 'light' : 'dark';
        const twin = Gio.File.new_for_uri(
            used.get_uri().replace(/-(dark|light)\.css$/, `-${wanted}.css`));
        return twin.query_exists(null) ? twin : used;
    }

    _apply() {
        const theme = currentTheme(this._settings);
        const source = this._source(theme);
        if (!source) {
            this._unload();
            return;
        }
        const made = `${source.get_uri()} ${JSON.stringify(theme)}`;
        if (made === this._made)
            return;
        const [, bytes] = source.load_contents(null);
        const css = menuCss(new TextDecoder().decode(bytes), theme);
        GLib.mkdir_with_parents(this._folder, 0o700);
        const file = Gio.File.new_for_path(
            GLib.build_filenamev([this._folder, 'menus.css']));
        this._unload();
        file.replace_contents(new TextEncoder().encode(css), null, false,
            Gio.FileCreateFlags.REPLACE_DESTINATION, null);
        this._theme.load_stylesheet(file);
        this._file = file;
        this._made = made;
    }

    _unload() {
        const file = this._file;
        this._file = this._made = null;
        if (file)
            this._theme.unload_stylesheet(file);
    }

    destroy() {
        this._settings.disconnectObject(this);
        St.ThemeContext.get_for_stage(global.stage).disconnectObject(this);
        Main.sessionMode.disconnectObject(this);
        if (this._waitId)
            GLib.source_remove(this._waitId);
        this._waitId = 0;
        this._unload();
    }
}
