// Pure layout math: snapping, tidying, placing, navigating and the minimap.
// No GNOME imports, so it can be tested with plain gjs.

const centreX = r => r.x + r.width / 2;
const centreY = r => r.y + r.height / 2;

export const snapValue = (v, step) => Math.round(v / step) * step + 0;

export function snapMove(rect, step) {
    return {x: snapValue(rect.x, step), y: snapValue(rect.y, step)};
}

// After a resize from `before` to `after`: put the edges that moved on grid
// lines and leave the others where they are.
export function snapResize(before, after, step) {
    const axis = (start, size, oldStart, oldSize) => {
        let lo = start;
        let hi = start + size;
        if (Math.abs(lo - oldStart) > 0.5)
            lo = snapValue(lo, step);
        if (Math.abs(start + size - (oldStart + oldSize)) > 0.5)
            hi = snapValue(hi, step);
        return [lo, Math.max(hi - lo, step)];
    };
    const [x, width] = axis(after.x, after.width, before.x, before.width);
    const [y, height] = axis(after.y, after.height, before.y, before.height);
    return {x, y, width, height};
}

export function bounds(rects) {
    const x = Math.min(...rects.map(r => r.x));
    const y = Math.min(...rects.map(r => r.y));
    return {
        x, y,
        width: Math.max(...rects.map(r => r.x + r.width)) - x,
        height: Math.max(...rects.map(r => r.y + r.height)) - y,
    };
}

export function overlaps(a, b, gap = 0) {
    return a.x < b.x + b.width + gap && b.x < a.x + a.width + gap &&
        a.y < b.y + b.height + gap && b.y < a.y + a.height + gap;
}

export const contains = (r, x, y) =>
    x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height;

// Line windows up in rows with `gap` between them, keeping their rough order,
// around the same middle. Returns a new position for each rect, in order.
export function tidy(rects, gap) {
    if (!rects.length)
        return [];
    // Windows at about the same height form a row.
    const rows = [];
    for (const i of rects.map((_r, i) => i).sort((a, b) => centreY(rects[a]) - centreY(rects[b]))) {
        const r = rects[i];
        const row = rows.at(-1);
        if (row && centreY(r) - row.centre <= Math.min(r.height, row.height) / 2)
            row.items.push(i);
        else
            rows.push({centre: centreY(r), height: r.height, items: [i]});
    }
    // Rows that grow much wider than the whole would be if square-ish wrap.
    const total = rects.reduce((sum, r) => sum + (r.width + gap) * (r.height + gap), 0);
    const limit = Math.max(...rects.map(r => r.width), Math.sqrt(total) * 1.7);

    const result = new Array(rects.length);
    let y = 0;
    for (const row of rows) {
        row.items.sort((a, b) => centreX(rects[a]) - centreX(rects[b]));
        let x = 0;
        let height = 0;
        for (const i of row.items) {
            const r = rects[i];
            if (x > 0 && x + r.width > limit) {
                y += height + gap;
                x = height = 0;
            }
            result[i] = {x, y, width: r.width, height: r.height};
            x += r.width + gap;
            height = Math.max(height, r.height);
        }
        y += height + gap;
    }
    const was = bounds(rects);
    const now = bounds(result);
    const dx = Math.round(centreX(was) - centreX(now));
    const dy = Math.round(centreY(was) - centreY(now));
    return result.map(r => ({x: r.x + dx, y: r.y + dy}));
}

// Windows that cover each other moved apart, each as little as it takes, so
// that none covers another and `gap` is between them; sizes stay. Returns a
// new position for each rect, in order. aspect: the screen's width over its
// height, which the whole is kept near, to be seen as large as can be.
export function spread(rects, gap, aspect = 16 / 9) {
    const pushed = pushApart(rects, gap, aspect);
    if (rects.length < 3 || pushed.every((p, i) => p.x === rects[i].x && p.y === rects[i].y))
        return pushed;
    // In rows, if that shows them clearly larger.
    const seen = places => {
        const all = bounds(places.map((p, i) => ({...rects[i], ...p})));
        return Math.min(aspect / all.width, 1 / all.height);
    };
    let best = null;
    for (let count = 1; count <= rects.length; count++) {
        const rows = inRows(rects, gap, count);
        if (!best || seen(rows) > seen(best))
            best = rows;
    }
    return seen(pushed) >= seen(best) * NEAR_ENOUGH ? pushed : best;
}
// How much smaller pushed apart may look than in rows and still be chosen,
// for each stays nearer where it was.
const NEAR_ENOUGH = 0.85;

