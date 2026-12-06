// "#rrggbb" to [r, g, b] in 0..1, or null.
export function parseColor(text) {
    const match = /^#([0-9a-f]{6})$/i.exec((text ?? '').trim());
    if (!match)
        return null;
    return [0, 2, 4].map(i => parseInt(match[1].slice(i, i + 2), 16) / 255);
}

export function formatColor(r, g, b) {
    const hex = v => Math.round(Math.min(Math.max(v, 0), 1) * 255)
        .toString(16).padStart(2, '0');
    return `#${hex(r)}${hex(g)}${hex(b)}`;
}
