// A short message in the middle of the screen that goes away by itself.
import GLib from 'gi://GLib';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const SHOWN_MS = 1600;
let label = null;
let timeoutId = 0;

export function showToast(text) {
    removeToast();
    label = new St.Label({style_class: 'gnome-canvas-toast', text});
    Main.layoutManager.uiGroup.add_child(label);
    const monitor = Main.layoutManager.primaryMonitor;
    const [, width] = label.get_preferred_width(-1);
    label.set_position(Math.round(monitor.x + (monitor.width - width) / 2),
        Math.round(monitor.y + monitor.height * 0.8));
    timeoutId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, SHOWN_MS, () => {
        timeoutId = 0;
        removeToast();
        return GLib.SOURCE_REMOVE;
    });
}

export function removeToast() {
    if (timeoutId)
        GLib.source_remove(timeoutId);
    timeoutId = 0;
    label?.destroy();
    label = null;
}
