// The dock's parts and their order, in three sections: at the start (the top,
// or the right-hand end of the strip), in the middle of the dock, and at the end.
// `middle` and `spacer` mark where the second and third section begin. The
// minimap is always last. No GNOME imports: the preferences use this too.
export const MIDDLE = 'middle';
export const SPACER = 'spacer';
export const ZONES = ['start', 'middle', 'end'];
export const isMarker = id => id === MIDDLE || id === SPACER;
// In the order the shortcut goes through them.
export const STATES = ['open', 'narrow', 'closed'];
export const POSITIONS = [
    ['right', 'Right'], ['left', 'Left'], ['top', 'Top'], ['bottom', 'Bottom'],
];
// Along the top or bottom the dock is a thin strip: it has no open state.
export const isHorizontal = position => position === 'top' || position === 'bottom';
export const shownState = (state, position) =>
    (state === 'open' && isHorizontal(position) ? 'narrow' : state);

// The state after this one that looks different there.
export function nextState(state, position) {
    const states = STATES.filter(s => shownState(s, position) === s);
    return states[(states.indexOf(shownState(state, position)) + 1) % states.length];
}
export const DEFAULT_ORDER =
    ['system', 'clock', 'disks', MIDDLE, 'shortcuts', 'running', SPACER, 'perf'];
export const TITLES = {
    system: 'System buttons',
    clock: 'Clock',
    disks: 'Disks',
    shortcuts: 'Shortcuts',
    running: 'Running apps',
    perf: 'Performance',
    [MIDDLE]: '— Middle section starts here —',
    [SPACER]: '— End section starts here —',
};

// GNOME's buttons the dock can show, by their name in the top bar. Anything
// else there is `other`.
export const BUTTONS = [
    ['quickSettings', 'System menu', 'Network, sound, power. Super+S still opens it'],
    ['screenSharing', 'Screen sharing',
        'Hiding it also hides GNOME’s warning that your screen is shared'],
    ['screenRecording', 'Screen recording',
        'Hiding it also hides GNOME’s warning that your screen is recorded'],
    ['keyboard', 'Keyboard layout', 'Shown when there is more than one'],
    ['a11y', 'Accessibility', ''],
    ['dwellClick', 'Dwell click', ''],
    ['other', 'Other extensions’ buttons', ''],
];

// Every disk has a card of its own. Its place in the order is `disk:<key>`;
// `disks` marks where cards that have none yet go.
export const DISK = 'disk:';
export const isDisk = id => id.startsWith(DISK);

// Unknown and repeated names are dropped; missing ones go where they usually
// are. An order from before there was a middle section gets the shortcuts there.
export function normaliseOrder(saved) {
    let order = [...new Set(saved)]
        .filter(id => DEFAULT_ORDER.includes(id) || isDisk(id));
    if (order.length && !order.includes(MIDDLE)) {
        order = order.filter(id => id !== 'shortcuts');
        const end = order.indexOf(SPACER);
        order.splice(end < 0 ? order.length : end, 0, MIDDLE, 'shortcuts');
        if (end < 0)
            order.push(SPACER);
    }
    // New to an order saved before there was such a card: it belongs right
    // after the shortcuts, wherever those have been put.
    if (order.length && !order.includes('running') && order.includes('shortcuts'))
        order.splice(order.indexOf('shortcuts') + 1, 0, 'running');
    DEFAULT_ORDER.forEach((id, i) => {
        if (!order.includes(id))
            order.splice(i, 0, id);
    });
    const [middle, end] = [order.indexOf(MIDDLE), order.indexOf(SPACER)];
    if (middle > end)
        [order[end], order[middle]] = [MIDDLE, SPACER];
    return order;
}

export function zonesOf(order) {
    const [middle, end] = [order.indexOf(MIDDLE), order.indexOf(SPACER)];
    return {
        start: order.slice(0, middle),
        middle: order.slice(middle + 1, end),
        end: order.slice(end + 1),
    };
}

// The order with a part moved into a section, before another part of it or,
// with none named, at its end.
export function moveTo(order, id, zone, before = null) {
    const result = order.filter(other => other !== id);
    let at = before === null ? -1 : result.indexOf(before);
    if (at < 0) {
        const next = {start: MIDDLE, middle: SPACER}[zone];
        at = next ? result.indexOf(next) : result.length;
    }
    result.splice(at, 0, id);
    return result;
}

// The saved order with a place for every disk card there is. Places of disks
// that are not plugged in are kept.
export function withDisks(order, disks) {
    const fresh = disks.filter(id => !order.includes(id));
    return order.flatMap(id => (id === 'disks' ? [...fresh, id] : [id]));
}

// Swap a part with its neighbour above (-1) or below (1), stepping over the
// parts for which shown() is false.
export function movePart(order, id, step, shown = () => true) {
    const from = order.indexOf(id);
    let to = from + step;
    while (to >= 0 && to < order.length && !shown(order[to]))
        to += step;
    // The sections cannot pass each other.
    if (from < 0 || to < 0 || to >= order.length || (isMarker(id) && isMarker(order[to])))
        return order;
    const result = [...order];
    result.splice(from, 1);
    result.splice(to, 0, id);
    return result;
}

// Sizes. metrics: {scale, padding, icon, tray}: the widgets' size as a factor,
// the room inside their boxes, and the sides of a shortcut's and a system
// button's icon, in pixels. mode: 'open', 'compact', 'narrow' or 'strip'.
export const sizeMode = (compact, narrow, horizontal) =>
    horizontal ? 'strip' : narrow ? 'narrow' : compact ? 'compact' : 'open';

