// Notes as they are kept: each in a file of its own (noteStore.js), apart from
// the note widgets, which only show one. A note is
// {id, text, spans?, colour, textSize?, created, updated, place?}; place is
// where its widget was when it was last closed: {x, y, width, height,
// pinned, onTop}. No GNOME imports.

import {cleanSpans, TEXT_SIZE, TEXT_SIZES} from './noteText.js';

// A note's characters: room for a long one copied from elsewhere.
export const MAX_TEXT = 50000;
export const MAX_NOTES = 500;
export const ID = /^[A-Za-z0-9-]{1,64}$/;
const COLOUR = /^theme:[0-5]$/;

const finite = (...values) => values.every(Number.isFinite);

function cleanPlace(place) {
    if (!place || !finite(place.x, place.y, place.width, place.height) ||
        place.width <= 0 || place.height <= 0)
        return null;
    return {x: Math.round(place.x), y: Math.round(place.y),
        width: Math.round(Math.min(place.width, 2000)), height: Math.round(Math.min(place.height, 2000)),
        pinned: place.pinned === true, onTop: place.onTop === true};
}

// A note as it may be used, or null.
export function cleanNote(note, now = Date.now()) {
    if (!note || typeof note.id !== 'string' || !ID.test(note.id))
        return null;
    const text = typeof note.text === 'string' ? note.text.slice(0, MAX_TEXT) : '';
    const clean = {
        id: note.id, text,
        colour: typeof note.colour === 'string' && COLOUR.test(note.colour) ? note.colour : 'theme:3',
        created: Number.isFinite(note.created) ? note.created : now,
        updated: Number.isFinite(note.updated) ? note.updated : now,
    };
    const spans = cleanSpans(note.spans, text.length);
    if (spans.length)
        clean.spans = spans;
    if (TEXT_SIZES.includes(note.textSize) && note.textSize !== TEXT_SIZE)
        clean.textSize = note.textSize;
    const place = cleanPlace(note.place);
    if (place)
        clean.place = place;
    return clean;
}

// What is written to a note's file.
export function noteFile(note) {
    return JSON.stringify({version: 1, ...note});
}

// The notes, latest changed first, those with `words` in them only.
export function listed(notes, words = '') {
    const wanted = words.trim().toLocaleLowerCase();
    return [...notes]
        .filter(n => !wanted || n.text.toLocaleLowerCase().includes(wanted))
        .sort((a, b) => b.updated - a.updated || (a.id < b.id ? -1 : 1));
}

// Its first lines, for its card.
export function preview(text, lines = 6, chars = 320) {
    const shown = text.split('\n').slice(0, lines).join('\n');
    return shown.length > chars ? `${shown.slice(0, chars)}…` : shown;
}

// Note widgets kept before notes had a place of their own held their text:
// the notes to make of them ({id, ...}), with the widget's own id, and the
// widgets as they are to be after, which only point at them. Notes there
// already are not made again.
export function migrate(widgets, known, now = Date.now()) {
    const notes = [];
    const after = widgets.map(w => {
        if (w.kind !== 'note' || w.noteId)
            return w;
        const {text, spans, colour, textSize, ...place} = w;
        if (!known.has(w.id)) {
            const note = cleanNote({id: w.id, text, spans, colour, textSize,
                created: now, updated: now}, now);
            if (note)
                notes.push(note);
        }
        return {...place, noteId: w.id};
    });
    return {notes, widgets: after};
}
