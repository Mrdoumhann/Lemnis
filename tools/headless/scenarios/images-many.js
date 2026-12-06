// A board of many pictures still reads the one zoomed into sharp.
//   LEMNIS_MANY=<folder of 1500 pictures of 320×240 and a big one, zz-big.jpg,
//   made for the test> (never your own)
import GLib from 'gi://GLib';

export default async ({check, sleep, ext, say}) => {
    const many = GLib.getenv('LEMNIS_MANY');
    if (!many) {
        say('LEMNIS_MANY not set: skipped');
        return;
    }
    const widgets = ext()._widgets;
    widgets.add('images', 100, 100);
    await sleep(300);
    const view = widgets._views.find(v => v.widget.kind === 'images');
    const images = view.content;
    Object.assign(view.widget, {mode: 'board', folder: many});
    images._openFolder();
    for (let t = 0; t < 30000 && (images._boardView?.items.size ?? 0) < 1501; t += 500)
        await sleep(500);
    const board = images._boardView;
    check('all are on the board', board?.items.size === 1501, `${board?.items.size}`);
    await sleep(8000);
    const item = images._board.items['zz-big.jpg'];
    images._board.camera = {x: item.x, y: item.y, zoom: 400 / item.width * 3};
    images._applyCamera();
    let entry;
    for (let t = 0; t < 20000; t += 500) {
        await sleep(500);
        entry = board.items.get('zz-big.jpg');
        if (entry.size >= 1024)
            break;
    }
    check('the one zoomed into is read sharp', entry.size >= 1024, `${entry.size}`);
};
