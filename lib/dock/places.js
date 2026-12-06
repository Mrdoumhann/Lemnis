// The user's own shortcuts: square tiles for apps, folders, the trash and the
// like, and a + tile to add more.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {Launcher} from '../launcher.js';
import {loadJson, saveJson} from '../store.js';
import {showToast} from '../toast.js';
import {
    appTile, iconSize, labelStyle, markInUse, openApp, TILE_GAP, tileButton, tileRows,
} from './appTiles.js';
import {appsIcon} from './appsIcon.js';
import {tileGeometry} from './layout.js';
import {openUri} from './open.js';
import {dockScrollView} from './scroll.js';

const folderUri = path => (path ? Gio.File.new_for_path(path).get_uri() : null);

// The places offered by name in the + menu.
function suggestions() {
    const special = dir => folderUri(GLib.get_user_special_dir(dir));
    return [
        {name: 'Trash', uri: 'trash:///'},
        {name: 'Desktop', uri: special(GLib.UserDirectory.DIRECTORY_DESKTOP)},
        {name: 'Home', uri: folderUri(GLib.get_home_dir())},
        {name: 'Downloads', uri: special(GLib.UserDirectory.DIRECTORY_DOWNLOAD)},
    ].filter(s => s.uri);
}

export class Places {
    // showApp(app) brings an app to the user, starting it if needed.
    // hiddenDisks() and showDisk(key): disk cards that can be put back.
    constructor(settings, menus, extensionPath, expectWindow, showApp, hiddenDisks,
        showDisk, showAllApps) {
        this._showAllApps = showAllApps;
        this._openUri = uri => {
            Main.overview.hide();
            openUri(uri, expectWindow);
        };
        this._expectWindow = expectWindow;
        this._showApp = showApp;
        this._hiddenDisks = hiddenDisks;
        this._showDisk = showDisk;
        this._apps = Shell.AppSystem.get_default();
        this._dots = new Map(); // app id -> the dot shown while it runs
        this._chooser = new Launcher(app => this.addApp(app.get_id()), 'Add an app to the dock…');
        this._chooserId = 0;
        this._apps.connectObject(
            'app-state-changed', (_s, app) => this._syncDot(app),
            'installed-changed', () => this._rebuild(), this);
        this._settings = settings;
        this._tracker = Shell.WindowTracker.get_default();
        this._tracker.connectObject('notify::focus-app', () => this._highlight(), this);
        this._menus = menus;
        this._path = extensionPath;
        this._width = 256;
        this._growsBack = false;
        this._mode = 'open';
        this._metrics = {scale: 1, padding: 6, icon: 40};
        this._picker = null;
        this._tiles = new Map(); // uri -> icon
        this._cancel = new Gio.Cancellable();
        this.actor = new St.BoxLayout({orientation: Clutter.Orientation.VERTICAL});
        this._scroll = dockScrollView();
        this._rows = new St.BoxLayout({
            style: `spacing: ${TILE_GAP}px;`, orientation: Clutter.Orientation.VERTICAL,
        });
        this._scroll.set_child(this._rows);
        this.actor.add_child(this._scroll);

        // The trash can's icon shows whether it is empty.
        try {
            this._trash = Gio.File.new_for_uri('trash:///')
                .monitor_directory(Gio.FileMonitorFlags.NONE, null);
            this._trash.connect('changed', () => this._describe('trash:///'));
        } catch (e) {
            console.error(e, 'gnome-canvas: the trash is not watched');
            this._trash = null;
        }
        settings.connectObject(
            'changed::dock-shortcuts-data', () => this._rebuild(),
            'changed::dock-tile', () => this._rebuild(),
            'changed::dock-apps-icon', () => this._rebuild(),
            'changed::dock-apps-icon-file', () => this._rebuild(), this);
    }

    get _saved() {
        const saved = loadJson(this._settings, 'dock-shortcuts-data', []);
        return Array.isArray(saved) ? saved.filter(
            s => typeof s?.uri === 'string' || typeof s?.app === 'string') : [];
    }

    _save(list) {
        saveJson(this._settings, 'dock-shortcuts-data', list);
    }

    add(uri, name = null) {
        if (!this._saved.some(s => s.uri === uri))
            this._save([...this._saved, {uri, name}]);
    }

    addApp(app) {
        if (!this._saved.some(s => s.app === app))
            this._save([...this._saved, {app}]);
    }

    // In a strip: one row of icons.
    setSize(width, mode, metrics) {
        // Laid out again for any setting or theme change: the tiles are only
        // made again when what they are made from changed.
        const sized = JSON.stringify([width, mode, metrics]);
        if (sized === this._sized)
            return;
        this._sized = sized;
        this._width = width;
        this._mode = mode;
        this._metrics = metrics;
        this._narrow = mode === 'narrow' || mode === 'strip';
        this._horizontal = mode === 'strip';
        this._rebuild();
    }

    // back: the free room is before the shortcuts, above them or, in the strip,
    // to their left. The + goes there and they fill towards it.
    setGrowsBack(back) {
        if (back === this._growsBack)
            return;
        this._growsBack = back;
        this._rebuild();
    }

