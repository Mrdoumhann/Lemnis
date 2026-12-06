// The YouTube widget's window stays on YouTube's own pages: a page that goes
// elsewhere by itself is stopped, and sent to the browser (here only said).
// Its sign-in is in folders nobody else can read. Closed, the widget goes and
// the sign-in stays; signed out, the sign-in goes. Needs the network.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

export default async ({check, sleep, ext, out}) => {
    const widgets = ext()._widgets;
    GLib.setenv('LEMNIS_YT_OUTSIDE', '1', true);
    GLib.setenv('LEMNIS_YT_JSFILE', `${out}/../js`, true);
    // Once YouTube is up, the window is sent to another site by a script.
    GLib.setenv('LEMNIS_YT_DEBUG', 'js:location.href = "https://example.com/"', true);
    const log = () => new TextDecoder().decode(GLib.file_get_contents(`${out}/../shell.log`)[1]);
    const until = async (test, ms = 30000) => {
        for (let t = 0; t < ms && !test(); t += 500)
            await sleep(500);
        return test();
    };
    widgets.add('youtube', 200, 200);
    check('its window opens', await until(() => !!widgets._youtube?._win));
    check('a page sending it elsewhere goes to the browser instead',
        await until(() => log().includes('YTOUTSIDE https://example.com/')));
    await sleep(2000);
    const pages = log().match(/YTDBG \{"href":"[^"]*"/g) ?? [];
    check('and it stays on YouTube', pages.length > 0 && !pages.at(-1).includes('example.com'),
        pages.at(-1));
    const mode = path => Gio.File.new_for_path(path).query_info('unix::mode',
        Gio.FileQueryInfoFlags.NONE, null).get_attribute_uint32('unix::mode') & 0o777;
    const data = GLib.build_filenamev([GLib.get_user_data_dir(), 'gnome-canvas', 'youtube']);
    check('its sign-in is readable by nobody else', mode(data) === 0o700 &&
        mode(GLib.path_get_dirname(data)) === 0o700, mode(data).toString(8));
    // Signed in, as the cookie YouTube sets for that says.
    const jsFile = `${out}/../js`;
    GLib.file_set_contents(jsFile, '!signin');
    check('signed in, it says so', await until(() => log().includes('YTSIGNED true')));
    GLib.file_set_contents(jsFile, '!signout');
    check('signed out, it says so', await until(() => log().lastIndexOf('YTSIGNED false') > log().indexOf('YTSIGNED true')));
    GLib.file_set_contents(jsFile, '!signin');
    await until(() => log().split('YTSIGNED true').length > 2);
    // Closed as any window is.
    const process = widgets._youtube._process;
    widgets._youtube._win.delete(global.get_current_time());
    check('closed, its window goes', await until(() => !widgets._youtube, 10000));
    check('and the widget', !widgets._data.some(w => w.kind === 'youtube'));
    await sleep(3000);
    check('it is not started again', !widgets._youtube && process.get_identifier() === null);
    check('its sign-in is kept', GLib.file_test(data, GLib.FileTest.EXISTS));
    widgets.add('youtube', 200, 200);
    check('added again, it is still signed in', await until(() => log().split('YTSIGNED true').length > 3));
    widgets.closeYouTube();
    await sleep(2000);
};
