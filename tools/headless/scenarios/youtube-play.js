// A video plays in the YouTube widget, and a link in its description (through
// YouTube's redirect) opens in the browser while the video goes on. Needs the
// network.
import GLib from 'gi://GLib';

const VIDEO = 'https://www.youtube.com/watch?v=jNQXAC9IVRw';

export default async ({check, sleep, ext, out}) => {
    const widgets = ext()._widgets;
    GLib.setenv('LEMNIS_YT_OUTSIDE', '1', true);
    GLib.setenv('LEMNIS_YT_DEBUG', VIDEO, true);
    const file = `${out}/../js`;
    GLib.setenv('LEMNIS_YT_JSFILE', file, true);
    const log = () => new TextDecoder().decode(GLib.file_get_contents(`${out}/../shell.log`)[1]);
    const states = () => (log().match(/YTDBG (\{.*\})/g) ?? []).map(l => {
        try {
            return JSON.parse(l.slice(6));
        } catch {
            return {};
        }
    });
    const ratios = [];
    widgets.add('youtube', 200, 100);
    for (let t = 0; t < 30000 && !widgets._youtube; t += 500)
        await sleep(500);
    const onMessage = widgets._youtube._onMessage.bind(widgets._youtube);
    widgets._youtube._onMessage = m => {
        if (m?.type === 'ratio')
            ratios.push(m.ratio);
        onMessage(m);
    };
    const playing = () => states().filter(s => s.href?.includes('watch?v=') && s.h > 0);
    for (let t = 0; t < 60000 && playing().length < 3; t += 1000)
        await sleep(1000);
    const seen = playing();
    check('the video plays', seen.length >= 3 && seen.at(-1).t > seen[0].t,
        JSON.stringify(seen.at(-1)));
    check('its size reaches the Shell', ratios.some(r => r > 0), ratios.join(','));
    const before = seen.at(-1)?.t ?? 0;
    const loads = (log().match(/YTDBG/g) ?? []).length;
    // A description's link, as YouTube opens it.
    GLib.file_set_contents(file, 'location.href = "https://www.youtube.com/redirect?event=video_description&q=https%3A%2F%2Fexample.com%2F"');
    await sleep(6000);
    check('a description\'s link opens in the browser', log().includes('YTOUTSIDE https://example.com/'));
    const after = states().at(-1);
    check('and the video goes on', after?.href?.includes('watch?v=jNQXAC9IVRw') && after.t > before,
        `${before} → ${JSON.stringify(after)} (${loads})`);
    widgets._youtube?._onMessage({type: 'remove'});
    await sleep(3000);
};
