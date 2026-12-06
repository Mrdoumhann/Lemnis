// GNOME's overview shows a still of the canvas's background, not GNOME's
// wallpaper; with Lemnis off, GNOME's wallpaper is back.
export default async ({check, sleep, ext, window, shot, Main, settings, disable, enable}) => {
    settings.set_boolean('dock', false);
    await window('Backdrop A', 900, 600);
    await sleep(1500);
    await shot('desktop');
    const wall = () => [...new Set(Main.layoutManager._bgManagers.map(m => m._backgroundSource))]
        .flatMap(s => Object.values(s._backgrounds));
    const before = wall()[0];
    Main.overview.show();
    await sleep(1500);
    check('the overview is open', Main.overview.visible);
    check('GNOME\'s wallpaper is ours now', ext()._backdrop._changed.has(before));
    await shot('overview');
    Main.overview.hide();
    await sleep(1200);
    check('windows are back after', global.window_group.visible);
    await disable();
    await sleep(1800);
    check('off: GNOME loads its own again', !wall().includes(before));
    Main.overview.show();
    await sleep(1500);
    await shot('overview-off');
    Main.overview.hide();
    await sleep(800);
    await enable();
};
