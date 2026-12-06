// The YouTube widget starts again when its window dies; closed, it is gone,
// and its sign-in stays for the next one.
import GLib from 'gi://GLib';

export default async ({check, sleep, ext}) => {
    const widgets = ext()._widgets;
    const data = GLib.build_filenamev([GLib.get_user_data_dir(), 'gnome-canvas', 'youtube']);
    const exists = () => GLib.file_test(data, GLib.FileTest.EXISTS);
    const until = async (test, ms = 15000) => {
        for (let t = 0; t < ms && !test(); t += 200)
            await sleep(200);
        return test();
    };
    widgets.add('youtube', 200, 200);
    check('its window opens', await until(() => !!widgets._youtube?._win));
    check('it keeps its data', await until(exists));
    const first = widgets._youtube._process;
    first.force_exit();
    check('it starts again when killed',
        await until(() => widgets._youtube?._process && widgets._youtube._process !== first));
    check('its window comes back', await until(() => !!widgets._youtube?._win));
    widgets._youtube._send({type: 'noop-1'});
    widgets._youtube._send({type: 'noop-2'});
    widgets._youtube._send({type: 'noop-3'});
    check('lines go out one at a time', widgets._youtube._queue.length === 2);
    await sleep(300);
    check('and all of them', widgets._youtube._queue.length === 0);
    widgets.closeYouTube();
    check('it is gone from the list', !widgets._data.some(w => w.kind === 'youtube'));
    check('its data stays', exists());
    check('another can come', widgets.canAdd('youtube'));
    await sleep(1000);
    check('no window left', !global.display.list_all_windows().some(w => w.get_title() === 'YouTube'));
};
