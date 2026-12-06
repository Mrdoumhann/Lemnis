// Every shortcut, as listed in the preferences. The keys and their defaults are
// in the schema. No GNOME imports: the preferences use this too.
export const BOOKMARKS = [1, 2, 3, 4];
export const DIRECTIONS = ['left', 'right', 'up', 'down'];

export const SHORTCUTS = [
    ['View', [
        ['canvas-center-focused', 'Centre the focused window (1:1)'],
        ['canvas-zoom-reset', 'Zoom the canvas to 1:1'],
        ['canvas-toggle-overview', 'Show all / go back'],
        ['canvas-go-home', 'Back to the start'],
        ['canvas-zoom-in', 'Zoom in'],
        ['canvas-zoom-out', 'Zoom out'],
        ...DIRECTIONS.map(d => [`canvas-pan-${d}`, `Pan ${d}`]),
    ]],
    ['Windows and layout', [
        ...DIRECTIONS.map(d => [`canvas-focus-${d}`, `Go to window: ${d}`]),
        ['canvas-tidy', 'Clean up windows'],
        ['canvas-undo-tidy', 'Undo arrange'],
        ['canvas-toggle-snap', 'Grid snapping on / off'],
        ['canvas-new-group', 'New group at the pointer'],
    ]],
    ['Bookmarks', [
        ...BOOKMARKS.map(n => [`canvas-bookmark-go-${n}`, `Bookmark ${n}: go`]),
        ...BOOKMARKS.map(n => [`canvas-bookmark-set-${n}`, `Bookmark ${n}: save`]),
    ]],
    ['Display and apps', [
        ['canvas-toggle-dock', 'Dock: open, narrow, hidden'],
        ['canvas-toggle-minimap', 'Minimap on / off'],
        ['canvas-toggle-focus-ring', 'Focus ring on / off'],
        ['canvas-cycle-grid', 'Change the grid style'],
        ['canvas-cycle-animation', 'Change the animated background'],
        ['canvas-app-menu', 'App menu (besides the Super key)'],
        ['canvas-preferences', 'Open canvas settings'],
        ['canvas-toggle-nocull', 'Troubleshooting: redraw fallback'],
    ]],
];
