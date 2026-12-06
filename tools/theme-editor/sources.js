// What the theme editor can start from: Lemnis and Purple as first made, and
// the dark terminal palettes. Not part of the package; what is saved from them
// is (themes/curated.json). No DOM, so the tests can use it.
//
// A theme from a terminal palette is worked out from its background, text and
// 16 colours.
import {parseColor} from '../../lib/color.js';
import {contrast, LEMNIS, makeTheme, mix} from '../../lib/themes.js';
import {PALETTES} from './palettes.js';

// How far from grey, 0..1.
function saturation(hex) {
    const values = parseColor(hex);
    const high = Math.max(...values);
    return high ? (high - Math.min(...values)) / high : 0;
}

// Six hues, no two alike, as groups and graphs are told apart by them. Some
// palettes repeat themselves, and some have but one hue: then shades of the
// text make up the number. quiet: the sixth, if it can be.
function distinct(wanted, spare, quiet, text, background) {
    const taken = [];
    const shades = [0.15, 0.3, 0.55, 0.22, 0.38, 0.08, 0.5].map(t => mix(text, background, t));
    for (const choices of [...wanted, [quiet]])
        taken.push([...choices, ...spare, ...shades].find(c => !taken.includes(c)));
    return taken;
}

function fromPalette([background, text, ...colours]) {
    const pick = (order, least, fallback) =>
        order.map(i => colours[i]).find(c => contrast(c, background) >= least) ?? fallback;
    // Solarized, for one, has greys where others have their bright colours.
    const hued = [12, 13, 14, 4, 5, 6, 10, 11, 9].filter(i => saturation(colours[i]) >= 0.3);
    // The normal colour, or the bright one where that is hard to see.
    const hue = i => pick([i, i + 8], 2.5, colours[i + 8]);
    return makeTheme({
        base: background,
        panel: mix(background, '#000000', 0.22),
        popup: mix(background, text, 0.05),
        text,
        // The first bright colour that stands out: blue, magenta, cyan...
        accent: pick(hued, 3, text),
        ok: pick([10, 2], 2, '#6bcf7f'),
        warn: pick([11, 3], 2, '#e8b44c'),
        error: pick([9, 1], 2, '#ec6a5e'),
        series: distinct(
            [4, 2, 3, 1, 5].map(i => [hue(i), colours[i], colours[i + 8]]),
            [6, 14, 12, 10, 11, 9, 13].map(i => colours[i])
                .filter(c => contrast(c, background) >= 2.5),
            mix(text, background, 0.45), text, background),
    });
}

// Neutral greys and a purple accent.
const PURPLE = {
    base: '#242424', panel: '#1b1b1b', popup: '#2d2d2d', text: '#ffffff',
    accent: '#c2b0ff', ok: '#6bcf7f', warn: '#e8b44c', error: '#ec6a5e',
    series: ['#7aa2f7', '#6bcf7f', '#e8b44c', '#ec6a5e', '#c2b0ff', '#8c96a5'],
};

const FIXED = {
    lemnis: ['Lemnis', makeTheme(LEMNIS)],
    purple: ['Purple', makeTheme(PURPLE)],
};

// [id, name], in the order they are listed.
export const SOURCES = [
    ...Object.entries(FIXED).map(([id, [label]]) => [id, label]),
    ...Object.entries(PALETTES).map(([id, [label]]) => [id, label]),
];

export function sourceTheme(id) {
    if (FIXED[id])
        return FIXED[id][1];
    if (PALETTES[id])
        return fromPalette(PALETTES[id][1].split(' '));
    return FIXED.lemnis[1];
}
