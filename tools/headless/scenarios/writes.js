// Settings changed many at once, or a slideshow going, do not make Lemnis do
// the same work many times over.
import GLib from 'gi://GLib';

export default async ({check, sleep, ext, settings, say}) => {
    const lemnis = ext();
    const dock = lemnis._dock._main.dock;
    let layouts = 0;
    const layout = dock._layout.bind(dock);
    dock._layout = () => {
        layouts++;
        layout();
    };
    const places = dock._parts.get('places')?.widget ?? dock._parts.get('shortcuts')?.widget;
    let rebuilt = 0;
    if (places) {
        const rebuild = places._rebuild.bind(places);
        // Made again for a new size; not for apps installed meanwhile.
        places._rebuild = () => {
            if (new Error().stack.includes('setSize'))
                rebuilt++;
            rebuild();
        };
    }
    say(`parts: ${[...dock._parts.keys()]}`);
    // Ten of the theme's colours, at once: a theme being chosen.
    const keys = ['base', 'text', 'accent', 'panel', 'popup', 'text-weak', 'on-accent',
        'series1', 'series2', 'series3'].map(k => `theme-custom-${k}`);
    settings.set_string('theme', 'custom');
    keys.forEach((key, i) => settings.set_string(key, `#${(0x102030 + i * 0x010101).toString(16)}`));
    await sleep(600);
    check('the dock is laid out once for them', layouts <= 2, `${layouts}`);
    rebuilt = 0;
    settings.set_string('theme-custom-series4', '#445566');
    await sleep(400);
    check('a colour the tiles do not use makes no tiles again', rebuilt === 0, `${rebuilt}`);

    // A slideshow, a slide a second, saves nothing as it goes.
    const pics = GLib.getenv('LEMNIS_PICS');
    if (!pics)
        return;
    const widgets = lemnis._widgets;
    widgets.add('images', 100, 100);
    await sleep(500);
    const view = widgets._views.find(v => v.widget.kind === 'images');
    Object.assign(view.widget, {mode: 'slides', folder: pics, interval: 1});
    view.content._openFolder();
    await sleep(1500);
    let saves = 0;
    const id = settings.connect('changed::widgets-data', () => saves++);
    const first = view.widget.index;
    await sleep(4500);
    settings.disconnect(id);
    check('the slides go on', view.widget.index !== first, `${first} → ${view.widget.index}`);
    check('without being saved each time', saves === 0, `${saves}`);
};