// A box's padding, [above and below, at the sides]. The tighter forms never
// take more than they have room for.
export function cardPadding(padding, mode) {
    if (mode === 'strip')
        return [Math.min(padding, 2), Math.min(padding, 8)];
    if (mode === 'narrow')
        return [Math.min(padding, 6), Math.min(padding, 4)];
    return [mode === 'compact' ? Math.min(padding, 8) : padding, padding + 2];
}

// A shortcut's box. Beside each other they keep less at the sides than a card,
// so that names have room.
export function tilePadding(padding, mode) {
    const [v, h] = cardPadding(padding, mode);
    return [v, mode === 'open' || mode === 'compact' ? Math.max(padding - 2, 1) : h];
}

// The inline style of a box whose text is `font` pixels at 100%.
export function cardStyle(metrics, mode, font, [v, h] = cardPadding(metrics.padding, mode)) {
    return `font-size: ${(font * metrics.scale).toFixed(1)}px; padding: ${v}px ${h}px; ` +
        (metrics.box ?? '');
}

// How every box in the dock looks. look: {rgb: [0..1], opacity: 0..100,
// radius}. A box with no background has no outline either.
export function boxCss({rgb, opacity, radius, edge = [1, 1, 1]}) {
    const colour = rgb.map(v => Math.round(v * 255)).join(', ');
    const line = edge.map(v => Math.round(v * 255)).join(', ');
    return `background-color: rgba(${colour}, ${(opacity / 100).toFixed(2)}); ` +
        `border-color: rgba(${line}, ${opacity ? 0.1 : 0}); ` +
        `border-radius: ${radius}px;`;
}

// The corners of what is inside a box follow the box's.
export const innerRadius = radius => Math.max(radius - 3, 0);

// How many shortcut tiles share a row, how wide and how high each one is. A box
// fits its icon; spare width is shared out.
export function tileGeometry(metrics, mode, width, gap, wide) {
    const [v, h] = tilePadding(metrics.padding, mode);
    const labelled = mode === 'open' || mode === 'compact';
    // The icon, the name, and the dot of a running app.
    const height = metrics.icon + (labelled ? Math.round(17 * metrics.scale) + 4 : 0) +
        9 + 2 * v + 2;
    // In the strip they are as high as the other boxes.
    if (mode === 'strip') {
        return {columns: Infinity, width: metrics.icon + 2 * h + 2,
            height: Math.max(height, metrics.stripBox ?? 0)};
    }
    const least = Math.max(metrics.icon + 2 * h + 2, Math.round(68 * metrics.scale));
    const columns = !labelled || wide ? 1
        : Math.max(1, Math.floor((width + gap) / (least + gap)));
    return {columns, width: Math.floor((width - gap * (columns - 1)) / columns), height};
}

// A system button's box in the strip or the narrow dock.
const trayButton = metrics => Math.round(metrics.tray * metrics.scale * 2);

// How much of the screen the narrow dock and the strip take: enough for what
// is in them.
export function narrowSpace(metrics, shortcuts) {
    const [, h] = cardPadding(metrics.padding, 'narrow');
    return Math.max(shortcuts ? metrics.icon + 2 * h + 2 + 16 : 0,
        Math.round(56 * metrics.scale) + 16, trayButton(metrics) + 16);
}

export function stripSpace(metrics, shortcuts) {
    return Math.max(shortcuts ? tileGeometry(metrics, 'strip', 0, 0, false).height + 9 : 0,
        Math.round(40 * metrics.scale) + 16, trayButton(metrics) + 16);
}

// Where the three sections go along the dock: [position, size] of each. sizes:
// {min, natural} of each. The first keeps to the start and the last to the end;
// the middle one is centred on `centre` as far as the others let it be. Short of
// room, each gives up the same share of what it can spare.
export function placeZones(length, sizes, gap, centre) {
    const shown = sizes.filter(s => s.natural > 0);
    const gaps = gap * Math.max(shown.length - 1, 0);
    const short = shown.reduce((sum, s) => sum + s.natural, gaps) - length;
    const spare = shown.reduce((sum, s) => sum + s.natural - s.min, 0);
    const share = short > 0 && spare ? Math.min(short / spare, 1) : 0;
    const [first, middle, last] = sizes.map(
        s => Math.floor(s.natural - (s.natural - s.min) * share));
    const lower = first ? first + gap : 0;
    const upper = length - (last ? last + gap : 0) - middle;
    const at = Math.max(Math.min(Math.round(centre - middle / 2), upper), lower);
    return [[0, first], [at, middle], [length - last, last]];
}

// Which of the three sections, as they are seen, a part dropped at `p` goes to.
// spans: [from, to] of what is in each, or null while it is empty. Inside a
// section's cards it is that one; the room between is shared out, an empty
// middle taking the middle third.
export function zoneAt(p, [first, middle, last], from, to) {
    if (first && p <= first[1])
        return 0;
    if (last && p >= last[0])
        return 2;
    const [a, b] = [first ? first[1] : from, last ? last[0] : to];
    if (middle) {
        if (p < middle[0])
            return p < (a + middle[0]) / 2 ? 0 : 1;
        if (p > middle[1])
            return p > (middle[1] + b) / 2 ? 2 : 1;
        return 1;
    }
    return Math.max(0, Math.min(2, Math.floor(3 * (p - a) / Math.max(b - a, 1))));
}
