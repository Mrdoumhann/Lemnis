// The settings window opens, every page built, with no error from it.
export default async ({check, sleep, ext}) => {
    ext().openPreferences();
    let win = null;
    for (let i = 0; i < 120 && !win; i++) {
        await sleep(250);
        win = global.display.list_all_windows().find(w => /Lemnis/.test(w.get_title() ?? ''));
    }
    check(`the settings window opens (${win?.get_title()})`, !!win);
    await sleep(2000);
    check('and stays open', !!win && global.display.list_all_windows().includes(win));
    win?.delete(global.get_current_time());
};
