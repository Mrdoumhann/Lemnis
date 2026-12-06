import Gio from 'gi://Gio';

// Whether a press is the second of a double click, by the system's time and
// distance for one. GNOME's events no longer count clicks.
const DOUBLE_CLICK_PX = 8;
let lastPress = null;
let mouseSettings = null;
export function isDouble(event) {
    mouseSettings ??= new Gio.Settings({schema_id: 'org.gnome.desktop.peripherals.mouse'});
    const [x, y] = event.get_coords();
    const time = event.get_time();
    const last = lastPress;
    lastPress = {x, y, time, actor: global.stage.get_event_actor(event)};
    if (!last || last.actor !== lastPress.actor ||
        time - last.time > mouseSettings.get_int('double-click') ||
        Math.hypot(x - last.x, y - last.y) > DOUBLE_CLICK_PX)
        return false;
    // A third press starts again.
    lastPress = null;
    return true;
}
