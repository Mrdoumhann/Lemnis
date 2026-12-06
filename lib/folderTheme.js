// "Colour folder icons": GNOME's folders in the theme's folder colour, for
// Files, file choosers and the dock's places.
//
// While it is on, GNOME's icon theme is a small one of Lemnis's in the user's
// data folder: Adwaita's folder icons, coloured, and everything else from the
// icon theme that was set before, which it inherits. Its name changes with its
// colours, so that every app takes the new ones. Off, the icon theme from
// before is set again and Lemnis's goes.
//
// It stays when Lemnis is switched off, as any icon theme would: it needs
// nothing of Lemnis's. Choosing another icon theme elsewhere switches this off.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {FOLDER_ICONS, recolourFolder} from './folderIcons.js';
import {colourOf, THEME_KEYS} from './themes.js';

const PREFIX = 'Lemnis-Folders-';
// Raised when what is written changes, so that the old ones are made anew.
const VERSION = 1;
// While a colour is being picked it changes many times a second.
const DELAY = 400; // ms
const KEYS = ['folder-colours', 'folder-color', ...THEME_KEYS];

const iconsFolder = () => GLib.build_filenamev([GLib.get_user_data_dir(), 'icons']);

function read(path) {
    const [, bytes] = GLib.file_get_contents(path);
    return new TextDecoder().decode(bytes);
}

// Adwaita's own pictures of folders: [name, text].
function sources() {
    const found = [];
    for (const name of FOLDER_ICONS) {
        for (const data of [GLib.get_user_data_dir(), ...GLib.get_system_data_dirs()]) {
            const path = GLib.build_filenamev([data, 'icons', 'Adwaita', 'scalable', `${name}.svg`]);
            if (GLib.file_test(path, GLib.FileTest.EXISTS)) {
                found.push([name, read(path)]);
                break;
            }
        }
    }
    if (!found.some(([name]) => name === 'places/folder'))
        throw new Error('Adwaita’s folder icons were not found');
    return found;
}

function deleteAll(file) {
    const info = file.query_file_type(Gio.FileQueryInfoFlags.NOFOLLOW_SYMLINKS, null);
    if (info === Gio.FileType.DIRECTORY) {
        const children = file.enumerate_children('standard::name',
            Gio.FileQueryInfoFlags.NOFOLLOW_SYMLINKS, null);
        for (let child; (child = children.next_file(null));)
            deleteAll(file.get_child(child.get_name()));
        children.close(null);
    }
    file.delete(null);
}

function indexTheme(name, inherits) {
    const sizes = 'Size=128\nMinSize=8\nMaxSize=512\nType=Scalable\n';
    return `[Icon Theme]
Name=${name}
Comment=Folders in Lemnis's colours; the rest from ${inherits[0]}
Inherits=${inherits.join(',')}
Hidden=true
Directories=scalable/places,scalable/status

[scalable/places]
${sizes}Context=Places

[scalable/status]
${sizes}Context=Status
`;
}

export class FolderTheme {
    constructor(settings) {
        this._settings = settings;
        this._interface = new Gio.Settings({schema_id: 'org.gnome.desktop.interface'});
        this._waitId = 0;
        for (const key of KEYS)
            settings.connectObject(`changed::${key}`, () => this._soon(), this);
        this._interface.connectObject('changed::icon-theme', () => this._iconThemeChanged(),
            this);
        // Changed elsewhere while Lemnis was off: that choice stands.
        const current = this._interface.get_string('icon-theme');
        if (settings.get_boolean('folder-colours') && !current.startsWith(PREFIX) &&
            settings.get_string('folder-icons-before') &&
            current !== settings.get_string('folder-icons-before'))
            settings.set_boolean('folder-colours', false);
        this._run();
    }

    _iconThemeChanged() {
        const current = this._interface.get_string('icon-theme');
        if (!current.startsWith(PREFIX) && this._settings.get_boolean('folder-colours')) {
            this._settings.set_string('folder-icons-before', current);
            this._settings.set_boolean('folder-colours', false);
        }
    }

    _soon() {
        if (this._waitId)
            GLib.source_remove(this._waitId);
        this._waitId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, DELAY, () => {
            this._waitId = 0;
            this._run();
            return GLib.SOURCE_REMOVE;
        });
    }

    _run() {
        try {
            this._update();
        } catch (e) {
            console.error(e, 'gnome-canvas: the folder icons could not be coloured');
        }
    }

    _update() {
        const settings = this._settings;
        const current = this._interface.get_string('icon-theme');
        const ours = current.startsWith(PREFIX);
        if (!settings.get_boolean('folder-colours')) {
            if (ours)
                this._interface.set_string('icon-theme',
                    settings.get_string('folder-icons-before') || 'Adwaita');
            this._clean(null);
            return;
        }
        if (!ours)
            settings.set_string('folder-icons-before', current);
        const before = settings.get_string('folder-icons-before') || 'Adwaita';
        const colour = colourOf(settings, 'folder-color');
        const icons = sources();
        const name = PREFIX + GLib.compute_checksum_for_string(GLib.ChecksumType.SHA1,
            JSON.stringify([VERSION, colour, before, icons]), -1).slice(0, 12);
        const folder = GLib.build_filenamev([iconsFolder(), name]);
        if (!GLib.file_test(GLib.build_filenamev([folder, 'index.theme']), GLib.FileTest.EXISTS))
            this._write(folder, name, colour, before, icons);
        if (current !== name)
            this._interface.set_string('icon-theme', name);
        this._clean(name);
    }

    _write(folder, name, colour, before, icons) {
        for (const [icon, svg] of icons) {
            const path = GLib.build_filenamev([folder, 'scalable', `${icon}.svg`]);
            GLib.mkdir_with_parents(GLib.path_get_dirname(path), 0o755);
            GLib.file_set_contents(path, recolourFolder(svg, colour));
        }
        const inherits = [...new Set([before, 'Adwaita', 'hicolor'])];
        // Last, as it is what says the theme is whole.
        GLib.file_set_contents(GLib.build_filenamev([folder, 'index.theme']),
            indexTheme(name, inherits));
    }

    // Lemnis's icon themes other than `keep`.
    _clean(keep) {
        const icons = Gio.File.new_for_path(iconsFolder());
        if (!icons.query_exists(null))
            return;
        const children = icons.enumerate_children('standard::name',
            Gio.FileQueryInfoFlags.NOFOLLOW_SYMLINKS, null);
        const old = [];
        for (let child; (child = children.next_file(null));) {
            const childName = child.get_name();
            if (childName.startsWith(PREFIX) && childName !== keep)
                old.push(icons.get_child(childName));
        }
        children.close(null);
        for (const file of old)
            deleteAll(file);
    }

    destroy() {
        if (this._waitId)
            GLib.source_remove(this._waitId);
        this._waitId = 0;
        this._settings.disconnectObject(this);
        this._interface.disconnectObject(this);
    }
}
