// The surface of the canvas, with GNOME's own desktop menu on right click. From
// the bottom up: a plain colour or GNOME's (fixed) wallpaper with the grid, the
// optional animation, and the layer the group frames are drawn in. An abstract
// animated wallpaper goes under the grid instead.
import Clutter from 'gi://Clutter';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {BackgroundMenu} from 'resource:///org/gnome/shell/ui/backgroundMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import {Animation} from './animation.js';
import {parseColor} from './color.js';
import {colourOf, currentTheme, lookOf, THEME_KEYS} from './themes.js';
import {GridEffect, setUniform} from './effects.js';
import * as Geo from './geometry.js';
import {markColour} from './gridMarks.js';

const PATTERNS = ['none', 'dots', 'lines'];
const SETTINGS = ['background-base', 'background-pattern', 'background-color',
    'grid-color-custom', 'grid-color', 'grid-opacity', 'grid-spacing', 'grid-weight',
    ...THEME_KEYS];

export class Desktop {
    // fillMenu(menu) adds the canvas's own entries to the right-click menu;
    // fillSelectionMenu(menu) fills the one for windows chosen with a rectangle.
    // What draws the background itself: the surface with its grid, and the
    // moving background.
    get backdrop() {
        return [this._surface, this._animation?.actor].filter(Boolean);
    }

    constructor(canvas, settings, fillMenu, fillSelectionMenu) {
        this._canvas = canvas;
        this._settings = settings;
        // Where the menu was last opened, on screen.
        this.menuPoint = [0, 0];
        // GNOME's own, unexported: the canvas is drawn in it.
        this._group = Main.layoutManager._backgroundGroup;
        if (!this._group)
            throw new Error('GNOME’s background layer is not where it was');
        this.actor = new St.Widget({reactive: true});
        this._surface = new St.Widget();
        try {
            this._grid = new GridEffect();
            this._surface.add_effect(this._grid);
        } catch (e) {
            // A plain surface still works as a canvas.
            console.error(e, 'gnome-canvas: no grid');
            this._grid = null;
        }
        this.actor.add_child(this._surface);
        try {
            this._animation = new Animation(this.actor, settings, () => {
                // Not yet while it is being constructed.
                if (this._animation)
                    this._restyle();
            });
        } catch (e) {
            console.error(e, 'gnome-canvas: no animated background');
            this._animation = null;
        }
        this.layer = new St.Widget();
        this.actor.add_child(this.layer);
        // Widgets, above the groups' frames and below every window.
        this.widgetLayer = new St.Widget();
        this.actor.add_child(this.widgetLayer);

        this._group.add_child(this.actor);
        // GNOME adds a new wallpaper actor when the wallpaper changes.
        this._group.connectObject('child-added', (_g, child) => {
            if (child !== this.actor)
                this._group.set_child_above_sibling(this.actor, null);
        }, this);
        Main.layoutManager.connectObject('monitors-changed', () => this._resize(), this);
        for (const key of SETTINGS)
            settings.connectObject(`changed::${key}`, () => this._restyle(), this);

        this._menu = new BackgroundMenu(Main.layoutManager);
        this._menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        fillMenu(this._menu);
        // Looks like GNOME's desktop menu, holds only what acts on the choice.
        this._selectionMenu = new PopupMenu.PopupMenu(Main.layoutManager.dummyCursor,
            0, St.Side.TOP);
        this._selectionMenu.actor.add_style_class_name('background-menu');
        Main.layoutManager.uiGroup.insert_child_above(this._selectionMenu.actor,
            this._menu.actor);
        this._selectionMenu.actor.hide();
        fillSelectionMenu(this._selectionMenu);
        this._menuManager = new PopupMenu.PopupMenuManager(this.actor);
        this._menuManager.addMenu(this._menu);
        this._menuManager.addMenu(this._selectionMenu);
        // Only the right button: the left one selects or pans.
        const click = new Clutter.ClickGesture({
            required_button: Clutter.BUTTON_SECONDARY,
            recognize_on_press: true,
        });
        click.connect('recognize', () => {
            const {x, y} = click.get_coords_abs();
            this.openMenu(x, y);
        });
        this.actor.add_action(click);
        this._resize();
        this._restyle();
    }

