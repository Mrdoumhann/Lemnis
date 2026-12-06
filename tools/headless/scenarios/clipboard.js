// The clipboard widget keeps what is copied, reads no more than it may keep,
// and what it kept goes when it is removed.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import St from 'gi://St';

export default async ({check, sleep, ext, settings}) => {
    const widgets = ext()._widgets;
    const folder = GLib.build_filenamev([GLib.get_user_data_dir(), 'gnome-canvas', 'clipboard']);
    widgets.add('clipboard', 300, 200);
    await sleep(800);
    const view = widgets._views.find(v => v.widget.kind === 'clipboard');
    const clip = view.content;
    const copy = async text => {
        St.Clipboard.get_default().set_text(St.ClipboardType.CLIPBOARD, text);
        await sleep(1500);
    };
    await copy('hello there');
    check('a copied text is kept', clip._list.some(e => e.text === 'hello there'));
    await copy('x'.repeat(450000));
    check('a very big one is not', !clip._list.some(e => e.text?.length === 450000));
    // Mutter stops at the size asked for.
    const out = Gio.MemoryOutputStream.new_resizable();
    const size = await new Promise(done => global.display.get_selection().transfer_async(
        Meta.SelectionType.SELECTION_CLIPBOARD, 'text/plain;charset=utf-8', 11, out, null,
        (s, r) => {
            s.transfer_finish(r);
            out.close(null);
            done(out.get_data_size());
        }));
    check('only so much is read of it', size === 11, `${size} bytes`);
    await sleep(2500);
    check('it keeps its list on disk', GLib.file_test(`${folder}/history.json`, GLib.FileTest.EXISTS));
    // A setting that cannot be read erases nothing.
    settings.set_string('widgets-data', '[not json');
    await sleep(1000);
    check('a broken setting erases nothing', GLib.file_test(folder, GLib.FileTest.EXISTS) &&
        widgets._views.some(v => v.widget.kind === 'clipboard'));
    // Taken out of the settings from outside.
    settings.set_string('widgets-data', '[]');
    for (let t = 0; t < 3000 && GLib.file_test(folder, GLib.FileTest.EXISTS); t += 200)
        await sleep(200);
    check('removed from the settings, what it kept is gone', !GLib.file_test(folder, GLib.FileTest.EXISTS));
};
