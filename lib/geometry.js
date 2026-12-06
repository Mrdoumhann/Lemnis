// Pure coordinate math. No GNOME imports, so it can be tested with plain gjs.
//
// world:  the infinite canvas.
// camera: {x, y, zoom}. screen = (world - {x, y}) * zoom.
//         {0, 0, 1} is the plain GNOME desktop.

export const MIN_ZOOM = 0.1;
export const MAX_ZOOM = 1;
const GRID = 40;
const MIN_GRID_PX = 20;

export const clamp = (v, lo, hi) => Math.min(Math.max(v, lo), hi);

export function worldToScreen(cam, x, y) {
    return [(x - cam.x) * cam.zoom, (y - cam.y) * cam.zoom];
}

export function screenToWorld(cam, x, y) {
    return [x / cam.zoom + cam.x, y / cam.zoom + cam.y];
}

// Close to 100% the camera is snapped to whole pixels, which keeps text sharp.
export function snapCamera(cam) {
    if (Math.abs(cam.zoom - 1) > 0.002)
        return {...cam};
    return {x: Math.round(cam.x), y: Math.round(cam.y), zoom: 1};
}

// The transform (pivot 0,0) of a window actor at (ox, oy) whose window is
// displaced by (dx, dy) on the canvas from its real position. This is the one
// place where canvas positions become something Mutter draws.
export function actorTransform(cam, ox, oy, dx, dy) {
    const [x, y] = worldToScreen(cam, ox + dx, oy + dy);
    return {x: x - ox, y: y - oy, scale: cam.zoom};
}

// Zoom while the world point under screen point (sx, sy) stays there.
export function zoomAt(cam, sx, sy, zoom) {
    const z = clamp(zoom, MIN_ZOOM, MAX_ZOOM);
    const [wx, wy] = screenToWorld(cam, sx, sy);
    return {x: wx - sx / z, y: wy - sy / z, zoom: z};
}

export function panByScreen(cam, dx, dy) {
    return {x: cam.x + dx / cam.zoom, y: cam.y + dy / cam.zoom, zoom: cam.zoom};
}

const centre = r => [r.x + r.width / 2, r.y + r.height / 2];

// Show the world point (wx, wy) in the middle of the screen area.
export function cameraAt(wx, wy, zoom, area) {
    const [ax, ay] = centre(area);
    return {x: wx - ax / zoom, y: wy - ay / zoom, zoom};
}

// Centre a window (world rect). One larger than the area keeps its top left
// corner visible, so that its title bar stays reachable.
export function cameraForWindow(rect, area, zoom = 1) {
    const axis = (pos, size, start, length) =>
        pos - (start + Math.max(0, (length - size * zoom) / 2)) / zoom;
    return {
        x: axis(rect.x, rect.width, area.x, area.width),
        y: axis(rect.y, rect.height, area.y, area.height),
        zoom,
    };
}

export function boundingBox(rects) {
    const x = Math.min(...rects.map(r => r.x));
    const y = Math.min(...rects.map(r => r.y));
    return {
        x, y,
        width: Math.max(...rects.map(r => r.x + r.width)) - x,
        height: Math.max(...rects.map(r => r.y + r.height)) - y,
    };
}

export function fitCamera(box, area, margin = 60) {
    const zoom = clamp(Math.min(
        (area.width - 2 * margin) / box.width,
        (area.height - 2 * margin) / box.height), MIN_ZOOM, MAX_ZOOM);
    return cameraAt(...centre(box), zoom, area);
}

// A step of a camera flight: the point in the middle of the area moves in a
// straight line and the zoom changes by a constant ratio.
export function mixCamera(from, to, t, area) {
    const [ax, ay] = centre(area);
    const a = screenToWorld(from, ax, ay);
    const b = screenToWorld(to, ax, ay);
    const zoom = from.zoom * (to.zoom / from.zoom) ** t;
    return cameraAt(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, zoom, area);
}

// Share of a screen rect that is inside the area, relative to the most that
// could be.
export function visibleShare(rect, area) {
    const w = Math.min(rect.x + rect.width, area.x + area.width) - Math.max(rect.x, area.x);
    const h = Math.min(rect.y + rect.height, area.y + area.height) - Math.max(rect.y, area.y);
    if (w <= 0 || h <= 0)
        return 0;
    return w * h / (Math.min(rect.width, area.width) * Math.min(rect.height, area.height));
}

export function fitsInside(rect, area) {
    return rect.x >= area.x && rect.y >= area.y &&
        rect.x + rect.width <= area.x + area.width &&
        rect.y + rect.height <= area.y + area.height;
}

export function clampIntoArea(rect, area) {
    return {
        x: clamp(rect.x, area.x, area.x + Math.max(0, area.width - rect.width)),
        y: clamp(rect.y, area.y, area.y + Math.max(0, area.height - rect.height)),
    };
}

// World distance between grid marks; doubles as the canvas gets smaller.
export function gridSpacing(zoom, base = GRID) {
    let spacing = base;
    while (spacing * zoom < MIN_GRID_PX)
        spacing *= 2;
    return spacing;
}
