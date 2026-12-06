// Processor, memory, graphics cards and network as graphs over the last two
// minutes: the dock's performance card, larger. Read only while it is seen.
import Clutter from 'gi://Clutter';
import St from 'gi://St';

import {Perf} from '../dock/perf.js';

export class Monitor {
    constructor(_widget, context) {
        this.actor = new St.BoxLayout({
            style_class: 'gnome-canvas-widget-body gnome-canvas-graphs gnome-canvas-widget-graphs',
            orientation: Clutter.Orientation.VERTICAL,
        });
        this.actor.add_child(new St.Label({
            style_class: 'gnome-canvas-graph-note', text: 'Last 2 minutes',
        }));
        this._perf = new Perf(null, context.theme);
        this._perf.showGraphsIn(this.actor);
    }

    setActive(active) {
        this._perf?.setActive(active);
    }

    destroy() {
        this._perf?.showGraphsIn(null);
        this._perf?.destroy();
        this._perf = null;
    }
}
