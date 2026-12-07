// Pinned to the screen, windows and widgets still go onto the grid as it is
// seen and line up with the rest; a group lines up as it is moved; every
// widget looks alike.
import Meta from 'gi://Meta';
import St from 'gi://St';

export default async ({check, sleep, ext, window, mouse, shot}) => {
    const lemnis = ext();
    const canvas = lemnis._canvas;
    const step = lemnis._settings.get_int('grid-spacing');
    const onGrid = v => Math.abs(v - Math.round(v / step) * step) < 1;
    mouse.move(960, 540);
    await sleep(300);
    // The camera off the grid, so that the screen's grid is not the canvas's.
    lemnis._motion.flyTo({x: 13, y: 7, zoom: 1});
    await sleep(1200);

    const placed = await window('Align A', 600, 300);
    const pinned = await window('Align B', 500, 300);
    await sleep(800);
    const a = canvas.entryFor(placed);
    const b = canvas.entryFor(pinned);
    canvas.moveEntry(a, 200, 600);
    canvas.pin(b);
    await sleep(500);
    check('one is pinned', b.userPinned && b.pinned);

    // GNOME moves the pinned one: its left edge near the other's.
    const lines = () => lemnis._guides._lines.filter(l => l.visible).length;
    lemnis._onGrabBegin(pinned, Meta.GrabOp.MOVING);
    const ax = (200 - canvas.camera.x) * canvas.camera.zoom;
    pinned.move_frame(true, Math.round(ax) + 3, 251);
    await sleep(400);
    check('a pinned window lines up with the others', lines() > 0, `${lines()} lines`);
    lemnis._onGrabEnd();
    await sleep(500);
    const at = lemnis._arranger.pinnedRect(b);
    check('let go, it goes onto the grid as seen', onGrid(at.x) && onGrid(at.y), `${at.x},${at.y}`);
    check('in line with the other', Math.abs(at.x - 200) < 1, `${at.x}`);
    check('and stays pinned', b.userPinned);

    // A widget pinned to the screen, moved by its bar.
    const widgets = lemnis._widgets;
    widgets.add('clock', 900, 300);
    await sleep(800);
    const view = widgets._views.find(v => v.widget.kind === 'clock');
    widgets._togglePin(view);
    await sleep(500);
    check('the widget is pinned', view.widget.pinned);
    const [bx, by] = view.bar.get_transformed_position();
    mouse.move(bx + 30, by + 12);
    await sleep(300);
    mouse.down();
    await sleep(100);
    for (let i = 1; i <= 8; i++) {
        mouse.move(bx + 30 + i * 9, by + 12 + i * 7);
        await sleep(40);
    }
    mouse.up();
    await sleep(500);
    const w = widgets._worldRect(view);
    check('a pinned widget goes onto the grid as seen', onGrid(w.x) && onGrid(w.y), `${w.x},${w.y}`);
    check('and stays pinned', view.widget.pinned);

    // A group lines up as it is moved, without the windows in it.
    const groups = lemnis._groups;
    const calls = [];
    const guideFor = lemnis._guideFor.bind(lemnis);
    lemnis._guideFor = (rect, ...moving) => {
        calls.push({rect, moving});
        return guideFor(rect, ...moving);
    };
    groups.addAround([a]);
    await sleep(500);
    const group = groups.rects[0];
    mouse.move(700, 700);
    await sleep(200);
    mouse.down();
    groups._startDrag(group, 'move');
    for (let i = 1; i <= 6; i++) {
        mouse.move(700 + i * 10, 700 + i * 5);
        await sleep(40);
    }
    mouse.up();
    await sleep(500);
    lemnis._guideFor = guideFor;
    const moved = calls.filter(c => c.rect && c.moving[0] === group);
    check('a group moved shows where it lines up', moved.length > 0, `${calls.length} calls`);
    check('not with the windows in it', moved.every(c => c.moving.includes(a)));

    // Widgets alike: the same line round each, as see-through.
    for (let i = 0; i < 50 && !widgets._notes.ready; i++)
        await sleep(100);
    widgets.add('note', 900, 600);
    widgets.add('clipboard', 1250, 300);
    await sleep(800);
    const note = widgets._views.find(v => v.widget.kind === 'note');
    const clip = widgets._views.find(v => v.widget.kind === 'clipboard');
    const border = v => v.frame.get_theme_node().get_border_width(St.Side.TOP);
    const background = v => v.frame.get_theme_node().get_background_color();
    check('a note has the line every widget has', border(note) === border(clip) && border(clip) > 0,
        `${border(note)} ${border(clip)}`);
    check('and is as see-through', background(note).alpha === background(clip).alpha,
        `${background(note).alpha} ${background(clip).alpha}`);
    note.content.edit();
    await sleep(300);
    await shot('widgets');
    note.content._end();
};

