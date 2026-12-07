// The canvas's menus (the canvas menu, and the one for windows chosen with a
// rectangle) and what the screen's corners do. Methods of the extension
// (extension.js), here so that each file holds one thing.

import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import {CascadeMenuItem} from './cascadeMenu.js';
import {cornerKey, CORNERS, migrateCorner} from './corners.js';
import * as Geo from './geometry.js';
import {MenuTiles, ownIcon, pinIcon} from './menuTiles.js';
import {Minimap} from './minimap.js';
import {showToast} from './toast.js';
import {KINDS as WIDGET_KINDS} from './widgets/data.js';

export class CanvasMenus {
    // The canvas's entries in GNOME's desktop menu. Of GNOME's own only
    // Settings stays: the background and the displays are found there.
    _fillMenu(menu) {
        const settings = this._settings;
        for (const id of ['gnome-background-panel.desktop', 'gnome-display-panel.desktop']) {
            menu._settingsActions?.[id]?.destroy();
            delete menu._settingsActions?.[id];
        }
        // Nothing above Settings to set apart.
        for (const item of menu._getMenuItems()) {
            if (!(item instanceof PopupMenu.PopupSeparatorMenuItem))
                break;
            item.destroy();
        }
        menu.addAction('Show all', () => this._frameAll());
        // Once the menu has let go of the input.
        menu.addAction('Reveal windows', () => GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
            this._hotCorner?.open(true);
            return GLib.SOURCE_REMOVE;
        }));
        menu.addAction('Clean up windows', () => this._arranger.tidy());
        menu.addAction('Arrange in a row', () => this._arranger.lineUp());
        menu.addAction('Arrange in a column', () => this._arranger.stack());
        const undo = menu.addAction('Undo arrange', () => this._arranger.undoTidy());
        // It opens its own menu to the side.
        const widgets = new CascadeMenuItem('Add widget');
        // Notes are made and opened from the Notes widget.
        const widgetItems = WIDGET_KINDS.filter(([kind]) => kind !== 'note').map(([kind, name]) => [kind,
            widgets.menu.addAction(name, () => this._widgets?.add(kind, ...this._desktop.menuPoint))]);
        menu.addMenuItem(widgets);

        let syncing = false;
        const toggle = (title, keys) => {
            const item = new PopupMenu.PopupSwitchMenuItem(title, false);
            item.connect('toggled', (_item, state) => {
                if (!syncing)
                    keys.forEach(key => settings.set_boolean(key, state));
            });
            menu.addMenuItem(item);
            item.sync = () => item.setToggleState(keys.some(key => settings.get_boolean(key)));
            return item;
        };
        const toggles = [
            toggle('Snap to grid', ['snap-move', 'snap-resize']),
            toggle('Minimap', ['minimap']),
        ];
        menu.addAction('Lemnis settings', () => this.openPreferences());
        menu.connect('open-state-changed', (_menu, open) => {
            if (!open)
                return;
            undo.setSensitive(this._arranger.canUndo);
            // The minimap is in Lemnis's dock.
            toggles[1].visible = settings.get_boolean('dock');
            widgets.visible = !!this._widgets;
            for (const [kind, item] of widgetItems) {
                item.visible = !!this._widgets?.offers(kind);
                item.setSensitive(!!this._widgets?.canAdd(kind));
            }
            syncing = true;
            toggles.forEach(item => item.sync());
            syncing = false;
        });
    }

    // The menu for windows chosen with a rectangle: everything in it acts on
    // them alone.
    _fillSelectionMenu(menu) {
        // Kept here: the menu closes, and clears the marks, before the item acts.
        let picked = [];
        // The three most used, as square buttons side by side on top.
        const tiles = new MenuTiles(menu);
        const focus = tiles.add(ownIcon(this.path, 'focus'), 'Focus', () => this._focusOn(picked));
        const pin = tiles.add(pinIcon(this.path), 'Pin', () => {
            const pinning = picked.some(e => !e.userPinned);
            picked.forEach(e => pinning ? this._canvas.pin(e) : this._canvas.unpin(e));
        });
        const group = tiles.add(ownIcon(this.path, 'group'), 'Group', () => this._groups?.addAround(
            picked.filter(e => !e.userPinned)));
        const tidy = menu.addAction('Clean up', () => this._arranger.tidy(picked));
        const lineUp = menu.addAction('Arrange in a row', () => this._arranger.lineUp(picked));
        const stack = menu.addAction('Arrange in a column', () => this._arranger.stack(picked));
        menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        const reset = menu.addAction('Reset size', () => this._arranger.resetSizes(picked));
        const height = this._halfOrFull(menu, 'height', () => picked);
        const width = this._halfOrFull(menu, 'width', () => picked);
        const undo = menu.addAction('Undo arrange', () => this._arranger.undoTidy());
        menu.connect('open-state-changed', (_menu, open) => {
            if (!open) {
                this._selection.clear();
                return;
            }
            picked = [...this._selection.entries];
            const free = picked.filter(e => !e.userPinned);
            const placed = this._canvas.placedWindows();
            const arrangeable = free.filter(e => placed.includes(e) &&
                !e.win.get_transient_for());
            group.visible = !!this._groups?.enabled && free.length > 0;
            focus.reactive = arrangeable.length > 0;
            pin.label = free.length ? 'Pin' : 'Unpin';
            tidy.setSensitive(arrangeable.length > 1);
            lineUp.setSensitive(arrangeable.length > 1);
            stack.setSensitive(arrangeable.length > 1);
            reset.setSensitive(this._arranger.canResetSizes(picked));
            height.syncShare(picked);
            width.syncShare(picked);
            undo.setSensitive(this._arranger.canUndo);
        });
    }

    // "Height 50%", or "Height 100%" once they all have half; the same for the
    // width. chosen(): the windows it is for, or null for all of them.
    _halfOrFull(menu, side, chosen) {
        const name = side === 'height' ? 'Height' : 'Width';
        let share = 0.5;
        const item = menu.addAction(`${name} 50%`,
            () => this._arranger.sizeAll(side, share, chosen()));
        item.syncShare = windows => {
            share = this._arranger.hasSize(side, 0.5, windows) ? 1 : 0.5;
            item.label.text = `${name} ${share * 100}%`;
            item.setSensitive(this._arranger.canResize(windows));
        };
        return item;
    }

    // Fly so that the given windows fill the view; one alone is centred.
    _focusOn(entries) {
        const placed = this._canvas.placedWindows();
        const shown = entries.filter(e => placed.includes(e));
        if (shown.length === 1) {
            this._center(shown[0]);
            return;
        }
        if (!shown.length)
            return;
        const box = Geo.boundingBox(shown.map(e => this._canvas.worldRect(e)));
        this._motion.flyTo(Geo.fitCamera(box, this._canvas.currentArea));
    }

    // Before v28 there was one corner, which showed every window.
    _migrateCorner() {
        const old = this._settings.get_user_value('hot-corner');
        if (!old)
            return;
        const actions = migrateCorner(old.unpack());
        for (const corner of CORNERS)
            this._settings.set_string(cornerKey(corner), actions[corner]);
        this._settings.reset('hot-corner');
    }

    // ---- what a corner does, besides showing every window ---------------

    _cornerAction(action) {
        const canvas = this._canvas;
        const {camera} = canvas;
        switch (action) {
        case 'previous-view': {
            const {previous} = this._views;
            if (!previous)
                return;
            // Back and forth between the two.
            this._views = {previous: {...camera}, current: previous};
            this._motion.flyTo(previous);
            return;
        }
        case 'home':
            this._motion.flyTo({x: 0, y: 0, zoom: 1});
            return;
        case 'focused': {
            const entry = this._focusedEntry();
            if (entry && !entry.pinned)
                this._center(entry);
            return;
        }
        case 'next-group': {
            const rects = this._groups?.rects ?? [];
            if (!rects.length)
                return;
            this._groupIndex = ((this._groupIndex ?? -1) + 1) % rects.length;
            this._motion.flyTo(Geo.fitCamera(rects[this._groupIndex], canvas.currentArea, 60));
            return;
        }
        case 'widgets':
            this._toggleWidgets();
            return;
        case 'tidy':
            this._arranger.tidy();
            return;
        case 'undo-arrange':
            this._arranger.undoTidy();
            return;
        case 'line-up':
            this._arranger.lineUp();
            return;
        case 'stack':
            this._arranger.stack();
            return;
        case 'half-height':
            this._arranger.sizeAll('height', 0.5);
            return;
        case 'half-width':
            this._arranger.sizeAll('width', 0.5);
            return;
        case 'minimap': {
            const on = !this._settings.get_boolean('minimap');
            this._settings.set_boolean('minimap', on);
            showToast(`Minimap: ${on ? 'on' : 'off'}`);
            return;
        }
        case 'lock':
            Main.screenShield?.lock(true);
        }
    }
}
