// Choosing windows by drawing a rectangle on the empty canvas, as with files on
// a desktop. The band and the marks are above the windows, in screen
// coordinates; the camera stands still while they are shown.
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import * as Arrange from './arrange.js';

export class Selection {
    // `above`: the actor the band and marks must stay below.
    constructor(canvas, above) {
        this._canvas = canvas;
        this._above = above;
        this._band = null;
        this._marks = [];
        this.entries = [];
    }

    // The band between two screen points; windows it touches are marked.
    stretch(x0, y0, x1, y1) {
        const rect = {
            x: Math.round(Math.min(x0, x1)), y: Math.round(Math.min(y0, y1)),
            width: Math.round(Math.abs(x1 - x0)), height: Math.round(Math.abs(y1 - y0)),
        };
        if (!this._band) {
            this._band = new St.Widget({style_class: 'gnome-canvas-selection-band'});
            this._add(this._band);
        }
        this._band.set_position(rect.x, rect.y);
        this._band.set_size(rect.width, rect.height);
        const entries = this._canvas.selectableWindows()
            .filter(e => Arrange.overlaps(this._canvas.screenRect(e), rect));
        if (entries.length !== this.entries.length ||
            entries.some((e, i) => e !== this.entries[i]))
            this._mark(entries);
    }

    _add(actor) {
        Main.layoutManager.uiGroup.insert_child_below(actor, this._above);
    }

    // The button was let go: the marks stay, the band goes.
    finish() {
        this._band?.destroy();
        this._band = null;
    }

    _mark(entries) {
        this._marks.forEach(mark => mark.destroy());
        this.entries = entries;
        this._marks = entries.map(entry => {
            const r = this._canvas.screenRect(entry);
            const mark = new St.Widget({style_class: 'gnome-canvas-selected'});
            mark.set_position(Math.round(r.x), Math.round(r.y));
            mark.set_size(Math.round(r.width), Math.round(r.height));
            this._add(mark);
            return mark;
        });
    }

    clear() {
        this.finish();
        this._mark([]);
    }
}
