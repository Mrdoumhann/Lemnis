// Pictures for the extensions.gnome.org page, in a headless Shell with apps
// from a fresh home and pictures made for the test (LEMNIS_PICS). Not one of
// the scenarios: tools/headless/run.sh tools/headless/shots/ego.js
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

export default async ({sleep, ext, shot, spawn, mouse, say, settings, Main}) => {
    const lemnis = ext();
    const canvas = lemnis._canvas;
    const widgets = lemnis._widgets;
    mouse.move(1900, 1060);
    // Nothing of the computer it is made on: no disks, no meters, no network
    // names, no file manager (its side bar lists the disks).
    settings.set_boolean('dock-disks', false);
    settings.set_boolean('dock-perf', false);
    settings.set_string('dock-apps-icon', 'lemnis');
    // And of its apps only GNOME's own: the rest are hidden in the test's
    // own data folder.
    const KEEP = /^org\.gnome\.(Nautilus|TextEditor|Calculator|Settings|Shell\.Extensions|baobab|DiskUtility|FileRoller|Papers|Resources|tweaks|ColorProfileViewer|PowerStats|Meld)\.desktop$|^yelp\.desktop$/i;
    const hidden = GLib.build_filenamev([GLib.get_user_data_dir(), 'applications']);
    GLib.mkdir_with_parents(hidden, 0o700);
    for (const info of Gio.AppInfo.get_all()) {
        const id = info.get_id();
        if (id && !KEEP.test(id))
            GLib.file_set_contents(`${hidden}/${id}`, '[Desktop Entry]\nType=Application\nName=-\nHidden=true\n');
    }
    await sleep(1500);

    const seen = new Set();
    const app = async (argv, title) => {
        spawn(argv);
        for (let i = 0; i < 100; i++) {
            await sleep(200);
            const win = global.display.list_all_windows().find(w =>
                !seen.has(w) && title.test(w.get_title() ?? ''));
            if (win && canvas.entryFor(win)) {
                seen.add(win);
                return win;
            }
        }
        say(`no window for ${argv[0]}`);
        return null;
    };
    // Two texts, written into the test's own home.
    const write = (name, text) => {
        const path = GLib.build_filenamev([GLib.get_home_dir(), name]);
        GLib.file_set_contents(path, text);
        return path;
    };
    const chapter = write('Chapter 3.md', '# Chapter 3\n\nThe windows sat where they were left, side by ' +
        'side, on a desk that went on for ever. Nothing was hidden behind anything else; ' +
        'a turn of the wheel brought the whole of it into view.\n\nShe pulled the notes ' +
        'closer and began again.\n');
    const outline = write('Outline.md', '# Outline\n\n- Opening: the empty desk\n' +
        '- The map in the corner\n- Groups that keep work together\n- Ending: everything in view\n');
    const editor = await app(['gnome-text-editor', '--new-window', chapter], /Chapter 3/);
    const files = await app(['gnome-text-editor', '--new-window', outline], /Outline/);
    const calc = await app(['gnome-calculator'], /Calculator/);
    await sleep(1500);

    // Two of them in a group.
    lemnis._groups.addAround([editor, files].filter(Boolean).map(w => canvas.entryFor(w)));
    lemnis._groups._data[0].name = 'Writing';
    lemnis._groups._changed(true);

    // Widgets to the right of the windows.
    const bounds = [...canvas._entries.values()].map(e => canvas.worldRect(e));
    const right = Math.max(...bounds.map(r => r.x + r.width));
    const top = Math.min(...bounds.map(r => r.y));
    const place = (kind, x, y) => {
        const cam = canvas.camera;
        widgets.add(kind, (x - cam.x) * cam.zoom, (y - cam.y) * cam.zoom);
        return widgets._views.at(-1);
    };
    const note = place('note', right + 80, top);
    place('clock', right + 80, top + 300);
    const pics = GLib.getenv('LEMNIS_PICS');
    if (pics) {
        const images = place('images', right + 400, top);
        images.widget.mode = 'board';
        images.widget.folder = pics;
        images.content._openFolder();
    }
    widgets.update();
    await sleep(800);
    // A few lines in the note.
    note.content.edit();
    await sleep(300);
    note.content._text.set_text('Today\nFinish the draft\nCall back at 4\nTidy the canvas');
    await sleep(300);
    note.content._end();
    await sleep(500);

    // Everything in view.
    const all = [...canvas._entries.values()].map(e => canvas.worldRect(e));
    for (const v of widgets._views)
        all.push({x: v.widget.x, y: v.widget.y, width: v.widget.width ?? 300, height: v.widget.height ?? 300});
    const x0 = Math.min(...all.map(r => r.x)) - 60, y0 = Math.min(...all.map(r => r.y)) - 80;
    const x1 = Math.max(...all.map(r => r.x + r.width)) + 60, y1 = Math.max(...all.map(r => r.y + r.height)) + 60;
    const zoom = Math.min(1, 1580 / (x1 - x0), 1000 / (y1 - y0));
    canvas.setCamera({x: x0 - (1630 / zoom - (x1 - x0)) / 2, y: y0 - (1080 / zoom - (y1 - y0)) / 2, zoom});
    await sleep(2500);
    await shot('1-canvas');

    // Another theme and background.
    settings.set_string('theme', 'deep-sea');
    settings.set_string('art-palette', 'ocean');
    settings.set_string('background-animation', 'ridges');
    await sleep(3000);
    await shot('2-waves');

    settings.set_string('art-palette', 'theme');
    settings.set_string('theme', 'graphite');
    settings.set_string('background-animation', 'matrix');
    await sleep(3000);
    await shot('3-digital-rain');

    // The app menu.
    settings.set_string('theme', 'lemnis');
    settings.set_string('background-animation', 'silk');
    await sleep(2000);
    lemnis._launcher?.open();
    await sleep(2000);
    await shot('4-apps');
    lemnis._launcher?.close?.();
    await sleep(800);

    // Settings.
    lemnis.openPreferences();
    for (let i = 0; i < 80; i++) {
        await sleep(250);
        if (global.display.list_all_windows().some(w => /Lemnis/.test(w.get_title() ?? '')))
            break;
    }
    await sleep(1500);
    // At 100%, in the middle of the screen.
    const prefs = global.display.list_all_windows().find(w => /Lemnis/.test(w.get_title() ?? ''));
    if (prefs) {
        const r = canvas.worldRect(canvas.entryFor(prefs));
        say(`prefs ${r.width}x${r.height}`);
        canvas.setCamera({x: r.x + r.width / 2 - 815, y: r.y + r.height / 2 - 540, zoom: 1});
    }
    await sleep(2000);
    await shot('5-settings');
};
