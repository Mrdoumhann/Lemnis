// What a note does to its text while it is written in, and how it is shown.
// Lists are in the text itself, as they look: lines that begin with "• ",
// "1. ", "☐ " or "☑ ". Bold, italic, struck out and headings are kept beside
// it, as spans [start, end, kind], so that only what they look like shows.
// Offsets are JavaScript string offsets. No GNOME imports.

export const INDENT = '    ';
export const BULLET = '• ';
export const OPEN = '☐';
export const DONE = '☑';
// Sizes a note's text can have, in px.
export const TEXT_SIZES = [11, 12, 13, 15, 17, 19, 22, 26, 30, 36];
export const TEXT_SIZE = 15;

// Its indent, its list mark (with the space after it) and what follows.
const LINE = /^([ \t]*)(• |☐ |☑ |\d{1,3}\. )?(.*)$/;

// Where the line holding `at` begins and ends.
export function lineAt(text, at) {
    const start = text.lastIndexOf('\n', at - 1) + 1;
    const next = text.indexOf('\n', at);
    return {start, end: next < 0 ? text.length : next};
}

function parts(line) {
    const [, indent, mark = '', rest] = LINE.exec(line);
    return {indent, mark, rest};
}

// The text with [start, end) replaced, and where the cursor goes.
function edit(text, start, end, put, cursor = start + put.length) {
    return {text: text.slice(0, start) + put + text.slice(end), cursor};
}

// Enter: a new line that goes on with the list it is in; on a list line with
// nothing written yet, the list stops there instead.
export function newLine(text, at) {
    const {start, end} = lineAt(text, at);
    const {indent, mark, rest} = parts(text.slice(start, end));
    if (!mark)
        return edit(text, at, at, `\n${indent}`);
    if (!rest.trim() && at >= start + indent.length + mark.length)
        return edit(text, start + indent.length, end, '');
    let next = mark;
    if (/^\d/.test(mark))
        next = `${parseInt(mark) + 1}. `;
    else if (mark === `${DONE} `)
        next = `${OPEN} `;
    return edit(text, at, at, `\n${indent}${next}`);
}

// The lines from the one holding `from` to the one holding `to`.
export function lineRange(text, from, to) {
    const first = lineAt(text, from).start;
    let last = lineAt(text, Math.max(from, to)).end;
    // A selection ending at the start of a line does not take that line.
    if (to > from && text[to - 1] === '\n')
        last = to - 1;
    return {first, last};
}

// Changes each line from the one holding `from` to the one holding `to`;
// what was chosen stays chosen.
function eachLine(text, from, to, change) {
    const {first, last} = lineRange(text, from, to);
    const lines = text.slice(first, last).split('\n');
    const changed = lines.map(change);
    const put = changed.join('\n');
    // Where an offset goes: by as much as its line grew or shrank, which is
    // at its start. What is chosen from the start of a line keeps all of it.
    const moved = (offset, keepStart) => {
        let at = first;
        let to = first;
        for (let i = 0; i < lines.length; i++) {
            const column = offset - at;
            if (column <= lines[i].length || i === lines.length - 1) {
                const shift = changed[i].length - lines[i].length;
                const now = column === 0 && keepStart ? 0 : column + shift;
                return to + Math.min(Math.max(now, 0), changed[i].length);
            }
            at += lines[i].length + 1;
            to += changed[i].length + 1;
        }
        return offset;
    };
    return {text: text.slice(0, first) + put + text.slice(last),
        start: moved(from, from !== to), end: moved(to, false)};
}

// Tab and Shift+Tab: the lines chosen in or out by one step.
export function indent(text, from, to, out = false) {
    const step = line => {
        if (!out)
            return INDENT + line;
        const lead = /^ {0,4}|^\t/.exec(line)[0];
        return line.slice(lead.length);
    };
    return eachLine(text, from, to, step);
}

// The box at the start of the line holding `at` ticked or not; a line with
// no box gets one.
export function toggleBox(text, at) {
    const {start, end} = lineAt(text, at);
    const {indent: lead, mark} = parts(text.slice(start, end));
    const from = start + lead.length;
    if (mark === `${OPEN} ` || mark === `${DONE} `) {
        const put = mark === `${OPEN} ` ? DONE : OPEN;
        return edit(text, from, from + 1, put, at);
    }
    // In place of a bullet or a number.
    const put = `${OPEN} `;
    return edit(text, from, from + mark.length, put,
        Math.max(at + put.length - mark.length, from + put.length));
}

