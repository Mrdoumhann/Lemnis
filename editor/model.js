// What a saved theme is: every colour of it, written out, so that what was
// approved by eye stays as it was whatever happens to the formula. No DOM.
import {parseColor} from '../lib/color.js';
import {contrast, readableOn} from '../lib/themes.js';
import {sourceTheme, SOURCES} from '../sources.js';
import {LOOK} from '../lib/userThemes.js';

const list = (key, labels) => labels.map((label, i) => [`${key}.${i}`, label]);

// [title, folded away, [[path into a theme, label, what it is seen on]]]
export const SECTIONS = [
    ['Main', false, [
        ['backdrop', 'Background base', 'Under the grid and moving backgrounds; the abstract ones blend with it'],
        ['base', 'Base', 'App windows, with “Colour GNOME apps” on'],
        ['panel', 'Dock', 'Dock, handle, toast, size badge'],
        ['popup', 'Menus', 'App menu and GNOME’s menus'],
        ['text', 'Text', 'Text, grid, outlines'],
        ['textWeak', 'Secondary text', 'Dates, sizes, small print'],
        ['accent', 'Accent', 'Selection, focus ring, switches, bars'],
        ['onAccent', 'Text on accent', 'On switched-on buttons'],
        ['folder', 'Folders', 'Folder icons, with “Colour folder icons” on'],
    ]],
    ['Background', false, [
        ...list('anim', ['Animation 1', 'Animation 2']),
        ...list('matrix', ['Rain 1', 'Rain 2']),
        ...list('art', ['Art 1', 'Art 2', 'Art 3', 'Art 4']),
    ]],
    ['Signals', false, [
        ['ok', 'Good', 'Digital rain'],
        ['warn', 'Warning', 'Nearly full disk, view box on the minimap'],
        ['error', 'Alert', 'Full disk'],
    ]],
    ['Hues', false, list('series', [
        'Hue 1 · CPU, groups', 'Hue 2 · GPU, groups', 'Hue 3 · Network, groups',
        'Hue 4 · Groups', 'Hue 5 · Memory, groups', 'Hue 6 · Groups'])],
];

export const PATHS = SECTIONS.flatMap(([, , rows]) => rows.map(([path]) => path));

export function get(colours, path) {
    const [key, i] = path.split('.');
    return i === undefined ? colours[key] : colours[key][i];
}

export function set(colours, path, value) {
    const [key, i] = path.split('.');
    if (i === undefined)
        colours[key] = value;
    else
        colours[key][i] = value;
}

export const copy = colours => JSON.parse(JSON.stringify(colours));

// A theme as the formula makes it, as a starting point.
export const sourceColours = id => ({look: {}, ...copy(sourceTheme(id))});

export {SOURCES};

export const isColour = text => parseColor(text) !== null && text.startsWith('#');

// The background settings a theme may have (lib/userThemes.js), kept in the
// editor as colours.look.
export const LOOK_KEYS = Object.keys(LOOK);
export const same = (a, b) => PATHS.every(p => get(a, p).toLowerCase() === get(b, p).toLowerCase()) &&
    LOOK_KEYS.every(key => a.look?.[key] === b.look?.[key]);

// prefix: what every id starts with, if anything.
export function slug(name, taken, prefix = '') {
    const stem = prefix + (name.toLowerCase().normalize('NFKD').replace(/[^a-z0-9]+/g, '-')
        .replace(/^-|-$/g, '') || 'theme');
    let id = stem;
    // "custom" is the one's-own theme's.
    for (let n = 2; id === 'custom' || taken.includes(id); n++)
        id = `${stem}-${n}`;
    return id;
}

// Pairs worth looking at. Told, never enforced. least: WCAG's 4.5 for text of
// ordinary size, 3 for what only has to be made out.
export function readings(c) {
    return [
        ['Text on menus', c.text, c.popup, 4.5],
        ['Secondary text on menus', c.textWeak, c.popup, 4.5],
        ['Secondary text on dock', c.textWeak, c.panel, 4.5],
        ['Text on accent', c.onAccent, c.accent, 4.5],
        ['Accent on menus', c.accent, c.popup, 3],
        ['Text on background', c.text, c.backdrop, 4.5],
        ['Text on windows', c.text, c.base, 4.5],
    ].map(([label, front, back, least]) => {
        const ratio = contrast(front, back);
        return {label, front, back, ratio, ok: ratio >= least, least};
    });
}

export {readableOn};
