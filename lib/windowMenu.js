// "Reset size" in GNOME's window menu: the one a right click on a title bar
// opens, or Alt+Space. Apps that draw a menu of their own there do not show it.
import GLib from 'gi://GLib';

import {WindowMenu} from 'resource:///org/gnome/shell/ui/windowMenu.js';

export function addResetSize(injections, canvas) {
    injections.overrideMethod(WindowMenu.prototype, '_buildMenu',
        original => function (window) {
            original.call(this, window);
            const item = this.addAction('Reset size', () => canvas.resetSize(window));
            item.setSensitive(canvas.canResetSize(window));
            // Under "Resize", where GNOME has it.
            const resize = GLib.dgettext('gnome-shell', 'Resize');
            const index = this._getMenuItems()
                .findIndex(other => other.label?.text === resize);
            if (index >= 0)
                this.moveMenuItem(item, index + 1);
        });
}
