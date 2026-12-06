// The themes: every colour Lemnis draws with comes from here. No GNOME imports,
// so the Shell, the settings window and the tests can all use it.
//
// The themes offered are Lemnis's own (savedThemes.js, made from
// themes/curated.json), then the user's (userThemes.js, made in the settings'
// theme editor), each with every colour written out, then Custom.
import {formatColor, parseColor} from './color.js';
import {SAVED} from './savedThemes.js';
import {LOOK, readUserThemes, USER_PREFIX} from './userThemes.js';

const rgb = hex => parseColor(hex);

// A part of the way from one colour to another.
export function mix(from, to, t) {
    const [a, b] = [rgb(from), rgb(to)];
    return formatColor(...a.map((v, i) => v + (b[i] - v) * t));
}

// WCAG's relative luminance, and contrast ratio (1..21).
export function luminance(hex) {
    const [r, g, b] = rgb(hex).map(
        v => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrast(a, b) {
    const [x, y] = [luminance(a), luminance(b)];
    return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

// What can be read on a patch of a colour: white, or else the dark one.
export const readableOn = (colour, dark) =>
    (contrast(colour, '#ffffff') >= contrast(colour, dark) ? '#ffffff' : dark);

// One theme's colours, from the few that make it:
//   base     app windows      panel   the dock
//   popup    menus and the app menu
//   series   six hues that tell things apart: blue, green, yellow, red,
//            magenta and a quiet one
// and what the moving backgrounds and folder icons start with. backdrop: the
// colour under the grid and the backgrounds, which the abstract ones blend with.
export function makeTheme({base, panel, popup, text, accent, ok, warn, error, series,
    anim = [accent, series[4]],
    matrix = [ok, mix(ok, '#ffffff', 0.75)],
    art = [mix(base, series[0], 0.45), series[4], series[3], series[2]],
    folder = accent, backdrop = base}) {
    return {
        base, panel, popup, text, accent, ok, warn, error, series, anim, matrix, art, folder,
        backdrop,
        textWeak: mix(text, base, 0.38),
        onAccent: readableOn(accent, panel),
    };
}

// Lemnis's first look, with one blue where there used to be four. A custom theme
// takes from it what cannot be worked out.
export const LEMNIS = {
    base: '#202025', panel: '#17171c', popup: '#202025', text: '#ffffff',
    accent: '#62a0ea', ok: '#57e389', warn: '#f8b84e', error: '#f66151',
    series: ['#62a0ea', '#57e389', '#f8b84e', '#f66151', '#c061cb', '#8c96a5'],
    anim: ['#62a0ea', '#7a5cc8'],
    matrix: ['#19ff66', '#d8ffe6'],
    art: ['#1b2a6b', '#7b3fb3', '#ff5e7e', '#ffb25c'],
};

const saved = new Map(SAVED.map(entry => [entry.id, entry.colors]));
// Taken when none is chosen, or when the chosen one is no longer among them.
export const DEFAULT_THEME = saved.has('lemnis') ? 'lemnis' : SAVED[0].id;

// Lemnis's own, [id, name], in the order they are offered, then one's own.
export const THEMES = [...SAVED.map(({id, name}) => [id, name]), ['custom', 'Custom']];
// No theme of the user's may be called as one of these is.
export const TAKEN_NAMES = THEMES.map(([, name]) => name);

// The user's themes; read again only when the setting has changed.
let userText = null, userList = [];
export function userThemes(settings) {
    const text = settings.get_string('user-themes');
    if (text !== userText) {
        userText = text;
        userList = readUserThemes(text, TAKEN_NAMES);
    }
    return userList;
}

// Every theme offered, [id, name]: Lemnis's, the user's, then Custom.
export const themeList = settings => [...SAVED.map(({id, name}) => [id, name]),
    ...userThemes(settings).map(({id, name}) => [id, name]), ['custom', 'Custom']];

// The custom theme's colours: [key, the token it sets, title]. Base, text and
// accent make the theme; any other left unset is worked out from them, or is
// Lemnis's.
export const CUSTOM = [
    ['theme-custom-base', 'base', 'Base'],
    ['theme-custom-text', 'text', 'Text'],
    ['theme-custom-accent', 'accent', 'Accent'],
    ['theme-custom-panel', 'panel', 'Dock'],
    ['theme-custom-popup', 'popup', 'App menu and menus'],
    ['theme-custom-text-weak', 'textWeak', 'Secondary text'],
    ['theme-custom-on-accent', 'onAccent', 'Text on the accent'],
    ['theme-custom-series1', 0, 'Hue 1'],
    ['theme-custom-series2', 1, 'Hue 2'],
    ['theme-custom-series3', 2, 'Hue 3'],
    ['theme-custom-series4', 3, 'Hue 4'],
    ['theme-custom-series5', 4, 'Hue 5'],
    ['theme-custom-series6', 5, 'Hue 6'],
    ['theme-custom-ok', 'ok', 'Good'],
    ['theme-custom-warn', 'warn', 'Warning'],
    ['theme-custom-error', 'error', 'Alert'],
];
export const CUSTOM_KEYS = CUSTOM.map(([key]) => key);
// What changes the theme itself.
export const THEME_KEYS = ['theme', 'user-themes', ...CUSTOM_KEYS];

// chosen: {token or hue number: colour} of what has been set.
function custom(chosen) {
    const {base = LEMNIS.base, text = LEMNIS.text, accent = LEMNIS.accent} = chosen;
    const made = makeTheme({
        base, text, accent,
        panel: chosen.panel ?? mix(base, '#000000', 0.22),
        popup: chosen.popup ?? mix(base, text, 0.05),
        ok: chosen.ok ?? LEMNIS.ok,
        warn: chosen.warn ?? LEMNIS.warn,
        error: chosen.error ?? LEMNIS.error,
        series: LEMNIS.series.map((colour, i) => chosen[i] ?? colour),
    });
    made.textWeak = chosen.textWeak ?? made.textWeak;
    made.onAccent = chosen.onAccent ?? made.onAccent;
    return made;
}

// What a setting's id stands for. settings: to know the user's themes.
export const themeId = (id, settings = null) => (id === 'custom' || saved.has(id) ||
    id.startsWith(USER_PREFIX) && settings && userThemes(settings).some(t => t.id === id)
    ? id : DEFAULT_THEME);

// A saved theme's colours as they are: they were chosen by eye, so nothing here
// is worked out again.
export const themeById = id => saved.get(id) ?? saved.get(DEFAULT_THEME);

export function customTheme(settings) {
    return custom(Object.fromEntries(CUSTOM
        .map(([key, token]) => [token, settings.get_string(key)])
        .filter(([, colour]) => parseColor(colour))));
}

// The colours of the theme with this id, the user's too.
export function themeOf(settings, id) {
    if (id === 'custom')
        return customTheme(settings);
    if (id.startsWith(USER_PREFIX)) {
        const mine = userThemes(settings).find(t => t.id === id);
        if (mine)
            return mine.colors;
    }
    return themeById(id);
}

export const currentTheme = settings => themeOf(settings, settings.get_string('theme'));

// What the theme in use says of its background (see LOOK in userThemes.js).
const savedLooks = new Map(SAVED.map(entry => [entry.id, entry.look ?? {}]));
export function currentLook(settings) {
    const id = settings.get_string('theme');
    if (id.startsWith(USER_PREFIX)) {
        const mine = userThemes(settings).find(t => t.id === id);
        if (mine)
            return mine.look;
    }
    return id === 'custom' ? {} : savedLooks.get(themeId(id)) ?? {};
}

export const LOOK_KEYS = Object.keys(LOOK);

// A background setting as it is: one's own if set, else the theme's, else the
// default. Strings and whole numbers.
export function lookOf(settings, key) {
    if (!isOwn(settings, key)) {
        const value = currentLook(settings)[key];
        if (value !== undefined)
            return value;
    }
    return settings.get_value(key).recursiveUnpack();
}

// The colour settings a part may have of its own, and what each follows.
const FOLLOWS = {
    'background-color': t => t.backdrop,
    'grid-color': t => t.text,
    'anim-color': t => t.anim[0],
    'anim-color2': t => t.anim[1],
    'matrix-color': t => t.matrix[0],
    'matrix-color2': t => t.matrix[1],
    'art-color1': t => t.art[0],
    'art-color2': t => t.art[1],
    'art-color3': t => t.art[2],
    'art-color4': t => t.art[3],
    'focus-ring-color': t => t.accent,
    'folder-color': t => t.folder,
    'dock-color': t => t.panel,
    'dock-box-color': t => t.text,
};
// What tells the performance readings apart.
export const meterColours = ({series}) =>
    ({cpu: series[0], ram: series[4], gpu: series[1], net: series[2]});

// The colours "use the theme everywhere" counts and resets. A background picked
// on the Background page is a choice, not a colour, and keeps its own reset there.
export const OWN_KEYS = [...Object.keys(FOLLOWS), 'art-palette'];

// Chosen by the user, and so kept whatever the theme.
export const isOwn = (settings, key) => settings.get_user_value(key) !== null;

// The colour a part is drawn with: its own, or else the theme's.
export function colourOf(settings, key) {
    return isOwn(settings, key) && parseColor(settings.get_string(key))
        ? settings.get_string(key) : FOLLOWS[key](currentTheme(settings));
}

export const followsTheme = key => key in FOLLOWS;

// A colour setting whose unset state stands for a colour from elsewhere.
export const isDerived = key => followsTheme(key) || CUSTOM_KEYS.includes(key);

// What such a setting comes to.
export function effectiveColour(settings, key) {
    if (followsTheme(key))
        return colourOf(settings, key);
    const [, token] = CUSTOM.find(c => c[0] === key);
    const theme = customTheme(settings);
    return typeof token === 'number' ? theme.series[token] : theme[token];
}

// "r, g, b" for a CSS rgba().
export const channels = hex => rgb(hex).map(v => Math.round(v * 255)).join(', ');
