// A minimal app menu: a search field with app icons below. Apps can be put in
// folders, which are GNOME's own: drag one app onto another to make one, or
// onto a folder to add it. Searching looks through all of them at once.
import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Pango from 'gi://Pango';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as AppFavorites from 'resource:///org/gnome/shell/ui/appFavorites.js';
import * as DND from 'resource:///org/gnome/shell/ui/dnd.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {ensureActorVisibleInScrollView} from 'resource:///org/gnome/shell/misc/animationUtils.js';

import {AppFolders} from './appFolders.js';

// Keys pressed in `actor`, before it handles them: handler(keysym) returns
// whether it took the key. GNOME 51 has key controllers; before it the
// event is caught on its way.
function onKeys(actor, name, handler) {
    if (Clutter.KeyController) {
        const keys = new Clutter.KeyController();
        keys.connect('key-press', () => handler(keys.get_key()[1]));
        actor.add_action_full(name, Clutter.EventPhase.CAPTURE, keys);
    } else {
        actor.connect('captured-event', (_a, event) =>
            event.type() === Clutter.EventType.KEY_PRESS
                ? handler(event.get_key_symbol()) : Clutter.EVENT_PROPAGATE);
    }
}
import {Menus} from './dock/menu.js';

const COLUMNS = 6;
const ICON_SIZE = 56;
const NEW_FOLDER = 'New folder';
const MAX_WIDTH = 780;
const MAX_HEIGHT = 560; // some four rows; the rest is scrolled to
const HEIGHT_SHARE = 0.72; // at most, on a low screen

export class Launcher {
    constructor(showApp, hint = 'Search apps…') {
        this._showApp = showApp;
        this._hint = hint;
        this._actor = null;
        this._grab = null;
        this._apps = [];
        this._cells = [];
        this._selected = 0;
        this._folders = null;
        this._folder = null; // the id of the one that is open
        this._menus = new Menus(() => St.Side.TOP);
        this._refillId = 0;
    }

    get isOpen() {
        return this._actor !== null;
    }

    // False if the menu could not be opened.
    toggle() {
        if (!this.isOpen)
            return this.open();
        this.close();
        return true;
    }

    open() {
        if (this.isOpen || Main.sessionMode.isLocked || Main.modalCount > 0 ||
            Main.overview.visible)
            return false;
        const monitor = Main.layoutManager.primaryMonitor;
        const width = Math.min(MAX_WIDTH, monitor.width - 80);
        const height = Math.min(MAX_HEIGHT, Math.round(monitor.height * HEIGHT_SHARE));

        this._actor = new St.Widget({
            style_class: 'gnome-canvas-launcher-shade',
            reactive: true,
            x: monitor.x, y: monitor.y,
            width: monitor.width, height: monitor.height,
        });
        // The grab is taken last: if anything fails, no input is left captured.
        try {
            const panel = new St.BoxLayout({
                style_class: 'gnome-canvas-launcher',
                orientation: Clutter.Orientation.VERTICAL,
                reactive: true,
                x: Math.round((monitor.width - width) / 2),
                y: Math.round((monitor.height - height) / 2),
                width, height,
            });
            this._entry = new St.Entry({
                style_class: 'gnome-canvas-launcher-search',
                hint_text: this._hint,
                can_focus: true,
                x_expand: true,
            });
            this._list = new St.BoxLayout({
                orientation: Clutter.Orientation.VERTICAL,
                x_align: Clutter.ActorAlign.CENTER,
            });
            this._scroll = new St.ScrollView({
                child: this._list,
                x_expand: true,
                y_expand: true,
            });
            // Its drag-to-scroll would take the drags that move an app.
            for (const action of this._scroll.get_actions()) {
                if (action instanceof Clutter.PanGesture)
                    action.enabled = false;
            }
            panel.add_child(this._entry);
            panel.add_child(this._folderBar());
            panel.add_child(this._scroll);
            this._actor.add_child(panel);
            Main.layoutManager.uiGroup.add_child(this._actor);

            this._cellWidth = Math.floor((width - 48) / COLUMNS);
            // A click beside the panel closes it. Presses on the icons pass
            // through here too: stopping one would cancel the button's click
            // gesture, and the app would never start.
            this._actor.connect('button-press-event', (_a, event) => {
                if (global.stage.get_event_actor(event) !== this._actor)
                    return Clutter.EVENT_PROPAGATE;
                this.close();
                return Clutter.EVENT_STOP;
            });
            this._entry.clutter_text.connect('text-changed', () => this._fill());
            // The text field takes Enter and the left and right arrows for
            // itself. Enter comes back as `activate`; the arrows have to be
            // caught before they reach it, as GNOME's own search does.
            this._entry.clutter_text.connect('activate', () => this._launchSelected());
            onKeys(this._entry, 'gnome-canvas-keys', key => this._onKey(key));

            this._apps = this._installedApps();
            this._folder = null;
            this._folders = new AppFolders(() => this._fillSoon());
            this._fill();
            // OVERVIEW mode lets the Super key through, to close this again.
            this._grab = Main.pushModal(this._actor, {actionMode: Shell.ActionMode.OVERVIEW});
            this._entry.grab_key_focus();
        } catch (e) {
            console.error(e, 'gnome-canvas: could not open the app menu');
            this.close();
        }
        return this.isOpen;
    }

