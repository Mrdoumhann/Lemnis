// A small menu beside an actor in the dock, or where the pointer is, gone once
// it closes.
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

export class Menus {
    // side() is the screen edge the dock is at.
    constructor(side) {
        this._side = side;
        this._menu = null;
        this._owner = null;
    }

    // fill(menu) adds the items.
    open(source, fill) {
        this._open(source, source, 0.5, fill);
    }

    // A context menu: it starts where was clicked. owner: the actor clicked.
    openAtPointer(owner, fill) {
        const [x, y] = global.get_pointer();
        Main.layoutManager.setDummyCursorGeometry(x, y, 0, 0);
        // Its arrow near the menu's start, so that it runs on from the pointer.
        this._open(Main.layoutManager.dummyCursor, owner, 0.1, fill);
    }

    _open(source, owner, alignment, fill) {
        this.close();
        this._owner = owner;
        const menu = this._menu = new PopupMenu.PopupMenu(source, alignment, this._side());
        menu.actor.add_style_class_name('gnome-canvas-menu');
        Main.layoutManager.uiGroup.add_child(menu.actor);
        menu.actor.hide();
        const manager = new PopupMenu.PopupMenuManager(owner);
        manager.addMenu(menu);
        fill(menu);
        menu.connect('open-state-changed', (_m, isOpen) => {
            if (isOpen)
                return;
            // Not while it is still closing.
            global.compositor.get_laters().add(Meta.LaterType.BEFORE_REDRAW, () => {
                if (this._menu === menu)
                    this.close();
                return GLib.SOURCE_REMOVE;
            });
        });
        menu.open();
    }

    // Close the menu if it was opened from `actor` or from something in it.
    closeFor(actor) {
        if (this._menu && this._owner && actor.contains(this._owner))
            this.close();
    }

    close() {
        const menu = this._menu;
        this._menu = this._owner = null;
        menu?.destroy();
    }
}
