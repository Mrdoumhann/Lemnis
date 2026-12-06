// A corner with an action acts once when the pointer comes to it, over a
// window too; two pixels from it nothing happens, and its patch takes no
// click there.
export default async ({check, sleep, ext, mouse, settings, window}) => {
    const corner = ext()._hotCorner;
    // Where the pointer was each time it acted. The test's pointer jumps,
    // which GNOME's barriers sometimes count as a push on the way out too.
    const at = [];
    const fire = corner._fire.bind(corner);
    corner._fire = (...args) => {
        at.push(global.get_pointer().slice(0, 2).join());
        fire(...args);
    };
    settings.set_string('hot-corner-top-right', 'minimap');
    await sleep(500);
    const win = await window('Corner', 900, 600);
    await sleep(800);
    const {width} = global.stage;
    mouse.move(width / 2, 300);
    await sleep(300);
    mouse.move(width - 1, 0);
    await sleep(900);
    const inCorner = at.filter(p => p === `${width - 1},0`).length;
    check('coming to the corner acts, once', inCorner === 1, at.join(' '));
    mouse.move(width / 2, 300);
    await sleep(300);
    mouse.move(width - 3, 2);
    await sleep(900);
    check('two pixels away it does not', !at.includes(`${width - 3},2`), at.join(' '));
    const actor = global.stage.get_actor_at_pos(0, width - 3, 2);
    check('and a click there is not taken by its patch',
        !corner._corners.some(c => c.zones.some(z => z.actor === actor)));
    check('the window is still there', !!win.get_compositor_private());
};
