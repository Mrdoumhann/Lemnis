// GNOME's menus in a theme's colours: every colour rule of the Shell's own
// stylesheet, said again for what is inside those menus, so that all their
// states are covered and keep GNOME's order. No GNOME imports.
import {formatColor, parseColor} from './color.js';
import {mix} from './themes.js';

// The panel's menus (system, calendar and the indicators'), the window menu and
// the desktop's right-click menu. Lemnis's own menus have their own rules.
export const MENU_ROOTS = ['.panel-menu', '.window-menu', '.background-menu'];

// Parts of the Shell that are never inside a menu. Left out to spare St the
// matching; a rule too many would match nothing.
const ELSEWHERE = new RegExp('login-dialog|unlock-dialog|screen-shield|lockDialog|' +
    '#keyboard|\\.keyboard-key|#panel\\b|\\.dash\\b|dash-|\\.overview|\\.workspace|' +
    '\\.window-picker|\\.app-folder|\\.search-section|\\.screenshot-ui');

// Greys are GNOME's surfaces and text. Other colours (warnings, destructive
// actions) mean something, and stay.
const GREY_BELOW = 0.2; // saturation

const clamp = v => Math.max(0, Math.min(1, v));

const toHex = ([r, g, b]) => formatColor(r, g, b);

function toHsl([r, g, b]) {
    const high = Math.max(r, g, b), low = Math.min(r, g, b);
    const l = (high + low) / 2, d = high - low;
    if (!d)
        return [0, 0, l];
    const s = d / (1 - Math.abs(2 * l - 1));
    const h = high === r ? ((g - b) / d + 6) % 6 : high === g ? (b - r) / d + 2 : (r - g) / d + 4;
    return [h, s, l];
}

function fromHsl([h, s, l]) {
    const c = (1 - Math.abs(2 * l - 1)) * s;
    const x = c * (1 - Math.abs(h % 2 - 1));
    const [r, g, b] = [[c, x, 0], [x, c, 0], [0, c, x], [0, x, c], [x, 0, c], [c, 0, x]][
        Math.floor(h) % 6];
    return [r, g, b].map(v => v + l - c / 2);
}

// A colour is {rgb: [0..1 ×3], a: 0..1}.
const colour = (hex, a = 1) => ({rgb: parseColor(hex).slice(0, 3), a});

const FUNCTIONS = {
    // The weight is the first colour's share. As St has it, a colour counts
    // for less the more it is seen through.
    'st-mix': (a, b, w) => {
        const alpha = a.a * w + b.a * (1 - w);
        return {
            rgb: a.rgb.map((v, i) => (alpha
                ? (v * a.a * w + b.rgb[i] * b.a * (1 - w)) / alpha
                : v * w + b.rgb[i] * (1 - w))),
            a: alpha,
        };
    },
    'st-lighten': (c, n) => {
        const [h, s, l] = toHsl(c.rgb);
        return {rgb: fromHsl([h, s, clamp(l + n)]), a: c.a};
    },
    'st-darken': (c, n) => FUNCTIONS['st-lighten'](c, -n),
    'st-transparentize': (c, n) => ({rgb: c.rgb, a: clamp(c.a - n)}),
};