// The offset of a box to tick at `at` or just before it, or -1.
export function boxAt(text, at) {
    for (const i of [at, at - 1]) {
        if (i < 0 || (text[i] !== OPEN && text[i] !== DONE))
            continue;
        const {start} = lineAt(text, i);
        if (/^[ \t]*$/.test(text.slice(start, i)))
            return i;
    }
    return -1;
}

// The lines chosen made a list of bullets, numbers or boxes, or not.
export function toggleLines(text, from, to, kind) {
    const {first, last} = lineRange(text, from, to);
    const lines = text.slice(first, last).split('\n');
    const all = isList(text, from, to, kind);
    let n = 0;
    return eachLine(text, from, to, line => {
        const {indent: lead, mark, rest} = parts(line);
        if (all)
            return lead + rest;
        n++;
        const put = kind === 'box' ? `${OPEN} ` : kind === 'bullet' ? BULLET : `${n}. `;
        return lead + put + rest;
    });
}

// True when every line chosen is already a list of that kind.
export function isList(text, from, to, kind) {
    const {first, last} = lineRange(text, from, to);
    const has = {
        bullet: m => m === BULLET,
        number: m => /^\d/.test(m),
        box: m => m === `${OPEN} ` || m === `${DONE} `,
    }[kind];
    return text.slice(first, last).split('\n').every(l => has(parts(l).mark));
}

const LINK = /\bhttps?:\/\/[^\s<>"'`]+/g;

// The web address at `at`, or null.
export function linkAt(text, at) {
    for (const m of text.matchAll(LINK)) {
        const url = trimLink(m[0]);
        if (at >= m.index && at <= m.index + url.length)
            return url;
    }
    return null;
}

// Without what ends the sentence it is in.
function trimLink(url) {
    return url.replace(/[.,;:!?)\]}]+$/, '');
}

export const KINDS = ['bold', 'italic', 'strike', 'heading'];

// How to show it: [{start, end, kind}] with kind one of KINDS (from its
// spans), mark (a list's mark, shown dimmer), done (a ticked line) or link.
export function styles(text, spans = []) {
    const out = [];
    const add = (start, end, kind) => end > start && out.push({start, end, kind});
    let at = 0;
    for (const line of text.split('\n')) {
        const {indent: lead, mark} = parts(line);
        const from = at + lead.length;
        const body = from + mark.length;
        if (mark === `${DONE} `)
            add(body, at + line.length, 'done');
        else if (mark === BULLET || /^\d/.test(mark))
            add(from, body, 'mark');
        at += line.length + 1;
    }
    for (const m of text.matchAll(LINK))
        add(m.index, m.index + trimLink(m[0]).length, 'link');
    for (const [start, end, kind] of spans)
        add(Math.max(start, 0), Math.min(end, text.length), kind);
    return out;
}

// ---- spans: [start, end, kind], kept as the text changes ---------------

// Sorted, those of a kind that touch made one, none empty.
export function tidySpans(spans) {
    const out = [];
    for (const kind of KINDS) {
        const own = spans.filter(s => s[2] === kind && s[1] > s[0]).sort((a, b) => a[0] - b[0]);
        for (const [start, end] of own) {
            const last = out[out.length - 1];
            if (last && last[2] === kind && start <= last[1])
                last[1] = Math.max(last[1], end);
            else
                out.push([start, end, kind]);
        }
    }
    return out.sort((a, b) => a[0] - b[0] || KINDS.indexOf(a[2]) - KINDS.indexOf(b[2]));
}

// After `length` was put in at `at`. A span that ends there grows with what
// is typed after it, when grows(kind); never by a new line.
export function spansInserted(spans, at, put, grows = () => true) {
    const n = put.length;
    return spans.map(([start, end, kind]) => {
        if (at < start || (at === start && start < end))
            return [start + n, end + n, kind];
        if (at < end || (at === end && !put.includes('\n') && grows(kind)))
            return [start, end + n, kind];
        return [start, end, kind];
    });
}

// After [from, to) was taken out.
export function spansDeleted(spans, from, to) {
    const n = to - from;
    const move = x => x <= from ? x : x >= to ? x - n : from;
    return tidySpans(spans.map(([start, end, kind]) => [move(start), move(end), kind]));
}

// [from, to) given a kind, or no longer.
export function spansWith(spans, from, to, kind) {
    return tidySpans([...spans, [from, to, kind]]);
}

