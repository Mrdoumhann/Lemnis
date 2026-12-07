// Runs one scenario in a headless GNOME Shell started by tools/headless/run.sh,
// then ends the Shell. A scenario is a module whose default export is an async
// function given the tools below; it says how things went with check().
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const sleep = ms => new Promise(done => GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => {
    done();
    return GLib.SOURCE_REMOVE;
}));

const UUID = 'lemnis@mrdoumhann.github.io';

export default class Test {
    enable() {
        if (this._started)
            return;
        this._started = true;
        this._run().then(() => console.log('SCENARIO DONE'))
            .catch(e => console.error(`SCENARIO FAILED: ${e}\n${e.stack}`))
            .finally(() => global.context.terminate());
    }

    async _run() {
        const out = GLib.getenv('LEMNIS_OUT');
        await sleep(3000);
        Main.overview.hide();
        await sleep(800);
        const seat = global.stage.context.get_backend().get_default_seat();
        const pointer = seat.create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
        const now = () => GLib.get_monotonic_time();
        const mouse = {
            move: (x, y) => pointer.notify_absolute_motion(now(), x, y),
            down: () => pointer.notify_button(now(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED),
            up: () => pointer.notify_button(now(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED),
            wheel: (down = true) => pointer.notify_discrete_scroll(now(),
                down ? Clutter.ScrollDirection.DOWN : Clutter.ScrollDirection.UP, Clutter.ScrollSource.WHEEL),
            // A click reaches a client window only after the pointer moved a little.
            click: async (x, y) => {
                mouse.move(x - 4, y - 3);
                await sleep(150);
                mouse.move(x, y);
                await sleep(250);
                mouse.down();
                await sleep(60);
                mouse.up();
            },
        };
        const shot = name => new Promise((done, fail) => {
            const stream = Gio.File.new_for_path(`${out}/${name}.png`).replace(null, false, 0, null);
            new Shell.Screenshot().screenshot(false, stream, (s, result) => {
                try {
                    s.screenshot_finish(result);
                    stream.close(null);
                    done();
                } catch (e) {
                    fail(e);
                }
            });
        });
        const spawn = argv => Gio.Subprocess.new(argv, Gio.SubprocessFlags.NONE);
        const say = text => console.log(`SAY: ${text}`);
        const check = (name, ok, detail = '') =>
            console.log(`${ok ? 'PASS' : 'FAIL'}: ${name}${detail ? ` (${detail})` : ''}`);
        // How much memory the Shell holds, in MB.
        const rss = () => {
            const text = new TextDecoder().decode(GLib.file_get_contents('/proc/self/status')[1]);
            return Number(/VmRSS:\s+(\d+)/.exec(text)[1]) / 1024;
        };
        const manager = Main.extensionManager;
        const ext = () => manager.lookup(UUID).stateObj;
        // The extension off and on again, as GNOME does it.
        const disable = async () => {
            manager.disableExtension(UUID);
            await sleep(500);
        };
        const enable = async () => {
            manager.enableExtension(UUID);
            await sleep(1500);
        };
        // A plain window with a title, from win.js.
        const window = async (title, width = 800, height = 500) => {
            spawn(['gjs', '-m', GLib.getenv('LEMNIS_WIN'), title, String(width), String(height)]);
            for (let i = 0; i < 60; i++) {
                await sleep(100);
                const win = global.display.list_all_windows().find(w => w.get_title() === title);
                if (win)
                    return win;
            }
            throw new Error(`no window ${title}`);
        };
        const {default: scenario} = await import(`file://${GLib.getenv('LEMNIS_SCENARIO')}`);
        await scenario({say, check, sleep, shot, Main, ext, mouse, spawn, rss, disable, enable,
            window, settings: ext().getSettings(), out, root: GLib.getenv('LEMNIS_ROOT')});
    }

    disable() {}
}
