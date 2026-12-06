// An app as a square tile of the dock, and what a click on it does: shared by
// the shortcuts and the running apps, so that both look and behave alike.
import Clutter from 'gi://Clutter';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {cardStyle, tilePadding} from './layout.js';

export const TILE_GAP = 8;

// The look of every tile; look: {metrics, mode}.
export function tileButton({metrics, mode}, size, name) {
    return new St.Button({
        style_class: 'gnome-canvas-card gnome-canvas-tile',
        width: size.width, height: size.height,
        style: cardStyle(metrics, mode, 12, tilePadding(metrics.padding, mode)),
        can_focus: true, accessible_name: name,
        button_mask: St.ButtonMask.ONE | St.ButtonMask.THREE,
    });
}

// The icon's side: what was asked for, or what fits a squeezed box.
export function iconSize({metrics, mode}, size) {
    const [, h] = tilePadding(metrics.padding, mode);
    return Math.min(metrics.icon, size.width - 2 * h - 2);
}

// The room for a name inside its box.
export function labelStyle({metrics, mode}, size) {
    const [, h] = tilePadding(metrics.padding, mode);
    return `max-width: ${Math.max(size.width - 2 * h - 2, 24)}px;`;
}

// Narrow tiles are icons only; the name is still read out.
export const isNarrow = mode => mode === 'narrow' || mode === 'strip';

// {button, dot}. clicked(mouseButton)
export function appTile(look, app, size, clicked) {
    const button = tileButton(look, size, app.get_name());
    button.button_mask |= St.ButtonMask.TWO;
    const narrow = isNarrow(look.mode);
    const icon = app.create_icon_texture(iconSize(look, size));
    icon.x_align = Clutter.ActorAlign.CENTER;
    const dot = new St.Widget({
        style_class: 'gnome-canvas-app-dot', x_align: Clutter.ActorAlign.CENTER,
    });
    let content;
    if (narrow) {
        // Icon only: it sits in the middle of its box, the dot under it,
        // taking no room from it.
        icon.y_align = Clutter.ActorAlign.CENTER;
        dot.y_align = Clutter.ActorAlign.END;
        dot.y_expand = true;
        dot.add_style_class_name('gnome-canvas-app-dot-edge');
        // Down into the padding, out of the icon's way, without moving it.
        dot.translation_y = Math.ceil(tilePadding(look.metrics.padding, look.mode)[0] / 2);
        content = new St.Widget({
            layout_manager: new Clutter.BinLayout(), x_expand: true, y_expand: true,
        });
        content.add_child(icon);
        content.add_child(dot);
    } else {
        content = new St.BoxLayout({
            style_class: 'gnome-canvas-tile-content', orientation: Clutter.Orientation.VERTICAL,
            x_align: Clutter.ActorAlign.CENTER, y_align: Clutter.ActorAlign.CENTER,
        });
        const label = new St.Label({
            text: app.get_name(), style: labelStyle(look, size),
            x_align: Clutter.ActorAlign.CENTER,
        });
        for (const child of [icon, label, dot])
            content.add_child(child);
    }
    button.set_child(content);
    button.connect('clicked', (_b, mouseButton) => clicked(mouseButton));
    return {button, dot};
}

// The app in use has a longer dot, on whichever card its tile is. dots: app id
// -> the dot of its tile.
export function markInUse(dots, focused) {
    for (const [id, dot] of dots) {
        if (id === focused)
            dot.add_style_class_name('gnome-canvas-in-use');
        else
            dot.remove_style_class_name('gnome-canvas-in-use');
    }
}

// A running app is shown where it is, going through its windows on further
// clicks; a new window opens in the middle of the view. actions: {expectWindow,
// showApp}.
export function openApp(app, another, {expectWindow, showApp}) {
    Main.overview.hide();
    const windows = app.get_windows();
    if (another && windows.length && app.can_open_new_window()) {
        expectWindow(app.get_id());
        app.open_new_window(-1);
    } else if (!windows.length) {
        expectWindow(app.get_id());
        showApp(app);
    } else {
        const focused = windows.includes(global.display.focus_window);
        showApp(app, focused && windows.length > 1 ? windows.at(-1) : windows[0]);
    }
}

// Lay tiles out in rows. back: the free room is before them, so that the row
// with room left is the first one; the strip, one row, runs the other way.
export function tileRows(box, tiles, columns, {back = false, horizontal = false} = {}) {
    const rows = [];
    for (let i = 0; i < tiles.length; i += columns)
        rows.push(tiles.slice(i, i + columns));
    if (back && rows.length) {
        if (horizontal)
            rows[0].reverse();
        else
            rows.reverse();
    }
    for (const group of rows) {
        const row = new St.BoxLayout({style: `spacing: ${TILE_GAP}px;`});
        group.forEach(tile => row.add_child(tile));
        box.add_child(row);
    }
}
