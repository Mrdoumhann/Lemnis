// The apps that are running and have no shortcut of their own: with the top bar
// gone, this is where they are seen. Those with a shortcut show a dot on it.
import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import St from 'gi://St';

import {loadJson, saveJson} from '../store.js';
import {stableOrder} from './appOrder.js';
import {appTile, markInUse, openApp, TILE_GAP, tileRows} from './appTiles.js';
import {tileGeometry} from './layout.js';
import {dockScrollView} from './scroll.js';
import {isOwn, onOwnChanged} from '../ownWindows.js';

const SHORTCUTS = 'dock-shortcuts-data';

export class Running {
    // actions: {expectWindow, showApp}, as for the shortcuts. onShown() is
    // called when the card comes or goes.
    constructor(settings, menus, actions, onShown) {
        this._settings = settings;
        this._menus = menus;
        this._actions = actions;
        this._onShown = onShown;
        this._apps = Shell.AppSystem.get_default();
        this._tracker = Shell.WindowTracker.get_default();
        this._order = [];
        this._tiles = new Map(); // app id -> {button, dot}
        this._shown = null; // what the tiles were last built from
        this._laterId = 0;
        this._width = 256;
        this._mode = 'open';
        this._metrics = {scale: 1, padding: 6, icon: 40};
        this.actor = new St.BoxLayout({
            orientation: Clutter.Orientation.VERTICAL, visible: false,
        });
        this._scroll = dockScrollView();
        this._rows = new St.BoxLayout({
            style: `spacing: ${TILE_GAP}px;`, orientation: Clutter.Orientation.VERTICAL,
        });
        this._scroll.set_child(this._rows);
        this.actor.add_child(this._scroll);
        // GNOME going away takes the tiles first, then runs what waits:
        // nothing is left to wait.
        this.actor.connect('destroy', () => this._stop());

        this._stopOwn = onOwnChanged(() => this._syncSoon());
        this._apps.connectObject(
            'app-state-changed', () => this._syncSoon(),
            'installed-changed', () => {
                this._shown = null;
                this._syncSoon();
            }, this);
        this._tracker.connectObject('notify::focus-app', () => this._highlight(), this);
        settings.connectObject(
            `changed::${SHORTCUTS}`, () => this._syncSoon(),
            'changed::dock-shortcuts', () => this._syncSoon(),
            'changed::dock-tile', () => this._rebuild(), this);
        this._sync();
    }

    // The ids that have a shortcut, which shows them already.
    get _pinned() {
        if (!this._settings.get_boolean('dock-shortcuts'))
            return new Set();
        const saved = loadJson(this._settings, SHORTCUTS, []);
        return new Set(Array.isArray(saved) ? saved.map(s => s?.app).filter(Boolean) : []);
    }

    // Apps change state several times over as they start and stop.
    _syncSoon() {
        if (this._laterId)
            return;
        this._laterId = GLib.idle_add(GLib.PRIORITY_DEFAULT_IDLE, () => {
            this._laterId = 0;
            this._sync();
            return GLib.SOURCE_REMOVE;
        });
    }

    _sync() {
        if (this._stopped)
            return;
        // Not Lemnis's own widget windows: they are widgets, not apps.
        const running = this._apps.get_running().filter(app => !app.get_windows().length ||
            !app.get_windows().every(w => isOwn(w)));
        this._byId = new Map(running.map(app => [app.get_id(), app]));
        this._order = stableOrder(this._order, [...this._byId.keys()]);
        const pinned = this._pinned;
        const ids = this._order.filter(id => !pinned.has(id));
        if (this._shown !== null && ids.join('\n') === this._shown.join('\n')) {
            this._highlight();
            return;
        }
        this._shown = ids;
        this._rebuild();
    }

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
        this._rebuild();
    }

    _rebuild() {
        // A menu of ours would be left without its tile.
        this._menus.closeFor(this.actor);
        this._rows.destroy_all_children();
        this._tiles.clear();
        const ids = this._shown ?? [];
        const size = tileGeometry(this._metrics, this._mode, this._width, TILE_GAP,
            this._settings.get_string('dock-tile') === 'large');
        const look = {metrics: this._metrics, mode: this._mode};
        const tiles = ids.map(id => {
            const app = this._byId.get(id);
            const tile = appTile(look, app, size, clicked => {
                if (clicked === Clutter.BUTTON_SECONDARY)
                    this._menu(tile.button, app);
                else
                    openApp(app, clicked === Clutter.BUTTON_MIDDLE, this._actions);
            });
            this._tiles.set(id, tile);
            return tile.button;
        });
        // Never squeezed to less than one whole row.
        this._scroll.style = `min-height: ${size.height}px;`;
        tileRows(this._rows, tiles, size.columns);
        this._highlight();
        // With nothing to show there is no card.
        const visible = tiles.length > 0;
        if (this.actor.visible !== visible) {
            this.actor.visible = visible;
            this._onShown?.();
        }
    }

    _highlight() {
        markInUse(new Map([...this._tiles].map(([id, {dot}]) => [id, dot])),
            this._tracker.focus_app?.get_id());
    }

    _menu(button, app) {
        this._menus.openAtPointer(button, menu => {
            menu.addAction('Open', () => openApp(app, false, this._actions));
            if (app.can_open_new_window())
                menu.addAction('New window', () => openApp(app, true, this._actions));
            // An app without a file of its own cannot be found again later.
            if (!app.is_window_backed())
                menu.addAction('Add to shortcuts', () => this._pin(app.get_id()));
            menu.addAction('Quit', () => app.request_quit());
        });
    }

    _pin(id) {
        const saved = loadJson(this._settings, SHORTCUTS, []);
        const list = Array.isArray(saved) ? saved : [];
        if (!list.some(s => s?.app === id))
            saveJson(this._settings, SHORTCUTS, [...list, {app: id}]);
        // Pinned apps are seen on their shortcut.
        if (!this._settings.get_boolean('dock-shortcuts'))
            this._settings.set_boolean('dock-shortcuts', true);
    }

    setActive() {}

    _stop() {
        if (this._stopped)
            return;
        this._stopped = true;
        this._stopOwn?.();
        if (this._laterId)
            GLib.source_remove(this._laterId);
        this._laterId = 0;
        this._apps.disconnectObject(this);
        this._tracker.disconnectObject(this);
        this._settings.disconnectObject(this);
        this._onShown = null;
    }

    destroy() {
        this._stop();
        this._tiles.clear();
        this.actor.destroy();
    }
}
