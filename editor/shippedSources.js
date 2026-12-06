// What the settings' theme editor starts from: Lemnis's own themes. Served as
// /sources.js; the development editor has the palettes there instead.
import {SAVED} from '../lib/savedThemes.js';

export const SOURCES = SAVED.map(({id, name}) => [id, name]);

export function sourceTheme(id) {
    const theme = SAVED.find(t => t.id === id) ?? SAVED[0];
    return JSON.parse(JSON.stringify({...theme.colors, look: theme.look ?? {}}));
}