export function spansWithout(spans, from, to, kind) {
    const out = [];
    for (const [start, end, k] of spans) {
        if (k !== kind || end <= from || start >= to) {
            out.push([start, end, k]);
            continue;
        }
        if (start < from)
            out.push([start, from, k]);
        if (end > to)
            out.push([to, end, k]);
    }
    return tidySpans(out);
}

// True when all of [from, to) has the kind; with nothing chosen, when what
// is typed at `from` gets it.
export function hasKind(spans, from, to, kind) {
    const own = tidySpans(spans).filter(s => s[2] === kind);
    if (from === to)
        return own.some(([start, end]) => start < from && from <= end);
    return own.some(([start, end]) => start <= from && to <= end);
}

// Spans as they may be kept: whole, of a known kind, inside the text.
export function cleanSpans(spans, length) {
    if (!Array.isArray(spans))
        return [];
    return tidySpans(spans.filter(s => Array.isArray(s) && s.length === 3 &&
        Number.isInteger(s[0]) && Number.isInteger(s[1]) && KINDS.includes(s[2]) &&
        s[0] >= 0 && s[0] < s[1] && s[1] <= length).slice(0, 2000).map(s => [...s]));
}

// A string offset as Clutter counts, in characters, and back.
export function toChars(text, offset) {
    let n = 0;
    for (let i = 0; i < offset && i < text.length; i++) {
        const c = text.charCodeAt(i);
        if (c < 0xdc00 || c > 0xdfff)
            n++;
    }
    return n;
}

export function fromChars(text, chars) {
    let i = 0;
    for (let n = 0; n < chars && i < text.length; n++)
        i += text.codePointAt(i) > 0xffff ? 2 : 1;
    return i;
}

// UTF-8 offsets, as Pango counts, for each string offset.
export function byteOffsets(text) {
    const out = new Array(text.length + 1);
    let bytes = 0;
    for (let i = 0; i < text.length; i++) {
        out[i] = bytes;
        const c = text.charCodeAt(i);
        if (c < 0x80)
            bytes += 1;
        else if (c < 0x800)
            bytes += 2;
        else if (c >= 0xd800 && c <= 0xdbff)
            bytes += 4, out[++i] = bytes;
        else
            bytes += 3;
    }
    out[text.length] = bytes;
    return out;
}

// What it said before, and how it looked, to go back to with Ctrl+Z and
// forward again with Ctrl+Shift+Z. Letters typed one after another, within a
// second, are one step; a space or a new line starts the next one.
export class History {
    constructor(text, spans = [], limit = 200) {
        this._states = [{text, spans}];
        this._index = 0;
        this._last = 0;
        this._limit = limit;
    }

    get canUndo() {
        return this._index > 0;
    }

    get canRedo() {
        return this._index < this._states.length - 1;
    }

    record(text, spans = [], now = Date.now()) {
        const state = {text, spans};
        const {text: before, spans: was} = this._states[this._index];
        if (text === before && JSON.stringify(spans) === JSON.stringify(was))
            return;
        const typed = text.length === before.length + 1 && one(before, text);
        const joins = typed && this._typing && now - this._last < 1000 && this._index > 0;
        this._states.length = this._index + 1;
        if (joins) {
            this._states[this._index] = state;
        } else {
            this._states.push(state);
            if (this._states.length > this._limit)
                this._states.shift();
            this._index = this._states.length - 1;
        }
        this._typing = typed;
        this._last = now;
    }

    // {text, spans, cursor}, or null when there is nothing to go back to.
    undo() {
        if (!this.canUndo)
            return null;
        const from = this._states[this._index--];
        this._typing = false;
        return this._at(from);
    }

    redo() {
        if (!this.canRedo)
            return null;
        const from = this._states[this._index++];
        this._typing = false;
        return this._at(from);
    }

    _at(from) {
        const {text, spans} = this._states[this._index];
        return {...at(text, from.text), spans};
    }
}

// True when `after` is `before` with one letter typed, not a space.
function one(before, after) {
    let i = 0;
    while (i < before.length && before[i] === after[i])
        i++;
    return !/\s/.test(after[i]) && after.slice(i + 1) === before.slice(i);
}

// The text, with the cursor after where it differs from what it was; null
// when only how it looks changed.
function at(text, was) {
    if (text === was)
        return {text, cursor: null};
    let end = 0;
    while (end < text.length && end < was.length &&
        text[text.length - 1 - end] === was[was.length - 1 - end])
        end++;
    let start = 0;
    while (start < text.length - end && start < was.length - end && text[start] === was[start])
        start++;
    return {text, cursor: Math.max(start, text.length - end)};
}
