// Lemnis's dock takes GNOME's top bar in: its system buttons go to the dock's
// card, one can be hidden. Switched off, there is no dock and the bar is
// GNOME's again, with its buttons, and so is the Super key; on again, the
// dock is back, and the Super key opens Lemnis's app menu.
export default async ({check, sleep, ext, settings, Main}) => {
    settings.set_boolean('dock', true);
    await sleep(1500);
    const dock = ext()._dock._main.dock;
    check('the top bar is hidden', !Main.panel.visible);
    check('its buttons are in the dock', dock._borrowed.length > 0, `${dock._borrowed.length}`);
    check('and the card is shown', dock._tray.visible);
    const role = dock._roleOf(dock._borrowed[0]);
    settings.set_strv('dock-buttons-hidden', [role]);
    await sleep(500);
    check(`one (${role}) can be hidden`, !dock._borrowed[0].visible);
    settings.set_strv('dock-buttons-hidden', []);
    const before = global.display.get_workspace_manager().get_active_workspace()
        .get_work_area_for_monitor(Main.layoutManager.primaryIndex);
    settings.set_boolean('dock', false);
    await sleep(1500);
    check('no dock', !ext()._dock);
    check('the top bar is back', Main.panel.visible);
    check('with its buttons', Main.panel._rightBox.get_n_children() > 0);
    const after = global.display.get_workspace_manager().get_active_workspace()
        .get_work_area_for_monitor(Main.layoutManager.primaryIndex);
    check('no app menu of ours', !ext()._launcher && !ext()._superKey);
    global.display.emit('overlay-key');
    await sleep(800);
    check('Super opens GNOME\'s overview', Main.overview.visible);
    Main.overview.hide();
    await sleep(800);
    check(`the dock's room is given back (${before.width} -> ${after.width})`, after.width > before.width);
    settings.set_boolean('dock', true);
    await sleep(1500);
    check('on again: a dock', !!ext()._dock?._main.dock);
    check('and the bar in it', !Main.panel.visible);
    check('the app menu is ours again', !!ext()._launcher && !!ext()._superKey);
    global.display.emit('overlay-key');
    await sleep(800);
    check('Super opens it, not the overview', !Main.overview.visible && ext()._launcher.isOpen);
    ext()._launcher.close();
};
