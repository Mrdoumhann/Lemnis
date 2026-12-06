// What the clipboard widget keeps: a list of entries, newest first,
// {id, kind: 'text' | 'image', text?, hash, pinned, time}. A text is kept as it
// is; a picture as a PNG file named after its id. No GNOME imports.

// Entries not starred: the oldest go past this many.
export const MAX_KEPT = 60;
// Entries not starred go a day after they were last copied.
export const KEEP_MS = 24 * 3600 * 1000;
// Starred ones stay until unstarred, but not more than this many.
export const MAX_PINNED = 60;
// Longer texts are not kept.
export const MAX_TEXT = 100000;
// Nor bigger pictures.
export const MAX_IMAGE_BYTES = 16 * 1024 * 1024;

const ID = /^[a-z0-9-]{1,40}$/;

// The entries that are whole, newest first; never throws.
export function cleanHistory(list) {
    if (!Array.isArray(list))
        return [];
    const ids = new Set();
    const kept = [];
    for (const e of list) {
        if (typeof e?.id !== 'string' || !ID.test(e.id) || ids.has(e.id) ||
            typeof e.hash !== 'string' || !e.hash)
            continue;
        const entry = {id: e.id, kind: e.kind, hash: e.hash, pinned: e.pinned === true,
            time: Number.isFinite(e.time) ? e.time : 0};
        if (e.kind === 'text') {
            if (typeof e.text !== 'string' || !e.text || e.text.length > MAX_TEXT)
                continue;
            entry.text = e.text;
        } else if (e.kind !== 'image') {
            continue;
        }
        ids.add(e.id);
        kept.push(entry);
    }
    return trim(kept).list;
}

// Past the limits: the oldest unstarred, and starred ones over theirs.
function trim(list) {
    const dropped = [];
    let free = 0;
    let pinned = 0;
    const kept = list.filter(e => {
        const over = e.pinned ? ++pinned > MAX_PINNED : ++free > MAX_KEPT;
        if (over)
            dropped.push(e);
        return !over;
    });
    return {list: kept, dropped};
}

// The list with an entry copied now: on top, or the same one moved there.
// Resolves to {list, dropped}: what fell off, whose files go too.
export function addEntry(list, entry) {
    const same = list.find(e => e.hash === entry.hash && e.kind === entry.kind);
    const rest = list.filter(e => e !== same);
    const top = same ? {...same, time: entry.time} : entry;
    return trim([top, ...rest]);
}

// Without the unstarred ones copied last over `keep` ms before `now`:
// {list, dropped}.
export function expireHistory(list, now, keep = KEEP_MS) {
    const old = e => !e.pinned && !(now - e.time < keep);
    return {list: list.filter(e => !old(e)), dropped: list.filter(old)};
}

// Without the unstarred ones: {list, dropped}.
export function clearHistory(list) {
    return {list: list.filter(e => e.pinned), dropped: list.filter(e => !e.pinned)};
}

// Those whose text has every word looked for, in any case; pictures only
// without words.
export function filterHistory(list, words) {
    const parts = words.toLowerCase().split(/\s+/).filter(Boolean);
    if (!parts.length)
        return list;
    return list.filter(e => e.kind === 'text' &&
        parts.every(p => e.text.toLowerCase().includes(p)));
}

// Starred ones first, each part newest first.
export function ordered(list) {
    return [...list.filter(e => e.pinned), ...list.filter(e => !e.pinned)];
}

// One line or a few, for its row: spaces made plain, cut short.
export function preview(text, max = 200, lines = 4) {
    const parts = text.replace(/\t/g, '    ').trim().split('\n')
        .map(l => l.trimEnd()).filter((l, i, all) => l || all[i - 1]);
    let plain = parts.slice(0, lines).join('\n');
    const cut = parts.length > lines || plain.length > max;
    plain = plain.slice(0, max);
    return cut ? `${plain.trimEnd()}…` : plain;
}
