// The settings window's first page: the theme everything takes its colours from.
import Adw from 'gi://Adw';
import Gio from 'gi://Gio';
import Gtk from 'gi://Gtk';

import {parseColor} from './color.js';
import {colorRow} from './colorRow.js';
import {openThemeEditor} from './editorWindow.js';
import {setGtkColours} from './gtkColours.js';
import {Throttle} from './throttle.js';
import {
    CUSTOM, currentTheme, isOwn, OWN_KEYS, THEME_KEYS, themeId, themeList, themeOf,
} from './themes.js';

// A theme at a glance: its base, dock, text, accent and hues.
function paint(cr, w, h, theme) {
    const fill = (colour, x, y, width, height) => {
        cr.setSourceRGBA(...parseColor(colour), 1);
        cr.rectangle(x, y, width, height);
        cr.fill();
    };
    fill(theme.base, 0, 0, w, h);
    fill(theme.panel, w - 28, 0, 28, h);
    fill(theme.text, 8, h / 2 - 5, 22, 3);
    fill(theme.text, 8, h / 2 + 2, 14, 3);
    fill(theme.accent, 38, h / 2 - 7, 22, 14);
    theme.series.forEach((colour, i) => fill(colour, 68 + i * 12, h / 2 - 4, 8, 8));
}

// A name beside its theme's colours, for the list and for the row itself.
// read(name) gives the theme. In the list, a check marks the one in use:
// isChosen(position) says which it is, and `marks` gathers what refresh() needs.
function themeFactory(read, areas, inList, isChosen = null, marks = null) {
    const factory = new Gtk.SignalListItemFactory();
    factory.connect('setup', (_f, item) => {
        const box = new Gtk.Box({spacing: 12});
        const label = new Gtk.Label({xalign: 0, hexpand: inList});
        const area = new Gtk.DrawingArea({
            content_width: 172, content_height: 24, valign: Gtk.Align.CENTER,
        });
        area.set_draw_func((_a, cr, w, h) => {
            if (area.themeName)
                paint(cr, w, h, read(area.themeName));
            cr.$dispose();
        });
        areas.add(area);
        box.append(label);
        box.append(area);
        box.label = label;
        box.area = area;
        if (inList) {
            box.check = new Gtk.Image({icon_name: 'object-select-symbolic', opacity: 0});
            box.append(box.check);
        }
        item.child = box;
    });
    factory.connect('bind', (_f, item) => {
        const {label, area} = item.child;
        label.label = area.themeName = item.item.string;
        area.queue_draw();
        if (inList) {
            marks.add(item);
            mark(item, isChosen);
        }
    });
    factory.connect('unbind', (_f, item) => marks?.delete(item));
    return factory;
}

// The theme in use: a check, and its name in bold.
function mark(item, isChosen) {
    const chosen = isChosen(item.position);
    item.child.check.opacity = chosen ? 1 : 0;
    if (chosen)
        item.child.label.add_css_class('heading');
    else
        item.child.label.remove_css_class('heading');
}

// The themes in a drop-down that can be searched. Returns the row and what
// brings it up to date.
function themeRow(settings) {
    let list = themeList(settings);
    const read = name => themeOf(settings, list.find(([, n]) => n === name)?.[0] ?? '');
    const areas = new Set();
    const marks = new Set();
    const model = Gtk.StringList.new(list.map(([, name]) => name));
    let row = null;
    const at = () => {
        const chosen = themeId(settings.get_string('theme'), settings);
        return list.findIndex(([id]) => id === chosen);
    };
    row = new Adw.ComboRow({
        title: 'Theme',
        model,
        factory: themeFactory(read, areas, false),
        list_factory: themeFactory(read, areas, true, position => position === at(), marks),
        // Without this, typing in the search box finds nothing.
        expression: Gtk.PropertyExpression.new(Gtk.StringObject, null, 'string'),
        enable_search: true,
    });
    // Any part of a name, not only its start.
    if ('search_match_mode' in row)
        row.search_match_mode = Gtk.StringFilterMatchMode.SUBSTRING;
    row.selected = at();
    let rebuilding = false;
    row.connect('notify::selected', () => {
        if (rebuilding)
            return;
        const id = list[row.selected]?.[0];
        if (id && id !== settings.get_string('theme'))
            settings.set_string('theme', id);
    });
    const update = () => {
        // The user's themes, added, renamed or taken away in the editor.
        const next = themeList(settings);
        if (JSON.stringify(next) !== JSON.stringify(list)) {
            rebuilding = true;
            list = next;
            model.splice(0, model.get_n_items(), list.map(([, name]) => name));
            rebuilding = false;
        }
        if (row.selected !== at())
            row.selected = at();
        areas.forEach(area => area.queue_draw());
        marks.forEach(item => mark(item, position => position === at()));
    };
    return [row, update];
}

// GTK's colour files written no more often than this.
const GTK_WRITE_MS = 300;

// What each of the custom theme's colours is seen on.
const USES = {
    'theme-custom-base': 'App windows, and under the backgrounds unless the Background page has its own',
    'theme-custom-text': 'Also the grid and the outlines of boxes',
    'theme-custom-accent': 'Focus ring, selection, bars and the first animation colour',
    'theme-custom-panel': 'The dock and its handle',
    'theme-custom-popup': 'The app menu, and menus, GNOME’s too if themed',
    'theme-custom-text-weak': 'Dates, sizes and other small print in the dock',
    'theme-custom-on-accent': 'Seen in GNOME apps only, if they are coloured',
    'theme-custom-series1': 'Groups; processor and download graphs',
    'theme-custom-series2': 'Groups; graphics card graphs',
    'theme-custom-series3': 'Groups; network',
    'theme-custom-series4': 'Groups',
    'theme-custom-series5': 'Groups; memory; second animation colour',
    'theme-custom-series6': 'Groups',
    'theme-custom-ok': 'Digital rain',
    'theme-custom-warn': 'A nearly full disk; the view’s box on the minimap',
    'theme-custom-error': 'A full disk',
};

