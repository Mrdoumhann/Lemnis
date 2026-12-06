// Lemnis starts, a window comes onto the canvas, and the camera moves it.
export default async ({check, sleep, ext, window}) => {
    const win = await window('Smoke');
    const canvas = ext()._canvas;
    // Slow machines (software drawing) take a while to show it at all.
    for (let i = 0; i < 30 && !canvas.entryFor(win); i++)
        await sleep(100);
    await sleep(800);
    check('a new window is on the canvas', !!canvas.entryFor(win));
    const actor = win.get_compositor_private();
    canvas.setCamera({x: 300, y: 0, zoom: 0.5});
    await sleep(500);
    check('the camera moves and scales it', actor.scale_x === 0.5 && actor.translation_x !== 0,
        `scale ${actor.scale_x}, x ${actor.translation_x}`);
    canvas.setCamera({x: 0, y: 0, zoom: 1});
    await sleep(500);
    check('home again, as it was', actor.scale_x === 1 && actor.translation_x === 0);
};