// In `count` rows, top to bottom as their middles are, each row left to right,
// in the middle of where they were.
function inRows(rects, gap, count) {
    const order = rects.map((_r, i) => i).sort((a, b) => centreY(rects[a]) - centreY(rects[b]));
    const each = Math.ceil(rects.length / count);
    const result = new Array(rects.length);
    const rows = [];
    for (let start = 0; start < order.length; start += each)
        rows.push(order.slice(start, start + each).sort((a, b) => centreX(rects[a]) - centreX(rects[b])));
    const widths = rows.map(row => row.reduce((sum, i) => sum + rects[i].width, 0) + gap * (row.length - 1));
    const widest = Math.max(...widths);
    let y = 0;
    rows.forEach((row, r) => {
        let x = (widest - widths[r]) / 2;
        const height = Math.max(...row.map(i => rects[i].height));
        for (const i of row) {
            result[i] = {x, y: y + (height - rects[i].height) / 2, width: rects[i].width, height: rects[i].height};
            x += rects[i].width + gap;
        }
        y += height + gap;
    });
    const was = bounds(rects);
    const now = bounds(result);
    const dx = centreX(was) - centreX(now);
    const dy = centreY(was) - centreY(now);
    return result.map(r => ({x: Math.round(r.x + dx), y: Math.round(r.y + dy)}));
}

function pushApart(rects, gap, aspect) {
    const placed = rects.map(r => ({x: r.x, y: r.y, width: r.width, height: r.height}));
    for (let round = 0; round < SPREAD_ROUNDS; round++) {
        let moved = false;
        // Wider than the screen so far: up and down rather.
        const all = bounds(placed);
        const sideways = all.width / all.height > aspect ? 1 / SIDEWAYS : SIDEWAYS;
        for (let i = 0; i < placed.length; i++) {
            for (let j = i + 1; j < placed.length; j++) {
                const a = placed[i], b = placed[j];
                const ox = Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x) + gap;
                const oy = Math.min(a.y + a.height, b.y + b.height) - Math.max(a.y, b.y) + gap;
                if (ox <= 0.5 || oy <= 0.5)
                    continue;
                moved = true;
                // Apart the shorter way, or the way the whole is too
                // narrow; one right over the other goes right.
                if (ox <= oy * sideways) {
                    const side = Math.sign(centreX(b) - centreX(a)) || 1;
                    a.x -= side * ox / 2;
                    b.x += side * ox / 2;
                } else {
                    const side = Math.sign(centreY(b) - centreY(a)) || 1;
                    a.y -= side * oy / 2;
                    b.y += side * oy / 2;
                }
            }
        }
        if (!moved)
            return placed.map(r => ({x: Math.round(r.x), y: Math.round(r.y)}));
    }
    // Still covering each other: in rows.
    return inRows(rects, gap, Math.max(1, Math.round(Math.sqrt(rects.length / aspect))));
}
const SPREAD_ROUNDS = 400;
const SIDEWAYS = 1.5;

// All windows in one row, in their order from left to right, `gap` apart, tops
// in line, around the same middle. Returns a new position for each rect.
export function lineUp(rects, gap) {
    if (!rects.length)
        return [];
    const order = rects.map((_r, i) => i).sort((a, b) =>
        centreX(rects[a]) - centreX(rects[b]) || centreY(rects[a]) - centreY(rects[b]));
    const was = bounds(rects);
    const width = rects.reduce((sum, r) => sum + r.width, 0) + gap * (rects.length - 1);
    const height = Math.max(...rects.map(r => r.height));
    let x = Math.round(centreX(was) - width / 2);
    const y = Math.round(centreY(was) - height / 2);
    const result = new Array(rects.length);
    for (const i of order) {
        result[i] = {x, y};
        x += rects[i].width + gap;
    }
    return result;
}

// All windows in one column, in their order from top to bottom, `gap` apart,
// left edges in line, around the same middle.
export function stack(rects, gap) {
    if (!rects.length)
        return [];
    const order = rects.map((_r, i) => i).sort((a, b) =>
        centreY(rects[a]) - centreY(rects[b]) || centreX(rects[a]) - centreX(rects[b]));
    const was = bounds(rects);
    const height = rects.reduce((sum, r) => sum + r.height, 0) + gap * (rects.length - 1);
    const width = Math.max(...rects.map(r => r.width));
    const x = Math.round(centreX(was) - width / 2);
    let y = Math.round(centreY(was) - height / 2);
    const result = new Array(rects.length);
    for (const i of order) {
        result[i] = {x, y};
        y += rects[i].height + gap;
    }
    return result;
}

