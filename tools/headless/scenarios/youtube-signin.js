// Signing in to Google in the YouTube widget's window: Google's page opens,
// and a strip under the bar says where it is and that the connection is safe.
// Needs the network; signs nobody in.
import GLib from 'gi://GLib';

export default async ({check, sleep, ext, out, shot}) => {
    const widgets = ext()._widgets;
    GLib.setenv('LEMNIS_YT_OUTSIDE', '1', true);
    GLib.setenv('LEMNIS_YT_DEBUG', 'signin', true);
    const log = () => new TextDecoder().decode(GLib.file_get_contents(`${out}/../shell.log`)[1]);
    widgets.add('youtube', 200, 100);
    let where = null;
    for (let t = 0; t < 40000 && !where; t += 500) {
        await sleep(500);
        where = /YTWHERE (\S+) (\S+)/.exec(log());
    }
    await sleep(2000);
    await shot('signin');
    check('Google\'s page opens, said to be safe',
        where?.[1] === 'accounts.google.com' && where?.[2] === 'channel-secure-symbolic',
        where?.[0]);
    check('nothing was sent away while signing in', !log().includes('YTOUTSIDE'));
    widgets._youtube?._onMessage({type: 'remove'});
    await sleep(3000);
};