export function themePage(settings, root) {
    const page = new Adw.PreferencesPage({
        title: 'Theme', icon_name: 'lemnis-theme-symbolic',
    });

    const list = new Adw.PreferencesGroup({
        title: 'Theme',
        description: 'The canvas, grid, dock, app menu, menus, focus ring, selection, ' +
            'groups, graphs and moving backgrounds take their colours from it',
    });
    page.add(list);
    const [row, updateRow] = themeRow(settings);
    list.add(row);

    const customGroups = [
        ['Custom theme', 'A colour you leave alone is worked out from base, text and ' +
            'accent, or is Lemnis’s. Each animation’s colours can also be set on the ' +
            'Background page', CUSTOM.slice(0, 7)],
        ['Custom hues', 'Six colours that tell things apart', CUSTOM.slice(7, 13)],
        ['Custom signals', '', CUSTOM.slice(13)],
    ].map(([title, description, colours]) => {
        const group = new Adw.PreferencesGroup({title, description});
        for (const [key, , name] of colours)
            group.add(colorRow(settings, key, name, USES[key]));
        page.add(group);
        return group;
    });

    const menus = new Adw.PreferencesGroup({title: 'GNOME’s menus'});
    page.add(menus);
    const menuRow = new Adw.SwitchRow({
        title: 'Theme GNOME’s menus too',
        subtitle: 'System menu, calendar and notifications, window menu and the ' +
            'desktop’s right-click menu. Left as they are with high contrast and on ' +
            'the lock screen',
    });
    settings.bind('theme-gnome-menus', menuRow, 'active', Gio.SettingsBindFlags.DEFAULT);
    menus.add(menuRow);

    const own = new Adw.PreferencesGroup({title: 'Your own colours'});
    page.add(own);
    const everywhere = new Gtk.Button({label: 'Follow the theme', valign: Gtk.Align.CENTER});
    everywhere.connect('clicked', () => OWN_KEYS.forEach(key => settings.reset(key)));
    const count = new Adw.ActionRow({title: 'Use the theme everywhere'});
    count.add_suffix(everywhere);
    own.add(count);

    const apps = new Adw.PreferencesGroup({title: 'GNOME apps'});
    page.add(apps);
    const gtk = new Adw.SwitchRow({title: 'Colour GNOME apps with the theme'});
    const about = 'Writes to gtk-3.0 and gtk-4.0 in your settings folder. Reopen apps ' +
        'to see it. Switch this off before removing Lemnis';
    gtk.subtitle = about;
    gtk.active = settings.get_boolean('gtk-colours');
    gtk.connect('notify::active', () => settings.set_boolean('gtk-colours', gtk.active));
    apps.add(gtk);
    const folders = new Adw.SwitchRow({
        title: 'Colour folder icons',
        subtitle: 'Folders in Files, file choosers and the dock. While on, GNOME’s icon ' +
            'theme is Lemnis’s, made from the one you had; off brings yours back',
    });
    settings.bind('folder-colours', folders, 'active', Gio.SettingsBindFlags.DEFAULT);
    apps.add(folders);
    const folderColour = colorRow(settings, 'folder-color', 'Folder colour',
        'The theme’s, until you pick one');
    apps.add(folderColour);
    const showFolders = () => (folderColour.visible = settings.get_boolean('folder-colours'));
    settings.connect('changed::folder-colours', showFolders);
    showFolders();

    const editor = new Adw.PreferencesGroup({
        title: 'Your own themes',
        description: 'Change one of these themes, or make one of your own, against a ' +
            'picture of the desktop. Saved, it is in the list above',
    });
    page.add(editor);
    const open = new Gtk.Button({label: 'Open the theme editor', valign: Gtk.Align.CENTER});
    const editorRow = new Adw.ActionRow({title: 'Theme editor'});
    editorRow.add_suffix(open);
    editorRow.activatable_widget = open;
    editor.add(editorRow);
    open.connect('clicked', () => {
        const problem = openThemeEditor(settings, root, page.get_root());
        if (problem)
            editorRow.subtitle = problem;
    });

    const showTheme = () => {
        const custom = settings.get_string('theme') === 'custom';
        customGroups.forEach(group => (group.visible = custom));
        updateRow();
    };
    const showOwn = () => {
        const n = OWN_KEYS.filter(key => isOwn(settings, key)).length;
        count.subtitle = n
            ? `${n === 1 ? '1 setting is your own and stays'
                : `${n} settings are your own and stay`} with any theme`
            : 'Every part follows the theme';
        everywhere.sensitive = n > 0;
    };
    const writeGtk = () => {
        const on = settings.get_boolean('gtk-colours');
        gtk.active = on;
        const problems = setGtkColours(on ? currentTheme(settings) : null);
        gtk.subtitle = problems.length ? problems.join('. ') : about;
    };
    // Files on disk: a few times a second at most while a colour is dragged.
    const gtkSoon = new Throttle(GTK_WRITE_MS, writeGtk);
    page.connect('destroy', () => {
        gtkSoon.flush();
        gtkSoon.destroy();
    });
    for (const key of THEME_KEYS) {
        settings.connect(`changed::${key}`, () => {
            showTheme();
            if (settings.get_boolean('gtk-colours'))
                gtkSoon.call();
        });
    }
    for (const key of OWN_KEYS)
        settings.connect(`changed::${key}`, showOwn);
    settings.connect('changed::gtk-colours', writeGtk);
    showTheme();
    showOwn();
    writeGtk();
    return page;
}
