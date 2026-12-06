// Asks for a folder and prints its path; prints nothing if none was chosen.
// GNOME Shell has no file chooser of its own, so the images widget runs this.
// Run: gjs -m chooseFolder.js [title] [folder to start in]
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Gtk from 'gi://Gtk?version=4.0';

const [title = 'Choose a folder', start = ''] = ARGV;
const app = new Gtk.Application({
    application_id: 'io.github.mrdoumhann.Lemnis.ChooseFolder',
    flags: Gio.ApplicationFlags.NON_UNIQUE,
});
app.connect('activate', () => {
    // Something for the dialog to belong to while it is open.
    app.hold();
    const dialog = new Gtk.FileDialog({title, modal: true});
    if (start && GLib.file_test(start, GLib.FileTest.IS_DIR))
        dialog.initial_folder = Gio.File.new_for_path(start);
    dialog.select_folder(null, null, (_d, result) => {
        try {
            const folder = dialog.select_folder_finish(result);
            const path = folder?.get_path();
            if (path)
                print(path);
        } catch {
            // Cancelled.
        }
        app.release();
    });
});
app.run([]);
