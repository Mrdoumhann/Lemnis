// The images widget's board reads sharp copies only of the pictures in view,
// within a budget; and does not open pictures too big for memory.
//   LEMNIS_PICS=<folder of pictures made for the test> (never your own)
import GLib from 'gi://GLib';

export default async ({check, sleep, ext, rss, say}) => {
    const pics = GLib.getenv('LEMNIS_PICS');
    if (!pics) {
        say('LEMNIS_PICS not set: skipped');
        return;
    }
    const widgets = ext()._widgets;
    widgets.add('images', 100, 100);
    await sleep(300);
    const view = widgets._views.find(v => v.widget.kind === 'images');
    const images = view.content;
    view.widget.mode = 'board';
    view.widget.folder = pics;
    images._openFolder();
    await sleep(6000);
    const board = images._boardView;
    check('the board shows the pictures', board?.items.size > 10, `${board?.items.size}`);
    const pixels = () => [...board.items.values()].reduce((sum, e) => sum + e.size ** 2, 0);
    const start = rss();
    say(`fitted: ${Math.round(start)} MB, sizes ${[...new Set([...board.items.values()].map(e => e.size))]}`);
    // Close on one picture.
    const name = [...board.items.keys()].find(n => n !== 'huge.png');
    const item = images._board.items[name];
    images._board.camera = {x: item.x, y: item.y, zoom: 400 / item.width * 3};
    images._applyCamera();
    await sleep(3000);
    const entry = board.items.get(name);
    const others = [...board.items.entries()].filter(([n]) => n !== name).map(([, e]) => e.size);
    check('the picture in view is read sharp', entry.size >= 1024, `${entry.size}`);
    check('the others stay small', others.every(s => s <= 256), `${Math.max(...others)}`);
    const close = rss();
    say(`close up: ${Math.round(close)} MB`);
    // Every picture big at once: the budget holds.
    for (const it of Object.values(images._board.items))
        it.width = 4000;
    images._fitBoard();
    await sleep(6000);
    check('all in view, within the budget', pixels() <= 64e6 * 1.6, `${Math.round(pixels() / 1e6)} MP`);
    images._board.camera = {x: item.x, y: item.y, zoom: 0.02};
    images._applyCamera();
    await sleep(3000);
    // Less than four times what is needed stays, so that a picture at the
    // edge of two sizes is not read again and again.
    check('zoomed out, copies are read smaller again',
        [...board.items.values()].every(e => e.size <= 512), `${Math.max(...[...board.items.values()].map(e => e.size))}`);
    const huge = board.items.get('huge.png');
    check('a picture too big to open is not opened', huge && !huge.picture.content, `${huge?.size}`);
    say(`end: ${Math.round(rss())} MB`);
};
