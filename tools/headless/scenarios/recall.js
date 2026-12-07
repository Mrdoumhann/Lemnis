// A reopened app's window comes at its remembered size, beside the others,
// not at its remembered place (far off, it would be lost); the view stays
// home.
import * as Arrange from '../../../lib/arrange.js';

export default async ({check, sleep, ext, window, shot}) => {
    const lemnis = ext();
    const canvas = lemnis._canvas;
    const memory = lemnis._memory;
    const base = await window('Recall base', 800, 500);
    await sleep(1000);
    const baseRect = canvas.worldRect(canvas.entryFor(base));

    // Each app's id as the memory knows it, from a first opening.
    const reopen = async (title, slot) => {
        let win = await window(title, 700, 450);
        await sleep(800);
        const id = memory._appId(win);
        win.delete(global.get_current_time());
        await sleep(800);
        memory._data[id] = [{...slot}];
        win = await window(title, 700, 450);
        await sleep(1200);
        return canvas.worldRect(canvas.entryFor(win));
    };

    const nearSlot = {x: baseRect.x + 300, y: baseRect.y + 2000, width: 640, height: 420};
    const near = await reopen('Recall near', nearSlot);
    check(`one comes beside the others, not where it was (${near.x},${near.y})`,
        !Arrange.overlaps(near, baseRect) && near.y !== nearSlot.y &&
        Arrange.overlaps(near, baseRect, 600));
    check('at its remembered size', near.width === 640 && near.height === 420);

    const farSlot = {x: -6000, y: -5000, width: 700, height: 450};
    const far = await reopen('Recall far', farSlot);
    check(`one remembered far off comes beside the others (${far.x},${far.y})`,
        far.x !== farSlot.x && Arrange.overlaps(far, Arrange.bounds([baseRect, near]), 600));
    check('with its remembered size', far.width === 700 && far.height === 450);
    const {camera} = canvas;
    check(`and the view stays home (${camera.x},${camera.y})`,
        Math.abs(camera.x) < 1500 && Math.abs(camera.y) < 1500);
    await sleep(1500);
    const id = Object.keys(memory._data).find(k => k.toLowerCase().includes('recallfar'));
    const kept = memory._data[id]?.[0];
    check(`the memory keeps the new place (${kept?.x},${kept?.y})`,
        kept && kept.x === far.x && kept.y === far.y);
    await shot('recall');
};