// Lines showing where a rect being moved lines up with others: an edge with an
// edge, no further apart than `slack`. Middles are left out. Each line goes
// from the rect to the nearest other one it lines up with there.
// Returns [{vertical, at, from, to}]: a vertical line at x = at, from y = from
// to y = to, or a horizontal one at y = at.
export function guides(moving, others, slack) {
    const lines = [];
    for (const vertical of [true, false]) {
        const start = vertical ? 'x' : 'y';
        const size = vertical ? 'width' : 'height';
        const across = vertical ? 'y' : 'x';
        const length = vertical ? 'height' : 'width';
        const marks = r => [r[start], r[start] + r[size]];
        const found = new Map(); // where -> {at, gap, other}
        for (const mine of marks(moving)) {
            for (const other of others) {
                for (const theirs of marks(other)) {
                    if (Math.abs(mine - theirs) > slack)
                        continue;
                    // How far apart the two are, across the line.
                    const gap = Math.max(other[across] - (moving[across] + moving[length]),
                        moving[across] - (other[across] + other[length]), 0);
                    const key = Math.round(mine);
                    const best = found.get(key);
                    if (!best || gap < best.gap)
                        found.set(key, {at: mine, gap, other});
                }
            }
        }
        for (const {at, other} of found.values()) {
            lines.push({vertical, at,
                from: Math.min(moving[across], other[across]),
                to: Math.max(moving[across] + moving[length], other[across] + other[length])});
        }
    }
    return lines;
}

// A free place for a window of `size`, as close to the rect `near` as
// possible: beside it or beside another window.
// A window's remembered place is used only if it is within `margin` of what
// is already there; one far off would leave a gap, and pull the view after it.
export function recalled(slot, around, margin) {
    return overlaps(slot, bounds(around), margin);
}

export function findFreeSpot(occupied, size, near, gap) {
    const centred = {
        x: Math.round(centreX(near) - size.width / 2),
        y: Math.round(centreY(near) - size.height / 2),
    };
    const free = p => !occupied.some(o => overlaps({...p, ...size}, o, gap - 1));
    if (free(centred))
        return centred;
    let best = null;
    let bestScore = Infinity;
    for (const o of occupied) {
        // Beside first: screens are wider than they are tall.
        const candidates = [
            [{x: o.x + o.width + gap, y: o.y}, 1],
            [{x: o.x - size.width - gap, y: o.y}, 1.05],
            [{x: o.x, y: o.y + o.height + gap}, 1.5],
            [{x: o.x, y: o.y - size.height - gap}, 1.55],
        ];
        for (const [p, weight] of candidates) {
            const score = weight * Math.hypot(
                p.x + size.width / 2 - centreX(near), p.y + size.height / 2 - centreY(near));
            if (score < bestScore && free(p)) {
                best = p;
                bestScore = score;
            }
        }
    }
    return best ? {x: Math.round(best.x), y: Math.round(best.y)} : centred;
}

const DIRECTIONS = {left: [-1, 0], right: [1, 0], up: [0, -1], down: [0, 1]};

// Index of the rect to go to from `from` in a direction, or -1.
export function neighbor(rects, from, direction) {
    const [ux, uy] = DIRECTIONS[direction];
    let best = -1;
    let bestScore = Infinity;
    rects.forEach((r, i) => {
        const dx = centreX(r) - centreX(from);
        const dy = centreY(r) - centreY(from);
        const ahead = dx * ux + dy * uy;
        if (ahead <= 1)
            return;
        const score = ahead + 2 * Math.abs(dx * uy - dy * ux);
        if (score < bestScore) {
            best = i;
            bestScore = score;
        }
    });
    return best;
}

// How the canvas rect `box` is drawn, centred, in a map of the given size.
export function mapTransform(box, width, height, pad) {
    const scale = Math.min((width - 2 * pad) / box.width, (height - 2 * pad) / box.height);
    return {
        scale,
        x: (width - box.width * scale) / 2 - box.x * scale,
        y: (height - box.height * scale) / 2 - box.y * scale,
    };
}

export const toMap = (m, r) => ({
    x: r.x * m.scale + m.x, y: r.y * m.scale + m.y,
    width: r.width * m.scale, height: r.height * m.scale,
});

export const fromMap = (m, x, y) => [(x - m.x) / m.scale, (y - m.y) / m.scale];

// A frame around a box, `pad` wider on every side, with its edges moved outwards
// to multiples of `step`.
// above: a title over the frame, whose top is the one on the grid.
export function frameAround(box, pad, step, min, above = 0) {
    const down = v => Math.floor(v / step) * step;
    const up = v => Math.ceil(v / step) * step;
    const x = down(box.x - pad);
    const y = down(box.y - pad - above) + above;
    return {
        x, y,
        width: Math.max(up(box.x + box.width + pad) - x, min.width),
        height: Math.max(up(box.y + box.height + pad) - y, min.height),
    };
}
