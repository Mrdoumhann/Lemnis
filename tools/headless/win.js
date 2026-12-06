// A plain GTK window with a given title and size: gjs win.js TITLE W H
import Gtk from 'gi://Gtk?version=4.0';
const [title, w, h] = ARGV;
const app = new Gtk.Application({application_id: `test.win${title.replace(/\W/g, '')}`});
app.connect('activate', () => {
    const win = new Gtk.ApplicationWindow({application: app, title,
        default_width: Number(w), default_height: Number(h)});
    win.set_child(new Gtk.Label({label: title}));
    win.present();
});
app.run([]);
