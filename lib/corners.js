// What the corners of the screen can do, and how sensitive they are. No GNOME
// imports.

export const CORNERS = ['top-left', 'top-right', 'bottom-left', 'bottom-right'];

// [id, name in the settings]
export const CORNER_ACTIONS = [
    ['none', 'Nothing'],
    ['show-all', 'Show every window'],
    ['reveal', 'Reveal windows: spread out to pick one'],
    ['previous-view', 'Previous view'],
    ['home', 'Go home'],
    ['focused', 'Centre the focused window'],
    ['next-group', 'Next group'],
    ['widgets', 'Hide or show widgets and pinned windows'],
    ['tidy', 'Clean up windows'],
    ['undo-arrange', 'Undo arrange'],
    ['line-up', 'Arrange windows in a row'],
    ['stack', 'Arrange windows in a column'],
    ['half-height', 'Every window at 50% height'],
    ['half-width', 'Every window at 50% width'],
    ['minimap', 'Minimap on or off'],
    ['lock', 'Lock the screen'],
];

// How hard to push (px within a second), and how long to rest in it (ms) for
// pointers that cannot push.
export const SENSITIVITY = {
    low: {pressure: 160, rest: 650},
    normal: {pressure: 100, rest: 400},
    high: {pressure: 50, rest: 250},
};

export const cornerKey = corner => `hot-corner-${corner}`;

// The old single corner setting ('off' or a corner, which showed every
// window), as an action for each corner.
export function migrateCorner(old) {
    const actions = Object.fromEntries(CORNERS.map(c => [c, 'none']));
    if (CORNERS.includes(old))
        actions[old] = 'show-all';
    return actions;
}