    _rebuild() {
        // Its tiles are about to go; a menu of another card stays.
        this._menus.closeFor(this.actor);
        this._rows.destroy_all_children();
        this._tiles.clear();
        this._dots.clear();
        const size = tileGeometry(
            this._metrics, this._mode, this._width, TILE_GAP, this._large);
        const perRow = size.columns;
        // An app that is not installed keeps its place but has no tile.
        const tiles = [this._appsTile(size), ...this._saved.map(s => (s.app
            ? this._appTile(s, size) : this._tile(s, size))).filter(Boolean),
        this._addTile(size)];
        // Never squeezed to less than one whole row.
        this._scroll.style = `min-height: ${size.height}px;`;
        // Filling backwards, the rows are stacked upwards, so that the one with
        // room left in it, and the +, are at the top.
        tileRows(this._rows, tiles, perRow,
            {back: this._growsBack, horizontal: this._horizontal});
        this._highlight();
    }

    _highlight() {
        markInUse(this._dots, this._tracker.focus_app?.get_id());
    }

    get _large() {
        return this._settings.get_string('dock-tile') === 'large';
    }

    get _look() {
        return {metrics: this._metrics, mode: this._mode};
    }

    _tile({uri, name: saved}, size) {
        const name = suggestions().find(s => s.uri === uri)?.name ?? saved;
        const button = tileButton(this._look, size, name ?? uri);
        const content = new St.BoxLayout({
            style_class: 'gnome-canvas-tile-content', orientation: Clutter.Orientation.VERTICAL,
            x_align: Clutter.ActorAlign.CENTER, y_align: Clutter.ActorAlign.CENTER,
        });
        const icon = new St.Icon({
            icon_name: 'folder', icon_size: iconSize(this._look, size),
        });
        const label = new St.Label({
            text: name ?? Gio.File.new_for_uri(uri).get_basename() ?? uri,
            style: labelStyle(this._look, size), x_align: Clutter.ActorAlign.CENTER,
        });
        // Narrow tiles are icons only; the name is still read out.
        label.visible = !this._narrow;
        content.add_child(icon);
        content.add_child(label);
        button.set_child(content);
        button.connect('clicked', (_b, clicked) => {
            if (clicked === Clutter.BUTTON_SECONDARY)
                this._tileMenu(button, uri);
            else
                this._openUri(uri);
        });
        this._tiles.set(uri, {icon, label, named: !!name});
        this._describe(uri);
        return button;
    }

    _appTile(entry, size) {
        const app = this._apps.lookup_app(entry.app);
        if (!app)
            return null;
        const {button, dot} = appTile(this._look, app, size, clicked => {
            if (clicked === Clutter.BUTTON_SECONDARY)
                this._appMenu(button, app, entry);
            else
                this._openApp(app, clicked === Clutter.BUTTON_MIDDLE);
        });
        this._dots.set(entry.app, dot);
        this._syncDot(app);
        return button;
    }

    _syncDot(app) {
        const dot = this._dots.get(app.get_id());
        if (dot)
            dot.opacity = app.state === Shell.AppState.STOPPED ? 0 : 255;
    }

    _openApp(app, another) {
        openApp(app, another,
            {expectWindow: this._expectWindow, showApp: this._showApp});
    }

    _appMenu(button, app, entry) {
        this._menus.openAtPointer(button, menu => {
            menu.addAction('Open', () => this._openApp(app, false));
            if (app.get_windows().length && app.can_open_new_window())
                menu.addAction('New window', () => this._openApp(app, true));
            if (app.state !== Shell.AppState.STOPPED)
                menu.addAction('Quit', () => app.request_quit());
            this._orderItems(menu, entry);
        });
    }

    _orderItems(menu, entry) {
        const same = s => (entry.app ? s.app === entry.app : s.uri === entry.uri);
        const index = this._saved.findIndex(same);
        const shift = step => {
            const list = this._saved;
            const [item] = list.splice(index, 1);
            list.splice(index + step, 0, item);
            this._save(list);
        };
        if (index > 0)
            menu.addAction('Move earlier', () => shift(-1));
        if (index < this._saved.length - 1)
            menu.addAction('Move later', () => shift(1));
        menu.addAction('Remove shortcut',
            () => this._save(this._saved.filter(s => !same(s))));
    }