    // The camera is moving, or GNOME moves a window: the animation waits.
    stirred() {
        this._animation?.disturb();
    }

    hold(held) {
        this._animation?.hold(held);
    }

    // filled(monitor): the background can rest there, as a window hides nearly
    // all of it.
    restWhen(filled) {
        if (this._animation)
            this._animation.filled = filled;
    }

    get menuActor() {
        return this._menu.actor;
    }

    openMenu(x, y) {
        this.menuPoint = [x, y];
        Main.layoutManager.setDummyCursorGeometry(x, y, 0, 0);
        this._menu.open();
    }

    openSelectionMenu(x, y) {
        this.menuPoint = [x, y];
        Main.layoutManager.setDummyCursorGeometry(x, y, 0, 0);
        this._selectionMenu.open();
    }

    _uniform(name, ...values) {
        setUniform(this._grid, name, ...values);
    }

    _restyle() {
        const settings = this._settings;
        const wallpaper = settings.get_string('background-base') === 'wallpaper';
        const base = parseColor(colourOf(settings, 'background-color'));

        // The widget must paint something for the effect to run on; the shader
        // replaces it.
        const fallback = wallpaper ? 'transparent'
            : `rgb(${base.map(v => Math.round(v * 255)).join(',')})`;
        this._surface.style = `background-color: ${this._grid ? 'black' : fallback};`;

        const pattern = PATTERNS.indexOf(lookOf(settings, 'background-pattern'));
        this._uniform('u_pattern', Math.max(pattern, 0));
        const art = this._grid && this._animation?.isArt;
        if (this._animation) {
            this._animation.setBase(...base, wallpaper ? 0 : 1);
            if (art)
                this.actor.set_child_below_sibling(this._animation.actor, this._surface);
            else
                this.actor.set_child_above_sibling(this._animation.actor, this._surface);
        }
        // Under a wallpaper animation only the grid's marks are drawn.
        this._uniform('u_base', ...base, wallpaper || art ? 0 : 1);
        let mark = markColour({base, wallpaper, art,
            text: parseColor(currentTheme(settings).text)});
        if (settings.get_boolean('grid-color-custom'))
            mark = parseColor(colourOf(settings, 'grid-color'));
        this._uniform('u_mark', ...mark, lookOf(settings, 'grid-opacity') / 100);
        this._uniform('u_weight', lookOf(settings, 'grid-weight') / 100);
        this.update();
    }

    // Resizing relayouts, so it is kept out of the per-frame path.
    _resize() {
        const width = global.stage.width;
        const height = global.stage.height;
        for (const actor of [this.actor, this._surface, this.layer, this.widgetLayer])
            actor.set_size(width, height);
        this._animation?.resize(width, height);
        this._uniform('u_size', width, height);
        this.update();
    }

    // The camera moved. The animation does not care.
    update() {
        if (!this._grid)
            return;
        const {x, y, zoom} = this._canvas.camera;
        this._uniform('u_camera', x, y);
        this._uniform('u_zoom', zoom);
        this._uniform('u_spacing',
            Geo.gridSpacing(zoom, this._settings.get_int('grid-spacing')));
        this._grid.queue_repaint();
    }

    destroy() {
        this._group.disconnectObject(this);
        Main.layoutManager.disconnectObject(this);
        this._settings.disconnectObject(this);
        this._animation?.destroy();
        this._menu.destroy();
        this._selectionMenu.destroy();
        this.actor.destroy();
        this._menu = this._selectionMenu = this._menuManager = this._animation = null;
        this.actor = this._surface = this.layer = this.widgetLayer = this._grid = null;
    }
}
