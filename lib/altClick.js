// Alt + left click on a window. Alt is not the window key, so GNOME gives the
// whole press to the app and the Shell sees none of it; only the window's
// user time changes. The click is followed from there, without touching it:
// a drag, or a button held down, is the app's business alone.
import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';

const CHECK_MS = 16;
const {ALT, OTHERS, BUTTON} = {
    ALT: Clutter.ModifierType.MOD1_MASK,
    OTHERS: Clutter.ModifierType.SHIFT_MASK | Clutter.ModifierType.CONTROL_MASK |
        Clutter.ModifierType.SUPER_MASK | Clutter.ModifierType.MOD4_MASK,
    BUTTON: Clutter.ModifierType.BUTTON1_MASK,
};

export class AltClick {
    // clicked(window) is called for a click that was let go within `time` ms.
    constructor(time, clicked) {
        this._time = time;
        this._clicked = clicked;
        this._pollId = 0;
        global.display.connectObject(
            'window-created', (_display, win) => this._watch(win), this);
        this._windows = new Set();
        for (const actor of global.get_window_actors())
            this._watch(actor.meta_window);
    }

    _watch(win) {
        this._windows.add(win);
        win.connectObject(
            'notify::user-time', () => this._pressed(win),
            'unmanaged', () => this._windows.delete(win), this);
    }

    _pressed(win) {
        // With Alt as the window key, GNOME's own move tells of the click.
        if (this._pollId || global.display.get_compositor_modifiers() & ALT)
            return;
        const [x, y, mods] = global.get_pointer();
        if (!(mods & ALT) || !(mods & BUTTON) || mods & OTHERS)
            return;
        const start = GLib.get_monotonic_time();
        this._pollId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, CHECK_MS, () => {
            const [nowX, nowY, now] = global.get_pointer();
            const held = (GLib.get_monotonic_time() - start) / 1000;
            if (held < this._time &&
                Math.hypot(nowX - x, nowY - y) < St.Settings.get().drag_threshold) {
                if (now & BUTTON)
                    return GLib.SOURCE_CONTINUE;
                if (this._windows.has(win))
                    this._clicked(win);
            }
            this._pollId = 0;
            return GLib.SOURCE_REMOVE;
        });
    }

    destroy() {
        if (this._pollId)
            GLib.source_remove(this._pollId);
        this._pollId = 0;
        global.display.disconnectObject(this);
        for (const win of this._windows)
            win.disconnectObject(this);
        this._windows.clear();
    }
}
