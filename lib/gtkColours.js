// Writes the theme's colours where GTK reads the user's own, and takes them out
// again. Only the settings window does this. These files are outside the
// extension and stay if it is removed: switch the colours off first.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {gtkCss, OURS, withImport, withoutImport} from './gtkCss.js';

const FOLDERS = ['gtk-3.0', 'gtk-4.0'];

const file = (folder, name) => Gio.File.new_for_path(
    GLib.build_filenamev([GLib.get_user_config_dir(), folder, name]));

function read(at) {
    if (!at.query_exists(null))
        return null;
    const [, bytes] = at.load_contents(null);
    return new TextDecoder().decode(bytes);
}

function write(at, text) {
    if (read(at) !== text) {
        at.replace_contents(new TextEncoder().encode(text), null, false,
            Gio.FileCreateFlags.NONE, null);
    }
}

// A link may lead into a theme's own folder, which is not ours to change.
const isLink = at => at.query_file_type(Gio.FileQueryInfoFlags.NOFOLLOW_SYMLINKS, null) ===
    Gio.FileType.SYMBOLIC_LINK;

function check(folder) {
    for (const name of ['gtk.css', 'lemnis.css']) {
        if (isLink(file(folder, name)))
            throw new Error(`${folder}/${name} is a link, so it was left alone`);
    }
    const ours = read(file(folder, 'lemnis.css'));
    if (ours !== null && !ours.startsWith(OURS))
        throw new Error(`${folder}/lemnis.css is not Lemnis’s, so it was left alone`);
}

function apply(folder, theme) {
    check(folder);
    const directory = file(folder, '.');
    if (!directory.query_exists(null))
        directory.make_directory_with_parents(null);
    const user = file(folder, 'gtk.css');
    const before = read(user);
    const after = withImport(before);
    // A copy of the file as it was, made once.
    const copy = file(folder, 'gtk.css.before-lemnis');
    if (before !== null && after !== before && !copy.query_exists(null))
        write(copy, before);
    write(file(folder, 'lemnis.css'), gtkCss(theme, folder));
    write(user, after);
}

function remove(folder) {
    const user = file(folder, 'gtk.css');
    const text = isLink(user) ? null : read(user);
    if (text !== null) {
        const rest = withoutImport(text);
        if (rest === null)
            user.delete(null);
        else
            write(user, rest);
    }
    const ours = file(folder, 'lemnis.css');
    if (!isLink(ours) && read(ours)?.startsWith(OURS))
        ours.delete(null);
}

// theme: the colours to write, or null to take them out. Returns what went
// wrong, if anything: [message].
export function setGtkColours(theme) {
    const problems = [];
    for (const folder of FOLDERS) {
        try {
            if (theme)
                apply(folder, theme);
            else
                remove(folder);
        } catch (e) {
            console.error(e, 'gnome-canvas: GTK colours');
            problems.push(e.message);
        }
    }
    return problems;
}