const TOKEN = /(st-mix|st-lighten|st-darken|st-transparentize|rgba?)\(|#[0-9a-fA-F]{3,8}\b|-st-accent-fg-color|-st-accent-color|\b(?:white|black)\b/g;

// The arguments of a function, from just after its "(": [the texts, where the
// matching ")" ends].
function argumentsAt(text, from) {
    const parts = [];
    let depth = 0, start = from;
    for (let i = from; i < text.length; i++) {
        if (text[i] === '(') {
            depth++;
        } else if (text[i] === ')' && depth) {
            depth--;
        } else if (!depth && (text[i] === ',' || text[i] === ')')) {
            parts.push(text.slice(start, i).trim());
            start = i + 1;
            if (text[i] === ')')
                return [parts, i + 1];
        }
    }
    throw new Error(`unbalanced: ${text}`);
}

// One colour expression of GNOME's. accent and onAccent stand for its named
// colours; leaf is applied to every part that does not depend on them, as a
// whole, so that GNOME's own shading is worked out before it is recoloured.
export function evaluate(text, {accent, onAccent}, leaf = c => c) {
    const accented = text.includes('-st-accent');
    if (!accented)
        return leaf(solve(text, {accent, onAccent}));
    if (text === '-st-accent-color')
        return colour(accent);
    if (text === '-st-accent-fg-color')
        return colour(onAccent);
    const name = text.slice(0, text.indexOf('('));
    const [parts] = argumentsAt(text, name.length + 1);
    return FUNCTIONS[name](...parts.map(part => (/^[\d.]+%?$/.test(part)
        ? number(part) : evaluate(part, {accent, onAccent}, leaf))));
}

const number = text => (text.endsWith('%') ? parseFloat(text) / 100 : parseFloat(text));

function solve(text, named) {
    if (text === 'white' || text === 'black')
        return colour(text === 'white' ? '#ffffff' : '#000000');
    if (text.startsWith('#')) {
        const digits = text.length < 6 ? text.slice(1).replace(/./g, '$&$&') : text.slice(1);
        return colour(`#${digits.slice(0, 6)}`,
            digits.length === 8 ? parseInt(digits.slice(6), 16) / 255 : 1);
    }
    const name = text.slice(0, text.indexOf('('));
    const [parts] = argumentsAt(text, name.length + 1);
    if (name.startsWith('rgb')) {
        const [r, g, b, a = '1'] = parts;
        return {rgb: [r, g, b].map(v => number(v) / 255), a: number(a)};
    }
    return FUNCTIONS[name](...parts.map(part => (/^[\d.]+%?$/.test(part)
        ? number(part) : solve(part, named))));
}

const written = ({rgb, a}) => (a >= 0.999
    ? toHex(rgb)
    : `rgba(${rgb.map(v => Math.round(clamp(v) * 255)).join(', ')}, ${
        Math.round(a * 1000) / 1000})`);

// Every colour in a declaration's value, replaced by what change makes of its
// text.
function replaceColours(value, change) {
    let result = '', last = 0;
    TOKEN.lastIndex = 0;
    for (let match; (match = TOKEN.exec(value));) {
        const end = match[1] ? argumentsAt(value, TOKEN.lastIndex)[1] : TOKEN.lastIndex;
        result += value.slice(last, match.index) + change(value.slice(match.index, end));
        last = TOKEN.lastIndex = end;
    }
    return result + value.slice(last);
}

const HAS_COLOUR = new RegExp(`${TOKEN.source}|\\btransparent\\b`);

// A border's colour, width and the shorthands for them override one another.
const BORDER = /^border(-(top|right|bottom|left))?(-(color|width|style))?$/;

// [[selectors], [[property, value]]] of the rules that bear on colour: all that
// sets a property which is given a colour anywhere, with or without one. A
// "box-shadow: none" left behind would be overruled by the shadow it takes away.
export function colourRules(css) {
    const all = [...css.replace(/\/\*.*?\*\//gs, '').matchAll(/([^{}]+)\{([^{}]*)\}/g)]
        .map(([, head, body]) => [
            head.split(',').map(s => s.trim()).filter(Boolean),
            body.split(';')
                .map(d => [d.slice(0, d.indexOf(':')).trim(), d.slice(d.indexOf(':') + 1).trim()])
                .filter(([property]) => property),
        ]);
    const painted = new Set(all.flatMap(([, declarations]) => declarations
        .filter(([, value]) => HAS_COLOUR.test(value)).map(([property]) => property)));
    const bordered = [...painted].some(property => BORDER.test(property));
    return all
        .map(([selectors, declarations]) => [selectors, declarations.filter(
            ([property]) => painted.has(property) || bordered && BORDER.test(property))])
        .filter(([selectors, declarations]) => selectors.length && declarations.length);
}

const light = ({rgb}) => (rgb[0] + rgb[1] + rgb[2]) / 3;

// The menus' own background and text in that stylesheet: what its greys are
// measured between.
function references(rules) {
    const set = (selector, wanted) => {
        let found = null;
        for (const [selectors, declarations] of rules) {
            for (const [property, value] of selectors.includes(selector) ? declarations : []) {
                if (property === wanted && /^(#|rgb|st-|white\b|black\b)/.test(value))
                    found = solve(value, {});
            }
        }
        return found && light(found);
    };
    const surface = set('.popup-menu-content', 'background-color') ??
        light(colour('#36363a'));
    // GNOME gives the text's colour to the menu, not to what is drawn as its
    // surface. Failing that: whatever stands out on the surface.
    const ink = set('.popup-menu', 'color') ?? set('stage', 'color') ??
        (surface < 0.5 ? 1 : 0);
    return {surface, ink};
}

// A grey of GNOME's, in the theme: as far from the menu's background towards
// its text as it was. Black stays, as what it is used for is shadows.
function recolour(theme, {surface, ink}) {
    // What lies past each background, on the side away from its text: black
    // behind light text, white behind dark.
    const pole = surface < ink ? 0 : 1;
    const away = light(colour(theme.popup)) < light(colour(theme.text))
        ? '#000000' : '#ffffff';
    return made => {
        const high = Math.max(...made.rgb), low = Math.min(...made.rgb);
        if (!high || (high - low) / high >= GREY_BELOW)
            return made;
        const along = (light(made) - surface) / (ink - surface);
        const room = Math.abs(pole - surface);
        const hex = along >= 0
            ? mix(theme.popup, theme.text, clamp(along))
            : mix(theme.popup, away,
                room ? clamp(Math.abs(light(made) - surface) / room) : 0);
        return colour(hex, made.a);
    };
}

// A selector, for what is in a menu: below each root, and, as the calendar's
// menu is its root itself, on the root.
function scoped(selector) {
    return MENU_ROOTS.flatMap(root => {
        const below = `${root} ${selector}`;
        return selector.startsWith('.')
            ? [below, selector.replace(/^[^\s>:]+/, first => `${first}${root}`)]
            : [below];
    });
}

// The stylesheet to load beside GNOME's, made from it and a theme.
export function menuCss(gnomeCss, theme) {
    const rules = colourRules(gnomeCss);
    const leaf = recolour(theme, references(rules));
    const named = {accent: theme.accent, onAccent: theme.onAccent};
    const out = [];
    for (const [selectors, declarations] of rules) {
        const wanted = selectors.filter(s => !ELSEWHERE.test(s));
        if (!wanted.length)
            continue;
        // All of them, changed or not: they are raised above GNOME's together.
        const body = declarations.map(([property, value]) =>
            `    ${property}: ${replaceColours(value,
                text => written(evaluate(text, named, leaf)))};`);
        out.push(`${wanted.flatMap(scoped).join(',\n')} {\n${body.join('\n')}\n}\n`);
    }
    return out.join('\n');
}
