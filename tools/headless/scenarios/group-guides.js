// A group lines up by its title's top, which is on the grid; the guide lines
// are in the theme's accent.
export default async ({check, sleep, ext, window, root, shot}) => {
    const lemnis = ext();
    const {Groups} = await import(`file://${root}/lib/groups.js`);
    lemnis._settings.set_boolean('align-guides', true);
    lemnis._settings.set_boolean('snap-move', true);
    const a = await window('Titled A', 600, 400);
    await sleep(1000);
    lemnis._groups.addAround([lemnis._canvas.entryFor(a)]);
    await sleep(500);
    const group = lemnis._groups._data[0];
    const outline = Groups.outline(group);
    const step = lemnis._settings.get_int('grid-spacing');
    check(`the title's top is on the grid (${outline.y}, step ${step})`, outline.y % step === 0);
    // A window dragged with its top a little off the title's top.
    lemnis._guideFor({x: outline.x + outline.width + 200, y: outline.y + 7, width: 400, height: 300});
    await sleep(300);
    const cam = lemnis._canvas.camera;
    const lines = lemnis._guides._lines.filter(l => l.visible && l.height === 1)
        .map(l => Math.round(l.y / cam.zoom + cam.y));
    check(`a line at the title's top (${lines} vs ${outline.y})`, lines.includes(outline.y));
    check(`none at the body's top (${group.y})`, !lines.includes(group.y));
    const {currentTheme} = await import(`file://${root}/lib/themes.js`);
    const c = lemnis._guides._lines.find(l => l.visible).get_theme_node().get_background_color();
    const hex = '#' + [c.red, c.green, c.blue].map(v => v.toString(16).padStart(2, '0')).join('');
    const accent = currentTheme(lemnis._settings).accent.toLowerCase().slice(0, 7);
    check(`the lines are in the accent (${hex} vs ${accent})`, hex === accent);
    await shot('title-guide');
};
