// While a window or a widget is moved: faint lines where it will line up with
// the others once let go. Moves are smooth and the grid only takes them on
// release, so the lines show where it is really going. They only show; nothing
// is pulled into line.
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import * as Arrange from './arrange.js';
import * as Geo from './geometry.js';

// px on the screen: how close counts as in line when nothing snaps.
const SLACK = 4;
// px on the screen: how far a line reaches past the two it joins.
const OVERHANG = 12;

export class AlignGuides {
    // `above`: the actor the lines must stay below, as the selection's marks.
    constructor(canvas, settings, above) {
        this._canvas = canvas;
        this._above = above;
        this._settings = settings;
        this._layer = null;
        this._lines = [];
    }

    // rect: the canvas rect being moved, as it is now. others: canvas rects.
    // snapped: the grid takes its place on release.
    update(rect, others, snapped) {
        if (!this._settings.get_boolean('align-guides')) {
            this.hide();
            return;
        }
        const {camera} = this._canvas;
        const step = this._settings.get_int('grid-spacing');
        const landing = snapped ? {...rect, ...Arrange.snapMove(rect, step)} : rect;
        const lines = Arrange.guides(landing, others,
            snapped ? 0.5 : SLACK / camera.zoom);
        this._show(lines.map(line => this._onScreen(line, camera)));
    }

    _onScreen({vertical, at, from, to}, camera) {
        const [ax, ay] = Geo.worldToScreen(camera, vertical ? at : from, vertical ? from : at);
        const [bx, by] = Geo.worldToScreen(camera, vertical ? at : to, vertical ? to : at);
        return vertical
            ? {x: Math.round(ax), y: Math.round(ay) - OVERHANG, width: 1,
                height: Math.round(by - ay) + 2 * OVERHANG}
            : {x: Math.round(ax) - OVERHANG, y: Math.round(ay),
                width: Math.round(bx - ax) + 2 * OVERHANG, height: 1};
    }

    _show(boxes) {
        if (boxes.length && !this._layer) {
            this._layer = new St.Widget({reactive: false});
            // Over the windows, under menus.
            Main.layoutManager.uiGroup.insert_child_below(this._layer, this._above);
        }
        while (this._lines.length < boxes.length) {
            // In the theme's accent, faint.
            const line = new St.Widget({style_class: 'gnome-canvas-align-guide'});
            this._layer.add_child(line);
            this._lines.push(line);
        }
        this._lines.forEach((line, i) => {
            const box = boxes[i];
            line.visible = !!box;
            if (box) {
                line.set_position(box.x, box.y);
                line.set_size(box.width, box.height);
            }
        });
    }

    hide() {
        this._lines.forEach(line => line.hide());
    }

    destroy() {
        this._layer?.destroy();
        this._layer = null;
        this._lines = [];
    }
}
