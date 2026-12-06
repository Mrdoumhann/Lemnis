// Open a folder or place with the app GNOME has for it, always in a window of
// its own.
import Gio from 'gi://Gio';

import {showToast} from '../toast.js';

const FILES = 'org.gnome.Nautilus.desktop';

// expectWindow(appId) is told which app is about to show a window.
export function openUri(uri, expectWindow) {
    const failed = e => showToast(`Could not open: ${e.message}`);
    const context = global.create_app_launch_context(0, -1);
    const app = Gio.AppInfo.get_default_for_type('inode/directory', false)?.get_id();
    if (app)
        expectWindow(app);
    // Asked the usual way, Files reuses a window it has open.
    if (app === FILES) {
        try {
            Gio.AppInfo.create_from_commandline('nautilus --new-window %U', 'Files',
                Gio.AppInfoCreateFlags.SUPPORTS_URIS).launch_uris([uri], context);
        } catch (e) {
            failed(e);
        }
        return;
    }
    Gio.AppInfo.launch_default_for_uri_async(uri, context, null, (_source, result) => {
        try {
            Gio.AppInfo.launch_default_for_uri_finish(result);
        } catch (e) {
            failed(e);
        }
    });
}
