// The widgets as they are kept in the setting `widgets-data`: a list of
// {id, kind, x, y, width, height, pinned, onTop, noteId?, links?, folder?,
// mode?, interval?, url?, paused?}. A note widget shows one of the notes,
// which are kept apart (notesData.js); before that it held its text (colour?,
// text?, textSize?, spans?), kept until it is moved there. On the canvas x and y are canvas coordinates; pinned
// to the screen, they are the screen's. onTop: in front of every window. No
// GNOME imports.

import {cleanSpans, TEXT_SIZE, TEXT_SIZES} from './noteText.js';
import {ID as NOTE_ID, MAX_TEXT} from './notesData.js';

export {MAX_TEXT};

// [kind, name, width, height or 0 for what its content needs]
export const KINDS = [
    // Every note, to open one or make one: the notes are kept apart from it.
    ['notes', 'Notes', 300, 420],
    ['note', 'Note', 260, 220],
    // All but notes are as wide as each other.
    ['clock', 'Clock', 380, 0],
    ['monitor', 'System monitor', 380, 0],
    ['media', 'Media', 380, 0],
    ['images', 'Images', 440, 320],
    ['clipboard', 'Clipboard', 340, 420],
    // A window of its own: see youtube.js.
    ['youtube', 'YouTube', 440, 560],
];
// Only these may be there more than once.
export const MANY = ['note', 'clock', 'images'];
// Those that are as big as they are made, no smaller than this.
export const MIN_SIZE = {
    notes: {width: 220, height: 200},
    note: {width: 160, height: 120},
    images: {width: 220, height: 160},
    clipboard: {width: 240, height: 200},
    youtube: {width: 240, height: 135},
};
export const MIN_NOTE = MIN_SIZE.note;
// How the images widget shows its folder.
export const IMAGE_MODES = ['single', 'board', 'slides'];
// Seconds a picture stays in a slideshow.
export const INTERVAL = {min: 1, max: 3600, initial: 5};
const MAX_PATH = 4096;
export const MAX_WIDGETS = 40;
// The media widget's list of links: [{title, url}].
export const MAX_LINKS = 50;
const MAX_URL = 2000;
const MAX_TITLE = 200;

// What a link may be: a web page, a file (a player's own track) or a song in
// Spotify. Any other kind of address could open any program.
const LINK = /^(?:https?:\/\/|file:\/\/|spotify:)\S+$/i;

// A link worth keeping: a URI of those kinds; its title, or the URI itself.
export function cleanLink(link) {
    const url = typeof link?.url === 'string' ? link.url.trim() : '';
    if (!url || url.length > MAX_URL || !LINK.test(url))
        return null;
    const title = typeof link.title === 'string' && link.title.trim()
        ? link.title.trim().slice(0, MAX_TITLE) : url.slice(0, MAX_TITLE);
    return {title, url};
}

const finite = (...values) => values.every(Number.isFinite);

// The widgets that are whole, as they are to be kept; never throws.
export function cleanWidgets(list) {
    if (!Array.isArray(list))
        return [];
    const ids = new Set();
    const kept = [];
    for (const w of list) {
        const kind = KINDS.find(k => k[0] === w?.kind);
        if (!kind || !finite(w.x, w.y) || typeof w.id !== 'string' || ids.has(w.id) ||
            kept.length >= MAX_WIDGETS)
            continue;
        if (!MANY.includes(w.kind) && kept.some(k => k.kind === w.kind))
            continue;
        ids.add(w.id);
        const widget = {id: w.id, kind: w.kind, x: Math.round(w.x), y: Math.round(w.y),
            width: kind[2], height: kind[3], pinned: w.pinned === true, onTop: w.onTop === true};
        const min = MIN_SIZE[w.kind];
        if (min && finite(w.width, w.height)) {
            widget.width = Math.round(Math.min(Math.max(w.width, min.width), 4000));
            widget.height = Math.round(Math.min(Math.max(w.height, min.height), 4000));
        }
        if (w.kind === 'note' && typeof w.noteId === 'string' && NOTE_ID.test(w.noteId)) {
            widget.width = Math.min(widget.width, 2000);
            widget.height = Math.min(widget.height, 2000);
            widget.noteId = w.noteId;
        } else if (w.kind === 'note') {
            widget.width = Math.min(widget.width, 2000);
            widget.height = Math.min(widget.height, 2000);
            widget.text = typeof w.text === 'string' ? w.text.slice(0, MAX_TEXT) : '';
            widget.colour = typeof w.colour === 'string' ? w.colour : 'theme:0';
            if (TEXT_SIZES.includes(w.textSize) && w.textSize !== TEXT_SIZE)
                widget.textSize = w.textSize;
            const spans = cleanSpans(w.spans, widget.text.length);
            if (spans.length)
                widget.spans = spans;
        }
        if (w.kind === 'media') {
            widget.links = (Array.isArray(w.links) ? w.links : [])
                .map(cleanLink).filter(Boolean).slice(0, MAX_LINKS);
        }
        if (w.kind === 'images') {
            widget.folder = typeof w.folder === 'string' && w.folder.startsWith('/') &&
                w.folder.length <= MAX_PATH ? w.folder : '';
            widget.mode = IMAGE_MODES.includes(w.mode) ? w.mode : 'single';
            widget.interval = Number.isFinite(w.interval)
                ? Math.round(Math.min(Math.max(w.interval, INTERVAL.min), INTERVAL.max))
                : INTERVAL.initial;
            widget.index = Number.isInteger(w.index) && w.index >= 0 ? w.index : 0;
        }
        if (w.kind === 'youtube')
            widget.url = cleanYouTube(w.url) ?? '';
        if (w.kind === 'clipboard')
            widget.paused = w.paused === true;
        kept.push(widget);
    }
    return kept;
}

// A new widget of a kind, with its top left corner at a canvas point.
export function newWidget(kind, x, y, id) {
    const [, , width, height] = KINDS.find(k => k[0] === kind);
    const widget = {id, kind, x: Math.round(x), y: Math.round(y), width, height,
        pinned: false, onTop: false};
    if (kind === 'note')
        widget.noteId = id;
    if (kind === 'media')
        widget.links = [];
    if (kind === 'images')
        Object.assign(widget, {folder: '', mode: 'single', interval: INTERVAL.initial, index: 0});
    if (kind === 'youtube')
        widget.url = '';
    if (kind === 'clipboard')
        widget.paused = false;
    return widget;
}

// A page of YouTube's to open again, or null.
export function cleanYouTube(url) {
    if (typeof url !== 'string' || url.length > MAX_URL)
        return null;
    return /^https:\/\/(?:m|www)\.youtube\.com\/[^\s]*$/.test(url) ? url : null;
}
