// A tab pulled out of a browser's window becomes a window of its own in the
// middle of the drag, and Mutter shows it without 'map'. It is on the canvas
// as the others are: held where it was taken, zoomed out too, left where it is
// let go, and it moves with the view. Dropped on the tabs of another window it
// goes back in. Needs a browser of Chromium's kind; its profile is thrown away.
import GLib from 'gi://GLib';

const BROWSERS = ['/opt/brave-bin/brave', 'brave', 'chromium', 'google-chrome-stable'];

export default async ({say, check, sleep, ext, mouse, spawn, shot}) => {
    const browser = BROWSERS.map(b => GLib.find_program_in_path(b)).find(b => b);
    if (!browser) {
        say('skipped: no browser of Chromium’s kind here');
        return;
    }
    mouse.move(960, 540);
    await sleep(200);
    mouse.move(961, 541);
    await sleep(300);
    const lemnis = ext();
    const canvas = lemnis._canvas;
    const wins = () => global.display.list_all_windows();
    const page = name => `data:text/html,<title>${name}</title><h1>${name}</h1>`;
    const fly = async camera => {
        lemnis._motion.flyTo(camera);
        await sleep(1200);
    };
    const move = async (from, to, steps = 30) => {
        for (let i = 1; i <= steps; i++) {
            mouse.move(from[0] + (to[0] - from[0]) * i / steps, from[1] + (to[1] - from[1]) * i / steps);
            await sleep(25);
        }
    };

    await fly({x: 3000, y: 2000, zoom: 1});
    spawn([browser, '--ozone-platform=wayland', `--user-data-dir=${GLib.get_home_dir()}/browser`,
        '--no-first-run', '--no-default-browser-check', '--disable-sync',
        '--disable-background-networking', '--disable-component-update',
        '--password-store=basic', '--host-resolver-rules=MAP * ~NOTFOUND',
        page('One'), page('Two'), page('Three')]);
    for (let i = 0; i < 150 && !wins().length; i++)
        await sleep(100);
    await sleep(6000);
    const [first] = wins();

    for (const zoom of [1, 0.6]) {
        const at = `at ${zoom * 100}%`;
        await fly({x: 3000, y: 2000, zoom});
        const seen = canvas.screenRect(canvas.entryFor(first));
        // On the first tab.
        const tab = [seen.x + 150 * zoom, seen.y + 20 * zoom];
        mouse.move(tab[0] - 3, tab[1]);
        await sleep(200);
        mouse.move(...tab);
        await sleep(400);
        mouse.down();
        await sleep(200);
        const out = [tab[0] + 300, tab[1] + 450];
        await move(tab, out);
        await sleep(500);
        const torn = wins().find(w => w !== first);
        const entry = torn && canvas.entryFor(torn);
        check(`the tab is a window, on the canvas (${at})`, !!entry);
        if (!entry) {
            mouse.up();
            return;
        }
        const held = canvas.screenRect(entry);
        const grip = [(out[0] - held.x) / zoom, (out[1] - held.y) / zoom];
        check(`it is held by its tab (${at}: ${grip.map(Math.round)})`,
            grip[0] > 0 && grip[0] < 300 && grip[1] >= 0 && grip[1] < 60);
        check(`as big as the view shows windows (${at})`,
            Math.abs(entry.actor.scale_x - zoom) < 0.001);
        await shot(`held-${zoom * 100}`);
        mouse.up();
        await sleep(1500);
        const left = canvas.screenRect(entry);
        check(`it stays where it is let go (${at})`,
            Math.hypot(left.x - held.x, left.y - held.y) < 40);
        const place = canvas.worldRect(entry);
        await fly({...canvas.camera, x: canvas.camera.x + 400});
        const moved = canvas.screenRect(entry);
        check(`it moves with the view (${at})`,
            Math.abs(left.x - 400 * zoom - moved.x) < 2 &&
            Math.abs(entry.actor.x + entry.actor.translation_x -
                (moved.x - (torn.get_frame_rect().x - entry.actor.x) * zoom)) < 2);
        check(`and keeps its place on the canvas (${at})`, canvas.worldRect(entry).x === place.x);
        await fly({...canvas.camera, x: canvas.camera.x - 400});

        // Back among the first window's tabs.
        const now = canvas.screenRect(entry);
        const from = [now.x + 150 * zoom, now.y + 20 * zoom];
        mouse.move(from[0] - 3, from[1]);
        await sleep(200);
        mouse.move(...from);
        await sleep(300);
        mouse.down();
        await sleep(200);
        await move(from, [tab[0] + 40, tab[1]]);
        await sleep(600);
        mouse.up();
        await sleep(1500);
        check(`dropped on the first window's tabs, it goes back in (${at})`, wins().length === 1);
        check(`and nothing is left held (${at})`, !canvas._hold && !canvas.grabbed);
    }
};
