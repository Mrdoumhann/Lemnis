// The Background page: the moving backgrounds to pick from as small pictures,
// what belongs to the one picked below them, then what is there whichever it is.
// The pictures are made by tools/thumbnails/make.sh.
import Adw from 'gi://Adw';
import Gtk from 'gi://Gtk';

import {colorRow} from './colorRow.js';
import {PALETTES} from './palettes.js';
import {lookOf, THEME_KEYS} from './themes.js';
import {choiceRow, follow, followButton, group, lookChoiceRow, lookNumberRow, numberRow, switchRow} from './rows.js';

export const KINDS = [
    ['none', 'None'], ['silk', 'Silk folds'],
    ['waves', 'Glass waves'], ['clouds', 'Colour clouds'], ['ripple', 'Dot ripple'], ['rings', 'Line rings'], ['ridges', 'Light ridges'],
    ['contours', 'Contour lines'],
    ['matrix', 'Digital rain'],
];
// These take their four colours from a palette.
const ART = ['silk', 'waves', 'clouds', 'ripple', 'rings', 'ridges'];
const ART_COLOURS = ['First colour (base)', 'Second colour', 'Third colour',
    'Fourth colour (light)'];
// What the two colours of each simple animation are called.
const NAMES = {
    contours: ['Major line colour', 'Minor line colour'],
};

const TILE = [120, 68];

function picker(settings, path) {
    const box = new Gtk.FlowBox({
        selection_mode: Gtk.SelectionMode.SINGLE, activate_on_single_click: true,
        homogeneous: true, min_children_per_line: 2, max_children_per_line: 5,
        row_spacing: 2, column_spacing: 2,
        margin_top: 12, margin_bottom: 12, margin_start: 12, margin_end: 12,
    });
    const tiles = new Map();
    for (const [id, name] of KINDS) {
        const content = new Gtk.Box({
            orientation: Gtk.Orientation.VERTICAL, spacing: 4,
            margin_top: 3, margin_bottom: 3, margin_start: 3, margin_end: 3,
        });
        // A fixed size, or the pictures shrink to icons.
        let picture;
        if (id === 'none') {
            picture = new Gtk.Image({icon_name: 'action-unavailable-symbolic',
                pixel_size: 24});
        } else {
            picture = Gtk.Picture.new_for_filename(`${path}/assets/backgrounds/${id}.png`);
            picture.can_shrink = true;
        }
        picture.set_size_request(...TILE);
        // Or it asks for all the width the file has, and few fit in a line.
        picture = new Adw.Clamp({child: picture, maximum_size: TILE[0],
            tightening_threshold: TILE[0]});
        // The frame shows where the dark ones end.
        picture = new Gtk.Frame({child: picture, halign: Gtk.Align.CENTER,
            overflow: Gtk.Overflow.HIDDEN});
        content.append(picture);
        content.append(new Gtk.Label({label: name, wrap: true,
            justify: Gtk.Justification.CENTER, css_classes: ['caption']}));
        const tile = new Gtk.FlowBoxChild({child: content});
        tile.update_property([Gtk.AccessibleProperty.LABEL], [name]);
        tiles.set(id, tile);
        box.append(tile);
    }
    const key = 'background-animation';
    follow(settings, [key, ...THEME_KEYS], () => {
        const tile = tiles.get(lookOf(settings, key));
        if (tile && !tile.is_selected())
            box.select_child(tile);
    });
    const choose = tile => {
        const id = KINDS[tile.get_index()][0];
        if (id !== lookOf(settings, key))
            settings.set_string(key, id);
    };
    box.connect('child-activated', (_box, tile) => choose(tile));
    box.connect('selected-children-changed', () => {
        const [tile] = box.get_selected_children();
        if (tile)
            choose(tile);
    });
    // One surface behind them all, like the one behind the rows below.
    const card = new Gtk.Box({css_classes: ['card']});
    box.hexpand = true;
    card.append(box);
    return card;
}

