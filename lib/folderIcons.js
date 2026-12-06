// GNOME's folder icons in another colour. No GNOME imports, so the Shell, the
// theme editor and the tests can all use it.
//
// Adwaita draws its folders in shades of one blue. Each shade is turned as far
// round as the folder's own blue is to reach the new colour, and stays as much
// lighter or darker than it, with as much of its colour: the new colour is the
// folder itself, the rest follow it. Other colours, such as the grey of a network folder, are
// left as they are.
import {formatColor, parseColor} from './color.js';

// Adwaita's icons of folders, as the folders they are in name them.
export const FOLDER_ICONS = [
    'places/folder', 'places/folder-documents', 'places/folder-download',
    'places/folder-drag-accept', 'places/folder-music', 'places/folder-pictures',
    'places/folder-projects', 'places/folder-publicshare', 'places/folder-remote',
    'places/folder-templates', 'places/folder-videos', 'places/user-bookmarks',
    'places/user-desktop', 'places/user-home', 'status/folder-open',
];

// Adwaita's folder blue.
const FOLDER_BLUE = '#62a0ea';

function toHsl([r, g, b]) {
    const high = Math.max(r, g, b), low = Math.min(r, g, b);
    const l = (high + low) / 2;
    if (high === low)
        return [0, 0, l];
    const d = high - low;
    const s = l > 0.5 ? d / (2 - high - low) : d / (high + low);
    const h = high === r ? (g - b) / d + (g < b ? 6 : 0)
        : high === g ? (b - r) / d + 2 : (r - g) / d + 4;
    return [h / 6, s, l];
}

function fromHsl([h, s, l]) {
    if (s === 0)
        return [l, l, l];
    const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
    const p = 2 * l - q;
    const channel = t => {
        t = (t + 1) % 1;
        if (t < 1 / 6)
            return p + (q - p) * 6 * t;
        if (t < 1 / 2)
            return q;
        if (t < 2 / 3)
            return p + (q - p) * (2 / 3 - t) * 6;
        return p;
    };
    return [channel(h + 1 / 3), channel(h), channel(h - 1 / 3)];
}

const clamp = v => Math.min(Math.max(v, 0), 1);
const [blueH, blueS, blueL] = toHsl(parseColor(FOLDER_BLUE));

// Whether a colour is one of the folder's blues.
function isFolderShade([h, s]) {
    const apart = Math.abs(h - blueH);
    return s > 0.2 && Math.min(apart, 1 - apart) < 25 / 360;
}

// The same picture with its folder in `colour` ("#rrggbb").
export function recolourFolder(svg, colour) {
    const rgb = parseColor(colour);
    if (!rgb)
        return svg;
    const [h, s, l] = toHsl(rgb);
    return svg.replace(/#[0-9a-fA-F]{6}\b/g, found => {
        const shade = toHsl(parseColor(found));
        if (!isFolderShade(shade))
            return found;
        // As far toward white or black, for the room the new colour has.
        const d = shade[2] - blueL;
        const lightness = d >= 0 ? l + d * (1 - l) / (1 - blueL) : l + d * l / blueL;
        return formatColor(...fromHsl([h + shade[0] - blueH, clamp(s * shade[1] / blueS),
            clamp(lightness)]));
    });
}