    // The place's own icon and, unless one was given, its name.
    _describe(uri) {
        if (!this._tiles.has(uri))
            return;
        Gio.File.new_for_uri(uri).query_info_async('standard::icon,standard::display-name',
            Gio.FileQueryInfoFlags.NONE, GLib.PRIORITY_DEFAULT, this._cancel,
            (file, result) => {
                let info = null;
                try {
                    info = file.query_info_finish(result);
                } catch (e) {
                    if (e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED))
                        return;
                }
                const tile = this._tiles.get(uri);
                if (!tile)
                    return;
                if (!info) {
                    // Gone, or not reachable just now.
                    tile.icon.icon_name = 'folder';
                    tile.icon.opacity = 110;
                    return;
                }
                tile.icon.gicon = info.get_icon();
                tile.icon.opacity = 255;
                if (!tile.named)
                    tile.label.text = info.get_display_name();
            });
    }

    _tileMenu(button, uri) {
        this._menus.openAtPointer(button, menu => {
            menu.addAction('Open', () => this._openUri(uri));
            this._orderItems(menu, {uri});
        });
    }

    // First of all: every app, as a start menu, with the system's logo (or
    // Lemnis's mark, or one's own picture).
    _appsGicon() {
        this._iconTheme ??= new St.IconTheme();
        const icon = appsIcon(this._settings.get_string('dock-apps-icon'),
            this._settings.get_string('dock-apps-icon-file'),
            // Logos often sit outside any theme, as icons/<name>.svg:
            // has_icon() misses those, a lookup finds them.
            name => !!this._iconTheme.lookup_icon(name, 64, 0), this._path);
        return icon.name ? new Gio.ThemedIcon({name: icon.name})
            : Gio.FileIcon.new(Gio.File.new_for_path(icon.path));
    }

    _appsTile(size) {
        const button = tileButton(this._look, size, 'Applications');
        button.add_style_class_name('gnome-canvas-apps-tile');
        const content = new St.BoxLayout({
            style_class: 'gnome-canvas-tile-content', orientation: Clutter.Orientation.VERTICAL,
            x_align: Clutter.ActorAlign.CENTER, y_align: Clutter.ActorAlign.CENTER,
        });
        content.add_child(new St.Icon({
            gicon: this._appsGicon(),
            icon_size: iconSize(this._look, size), x_align: Clutter.ActorAlign.CENTER,
        }));
        if (!this._narrow) {
            content.add_child(new St.Label({
                text: 'Applications', style: labelStyle(this._look, size),
                x_align: Clutter.ActorAlign.CENTER,
            }));
        }
        button.set_child(content);
        button.connect('clicked', (_b, clicked) => {
            if (clicked !== Clutter.BUTTON_SECONDARY)
                this._showAllApps?.();
        });
        return button;
    }

    _addTile(size) {
        const button = tileButton(this._look, size, 'Add shortcut');
        button.add_style_class_name('gnome-canvas-add');
        button.set_child(new St.Icon({
            icon_name: 'list-add-symbolic',
            icon_size: Math.round(iconSize(this._look, size) * 0.6),
        }));
        button.connect('clicked', () => this.openAddMenu(button));
        return button;
    }

    openAddMenu(button) {
        this._menus.open(button, menu => {
            menu.addAction('Add app…', () => this.chooseApp());
            const saved = this._saved;
            for (const {name, uri} of suggestions()) {
                if (!saved.some(s => s.uri === uri))
                    menu.addAction(name, () => this.add(uri));
            }
            menu.addAction('Choose folder…', () => this.pickFolder());
            for (const {key, name} of this._hiddenDisks())
                menu.addAction(`Add disk: ${name}`, () => this._showDisk(key));
        });
    }

    // Once the menu has let go of the input.
    chooseApp() {
        if (this._chooserId)
            return;
        Main.overview.hide();
        let tries = 10;
        this._chooserId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 150, () => {
            // Not while GNOME's overview is still closing.
            if (!this._chooser.open() && --tries > 0)
                return GLib.SOURCE_CONTINUE;
            this._chooserId = 0;
            return GLib.SOURCE_REMOVE;
        });
    }

    // GTK's folder chooser cannot run inside the Shell, so it is a small program
    // of its own that prints what was chosen.
    pickFolder() {
        if (this._picker)
            return;
        try {
            const picker = this._picker = Gio.Subprocess.new(
                ['gjs', '-m', `${this._path}/lib/dock/pickFolder.js`],
                Gio.SubprocessFlags.STDOUT_PIPE);
            picker.communicate_utf8_async(null, this._cancel, (process, result) => {
                try {
                    const [, output] = process.communicate_utf8_finish(result);
                    const uri = output.trim().split('\n').at(-1);
                    if (process.get_successful() && /^[a-z][a-z0-9+.-]*:/.test(uri))
                        this.add(uri);
                } catch (e) {
                    if (!e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED))
                        console.error(e, 'gnome-canvas: choosing a folder failed');
                }
                if (this._picker === process)
                    this._picker = null;
            });
        } catch (e) {
            this._picker = null;
            showToast(`Could not open the folder chooser: ${e.message}`);
        }
    }

    setActive(active) {
        if (active)
            this._describe('trash:///');
    }

    destroy() {
        this._cancel.cancel();
        if (this._chooserId)
            GLib.source_remove(this._chooserId);
        this._chooserId = 0;
        this._chooser.destroy();
        this._apps.disconnectObject(this);
        this._tracker.disconnectObject(this);
        this._dots.clear();
        this._picker?.force_exit();
        this._picker = null;
        this._trash?.cancel();
        this._settings.disconnectObject(this);
        this._tiles.clear();
        this.actor.destroy();
    }
}
