// Windows and widgets keep together. The first window on an empty canvas
// opens in the middle of the view, which is home from then on; the next
// ones go beside what is there, around home, and the camera follows them
// when they are out of sight. A widget goes under the pointer, or beside
// what is there. New notes stay near their list. Once the canvas is empty,
// home is forgotten: the next window opens in the middle of the view again.
const centre = r => [r.x + r.width / 2, r.y + r.height / 2];
const overlap = (a, b) => a.x < b.x + b.width && b.x < a.x + a.width &&
    a.y < b.y + b.height && b.y < a.y + a.height;

export default async ({check, sleep, ext, mouse, window}) => {
    mouse.move(960, 540);
    await sleep(200);
    mouse.move(961, 541);
    await sleep(300);
    const lemnis = ext();
    const canvas = lemnis._canvas;
    const widgets = lemnis._widgets;
    for (let i = 0; i < 50 && !widgets._notes.ready; i++)
        await sleep(100);
    const rectOf = win => canvas.worldRect(canvas.entryFor(win));
    const settle = async win => {
        for (let i = 0; i < 30 && (!canvas.entryFor(win) || canvas.entryFor(win).arriving); i++)
            await sleep(100);
        await sleep(1200);
    };
    const viewMiddle = () => {
        const area = canvas.area;
        const {camera} = canvas;
        return [camera.x + (area.x + area.width / 2) / camera.zoom,
            camera.y + (area.y + area.height / 2) / camera.zoom];
    };

    // Away from where the canvas starts.
    lemnis._motion.flyTo({x: 3000, y: 2000, zoom: 1});
    await sleep(1200);
    const a = await window('Cluster A', 700, 450);
    await settle(a);
    const [hx, hy] = viewMiddle();
    const ra = rectOf(a);
    check(`the first opens in the middle of the view (${centre(ra)} vs ${hx},${hy})`,
        Math.hypot(centre(ra)[0] - hx, centre(ra)[1] - hy) < 3);

    // Elsewhere, the next one goes beside the first, and the camera with it.
    lemnis._motion.flyTo({x: 9000, y: -4000, zoom: 1});
    await sleep(1200);
    const b = await window('Cluster B', 600, 400);
    await settle(b);
    const rb = rectOf(b);
    check(`the next goes beside the first, not where the view is (${rb.x},${rb.y})`,
        !overlap(ra, rb) && Math.hypot(centre(rb)[0] - centre(ra)[0], centre(rb)[1] - centre(ra)[1]) < 900);
    check('the camera goes to it', canvas.shownShare(canvas.screenRect(canvas.entryFor(b))) > 0.9);
    const c = await window('Cluster C', 600, 400);
    await settle(c);
    const rc = rectOf(c);
    const all = [ra, rb, rc];
    check('the third keeps with them, over none', !overlap(rc, ra) && !overlap(rc, rb) &&
        Math.hypot(centre(rc)[0] - centre(ra)[0], centre(rc)[1] - centre(ra)[1]) < 1000);

    // One asked for from the dock, while looking far away: with the rest
    // too, not in the middle of the view, and the camera goes to it.
    lemnis._motion.flyTo({x: -7000, y: 8000, zoom: 1});
    await sleep(1200);
    const takeExpected = canvas._takeExpected.bind(canvas);
    canvas._takeExpected = () => true;
    const e = await window('Cluster E', 600, 400);
    await settle(e);
    canvas._takeExpected = takeExpected;
    const re = rectOf(e);
    check(`one from the dock keeps with the rest (${re.x},${re.y})`,
        [ra, rb, rc].every(r => !overlap(r, re)) &&
        Math.hypot(centre(re)[0] - centre(ra)[0], centre(re)[1] - centre(ra)[1]) < 1300);
    check('and the camera goes to it', canvas.shownShare(canvas.screenRect(canvas.entryFor(e))) > 0.9);
    all.push(re);

    // A remembered place is not used, only its size.
    const entryA = canvas.entryFor(a);
    const farSlot = lemnis._arranger.recall(entryA, {x: -7000, y: 8000, width: 700, height: 450},
        canvas.currentMonitor);
    check(`a remembered place far from the rest is not used (${farSlot.x},${farSlot.y})`,
        Math.hypot(farSlot.x - ra.x, farSlot.y - ra.y) < 1500 && farSlot.width === 700);
    const onB = lemnis._arranger.recall(entryA, {...rb, width: 700, height: 450}, canvas.currentMonitor);
    check('nor one over another window', !overlap({...onB}, rb));
    check('the remembered size is kept', onB.width === 700 && onB.height === 450);

    // A widget under the pointer, over a window: beside it instead.
    const [sx, sy] = canvas.screenRect(canvas.entryFor(a)).x !== undefined
        ? [canvas.screenRect(canvas.entryFor(a)).x + 20, canvas.screenRect(canvas.entryFor(a)).y + 20]
        : [500, 500];
    widgets.add('clock', sx, sy);
    await sleep(800);
    const clock = widgets._views.find(v => v.widget.kind === 'clock');
    const rk = widgets._worldRect(clock);
    check(`a widget over a window goes beside it (${rk.x},${rk.y})`, all.every(r => !overlap(r, rk)));

    // Notes stay near their list.
    widgets.add('notes', 100, 100);
    await sleep(800);
    const list = widgets._views.find(v => v.widget.kind === 'notes');
    const rl = widgets._worldRect(list);
    check('the list goes where nothing is', [...all, rk].every(r => !overlap(r, rl)));
    for (let i = 0; i < 4; i++) {
        await widgets.newNote(list);
        await sleep(400);
        widgets._views.find(v => v.content.writing)?.content._end();
        await sleep(200);
    }
    const notes = widgets._views.filter(v => v.widget.kind === 'note').map(v => widgets._worldRect(v));
    const far = Math.max(...notes.map(r => Math.hypot(centre(r)[0] - centre(rl)[0],
        centre(r)[1] - centre(rl)[1])));
    check(`four new notes stay near their list (farthest ${Math.round(far)})`, notes.length === 4 && far < 900);
    check('and over nothing', notes.every((r, i) => [...all, rk, rl, ...notes.slice(0, i)]
        .every(o => !overlap(o, r))));

    // Everything closed: home is forgotten.
    for (const win of [a, b, c, e])
        win.delete(global.get_current_time());
    for (const view of [...widgets._views])
        widgets._closeView(view);
    await sleep(1000);
    lemnis._motion.flyTo({x: -6000, y: 5000, zoom: 1});
    await sleep(1200);
    const d = await window('Cluster D', 700, 450);
    await settle(d);
    const [mx, my] = viewMiddle();
    const rd = rectOf(d);
    check(`with all closed, the next opens in the middle of the view again (${centre(rd)} vs ${mx},${my})`,
        Math.hypot(centre(rd)[0] - mx, centre(rd)[1] - my) < 3);
};
