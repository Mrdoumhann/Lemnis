// A YouTube page that sends the widget's window elsewhere every time it loads:
// one browser tab, then it stops on a page of its own. Needs the network.
import GLib from 'gi://GLib';

export default async ({check, sleep, ext, out}) => {
    const widgets = ext()._widgets;
    GLib.setenv('LEMNIS_YT_OUTSIDE', '1', true);
    GLib.setenv('LEMNIS_YT_DEBUG', 'js:0', true);
    GLib.setenv('LEMNIS_YT_EVERY', 'setTimeout(() => { location.href = "https://example.com/"; }, 500)', true);
    const log = () => new TextDecoder().decode(GLib.file_get_contents(`${out}/../shell.log`)[1]);
    widgets.add('youtube', 200, 100);
    await sleep(60000);
    const tabs = log().match(/YTOUTSIDE/g)?.length ?? 0;
    const last = (log().match(/YTDBG \{"href":"[^"]*"/g) ?? []).at(-1);
    check('one browser tab, not one each time', tabs === 1, `${tabs}`);
    check('it stops on a page of its own', /about:blank/.test(last ?? ''), last);
    widgets._youtube?._onMessage({type: 'remove'});
    await sleep(3000);
};
