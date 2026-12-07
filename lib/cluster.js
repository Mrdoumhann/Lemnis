// Where new things go on the canvas, so that windows and widgets keep
// together around the first one: the "home", the middle of the view when
// the canvas was empty. No GNOME imports.

const centre = r => ({x: r.x + r.width / 2, y: r.y + r.height / 2});
const distance = (a, b) => Math.hypot(a.x - b.x, a.y - b.y);
// How much nearer the window last used counts than home.
const NEAR = 0.25;

function overlaps(a, b, gap) {
    return a.x < b.x + b.width + gap && b.x < a.x + a.width + gap &&
        a.y < b.y + b.height + gap && b.y < a.y + a.height + gap;
}

// The middle of everything: home, when it is not known (after a restart,
// with widgets still on the canvas).
export function middleOf(rects) {
    const x = Math.min(...rects.map(r => r.x));
    const y = Math.min(...rects.map(r => r.y));
    const right = Math.max(...rects.map(r => r.x + r.width));
    const bottom = Math.max(...rects.map(r => r.y + r.height));
    return {x: (x + right) / 2, y: (y + bottom) / 2};
}

// A free spot of `size`, beside what is there (`occupied`, canvas rects),
// as near home (a point) as it can be, and near `near` (a rect: what was
// used last), side by side before above or below. On an empty canvas, home
// itself.
export function clusterSpot(occupied, size, home, near = null, gap = 0) {
    const at = point => ({
        x: Math.round(point.x - size.width / 2),
        y: Math.round(point.y - size.height / 2),
    });
    const free = p => !occupied.some(o => overlaps({...p, ...size}, o, gap - 1));
    if (!occupied.length)
        return at(home);
    const toward = near ? centre(near) : home;
    const score = p => {
        const c = centre({...p, ...size});
        return distance(c, home) + NEAR * distance(c, toward);
    };
    let best = null;
    let bestScore = Infinity;
    const consider = (p, weight) => {
        const s = weight * score(p);
        if (s < bestScore && free(p)) {
            best = p;
            bestScore = s;
        }
    };
    consider(at(home), 1);
    for (const o of occupied) {
        // Beside first: screens are wider than they are tall. Level with its
        // top, and with its bottom.
        consider({x: o.x + o.width + gap, y: o.y}, 1);
        consider({x: o.x - size.width - gap, y: o.y}, 1.05);
        consider({x: o.x + o.width + gap, y: o.y + o.height - size.height}, 1.02);
        consider({x: o.x - size.width - gap, y: o.y + o.height - size.height}, 1.07);
        consider({x: o.x, y: o.y + o.height + gap}, 1.5);
        consider({x: o.x, y: o.y - size.height - gap}, 1.55);
        consider({x: o.x + o.width - size.width, y: o.y + o.height + gap}, 1.52);
        consider({x: o.x + o.width - size.width, y: o.y - size.height - gap}, 1.57);
    }
    if (best)
        return {x: Math.round(best.x), y: Math.round(best.y)};
    // Nowhere beside anything: right of everything.
    const right = Math.max(...occupied.map(o => o.x + o.width));
    const top = Math.min(...occupied.map(o => o.y));
    return {x: Math.round(right + gap), y: Math.round(top)};
}

// A free spot of `size` as near `near` (a rect) as it can be: where it is
// if that is free, else beside what is in the way. For what is put where
// the user is (a widget under the pointer, a note beside its list).
export function spotNear(occupied, size, near, gap = 0) {
    return clusterSpot(occupied, size, centre(near), near, gap);
}
