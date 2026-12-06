// How big windows may be, and the sizes they can open at. No GNOME imports: the
// preferences and the tests use this too.
//
// A preset is a share of the largest size a window may have, chosen separately
// for width and height.

export const WIDTHS = [
    ['full', '100%', 1], ['three-quarters', '75%', 3 / 4], ['half', '50%', 1 / 2],
    ['quarter', '25%', 1 / 4],
];
export const HEIGHTS = [
    ['full', '100%', 1], ['three-quarters', '75%', 3 / 4], ['half', '50%', 1 / 2],
    ['quarter', '25%', 1 / 4],
];
// Sizes there used to be, and the nearest there is now. Saved ones are read as
// these.
const FORMER = new Map([
    [WIDTHS, {third: 'quarter', fifth: 'quarter'}],
    [HEIGHTS, {third: 'half'}],
]);

const SMALLEST = 200;

export const currentId = (list, id) => (Object.hasOwn(FORMER.get(list), id)
    ? FORMER.get(list)[id] : id);

const shareOf = (list, id) =>
    list.find(([key]) => key === currentId(list, id))?.[2] ?? null;

// The largest rect a window may fill: the work area, which already leaves the
// dock out, less a margin on every side.
export function maxBox(area, margin) {
    return {
        x: area.x + margin,
        y: area.y + margin,
        width: Math.max(area.width - 2 * margin, SMALLEST),
        height: Math.max(area.height - 2 * margin, SMALLEST),
    };
}

// {width, height} in pixels for a rule {width: id, height: id}, or null.
export function presetSize(box, rule) {
    const width = shareOf(WIDTHS, rule?.width);
    const height = shareOf(HEIGHTS, rule?.height);
    return width && height
        ? {width: Math.floor(box.width * width), height: Math.floor(box.height * height)}
        : null;
}

// An app may take a little less than asked: whole rows of a terminal.
const ABOUT = 24;

// The presets of a box that long, shortest first: {share, size}.
const stepsOf = (list, boxSize) => list
    .map(([, , share]) => ({share, size: Math.floor(boxSize * share)}))
    .sort((a, b) => a.size - b.size);

// One step up (direction 1) or down (-1) from `size` among the presets of a box
// that long: {share, size}. At either end it stays there.
function step(list, size, boxSize, direction) {
    const steps = stepsOf(list, boxSize);
    return direction > 0
        ? steps.find(next => next.size > size + ABOUT) ?? steps.at(-1)
        : steps.findLast(next => next.size < size - ABOUT) ?? steps[0];
}

export const stepWidth = (width, boxWidth, direction) =>
    step(WIDTHS, width, boxWidth, direction);
export const stepHeight = (height, boxHeight, direction) =>
    step(HEIGHTS, height, boxHeight, direction);

// Where, down the screen, a window `height` tall goes when let go at y: as near
// y as stays within the box, as seen from the current distance.
export function keepInBox(y, height, box, zoom) {
    const spare = Math.max(box.height - Math.round(height * zoom), 0);
    return Math.min(Math.max(y, box.y), box.y + spare);
}

export function clampSize({width, height}, box) {
    return {width: Math.min(width, box.width), height: Math.min(height, box.height)};
}

// The size a new window opens at. The first there is wins: the app's rule, the
// size remembered for it, the default preset, the size the app asked for.
export function openingSize({natural, rule, remembered, fallback, box}) {
    return clampSize(rule ?? remembered ?? fallback ?? natural, box);
}

// How near the edge of the work area, or past it over the dock, the pointer
// counts as being at it.
const EDGE = 12;

// The edge a window dragged to screen point (x, y) would snap to, or null. In
// the top corners the side wins.
export function snapSide(x, y, area) {
    if (x < area.x + EDGE)
        return 'left';
    if (x >= area.x + area.width - EDGE)
        return 'right';
    return y < area.y + EDGE ? 'top' : null;
}

// The screen rect a window snapped to that edge takes: at the top all there is,
// at a side its own size against that side, in the middle from top to bottom.
export function snapSlot(side, size, box) {
    if (side === 'top')
        return {...box};
    const {width, height} = clampSize(size, box);
    return {
        x: side === 'left' ? box.x : box.x + box.width - width,
        y: box.y + Math.round((box.height - height) / 2),
        width, height,
    };
}

// How that slot is seen from further away: smaller by the zoom, still against
// its edge of box, and in its middle the other way. At 100% it is the slot.
export function snapSeen(side, slot, box, zoom) {
    const width = Math.round(slot.width * zoom);
    const height = Math.round(slot.height * zoom);
    const spare = box.width - width;
    return {
        x: box.x + (side === 'left' ? 0 : side === 'right' ? spare : Math.round(spare / 2)),
        y: box.y + Math.round((box.height - height) / 2),
        width, height,
    };
}

// The saved rules, {appId: {width, height}}, without the ones that make no sense.
export function parseRules(text) {
    let saved;
    try {
        saved = JSON.parse(text);
    } catch {
        return {};
    }
    return Object.fromEntries(Object.entries(saved ?? {})
        .filter(([, rule]) =>
            shareOf(WIDTHS, rule?.width) && shareOf(HEIGHTS, rule?.height))
        .map(([id, rule]) => [id, {
            width: currentId(WIDTHS, rule.width), height: currentId(HEIGHTS, rule.height),
        }]));
}
