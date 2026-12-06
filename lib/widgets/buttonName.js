// A button's name, shown under it after the pointer has rested on it for a
// moment, as GNOME's dash names its apps. The name is the button's
// accessible name, read when it shows: it may have changed since.
import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const WAIT_MS = 500;
const GAP = 6;

let label = null;
let shownFor = null;

function hide() {
    if (!label)
        return;
    label.remove_all_transitions();
    label.hide();
    shownFor = null;
}

function show(button) {
    const name = button.accessible_name;
    if (!name || !button.get_stage())
        return;
    if (!label) {
        label = new St.Label({style_class: 'dash-label', visible: false});
        Main.layoutManager.uiGroup.add_child(label);
    }
    label.text = name;
    Main.layoutManager.uiGroup.set_child_above_sibling(label, null);
    label.opacity = 0;
    label.show();
    const [x, y] = button.get_transformed_position();
    const [w, h] = button.get_transformed_size();
    const [, labelWidth] = label.get_preferred_width(-1);
    const [, labelHeight] = label.get_preferred_height(-1);
    const monitor = Main.layoutManager.findMonitorForActor(button) ?? Main.layoutManager.primaryMonitor;
    const left = monitor?.x ?? 0;
    const right = left + (monitor?.width ?? global.stage.width);
    const bottom = (monitor?.y ?? 0) + (monitor?.height ?? global.stage.height);
    let top = y + h + GAP;
    // No room under it: above.
    if (top + labelHeight > bottom)
        top = y - GAP - labelHeight;
    label.set_position(
        Math.round(Math.min(Math.max(x + w / 2 - labelWidth / 2, left), right - labelWidth)),
        Math.round(top));
    label.ease({opacity: 255, duration: 100, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
    shownFor = button;
}

// Shows a button's name when the pointer rests on it.
export function nameOnHover(button) {
    let wait = 0;
    const stop = () => {
        if (wait)
            GLib.source_remove(wait);
        wait = 0;
        if (shownFor === button)
            hide();
    };
    button.connect('notify::hover', () => {
        stop();
        if (!button.hover)
            return;
        wait = GLib.timeout_add(GLib.PRIORITY_DEFAULT, WAIT_MS, () => {
            wait = 0;
            show(button);
            return GLib.SOURCE_REMOVE;
        });
    });
    button.connect('clicked', stop);
    button.connect('destroy', stop);
    return button;
}

// When Lemnis goes.
export function destroyButtonNames() {
    label?.destroy();
    label = null;
    shownFor = null;
}
