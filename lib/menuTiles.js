// A row of square buttons, an icon over a word, at the top of a popup menu: for
// the few entries used most.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import St from 'gi://St';

import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

export class MenuTiles {
    constructor(menu) {
        this._menu = menu;
        this._item = new PopupMenu.PopupBaseMenuItem({
            reactive: false, can_focus: false, style_class: 'gnome-canvas-menu-tiles',
        });
        this._row = new St.BoxLayout({x_expand: true, style_class: 'gnome-canvas-menu-tile-row'});
        this._item.add_child(this._row);
        menu.addMenuItem(this._item);
    }

    // icon: a name or a Gio.Icon. Returns what can be changed while open.
    add(icon, text, action) {
        const label = new St.Label({text, style_class: 'gnome-canvas-menu-tile-label'});
        const box = new St.BoxLayout({orientation: Clutter.Orientation.VERTICAL, x_expand: true});
        box.add_child(new St.Icon({
            ...(typeof icon === 'string' ? {icon_name: icon} : {gicon: icon}),
            style_class: 'gnome-canvas-menu-tile-icon',
        }));
        box.add_child(label);
        const button = new St.Button({
            child: box, can_focus: true, x_expand: true,
            style_class: 'button gnome-canvas-menu-tile',
        });
        button.connect('clicked', () => {
            // As a menu item does: the menu closes first.
            this._menu.close();
            action();
        });
        this._row.add_child(button);
        return {
            set label(value) {
                label.text = value;
            },
            set visible(value) {
                button.visible = value;
            },
            set reactive(value) {
                button.reactive = value;
                button.can_focus = value;
                button.opacity = value ? 255 : 110;
            },
        };
    }
}

// The pin drawn for Lemnis.
// One of Lemnis's own icons, in icons/.
export const ownIcon = (path, name) => Gio.FileIcon.new(
    Gio.File.new_for_path(`${path}/icons/lemnis-${name}-symbolic.svg`));
export const pinIcon = path => ownIcon(path, 'pin');
