// Which new windows are pop-ups: they belong to another window and are shown in
// the middle of it.
import Meta from 'gi://Meta';

const DIALOG_TYPES = [Meta.WindowType.DIALOG, Meta.WindowType.MODAL_DIALOG];

// The file chooser an app asks the desktop for, when the app does not say which
// of its windows asked. GNOME's comes from the Files app, but unlike a Files
// window it is not one of the app's numbered windows.
function isPortalDialog(win) {
    const wmClass = win.get_wm_class() ?? '';
    return wmClass.startsWith('xdg-desktop-portal') ||
        (wmClass === 'org.gnome.Nautilus' &&
            win.get_gtk_application_id() === 'org.gnome.Nautilus' &&
            !win.get_gtk_window_object_path());
}

export function isPopup(win) {
    const type = win.get_window_type();
    if (win.get_transient_for())
        return type === Meta.WindowType.NORMAL || DIALOG_TYPES.includes(type);
    return DIALOG_TYPES.includes(type) || isPortalDialog(win);
}
