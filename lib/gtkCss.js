// The theme's colours for GNOME's own apps: the colours libadwaita (GTK 4) and
// the adw-gtk3 theme (GTK 3) name. No GNOME imports.
import {channels, mix} from './themes.js';

function colours(t) {
    const raised = mix(t.base, t.text, 0.08);
    return {
        window_bg: t.base, window_fg: t.text,
        view_bg: mix(t.base, '#000000', 0.12), view_fg: t.text,
        headerbar_bg: mix(t.base, t.text, 0.06), headerbar_fg: t.text,
        headerbar_backdrop: t.base,
        sidebar_bg: mix(t.base, t.text, 0.035), sidebar_fg: t.text,
        sidebar_backdrop: t.base,
        secondary_sidebar_bg: mix(t.base, t.text, 0.02), secondary_sidebar_fg: t.text,
        popover_bg: raised, popover_fg: t.text,
        dialog_bg: raised, dialog_fg: t.text,
        card_bg: `rgba(${channels(t.text)}, 0.07)`, card_fg: t.text,
        accent_bg: t.accent, accent_fg: t.onAccent, accent: t.accent,
    };
}

export const OURS = '/* Written by Lemnis from its theme. Changes here are lost. */';

export function gtkCss(t, folder) {
    const all = Object.entries(colours(t));
    const body = folder === 'gtk-4.0'
        ? `:root {\n${all.map(([name, value]) =>
            `  --${name.replaceAll('_', '-')}-color: ${value};`).join('\n')}\n}\n`
        : all.map(([name, value]) => `@define-color ${name}_color ${value};\n`).join('');
    return `${OURS}\n${body}`;
}

// gtk.css is the user's. Ours is one marked line in it, ahead of their own
// rules, which so keep the last word.
const LINE = /^@import url\("lemnis\.css"\); \/\* added by Lemnis(, with this file)? \*\/\n?/m;

const line = created =>
    `@import url("lemnis.css"); /* added by Lemnis${created ? ', with this file' : ''} */\n`;

// text: what gtk.css holds, or null if there is none.
export function withImport(text) {
    if (text === null)
        return line(true);
    if (LINE.test(text))
        return text;
    // Only @charset may stand before an @import.
    const charset = /^@charset[^;]*;[ \t]*\n?/.exec(text)?.[0] ?? '';
    return charset + line(false) + text.slice(charset.length);
}

// Null: the file was ours and nothing else is in it, so it can go.
export function withoutImport(text) {
    const found = LINE.exec(text);
    if (!found)
        return text;
    const rest = text.replace(LINE, '');
    return found[1] && !rest.trim() ? null : rest;
}
