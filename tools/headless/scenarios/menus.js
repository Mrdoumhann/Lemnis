// The canvas menu and the menu for chosen windows open and do what they say;
// "Add widget" opens its own menu to the side; of GNOME's own, Settings stays.
import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';

import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

export default async ({check, sleep, ext, window, mouse, shot, root}) => {
    const lemnis = ext();
    // The pointer away from the corners.
    mouse.move(960, 540);
    await sleep(300);
    const desktop = lemnis._desktop;
    const menu = desktop._menu;
    menu.open();
    await sleep(400);
    check('the canvas menu opens', menu.isOpen);
    const labels = menu._getMenuItems().map(i => i.label?.text ?? i.actor?.label_actor?.text)
        .filter(Boolean);
    check('with its entries', labels.includes('Add widget') && labels.includes('Lemnis settings'),
        labels.join(', '));
    check('of GNOME\'s own only Settings, first', labels[0] === 'Settings' &&
        !labels.includes('Display Settings') && !labels.some(l => l.startsWith('Change Background')),
        labels.join(', '));
    check('no Show all: Reveal windows does it', !labels.includes('Show all'));
    check('no Resize every window, no New group here', !labels.includes('Resize every window') &&
        !labels.includes('New group here'), labels.join(', '));
    check('nothing set apart above Settings',
        !(menu._getMenuItems()[0] instanceof PopupMenu.PopupSeparatorMenuItem));
    const widgets = menu._getMenuItems().find(i => i.label?.text === 'Add widget');
    const sub = widgets.menu._getMenuItems().map(i => [i.label.text, i.visible]);
    // Only the copy from GitHub has the YouTube widget.
    const here = GLib.file_test(`${root}/apps/youtube.js`, GLib.FileTest.EXISTS);
    const youtube = widgets.menu._getMenuItems().find(i => i.label.text === 'YouTube');
    check(`YouTube offered only where it is (${here ? 'GitHub' : 'extensions.gnome.org'} copy)`,
        youtube.visible === here && lemnis._widgets.canAdd('youtube') === here);
    check('no separate entry to remove YouTube: its own × does',
        !sub.some(([t]) => /YouTube widget/.test(t)), JSON.stringify(sub.slice(-2)));
    // Hovered, it opens to its side; the pointer goes over, and a click on
    // one of its items does it and closes the menu.
    const centre = actor => {
        const [x, y] = actor.get_transformed_position();
        const [w, h] = actor.get_transformed_size();
        return [x + w / 2, y + h / 2];
    };
    mouse.move(...centre(widgets));
    await sleep(400);
    check('"Add widget" opens to the side', widgets.isOpen);
    const [mx] = menu.box.get_transformed_position();
    const [mw] = menu.box.get_transformed_size();
    const [sx] = widgets._side.get_transformed_position();
    check('to the right of the menu, not inside it', sx >= mx + mw - 10, `${sx} ${mx + mw}`);
    await shot('cascade');
    const noteItem = widgets.menu._getMenuItems().find(i => i.label.text === 'Notes');
    const [nx, ny] = centre(noteItem);
    // Along the item, then over to the side.
    mouse.move(sx - 2, ny);
    await sleep(100);
    mouse.move(nx, ny);
    await sleep(300);
    const under = global.stage.get_actor_at_pos(Clutter.PickMode.REACTIVE, nx, ny);
    check('its items are under the pointer', noteItem.contains(under), `${under}`);
    check('and it stays open', widgets.isOpen);
    const count = lemnis._widgets._views.length;
    await mouse.click(nx, ny);
    await sleep(600);
    check('a click on one does it', lemnis._widgets._views.length === count + 1,
        `${count} -> ${lemnis._widgets._views.length}`);
    check('and closes the menu', !menu.isOpen && !widgets.isOpen);
    lemnis._widgets._views.at(-1).content.destroy?.();

    menu.open();
    await sleep(400);
    const other = menu._getMenuItems().find(i => i.label?.text === 'Reveal windows');
    mouse.move(...centre(widgets));
    await sleep(400);
    mouse.move(...centre(other));
    await sleep(600);
    check('it closes when another item is hovered', !widgets.isOpen);
    menu.close();
    await sleep(300);
    const a = await window('Chosen A', 500, 300);
    const b = await window('Chosen B', 500, 300);
    await sleep(800);
    // Both chosen with a rectangle around them.
    const ra = lemnis._canvas.screenRect(lemnis._canvas.entryFor(a));
    const rb = lemnis._canvas.screenRect(lemnis._canvas.entryFor(b));
    lemnis._selection.stretch(Math.min(ra.x, rb.x) - 5, Math.min(ra.y, rb.y) - 5,
        Math.max(ra.x + ra.width, rb.x + rb.width) + 5, Math.max(ra.y + ra.height, rb.y + rb.height) + 5);
    lemnis._selection.finish();
    desktop.openSelectionMenu(400, 300);
    await sleep(400);
    check('the menu for chosen windows opens', desktop._selectionMenu.isOpen);
    desktop._selectionMenu.close();
    // A corner's action, from the menus' file.
    const before = lemnis._settings.get_boolean('minimap');
    lemnis._cornerAction('minimap');
    await sleep(200);
    check('corner actions act', lemnis._settings.get_boolean('minimap') !== before);
    lemnis._cornerAction('minimap');
};
