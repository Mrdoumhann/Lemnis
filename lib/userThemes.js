// Themes made in the theme editor of the settings window, kept in the setting
// `user-themes` as JSON: [{id, name, source, colors}], every colour written
// out as the editor saves it. No GNOME imports.
//
// Read, a theme that is not whole is left out, so that a broken setting can
// never break the desktop. Written, anything not whole is refused.

// Every colour a theme has: one colour, or a list of so many; and what a
// theme may say of its background besides colours: settings of the
// Background page, each a choice or a whole number in a range. One a theme
// leaves out is the setting's default. From themes/rules.json.
import {LISTS, LOOK, SCALARS} from './themeRules.js';

export {LISTS, LOOK, SCALARS};

// The values of `look` that are right, as they are to be kept.
export function wholeLook(look) {
    const kept = {};
    if (!look || typeof look !== 'object')
        return kept;
    for (const [key, allowed] of Object.entries(LOOK)) {
        const value = look[key];
        if (typeof allowed[0] === 'string' ? allowed.includes(value)
            : Number.isInteger(value) && value >= allowed[0] && value <= allowed[1])
            kept[key] = value;
    }
    return kept;
}
// What the ids of these themes start with, so that none is ever one of
// Lemnis's own, now or in a later version.
export const USER_PREFIX = 'user-';

const isHex = value => typeof value === 'string' && /^#[0-9a-fA-F]{6}$/.test(value);

// The colours, as they are to be kept, or null if they are not whole.
function wholeColours(colours) {
    if (!colours || typeof colours !== 'object')
        return null;
    const kept = {};
    for (const key of SCALARS) {
        if (!isHex(colours[key]))
            return null;
        kept[key] = colours[key].toLowerCase();
    }
    for (const [key, length] of Object.entries(LISTS)) {
        const value = colours[key];
        if (!Array.isArray(value) || value.length !== length || !value.every(isHex))
            return null;
        kept[key] = value.map(c => c.toLowerCase());
    }
    return kept;
}

// The list as it is to be kept, or an Error saying what is wrong with it.
// taken: the names of the themes that are not the user's, in any case.
export function checkUserThemes(themes, taken = []) {
    if (!Array.isArray(themes))
        return new Error('The themes must be a list.');
    const names = new Set(taken.map(n => n.toLowerCase()));
    const ids = new Set();
    const clean = [];
    for (const theme of themes) {
        const name = typeof theme?.name === 'string' ? theme.name.trim() : '';
        if (!name)
            return new Error('A theme has no name.');
        if (name.length > 40)
            return new Error(`“${name.slice(0, 40)}…” is too long a name.`);
        if (names.has(name.toLowerCase()))
            return new Error(`There is a theme called “${name}” already.`);
        const id = theme.id;
        if (typeof id !== 'string' || !id.startsWith(USER_PREFIX) ||
            !/^[a-z0-9-]+$/.test(id) || ids.has(id))
            return new Error(`“${name}” has no usable id.`);
        const colors = wholeColours(theme.colors);
        if (!colors)
            return new Error(`“${name}” is missing colours.`);
        names.add(name.toLowerCase());
        ids.add(id);
        clean.push({id, name, source: typeof theme.source === 'string' ? theme.source : null,
            colors, look: wholeLook(theme.look)});
    }
    return clean;
}

// The themes in the setting's text that are whole; never throws.
export function readUserThemes(text, taken = []) {
    let list;
    try {
        list = JSON.parse(text || '[]');
    } catch {
        return [];
    }
    if (!Array.isArray(list))
        return [];
    // One at a time, so that one bad theme leaves the others.
    const kept = [];
    for (const theme of list) {
        // Saved before themes had a background base: the base, as it was then.
        // And before a folder colour: the accent.
        if (theme?.colors && typeof theme.colors === 'object') {
            theme.colors.backdrop ??= theme.colors.base;
            theme.colors.folder ??= theme.colors.accent;
        }
        const checked = checkUserThemes([...kept, theme], taken);
        if (!(checked instanceof Error))
            kept.splice(0, kept.length, ...checked);
    }
    return kept;
}