export function backgroundPage(settings, path) {
    const page = new Adw.PreferencesPage({
        title: 'Background', icon_name: 'lemnis-background-symbolic',
    });
    const moving = group(page, 'Moving background', [picker(settings, path)],
        'Fixed to the screen; it does not move with the camera. The theme picks one ' +
        'and its settings; one you pick here is yours.');
    moving.header_suffix = followButton(settings, 'background-animation');

    const first = colorRow(settings, 'anim-color', '');
    const second = colorRow(settings, 'anim-color2', '');
    const simple = [first, second,
        lookNumberRow(settings, 'anim-opacity', 'Opacity (%)', 0, 100, '', 5)];
    const matrix = [
        colorRow(settings, 'matrix-color', 'Text colour'),
        colorRow(settings, 'matrix-color2', 'Leading character colour'),
        lookNumberRow(settings, 'matrix-opacity', 'Text opacity (%)', 0, 100, '', 5),
        lookNumberRow(settings, 'matrix-shade', 'Darken the base (%)', 0, 100,
            '0: your base colour or wallpaper shows', 5),
    ];
    const palette = choiceRow(settings, 'art-palette', 'Colours', [
        ['theme', 'The theme’s'],
        ...Object.entries(PALETTES).map(([id, {label}]) => [id, label]),
        ['custom', 'My own colours']]);
    const ownColours = ART_COLOURS.map(
        (title, i) => colorRow(settings, `art-color${i + 1}`, title));
    const artOpacity = lookNumberRow(settings, 'art-opacity', 'Opacity (%)', 0, 100,
        'Lower it to blend in your base colour or wallpaper', 5);
    const speed = lookNumberRow(settings, 'anim-speed', 'Speed (%)', 0, 300, '0: still', 10);
    const density = lookNumberRow(settings, 'anim-density', 'Density (%)', 25, 300, '', 5);
    const chosen = group(page, ' ', [...simple, ...matrix, palette, ...ownColours,
        artOpacity, speed, density]);

    const color = colorRow(settings, 'background-color', 'Base colour');
    group(page, 'Base', [
        choiceRow(settings, 'background-base', 'Base',
            [['color', 'Plain colour'], ['wallpaper', 'Wallpaper (fixed)']]),
        color,
    ], 'Change the wallpaper itself in GNOME Settings.');
    follow(settings, ['background-base'], () => {
        color.visible = settings.get_string('background-base') === 'color';
    });

    const gridColor = colorRow(settings, 'grid-color', 'Grid colour');
    const gridRows = [
        lookNumberRow(settings, 'grid-opacity', 'Opacity (%)', 0, 100),
        lookNumberRow(settings, 'grid-weight', 'Dot / line weight (%)', 40, 300, '', 10),
        switchRow(settings, 'grid-color-custom', 'Choose the grid colour',
            'When off, light or dark to suit the base'),
        gridColor,
    ];
    group(page, 'Grid', [
        lookChoiceRow(settings, 'background-pattern', 'Style',
            [['dots', 'Dots'], ['lines', 'Lines'], ['none', 'None']]),
        numberRow(settings, 'grid-spacing', 'Spacing (pixels)', 16, 200,
            'Grid snapping uses this spacing too', 4),
        ...gridRows,
    ]);
    follow(settings, ['background-pattern', 'grid-color-custom', ...THEME_KEYS], () => {
        const shown = lookOf(settings, 'background-pattern') !== 'none';
        gridRows.forEach(row => (row.visible = shown));
        gridColor.visible = shown && settings.get_boolean('grid-color-custom');
    });

    const performance = group(page, 'While it moves', [
        numberRow(settings, 'anim-fps', 'Frame rate limit', 10, 60,
            'Higher is smoother and uses more power', 5),
        switchRow(settings, 'anim-freeze-motion', 'Wait while things move',
            'Eases to a stop while the view or a window moves'),
        switchRow(settings, 'anim-skip-hidden', 'Do not draw behind windows',
            'Turn off if a see-through window shows a stuck background'),
    ], 'It rests on the lock screen, in the overview, and while a window fills the screen: fullscreen, or maximised at 100% zoom.');

    follow(settings, ['background-animation', 'art-palette', ...THEME_KEYS], () => {
        const kind = lookOf(settings, 'background-animation');
        const art = ART.includes(kind);
        chosen.visible = performance.visible = kind !== 'none';
        chosen.title = KINDS.find(([id]) => id === kind)?.[1] ?? '';
        chosen.description = art ? 'It sits under the grid.' : '';
        simple.forEach(row => (row.visible = kind in NAMES));
        matrix.forEach(row => (row.visible = kind === 'matrix'));
        palette.visible = art;
        artOpacity.visible = art;
        ownColours.forEach(row => {
            row.visible = art && settings.get_string('art-palette') === 'custom';
        });
        [first.title, second.title] = NAMES[kind] ?? ['', ''];
    });
    return page;
}