    close() {
        // A name still being typed is kept.
        this._rename();
        if (!this.isOpen)
            return;
        const actor = this._actor;
        this._actor = null;
        this._menus.close();
        if (this._refillId)
            global.compositor.get_laters().remove(this._refillId);
        this._refillId = 0;
        this._folders?.destroy();
        this._folders = this._folder = null;
        if (this._grab)
            Main.popModal(this._grab);
        this._grab = null;
        actor.destroy();
        this._entry = this._list = this._scroll = null;
        this._bar = this._back = this._title = this._shownName = null;
        this._apps = [];
        this._cells = [];
    }

    // Favourites first, then everything else by name.
    _installedApps() {
        const system = Shell.AppSystem.get_default();
        const favorites = AppFavorites.getAppFavorites().getFavorites();
        const others = system.get_installed()
            .filter(info => {
                try {
                    info.get_id(); // throws for badly encoded .desktop files
                    return info.should_show();
                } catch {
                    return false;
                }
            })
            .map(info => system.lookup_app(info.get_id()))
            .filter(app => app && !favorites.includes(app))
            .sort((a, b) => a.get_name().localeCompare(b.get_name()));
        return [...favorites, ...others];
    }

    _matches() {
        const query = this._entry.get_text().trim();
        if (!query)
            return this._apps;
        // GNOME's own search: groups of ids, best group first.
        const system = Shell.AppSystem.get_default();
        return Shell.AppSystem.search(query).flat()
            .map(id => system.lookup_app(id))
            .filter(app => app?.get_app_info()?.should_show());
    }

    // Above the apps of an open folder: the way back, and its name to change.
    _folderBar() {
        this._bar = new St.BoxLayout({
            style_class: 'gnome-canvas-launcher-folder-bar', visible: false,
        });
        this._back = new St.Button({
            style_class: 'gnome-canvas-launcher-back', can_focus: true,
            label: '‹  All apps', accessible_name: 'All apps',
        });
        this._back.connect('clicked', () => this._openFolder(null));
        // An app dropped here leaves the folder.
        this._back._delegate = {
            handleDragOver: source => (source.launcherApp && this._folder
                ? DND.DragMotionResult.MOVE_DROP : DND.DragMotionResult.CONTINUE),
            acceptDrop: source => {
                if (!source.launcherApp || !this._folder)
                    return false;
                this._folders.remove(this._folder, source.launcherApp.get_id(), this._apps);
                return true;
            },
        };
        this._title = new St.Entry({
            style_class: 'gnome-canvas-launcher-folder-name', can_focus: true,
            x_expand: true, accessible_name: 'Folder name',
        });
        this._title.clutter_text.connect('activate', () => {
            this._rename();
            this._entry.grab_key_focus();
        });
        this._title.clutter_text.connect('key-focus-out', () => this._rename());
        onKeys(this._title, 'gnome-canvas-name-keys', key => {
            if (key !== Clutter.KEY_Escape)
                return Clutter.EVENT_PROPAGATE;
            // The name as it was.
            this._title.text = this._shownName ?? '';
            this._entry.grab_key_focus();
            return Clutter.EVENT_STOP;
        });
        this._bar.add_child(this._back);
        this._bar.add_child(this._title);
        return this._bar;
    }

