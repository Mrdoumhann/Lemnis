// Lists in widgets (the notes, the clipboard) show no scrollbar: the wheel
// scrolls them, and the canvas is not zoomed meanwhile.
export default async ({check, sleep, ext, mouse}) => {
    mouse.move(960, 540);
    await sleep(200);
    mouse.move(961, 541);
    await sleep(300);
    const lemnis = ext();
    const widgets = lemnis._widgets;
    for (let i = 0; i < 50 && !widgets._notes.ready; i++)
        await sleep(100);
    for (let i = 0; i < 12; i++)
        await widgets._notes.add({text: `Scroll note ${i}\nsecond line\nthird line`});
    widgets.add('notes', 960, 540);
    await sleep(1000);
    const view = widgets._views.find(v => v.widget.kind === 'notes');
    const scroll = view.content._scroll;
    check('the list shows no scrollbar', !scroll.vscrollbar_visible);
    check('there is more than fits', scroll.gnomeCanvasScrolls());
    const [x, y] = scroll.get_transformed_position();
    const [w, h] = scroll.get_transformed_size();
    mouse.move(x + w / 2, y + h / 2);
    await sleep(300);
    const zoom = lemnis._canvas.camera.zoom;
    const before = scroll.vadjustment.value;
    for (let i = 0; i < 3; i++) {
        mouse.wheel();
        await sleep(150);
    }
    await sleep(400);
    check(`the wheel scrolls it (${before} → ${scroll.vadjustment.value})`, scroll.vadjustment.value > before);
    check('and does not zoom the canvas', lemnis._canvas.camera.zoom === zoom);
};
