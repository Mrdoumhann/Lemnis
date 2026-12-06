// A titled graph of the last readings, newest at the right.
import Cairo from 'cairo';
import Clutter from 'gi://Clutter';
import St from 'gi://St';

import {parseColor} from '../color.js';

export const HISTORY = 60;
const HEIGHT = 56;

export function remember(history, value) {
    history.push(value);
    if (history.length > HISTORY)
        history.shift();
}

export class Graph {
    constructor(title, colours) {
        this._colours = colours.map(colour => parseColor(colour));
        this._series = [];
        this._top = 1;
        this.actor = new St.BoxLayout({
            style_class: 'gnome-canvas-graph', orientation: Clutter.Orientation.VERTICAL,
        });
        const head = new St.BoxLayout({style: 'spacing: 12px;'});
        this.title = new St.Label({text: title, x_expand: true});
        this._value = new St.Label({style_class: 'gnome-canvas-graph-value'});
        head.add_child(this.title);
        head.add_child(this._value);
        this._area = new St.DrawingArea({height: HEIGHT, x_expand: true});
        this._area.connect('repaint', () => this._draw());
        this.actor.add_child(head);
        this.actor.add_child(this._area);
    }

    // series: one list of readings per colour, from 0 to top.
    show(text, series, top) {
        this._value.text = text;
        this._series = series;
        this._top = top;
        this._area.queue_repaint();
    }

    _draw() {
        const cr = this._area.get_context();
        const [w, h] = this._area.get_surface_size();
        const step = w / (HISTORY - 1);
        // A shade to show how far it reaches, and a line at the half.
        cr.setSourceRGBA(0.5, 0.5, 0.5, 0.12);
        cr.rectangle(0, 0, w, h);
        cr.fill();
        cr.setSourceRGBA(0.5, 0.5, 0.5, 0.25);
        cr.rectangle(0, Math.round(h / 2), w, 1);
        cr.fill();
        cr.setLineCap(Cairo.LineCap.ROUND);
        this._series.forEach((history, n) => {
            if (history.length < 2)
                return;
            const [r, g, b] = this._colours[n];
            const start = w - step * (history.length - 1);
            const y = value => h - 1 - Math.min(value / this._top, 1) * (h - 2);
            const trace = () => history.forEach((value, i) =>
                cr.lineTo(start + i * step, y(value)));
            cr.moveTo(start, h);
            trace();
            cr.lineTo(w, h);
            cr.closePath();
            cr.setSourceRGBA(r, g, b, 0.18);
            cr.fill();
            cr.newSubPath();
            trace();
            cr.setSourceRGBA(r, g, b, 0.95);
            cr.setLineWidth(1.5);
            cr.stroke();
        });
        cr.$dispose();
    }
}
