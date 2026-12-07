// Reveal windows: windows over each other are spread out, sizes kept, and
// picking one puts them all back and goes to it; Escape puts them back too.
// From the canvas menu as well.
import Clutter from 'gi://Clutter';

export default async ({check, sleep, ext, window, mouse, shot}) => {
    const lemnis = ext();
    const canvas = lemnis._canvas;
    const corner = lemnis._hotCorner;
    // The pointer away from the corners: moving out of one would fire it.
    mouse.move(960, 540);
    await sleep(300);
    const wins = [];
    for (const [title, w, h] of [['Reveal A', 700, 450], ['Reveal B', 600, 400],
        ['Reveal C', 800, 500], ['Reveal D', 500, 350]])
        wins.push(await window(title, w, h));
    await sleep(800);
    const entries = wins.map(w => canvas.entryFor(w));
    // All in a heap.
    canvas.moveEntries(entries.map((entry, i) => ({entry, x: 100 + i * 40, y: 100 + i * 30})));
    await sleep(800);
    const before = entries.map(e => canvas.worldRect(e));
    const over = rects => rects.some((a, i) => rects.slice(i + 1).some(b =>
        a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height));
    check('the windows are over each other', over(before));

    corner.open(true);
    await sleep(1500);
    const spread = entries.map(e => canvas.worldRect(e));
    await shot('revealed');
    check('revealed, none is over another', !over(spread), JSON.stringify(spread));
    check('and each keeps its size', spread.every((r, i) =>
        r.width === before[i].width && r.height === before[i].height));
    check('all in view', entries.every(e => {
        const r = canvas.screenRect(e);
        return r.x >= 0 && r.y >= 0 && r.x + r.width <= global.stage.width &&
            r.y + r.height <= global.stage.height;
    }));

    // The one at the bottom of the heap, picked: only once the button is
    // up, never in the middle of the release (an app given the pointer then
    // may take it for a drag).
    const picks = [];
    const pick = lemnis._hotCorner._reveal.pick;
    lemnis._hotCorner._reveal.pick = entry => {
        picks.push(global.get_pointer()[2] & Clutter.ModifierType.BUTTON1_MASK);
        pick(entry);
    };
    const picked = entries[0];
    const r = canvas.screenRect(picked);
    await mouse.click(r.x + r.width / 2, r.y + r.height / 2);
    await sleep(1500);
    const after = entries.map(e => canvas.worldRect(e));
    check('picked, they are back where they were',
        after.every((a, i) => a.x === before[i].x && a.y === before[i].y), JSON.stringify(after));
    check('the one picked has the focus', global.display.focus_window === picked.win,
        `${global.display.focus_window?.get_title()} camera ${JSON.stringify(canvas.camera)} at ${JSON.stringify(r)}`);
    const shown = canvas.screenRect(picked);
    check('and is in view', shown.x >= 0 && shown.y >= 0 &&
        shown.x + shown.width <= global.stage.width);
    check('it is closed', !corner._open);
    check('picked with the button up', picks.length === 1 && picks[0] === 0, JSON.stringify(picks));
    lemnis._hotCorner._reveal.pick = pick;

    // Escape: back as they were.
    corner.open(true);
    await sleep(1200);
    check('revealed again', !over(entries.map(e => canvas.worldRect(e))));
    corner.close(true);
    await sleep(1500);
    check('closed, they are back where they were', entries.every((e, i) => {
        const a = canvas.worldRect(e);
        return a.x === before[i].x && a.y === before[i].y;
    }));

    // From the canvas menu.
    const menu = lemnis._desktop._menu;
    menu.open();
    await sleep(400);
    const item = menu._getMenuItems().find(i => i.label?.text === 'Reveal windows');
    check('the canvas menu has it', !!item);
    item?.activate(Clutter.get_current_event());
    await sleep(1200);
    check('and it reveals', !!corner._open?.reveal && !over(entries.map(e => canvas.worldRect(e))));
    corner.close(true);
    await sleep(1000);
};
