// Turning Lemnis off puts everything back, even when one part fails to go.
import Gio from 'gi://Gio';

export default async ({Main, check, sleep, ext, window, disable, enable, settings}) => {
    const mutter = new Gio.Settings({schema_id: 'org.gnome.mutter'});
    const prefs = new Gio.Settings({schema_id: 'org.gnome.desktop.wm.preferences'});
    // Lemnis is on already: what it keeps is what the user had (here GNOME's
    // default).
    const before = {modifier: prefs.get_string('mouse-button-modifier')};
    const untouched = () => mutter.get_user_value('edge-tiling') === null;
    const win = await window('Shut', 700, 400);
    const pinned = await window('Pinned', 400, 300);
    await sleep(800);
    const actor = win.get_compositor_private();
    let lemnis = ext();
    const pin = lemnis._canvas.entryFor(pinned);
    lemnis._canvas.pin(pin);
    await sleep(300);
    check('a window is pinned', lemnis._canvas.userPinnedWindows().length === 1);
    lemnis._toggleWidgets();
    await sleep(300);
    check('hiding widgets minimises the pinned window', pinned.minimized);
    lemnis._canvas.setCamera({x: 500, y: 200, zoom: 0.4});
    await sleep(400);
    check('the camera changes the window', actor.scale_x !== 1);
    // One part fails on the way out.
    lemnis._dock && (lemnis._dock.destroy = () => {
        throw new Error('test: the dock fails');
    });
    lemnis._groups && (lemnis._groups.destroy = () => {
        throw new Error('test: the groups fail');
    });
    await disable();
    check('the window is back at its size', actor.scale_x === 1 && actor.scale_y === 1,
        `scale ${actor.scale_x}`);
    check('and in its place', actor.translation_x === 0 && actor.translation_y === 0,
        `${actor.translation_x},${actor.translation_y}`);
    check('the hidden pinned window is back', !pinned.minimized);
    check('edge tiling as it was', untouched());
    check('the window modifier as it was',
        prefs.get_string('mouse-button-modifier') === before.modifier);
    check('nothing saved left over', settings.get_string('saved-edge-tiling') === '');
    await enable();
    lemnis = ext();
    check('on again', !!lemnis._canvas?.entryFor(win));
    await disable();
    await enable();
    check('and once more', !!ext()._canvas?.entryFor(win));
    // A start that fails half way leaves nothing behind.
    const proto = Object.getPrototypeOf(ext());
    const original = proto._startExtras;
    await disable();
    proto._startExtras = function () {
        throw new Error('test: the start fails');
    };
    await enable();
    proto._startExtras = original;
    check('a failed start puts the settings back',
        untouched() &&
        settings.get_string('saved-edge-tiling') === '');
    check('and the windows', actor.scale_x === 1 && actor.translation_x === 0);
    const {state} = Main.extensionManager.lookup('lemnis@mrdoumhann.github.io');
    check('GNOME marks it failed', state === 3 || state === 4, `state ${state}`);
};
