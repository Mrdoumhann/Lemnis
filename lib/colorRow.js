// A preferences row with a colour swatch that opens our own picker. (GTK's
// colour dialog was drawn out of proportion on the user's system.)
import Cairo from 'cairo';
import Adw from 'gi://Adw';
import Gtk from 'gi://Gtk';

import {formatColor, parseColor} from './color.js';
import {drawHues, drawShades, hsvToRgb, rgbToHsv} from './picker.js';
import {Throttle} from './throttle.js';
import {
    currentTheme, effectiveColour, followsTheme, isDerived, isOwn, THEME_KEYS,
} from './themes.js';

const WIDTH = 300;
const SHADES_HEIGHT = 200;
const HUES_HEIGHT = 22;
const WRITE_MS = 100;

const clamp = v => Math.min(Math.max(v, 0), 1);

// A drawing of a fixed size that reports where it is pressed and dragged.
function surface(width, height, draw, picked, released = null) {
    const area = new Gtk.DrawingArea({
        content_width: width, content_height: height,
        halign: Gtk.Align.CENTER, valign: Gtk.Align.CENTER,
    });
    area.set_draw_func((_a, cr, w, h) => {
        draw(cr, w, h);
        cr.$dispose();
    });
    if (picked) {
        const drag = new Gtk.GestureDrag();
        let start = [0, 0];
        const at = (x, y) => picked(
            clamp(x / (area.get_width() || width)), clamp(y / (area.get_height() || height)));
        drag.connect('drag-begin', (_g, x, y) => {
            start = [x, y];
            at(x, y);
        });
        drag.connect('drag-update', (_g, dx, dy) => at(start[0] + dx, start[1] + dy));
        drag.connect('drag-end', () => released?.());
        area.add_controller(drag);
    }
    return area;
}

const rectangle = (cr, w, h, hex) => {
    cr.setSourceRGBA(...parseColor(hex) ?? [0, 0, 0], 1);
    cr.rectangle(0, 0, w, h);
    cr.fill();
};

// The theme's hues, white and its base.
const swatches = settings => {
    const theme = currentTheme(settings);
    return [...theme.series, '#ffffff', theme.base];
};

// A part's colour follows the theme until one is picked here.
export function colorRow(settings, key, title, subtitle = '') {
    // What the part is drawn with.
    const stored = () => (isDerived(key)
        ? effectiveColour(settings, key) : settings.get_string(key));
    const read = () => parseColor(stored()) ?? [0.125, 0.125, 0.145];
    let hsv = rgbToHsv(...read());
    const hex = () => formatColor(...hsvToRgb(...hsv));

    // While dragging, the setting (and all that follows it in the Shell) is
    // written ten times a second at most, and once more when let go; what is
    // drawn here follows the pointer.
    const write = new Throttle(WRITE_MS, () => settings.set_string(key, hex()));
    const shades = surface(WIDTH, SHADES_HEIGHT,
        (cr, w, h) => drawShades(Cairo, cr, w, h, hsv),
        (x, y) => drag([hsv[0], x, 1 - y]), () => write.flush());
    const hues = surface(WIDTH, HUES_HEIGHT,
        (cr, w, h) => drawHues(Cairo, cr, w, h, hsv[0]),
        // The very end is the same red as the start.
        x => drag([Math.min(x, 0.999), hsv[1], hsv[2]]), () => write.flush());
    const swatch = surface(36, 20, (cr, w, h) => rectangle(cr, w, h, hex()));
    const field = new Gtk.Entry({text: hex(), max_length: 7});

    const refresh = () => {
        for (const area of [shades, hues, swatch])
            area.queue_draw();
        if (field.text.toLowerCase() !== hex())
            field.text = hex();
    };
    // Hue and saturation are kept here: black and grey would lose them.
    const change = next => {
        hsv = next;
        refresh();
        write.flush();
        settings.set_string(key, hex());
    };
    const drag = next => {
        hsv = next;
        refresh();
        write.call();
    };
    const reread = () => {
        // Its own write, still to come, wins over an older value read back.
        if (write.pending)
            return;
        if (stored().toLowerCase() !== hex()) {
            hsv = rgbToHsv(...read());
            refresh();
        }
    };
    settings.connect(`changed::${key}`, reread);
    field.connect('activate', () => {
        const rgb = parseColor(field.text);
        if (rgb)
            change(rgbToHsv(...rgb));
    });

    const presets = new Gtk.Box({spacing: 6, halign: Gtk.Align.CENTER});
    const dots = swatches(settings).map((_colour, i) => {
        const dot = surface(18, 18,
            (cr, w, h) => rectangle(cr, w, h, swatches(settings)[i]));
        const button = new Gtk.Button({child: dot, css_classes: ['flat']});
        button.connect('clicked', () => change(rgbToHsv(...parseColor(swatches(settings)[i]))));
        presets.append(button);
        return dot;
    });

    const content = new Gtk.Box({
        orientation: Gtk.Orientation.VERTICAL, spacing: 10,
        margin_top: 8, margin_bottom: 8, margin_start: 8, margin_end: 8,
    });
    for (const widget of [shades, hues, presets, field])
        content.append(widget);
    const open = new Gtk.MenuButton({
        child: swatch, popover: new Gtk.Popover({child: content}), valign: Gtk.Align.CENTER,
    });
    const row = new Adw.ActionRow({title, subtitle});
    if (isDerived(key)) {
        // Back to what it was: shown while the colour is one's own.
        const back = new Gtk.Button({
            icon_name: 'lemnis-reset-symbolic',
            tooltip_text: followsTheme(key) ? 'Follow the theme' : 'Back to the default',
            valign: Gtk.Align.CENTER, css_classes: ['flat'],
        });
        back.connect('clicked', () => settings.reset(key));
        const own = () => (back.visible = isOwn(settings, key));
        settings.connect(`changed::${key}`, own);
        own();
        row.add_suffix(back);
    }
    for (const changed of THEME_KEYS) {
        settings.connect(`changed::${changed}`, () => {
            reread();
            dots.forEach(dot => dot.queue_draw());
        });
    }
    row.add_suffix(open);
    row.activatable_widget = open;
    return row;
}
