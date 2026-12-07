// Widgets take the focus as windows do: a press gives one the focus ring
// (and takes it from the window that had it) and brings it in front of the
// windows, where Super moves it from anywhere on it; Alt and a click bring
// the camera to it; a window focused again takes the ring back, and the
// widget goes back behind. The Notes list keeps its bar while the pointer
// is over it, even as the new note its + made is being written in.
import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';

export default async ({check, sleep, ext, mouse, window, Main}) => {
    const seat = global.stage.context.get_backend().get_default_seat();
    const keys = seat.create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
    const t = () => GLib.get_monotonic_time();
    // The first move goes astray: two, away from the corners.
    mouse.move(960, 540);
    await sleep(200);
    mouse.move(961, 541);
    await sleep(300);
    const lemnis = ext();
    const widgets = lemnis._widgets;
    for (let i = 0; i < 50 && !widgets._notes.ready; i++)
        await sleep(100);

    // The list's bar stays while the pointer is on it.
    widgets.add('notes', 300, 200);
    await sleep(600);
    const list = widgets._views.find(v => v.widget.kind === 'notes');
    const [lx, ly] = list.frame.get_transformed_position();
    mouse.move(lx + 100, ly + 150);
    await sleep(200);
    mouse.move(lx + 101, ly + 151);
    await sleep(500);
    check('the bar shows with the pointer on the list', list.bar.opacity > 200, `${list.bar.opacity}`);
    list.content._notes.create();
    await sleep(1000);
    const note = widgets._views.find(v => v.widget.kind === 'note');
    check('+ made a note being written in', !!note?.content.writing);
    mouse.move(lx + 110, ly + 160);
    await sleep(500);
    check('the list keeps its bar meanwhile', list.bar.opacity > 200, `${list.bar.opacity}`);
    mouse.move(1700, 900);
    await sleep(500);
    check('and lets it go when the pointer leaves', list.bar.opacity < 50, `${list.bar.opacity}`);
    note.content._end();
    widgets._closeView(note);
    widgets._closeView(list);
    await sleep(300);

    // A press gives a widget the focus ring.
    const win = await window('Focus A', 500, 350);
    for (let i = 0; i < 30 && global.display.focus_window !== win; i++)
        await sleep(100);
    await sleep(800);
    widgets.add('clock', 200, 600);
    await sleep(600);
    const clock = widgets._views.find(v => v.widget.kind === 'clock');
    const [cx, cy] = clock.frame.get_transformed_position();
    await mouse.click(cx + 60, cy + 100);
    await sleep(500);
    const ring = widgets._ring;
    const bw = lemnis._settings.get_int('focus-ring-width');
    check('a click gives the widget the focus ring', ring.visible &&
        Math.abs(ring.width - (clock.frame.width * clock.frame.scale_x + 2 * bw)) <= 1,
    `${ring.visible} ${ring.width}`);
    check('and takes the focus from the window', global.display.focus_window === null);
    check('the window\'s ring goes', !lemnis._ring.actor.visible);
    check('it comes in front of the windows', clock.frame.get_parent() === widgets._topLayer);

    // In front, Super moves it from its body where a window lay over it.
    win.move_frame(true, Math.round(cx + 150), Math.round(cy + 40));
    await sleep(600);
    const [sx, sy] = clock.frame.get_transformed_position();
    const px = Math.round(sx + 250), py = Math.round(sy + 150);
    const under = global.stage.get_actor_at_pos(Clutter.PickMode.REACTIVE, px, py);
    check('where the window was over it, the widget is under the pointer', clock.frame.contains(under));
    const from = {x: clock.widget.x, y: clock.widget.y};
    mouse.move(px, py);
    await sleep(200);
    keys.notify_keyval(t(), Clutter.KEY_Super_L, Clutter.KeyState.PRESSED);
    await sleep(150);
    mouse.down();
    await sleep(100);
    for (let i = 1; i <= 6; i++) {
        mouse.move(px - i * 10, py - i * 5);
        await sleep(120);
    }
    await sleep(200);
    mouse.up();
    await sleep(100);
    keys.notify_keyval(t(), Clutter.KEY_Super_L, Clutter.KeyState.RELEASED);
    await sleep(500);
    // Let go, it settles on the grid.
    check('Super moves it from there', clock.widget.x < from.x - 20 && clock.widget.y < from.y,
        `${from.x},${from.y} -> ${clock.widget.x},${clock.widget.y}`);
    // Super alone opens the launcher: closed again.
    if (Main.modalCount)
        lemnis._launcher?.close?.();
    await sleep(300);

    // Alt and a click: the camera goes to it.
    const before = {...lemnis._canvas.camera};
    mouse.move(cx + 61, cy + 101);
    await sleep(200);
    keys.notify_keyval(t(), Clutter.KEY_Alt_L, Clutter.KeyState.PRESSED);
    await sleep(150);
    mouse.down();
    await sleep(60);
    mouse.up();
    await sleep(150);
    keys.notify_keyval(t(), Clutter.KEY_Alt_L, Clutter.KeyState.RELEASED);
    await sleep(1500);
    const after = lemnis._canvas.camera;
    check('Alt and a click bring the camera to it', Math.hypot(after.x - before.x, after.y - before.y) > 50,
        `${before.x},${before.y} -> ${after.x},${after.y}`);
    const [nx, ny] = clock.frame.get_transformed_position();
    check('the ring follows it', Math.abs(ring.x - (nx - bw)) <= 1 && Math.abs(ring.y - (ny - bw)) <= 1,
        `${ring.x},${ring.y} vs ${nx - bw},${ny - bw}`);

    // A window focused again takes it back.
    Main.activateWindow(win);
    await sleep(500);
    check('a window focused again takes the ring', !ring.visible);
    await sleep(300);
    check('and the widget goes back behind the windows', clock.frame.get_parent() === widgets._layer);
};
