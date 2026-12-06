// Run by the dock: asks for a folder and prints its URI.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Gtk from 'gi://Gtk?version=4.0';
import System from 'system';

Gtk.init();
const loop = new GLib.MainLoop(null, false);
let status = 1;
const dialog = new Gtk.FileDialog({
    title: 'Choose a folder for the dock', accept_label: 'Add',
    initial_folder: Gio.File.new_for_path(GLib.get_home_dir()),
});
dialog.select_folder(null, null, (_dialog, result) => {
    try {
        print(dialog.select_folder_finish(result).get_uri());
        status = 0;
    } catch {
        // Closed without choosing.
    }
    loop.quit();
});
loop.run();
System.exit(status);
