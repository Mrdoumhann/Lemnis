// The size settings, as the canvas asks about them.
import Shell from 'gi://Shell';

import {maxBox, parseRules, presetSize} from './sizes.js';

export class WindowSizes {
    // areaFor(monitor): its work area. Without a monitor: the primary one.
    constructor(settings, areaFor, monitors) {
        this._settings = settings;
        this._areaFor = areaFor;
        this._monitors = monitors;
    }

    box(monitor = this._monitors().primary) {
        return maxBox(this._areaFor(monitor), this._settings.get_int('window-margin'));
    }

    // As wide and as high as any monitor allows.
    largestBox() {
        const {count} = this._monitors();
        const boxes = Array.from({length: count}, (_v, i) => this.box(i));
        return {
            width: Math.max(...boxes.map(b => b.width)),
            height: Math.max(...boxes.map(b => b.height)),
        };
    }

    // The size the user chose for the window's app, or null.
    rule(win, monitor) {
        const id = Shell.WindowTracker.get_default().get_window_app(win)?.get_id() ??
            win.get_wm_class();
        const rules = parseRules(this._settings.get_string('size-rules'));
        return id && Object.hasOwn(rules, id)
            ? presetSize(this.box(monitor), rules[id]) : null;
    }

    // The size for apps without one, or null for the app's own.
    fallback(monitor) {
        return presetSize(this.box(monitor), {
            width: this._settings.get_string('default-width'),
            height: this._settings.get_string('default-height'),
        });
    }
}
