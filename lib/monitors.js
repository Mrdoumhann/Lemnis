// What follows from how GNOME has the monitors arranged. Monitors and areas are
// rects in screen coordinates, listed in GNOME's order. No GNOME imports. With
// one monitor every answer is that monitor.

const overlap = (a, b) =>
    Math.max(0, Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x)) *
    Math.max(0, Math.min(a.y + a.height, b.y + b.height) - Math.max(a.y, b.y));

const contains = (r, x, y) =>
    x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height;

// The monitor most of a rect is on, or -1 if none of it is on any.
export function monitorOfRect(rect, monitors) {
    let best = -1;
    let most = 0;
    monitors.forEach((monitor, i) => {
        const size = overlap(rect, monitor);
        if (size > most)
            [best, most] = [i, size];
    });
    return best;
}

// Share of a screen rect that can be seen in these areas, relative to the most
// that could be seen in one of them.
export function shownShare(rect, areas) {
    const seen = areas.reduce((sum, area) => sum + overlap(rect, area), 0);
    const most = Math.max(...areas.map(area =>
        Math.min(rect.width, area.width) * Math.min(rect.height, area.height)));
    return most > 0 ? Math.min(seen / most, 1) : 0;
}

// Whether monitors follow on from one another along `axis` and share some
// height (side by side) or width (stacked).
function inLine(monitors, axis) {
    const [pos, size, other, extent] = axis === 'x'
        ? ['x', 'width', 'y', 'height'] : ['y', 'height', 'x', 'width'];
    const sorted = [...monitors].sort((a, b) => a[pos] - b[pos]);
    const joined = sorted.every((m, i) =>
        !i || sorted[i - 1][pos] + sorted[i - 1][size] === m[pos]);
    return joined && Math.max(...monitors.map(m => m[other])) <
        Math.min(...monitors.map(m => m[other] + m[extent]));
}

// The largest rect to show everything in: one work area, or several of monitors
// side by side or on top of each other, across the height or width they share. A
// dock between two of them lies over it. areas[i] is monitors[i]'s work area.
export function spanArea(monitors, areas, primary) {
    let best = areas[primary];
    const size = r => r.width * r.height;
    // GNOME has few monitors: every choice of them can be tried.
    for (let set = 1; set < 1 << Math.min(monitors.length, 8); set++) {
        const chosen = monitors.map((_m, i) => i).filter(i => set & 1 << i);
        if (chosen.length < 2)
            continue;
        for (const axis of ['x', 'y']) {
            if (!inLine(chosen.map(i => monitors[i]), axis))
                continue;
            const parts = chosen.map(i => areas[i]);
            const outer = (side, extent) => [Math.min(...parts.map(a => a[side])),
                Math.max(...parts.map(a => a[side] + a[extent]))];
            const inner = (side, extent) => [Math.max(...parts.map(a => a[side])),
                Math.min(...parts.map(a => a[side] + a[extent]))];
            const [left, right] = (axis === 'x' ? outer : inner)('x', 'width');
            const [top, bottom] = (axis === 'y' ? outer : inner)('y', 'height');
            const rect = {x: left, y: top, width: right - left, height: bottom - top};
            if (rect.width > 0 && rect.height > 0 && size(rect) > size(best))
                best = rect;
        }
    }
    return best;
}

// The monitors that get the chosen hot corner, by GNOME's own rule: the primary
// always, another only where nothing lies beyond that corner, beside it or
// above or below it, so that the pointer does not just pass through.
export function cornerMonitors(monitors, primary, corner) {
    const left = corner.endsWith('left');
    const top = corner.startsWith('top');
    return monitors.map((_m, i) => i).filter(i => {
        if (i === primary)
            return true;
        const m = monitors[i];
        const x = left ? m.x : m.x + m.width - 1;
        const y = top ? m.y : m.y + m.height - 1;
        const beyond = [[x + (left ? -1 : 1), y], [x, y + (top ? -1 : 1)]];
        return !monitors.some((other, j) =>
            j !== i && beyond.some(([px, py]) => contains(other, px, py)));
    });
}
