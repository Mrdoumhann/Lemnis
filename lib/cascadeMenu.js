// A menu item that opens its own menu to its side, as in most desktops,
// instead of GNOME's submenu that opens inside the menu.
//
// The menu holds the pointer while it is open and takes no click outside it,
// so the side menu is in it: under a zero-sized anchor at the item's end, from
// which it is drawn out over the side. Its items are a section whose parent is
// the menu, so choosing one closes it all.
import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

// ms the pointer may be off both before the side menu closes: on the way
// from the item to it.
const CLOSE_MS = 250;
// px the side menu lies over the menu's edge, so there is no gap to cross.
const OVERLAP = 4;

export const CascadeMenuItem = GObject.registerClass(
class CascadeMenuItem extends PopupMenu.PopupBaseMenuItem {
    _init(text) {
        super._init();
        this.label = new St.Label({text, y_expand: true, y_align: Clutter.ActorAlign.CENTER});
        this.add_child(this.label);
        this.label_actor = this.label;
        this.add_child(new St.Icon({icon_name: 'go-next-symbolic',
            style_class: 'popup-menu-arrow', x_expand: true, x_align: Clutter.ActorAlign.END}));
        // Nothing of its own size: what it holds is drawn out to the side.
        this._anchor = new St.Widget({width: 0, height: 0});
        this.add_child(this._anchor);
        this._side = new St.BoxLayout({style_class: 'popup-menu-content gnome-canvas-cascade',
            orientation: Clutter.Orientation.VERTICAL, visible: false});
        this._anchor.add_child(this._side);
        // Filled as a submenu's is: addAction, addMenuItem.
        this.menu = new PopupMenu.PopupMenuSection();
        this._side.add_child(this.menu.actor);
        this._closeId = 0;
        this.connect('notify::hover', () => this._hoverChanged());
        // Still marked while its side menu is open and has the keyboard.
        this.connect('notify::active', () => {
            if (this.isOpen && !this.active)
                this.add_style_pseudo_class('selected');
        });
        this.connect('destroy', () => this._cancelClose());
    }

    _setParent(parent) {
        super._setParent(parent);
        this.menu._setParent(parent);
        // Where the menu ends may change once it is laid out again.
        parent.box?.connectObject('notify::allocation', () => {
            if (this.isOpen)
                this._place();
        }, this);
        parent.connectObject('open-state-changed', (_m, open) => {
            if (!open)
                this.close();
        }, this);
    }

    // A click opens it too; it does not close the menu.
    activate() {
        this.open();
    }

    get isOpen() {
        return this._side.visible;
    }

    // Over it or over its side menu (inside it): open; off both a moment: shut.
    _hoverChanged() {
        if (this.hover) {
            this._cancelClose();
            this.open();
            return;
        }
        if (!this.isOpen || this._closeId)
            return;
        this._closeId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, CLOSE_MS, () => {
            this._closeId = 0;
            if (!this.hover)
                this.close();
            return GLib.SOURCE_REMOVE;
        });
    }

    _cancelClose() {
        if (this._closeId)
            GLib.source_remove(this._closeId);
        this._closeId = 0;
    }

    open() {
        if (this.isOpen || !this.sensitive)
            return;
        this.menu.open();
        this._side.show();
        this._place();
        this.add_style_pseudo_class('selected');
    }

    close() {
        this._cancelClose();
        if (!this.isOpen)
            return;
        this._side.hide();
        this.menu.close();
        if (!this.active)
            this.remove_style_pseudo_class('selected');
    }

    // To the right of the menu, its first item level with this one; to the
    // left when the screen ends; never past the screen's bottom. Set from
    // the anchor, which is at this item's end and moves with it: the menu
    // may not be laid out at its last size yet.
    _place() {
        const box = this._getTopMenu()?.box;
        const node = box?.get_theme_node();
        const own = this.get_theme_node();
        const sideNode = this._side.get_theme_node();
        const edge = (n, side) => n ? n.get_padding(side) + n.get_border_width(side) : 0;
        const [, width] = this._side.get_preferred_width(-1);
        const [, height] = this._side.get_preferred_height(width);
        // From the anchor to the menu's right edge, and to this item's top.
        let x = edge(own, St.Side.RIGHT) + edge(node, St.Side.RIGHT) - OVERLAP;
        let y = -edge(own, St.Side.TOP) - edge(sideNode, St.Side.TOP);
        const [ax, ay] = this._anchor.get_transformed_position();
        const monitor = Main.layoutManager.findMonitorForActor(this) ??
            Main.layoutManager.primaryMonitor;
        if (ax + x + width > monitor.x + monitor.width) {
            // Wholly past the menu's left edge: what lies over the menu is
            // drawn below the items after this one.
            const [bx] = box?.get_transformed_position() ?? [ax];
            x = bx - ax - width + OVERLAP;
        }
        const bottom = monitor.y + monitor.height;
        if (ay + y + height > bottom)
            y = bottom - height - ay;
        this._side.set_position(Math.round(x), Math.round(y));
    }

    vfunc_key_press_event(event) {
        const symbol = event.get_key_symbol();
        const inside = this._side.contains(global.stage.get_key_focus());
        if (!inside && (symbol === Clutter.KEY_Right || symbol === Clutter.KEY_Return ||
            symbol === Clutter.KEY_KP_Enter || symbol === Clutter.KEY_space)) {
            this.open();
            this.menu.actor.navigate_focus(null, St.DirectionType.TAB_FORWARD, false);
            return Clutter.EVENT_STOP;
        }
        if (inside && symbol === Clutter.KEY_Left) {
            this.close();
            this.grab_key_focus();
            return Clutter.EVENT_STOP;
        }
        return super.vfunc_key_press_event(event);
    }
});
