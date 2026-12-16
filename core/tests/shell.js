// The Lemnis without GNOME, used with a virtual mouse in a headless GNOME
// Shell: core/test.sh. The GNOME extension is off: only the window counts.
import Clutter from 'gi://Clutter';
import GdkPixbuf from 'gi://GdkPixbuf';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

const decode = bytes => new TextDecoder().decode(bytes);

export default async ({say, check, sleep, mouse, shot, disable, root}) => {
    mouse.move(960, 540);
    await disable();
    const runtime = GLib.getenv('XDG_RUNTIME_DIR');
    const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
    launcher.setenv('WAYLAND_DISPLAY', 'lemnis-test', true);
    launcher.setenv('XKB_DEFAULT_LAYOUT', 'tr', true);
    // Never the sound of the computer this is run on.
    launcher.setenv('LEMNIS_SOUND', 'false', true);
    const proc = launcher.spawnv([`${root}/core/target/debug/lemnis`]);
    let win = null;
    for (let i = 0; i < 80 && !win; i++) {
        await sleep(100);
        win = global.display.list_all_windows().find(w => w.get_title() === 'Lemnis');
    }
    check('it opens in a window', !!win);
    if (!win)
        return;
    await sleep(800);
    const socket = [...Array(5).keys()].map(i => `wayland-${i}`)
        .find(n => GLib.file_test(`${runtime}/${n}.lemnis`, GLib.FileTest.EXISTS));
    check('apps have a socket to come to', !!socket);
    const ask = line => {
        const stream = new Gio.SocketClient().connect(
            Gio.UnixSocketAddress.new(`${runtime}/${socket}.lemnis`), null);
        stream.get_output_stream().write_all(`${line}\n`, null);
        const input = new Gio.DataInputStream({base_stream: stream.get_input_stream()});
        return JSON.parse(decode(input.read_line(null)[0]));
    };
    const state = () => ask('state');
    const rested = async () => {
        await sleep(250);
        for (let i = 0; i < 40 && state().moving; i++)
            await sleep(50);
        await sleep(200);
        return state();
    };
    const apps = [];
    const open = async (title, width, height) => {
        const l = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
        l.setenv('WAYLAND_DISPLAY', socket, true);
        l.setenv('GDK_BACKEND', 'wayland', true);
        apps.push(l.spawnv(['gjs', '-m', GLib.getenv('LEMNIS_WIN'), title, String(width), String(height)]));
        for (let i = 0; i < 60; i++) {
            await sleep(100);
            const found = state().windows.find(w => w.title === title);
            if (found)
                break;
        }
        return (await rested()).windows.find(w => w.title === title);
    };
    const find = title => state().windows.find(w => w.title === title);
    // A point of Lemnis's screen, on the screen of the Shell around it.
    const at = (x, y) => {
        const f = win.get_buffer_rect();
        return [f.x + x, f.y + y];
    };
    const onCanvas = (x, y) => {
        const {camera: c} = state();
        return at((x - c.x) * c.zoom, (y - c.y) * c.zoom);
    };
    const seat = global.stage.context.get_backend().get_default_seat();
    const keys = seat.create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
    const key = (sym, down) => keys.notify_keyval(GLib.get_monotonic_time(), sym,
        down ? Clutter.KeyState.PRESSED : Clutter.KeyState.RELEASED);
    const drag = async (from, to) => {
        mouse.move(...from);
        await sleep(150);
        mouse.down();
        await sleep(80);
        for (let i = 1; i <= 20; i++) {
            mouse.move(from[0] + (to[0] - from[0]) * i / 20, from[1] + (to[1] - from[1]) * i / 20);
            await sleep(16);
        }
        await sleep(200);
        mouse.up();
        await sleep(200);
    };
    const near = (a, b, by = 2) => Math.abs(a - b) <= by;
    const overlap = (a, b) => a.x < b.x + b.width && b.x < a.x + a.width &&
        a.y < b.y + b.height && b.y < a.y + a.height;

    const {screen} = state();
    say(`screen ${screen.width}x${screen.height}, socket ${socket}`);
    const a = await open('First', 600, 400);
    check(`the first opens in the middle of what the dock leaves (${a?.x},${a?.y})`,
        a && near(a.x + a.width / 2, screen.width / 2, 3) && near(a.y + a.height / 2, state().dock.top / 2, 3));
    const b = await open('Second', 900, 600);
    check('the second goes beside it, and is the one in use', b && !overlap(a, b) && b.focused);
    const c = await open('Third', 800, 700);
    check('the third too', c && !overlap(a, c) && !overlap(b, c));
    await shot('three');

    ask('show-all');
    let s = await rested();
    const seen = s.windows.every(w => (w.x - s.camera.x) * s.camera.zoom >= 0 &&
        (w.x + w.width - s.camera.x) * s.camera.zoom <= screen.width);
    check(`show-all shows them all (${s.camera.zoom.toFixed(2)})`, seen && s.camera.zoom < 1);
    await shot('all');

    // At that zoom: press in the first, then drag it by its title bar.
    let f = find('First');
    mouse.move(...onCanvas(f.x + f.width / 2, f.y + f.height / 2));
    await sleep(200);
    mouse.down();
    await sleep(60);
    mouse.up();
    await sleep(200);
    check('a press in a window focuses it, zoomed out too', find('First').focused);
    let from = onCanvas(f.x + f.width / 2, f.y + 20);
    let {zoom} = state().camera;
    await drag(from, [from[0] + 60, from[1] + 90]);
    let g = find('First');
    check(`its title bar moves it as far as the pointer goes (${g.x - f.x},${g.y - f.y})`,
        near(g.x - f.x, 60 / zoom) && near(g.y - f.y, 90 / zoom));

    // Resized at its left edge, the right one stays.
    f = find('First');
    from = onCanvas(f.x - 2, f.y + f.height / 2);
    await drag(from, [from[0] - 50, from[1]]);
    await sleep(300);
    g = find('First');
    check(`its left edge makes it wider (${f.width} → ${g.width})`, near(g.width - f.width, 50 / zoom));
    check('and the right one stays', near(g.x + g.width, f.x + f.width));

    // The empty canvas.
    const corner = at(12, 12);
    const before = state().camera;
    await drag(corner, [corner[0] + 300, corner[1] + 150]);
    s = await rested();
    check('a drag on the empty canvas moves the view', near((before.x - s.camera.x) * zoom, 300, 3) &&
        near((before.y - s.camera.y) * zoom, 150, 3));
    check('and leaves no window in use', !s.windows.some(w => w.focused));
    mouse.move(...at(20, 20));
    await sleep(150);
    for (let i = 0; i < 3; i++) {
        mouse.wheel(false);
        await sleep(60);
    }
    const closer = (await rested()).camera;
    check(`the wheel there zooms (${zoom.toFixed(2)} → ${closer.zoom.toFixed(2)})`, closer.zoom > zoom * 1.2);

    // Alt: the window key here.
    ask('show-all');
    await rested();
    f = find('Second');
    mouse.move(...onCanvas(f.x + f.width / 2, f.y + f.height / 2));
    await sleep(200);
    key(Clutter.KEY_Alt_L, true);
    await sleep(80);
    mouse.down();
    await sleep(60);
    mouse.up();
    await sleep(60);
    key(Clutter.KEY_Alt_L, false);
    s = await rested();
    f = s.windows.find(w => w.title === 'Second');
    check('Alt and a click go to the window, at 100%', s.camera.zoom === 1 && f.focused &&
        near(f.x + f.width / 2 - s.camera.x, screen.width / 2, 3));
    await shot('second');

    key(Clutter.KEY_Alt_L, true);
    await sleep(50);
    key(Clutter.KEY_q, true);
    await sleep(50);
    key(Clutter.KEY_q, false);
    key(Clutter.KEY_Alt_L, false);
    await sleep(800);
    s = state();
    check('Alt+Q closes it, and another is in use', s.windows.length === 2 && s.windows.some(w => w.focused));

    // A picture of it, in the home folder of the test; the Shell around has
    // the key for itself otherwise.
    const own = new Gio.Settings({schema_id: 'org.gnome.shell.keybindings'});
    for (const name of ['show-screenshot-ui', 'screenshot', 'screenshot-window'])
        own.set_strv(name, []);
    const folder = `${GLib.get_home_dir()}/Pictures/Screenshots`;
    check('the test has a home of its own', GLib.get_home_dir() !== `/home/${GLib.get_user_name()}`);
    await sleep(300);
    key(Clutter.KEY_Print, true);
    await sleep(50);
    key(Clutter.KEY_Print, false);
    let png = null;
    for (let i = 0; i < 30 && !png; i++) {
        await sleep(100);
        png = GLib.file_test(folder, GLib.FileTest.IS_DIR) && GLib.Dir.open(folder, 0).read_name();
    }
    await sleep(300);
    const image = png && GdkPixbuf.Pixbuf.new_from_file(`${folder}/${png}`);
    const dark = y => {
        const row = image.get_rowstride() * y, pixels = image.get_pixels();
        return Math.max(...pixels.slice(row + 30, row + 33)) < 60;
    };
    check('Print takes a picture, the dock at its bottom', image &&
        near(image.get_width(), screen.width, 1) && dark(image.get_height() - 20) && !dark(20),
    png);
    check('and Lemnis says so', state().notices.length === 1);

    for (const app of apps)
        app.force_exit();
    await sleep(600);
    check('apps that end leave nothing behind', state().windows.length === 0);
    ask('fly -4000 2500 1');
    const far = await rested();
    const d = await open('Fourth', 600, 400);
    check('on an empty canvas, the next opens in the middle again', d &&
        near(d.x + d.width / 2, far.camera.x + screen.width / 2, 3));
    check('a wrong question does no harm', !!ask('fly a b c').error && !!ask('what').error && !!state());
    apps.at(-1).force_exit();
    win.delete(global.get_current_time());
    await sleep(800);
    check('its window closed, it ends', proc.get_if_exited() && proc.get_exit_status() === 0);
};