    _rename() {
        if (!this.isOpen || !this._folder)
            return;
        const name = this._title.text.trim();
        if (name && name !== this._shownName) {
            this._shownName = name;
            this._folders.rename(this._folder, name);
        }
    }

    _openFolder(id) {
        // A click on a button does not take the focus from the name.
        this._rename();
        this._shownName = null;
        this._folder = id;
        this._fill();
        this._scroll.vadjustment.value = 0;
        this._entry.grab_key_focus();
    }

    // Not while the click or drop that changed something is still being
    // handled: the icons are about to be replaced.
    _fillSoon() {
        if (this._refillId || !this.isOpen)
            return;
        this._refillId = global.compositor.get_laters().add(Meta.LaterType.BEFORE_REDRAW, () => {
            this._refillId = 0;
            const at = this._scroll.vadjustment.value;
            const selected = this._selected;
            this._fill();
            this._select(selected);
            this._scroll.vadjustment.value = at;
            return GLib.SOURCE_REMOVE;
        });
    }

    // What there is to show: [{app} or {folder}].
    _items() {
        if (this._entry.get_text().trim())
            return this._matches().map(app => ({app}));
        const folders = this._folders.list(this._apps);
        const open = folders.find(f => f.id === this._folder);
        if (open)
            return open.apps.map(app => ({app, within: open}));
        this._folder = null;
        const grouped = new Set(folders.flatMap(f => f.apps));
        return [
            ...folders.map(folder => ({folder})),
            ...this._apps.filter(app => !grouped.has(app)).map(app => ({app})),
        ];
    }

    _fill() {
        this._menus.close();
        this._list.destroy_all_children();
        this._cells = [];
        const searching = !!this._entry.get_text().trim();
        const items = this._items();
        const within = items[0]?.within;
        this._bar.visible = !!this._folder && !searching;
        if (within && this._shownName !== within.name) {
            this._shownName = within.name;
            this._title.text = within.name;
        }
        let row = null;
        for (const item of items) {
            if (this._cells.length % COLUMNS === 0) {
                row = new St.BoxLayout();
                this._list.add_child(row);
            }
            const button = this._cell(item, searching);
            row.add_child(button);
            this._cells.push({...item, button, row});
        }
        this._select(0);
    }

    _cell(item, searching) {
        const {app, folder} = item;
        const content = new St.BoxLayout({orientation: Clutter.Orientation.VERTICAL});
        const icon = app ? app.create_icon_texture(ICON_SIZE) : this._folderIcon(folder);
        icon.x_align = Clutter.ActorAlign.CENTER;
        content.add_child(icon);
        const label = new St.Label({
            text: app ? app.get_name() : folder.name,
            x_align: Clutter.ActorAlign.CENTER,
        });
        label.clutter_text.ellipsize = Pango.EllipsizeMode.END;
        content.add_child(label);
        const button = new St.Button({
            style_class: 'gnome-canvas-launcher-app',
            child: content,
            width: this._cellWidth,
            reactive: true,
            track_hover: true,
            button_mask: St.ButtonMask.ONE | St.ButtonMask.THREE,
        });
        button.connect('clicked', (_button, clicked) => {
            if (clicked === Clutter.BUTTON_SECONDARY)
                this._itemMenu(item);
            else if (app)
                this._launch(app);
            else
                this._openFolder(folder.id);
        });
        // Search results are not arranged.
        if (!searching)
            this._makeDraggable(button, item);
        return button;
    }

    // The first four of its apps.
    _folderIcon({apps}) {
        const box = new St.Widget({
            style_class: 'gnome-canvas-launcher-folder',
            layout_manager: new Clutter.GridLayout({
                column_homogeneous: true, row_homogeneous: true,
                column_spacing: 2, row_spacing: 2,
            }),
            width: ICON_SIZE, height: ICON_SIZE,
        });
        apps.slice(0, 4).forEach((app, i) => box.layout_manager.attach(
            app.create_icon_texture(Math.floor(ICON_SIZE / 2) - 6), i % 2, i >> 1, 1, 1));
        return box;
    }

