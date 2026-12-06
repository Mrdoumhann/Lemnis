// Areas of the screen as lists of [x, y, width, height]. No GNOME imports.

// What is left of a rectangle with a hole cut out of it: up to four pieces.
export function subtract([x, y, w, h], [hx, hy, hw, hh]) {
    const [right, bottom] = [x + w, y + h];
    const [left, top] = [Math.max(x, hx), Math.max(y, hy)];
    const [far, low] = [Math.min(right, hx + hw), Math.min(bottom, hy + hh)];
    if (left >= far || top >= low)
        return [[x, y, w, h]];
    const pieces = [];
    if (top > y)
        pieces.push([x, y, w, top - y]);
    if (low < bottom)
        pieces.push([x, low, w, bottom - low]);
    if (left > x)
        pieces.push([x, top, left - x, low - top]);
    if (far < right)
        pieces.push([far, top, right - far, low - top]);
    return pieces;
}

export function subtractAll(rects, holes) {
    let pieces = rects;
    for (const hole of holes) {
        if (!pieces.length)
            break;
        pieces = pieces.flatMap(rect => subtract(rect, hole));
    }
    return pieces;
}

export const area = rects => rects.reduce((sum, [, , w, h]) => sum + w * h, 0);

// The part of the screen no window hides. Only the largest `most` windows are
// counted: with more, the pieces get small and many. Counting fewer only means
// drawing more.
export function uncovered(width, height, windows, most = 12) {
    const counted = windows.length > most
        ? [...windows].sort((a, b) => b[2] * b[3] - a[2] * a[3]).slice(0, most)
        : windows;
    return subtractAll([[0, 0, width, height]], counted);
}

// A window's rectangle on screen as something that hides what is behind it:
// without `margin` all round, where corners may be round, in whole pixels
// inside it. Null if nothing worth counting is left.
export function hiding([x, y, w, h], margin, least = 48) {
    const left = Math.ceil(x + margin);
    const top = Math.ceil(y + margin);
    const width = Math.floor(x + w - margin) - left;
    const height = Math.floor(y + h - margin) - top;
    return width >= least && height >= least ? [left, top, width, height] : null;
}

// From rects, about `budget` of their area, in the order given: the first
// that does not fit whole is cut to the rows that do (at least one).
// Returns [taken, left]: what is left, in the same order.
export function takeStrip(rects, budget) {
    let left = budget;
    for (let i = 0; i < rects.length; i++) {
        const [x, y, w, h] = rects[i];
        if (w * h <= left) {
            left -= w * h;
            continue;
        }
        const taken = rects.slice(0, i);
        const rows = Math.max(1, Math.floor(left / w));
        if (taken.length && left < w)
            return [taken, rects.slice(i)];
        taken.push([x, y, w, rows]);
        const rest = rects.slice(i + 1);
        if (rows < h)
            rest.unshift([x, y + rows, w, h - rows]);
        return [taken, rest];
    }
    return [rects.slice(), []];
}

// The rects cut into bands of `rows` rows, in the order to draw them in
// `strips` turns: each turn gets bands from all over, so that each costs about
// the same however the cost is spread over the screen.
export function interleave(rects, rows, strips) {
    const bands = [];
    rects.forEach(([x, y, w, h]) => {
        for (let i = 0, top = y; top < y + h; i++, top += rows)
            bands.push({turn: i % strips, band: [x, top, w, Math.min(rows, y + h - top)]});
    });
    return bands.sort((a, b) => a.turn - b.turn).map(b => b.band);
}