    _makeDraggable(button, {app, folder, within}) {
        // An app dropped on a folder goes into it; on another app outside a
        // folder, the two make a new one.
        const takes = source => !!source.launcherApp && !within &&
            source.launcherApp !== app;
        button._delegate = {
            launcherApp: app,
            getDragActor: () => (app ?? folder.apps[0]).create_icon_texture(ICON_SIZE),
            getDragActorSource: () => button,
            handleDragOver: source => {
                if (!takes(source))
                    return DND.DragMotionResult.CONTINUE;
                button.add_style_pseudo_class('drop');
                return DND.DragMotionResult.MOVE_DROP;
            },
            acceptDrop: source => {
                if (!takes(source))
                    return false;
                const id = source.launcherApp.get_id();
                if (folder)
                    this._folders.add(folder.id, id);
                else
                    this._folders.create(NEW_FOLDER, [app.get_id(), id]);
                return true;
            },
        };
        button.connect('notify::hover', () => {
            if (!button.hover)
                button.remove_style_pseudo_class('drop');
        });
        if (!app)
            return;
        const draggable = DND.makeDraggable(button, {dragActorOpacity: 220});
        draggable.connect('drag-begin', () => {
            this._menus.close();
            // Or letting go would also start it.
            button.fake_release();
        });
    }

    _itemMenu({app, folder, within}) {
        const cell = this._cells.find(c => c.app === app && c.folder?.id === folder?.id);
        if (!cell)
            return;
        this._menus.openAtPointer(cell.button, menu => {
            if (folder) {
                menu.addAction('Open', () => this._openFolder(folder.id));
                menu.addAction('Rename', () => {
                    this._openFolder(folder.id);
                    this._title.grab_key_focus();
                    this._title.clutter_text.set_selection(0, -1);
                });
                menu.addAction('Ungroup', () => this._folders.dissolve(folder.id));
                return;
            }
            const id = app.get_id();
            menu.addAction('Open', () => this._launch(app));
            if (within) {
                menu.addAction(`Remove from ${within.name}`,
                    () => this._folders.remove(within.id, id, this._apps));
            } else if (!this._entry.get_text().trim()) {
                menu.addAction('New folder with this app',
                    () => this._folders.create(NEW_FOLDER, [id]));
                for (const other of this._folders.list(this._apps)) {
                    menu.addAction(`Add to ${other.name}`,
                        () => this._folders.add(other.id, id));
                }
            }
        });
    }

    _select(index) {
        this._cells[this._selected]?.button.remove_style_pseudo_class('selected');
        this._selected = Math.min(Math.max(index, 0), Math.max(this._cells.length - 1, 0));
        const cell = this._cells[this._selected];
        if (!cell)
            return;
        cell.button.add_style_pseudo_class('selected');
        if (this._grab)
            ensureActorVisibleInScrollView(this._scroll, cell.button);
    }

    _launch(app) {
        this.close();
        this._showApp(app);
    }

    _launchSelected() {
        const cell = this._cells[this._selected];
        if (cell?.app)
            this._launch(cell.app);
        else if (cell)
            this._openFolder(cell.folder.id);
    }

    _onKey(key) {
        // Left and right move through the icons too, not the text cursor.
        const moves = {
            [Clutter.KEY_Left]: -1,
            [Clutter.KEY_Right]: 1,
            [Clutter.KEY_Up]: -COLUMNS,
            [Clutter.KEY_Down]: COLUMNS,
            [Clutter.KEY_Tab]: 1,
            [Clutter.KEY_ISO_Left_Tab]: -1,
        };
        if (key === Clutter.KEY_Escape && this._folder && !this._entry.get_text())
            this._openFolder(null);
        else if (key === Clutter.KEY_Escape)
            this.close();
        else if (key === Clutter.KEY_KP_Enter)
            this._launchSelected();
        else if (key in moves)
            this._select(this._selected + moves[key]);
        else
            return Clutter.EVENT_PROPAGATE;
        return Clutter.EVENT_STOP;
    }

    destroy() {
        this.close();
    }
}
