// The "Window sizes" page of the preferences.
import Adw from 'gi://Adw';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Gtk from 'gi://Gtk';

import {currentId, HEIGHTS, WIDTHS, parseRules} from './sizes.js';

const NEW_RULE = {width: 'half', height: 'full'};

const read = settings => parseRules(settings.get_string('size-rules'));
const write = (settings, rules) => settings.set_string('size-rules', JSON.stringify(rules));

function dropDown(choices, value, changed) {
    const widget = Gtk.DropDown.new_from_strings(choices.map(([, label]) => label));
    widget.valign = Gtk.Align.CENTER;
    widget.selected = Math.max(choices.findIndex(([id]) => id === value), 0);
    widget.connect('notify::selected', () => changed(choices[widget.selected][0]));
    return widget;
}

// list: the sizes among the choices, by which a former one is known.
function comboRow(settings, key, title, choices, list) {
    const row = new Adw.ComboRow({
        title, model: Gtk.StringList.new(choices.map(([, label]) => label)),
    });
    const saved = currentId(list, settings.get_string(key));
    row.selected = Math.max(choices.findIndex(([id]) => id === saved), 0);
    row.connect('notify::selected', () => settings.set_string(key, choices[row.selected][0]));
    return row;
}

const appIcon = app => new Gtk.Image({
    gicon: app?.get_icon() ?? Gio.ThemedIcon.new('application-x-executable'),
    pixel_size: 32,
});

// A searchable list of the installed apps.
function pickApp(parent, taken, picked) {
    const search = new Gtk.SearchEntry({placeholder_text: 'Search apps…'});
    const list = new Gtk.ListBox({
        selection_mode: Gtk.SelectionMode.NONE, css_classes: ['boxed-list'],
        valign: Gtk.Align.START,
    });
    const apps = Gio.AppInfo.get_all()
        .filter(app => app.get_id() && app.should_show() && !taken.includes(app.get_id()))
        .sort((a, b) => a.get_display_name().localeCompare(b.get_display_name()));
    const rows = new Map(); // row -> app
    for (const app of apps) {
        const row = new Adw.ActionRow({
            title: GLib.markup_escape_text(app.get_display_name(), -1), activatable: true,
        });
        row.add_prefix(appIcon(app));
        rows.set(row, app);
        list.append(row);
    }
    list.set_filter_func(row => rows.get(row).get_display_name().toLocaleLowerCase()
        .includes(search.text.trim().toLocaleLowerCase()));
    search.connect('search-changed', () => list.invalidate_filter());

    const content = new Gtk.Box({
        orientation: Gtk.Orientation.VERTICAL, spacing: 12,
        margin_top: 12, margin_bottom: 12, margin_start: 12, margin_end: 12,
    });
    content.append(search);
    content.append(new Gtk.ScrolledWindow({
        child: list, vexpand: true, hscrollbar_policy: Gtk.PolicyType.NEVER,
    }));
    const dialog = new Gtk.Window({
        title: 'Add app', modal: true, transient_for: parent,
        default_width: 420, default_height: 560, child: content,
    });
    list.connect('row-activated', (_list, row) => {
        picked(rows.get(row).get_id());
        dialog.close();
    });
    search.connect('stop-search', () => dialog.close());
    dialog.present();
    search.grab_focus();
}

export function sizesPage(settings, window) {
    const page = new Adw.PreferencesPage({
        title: 'Window sizes', icon_name: 'lemnis-sizes-symbolic',
    });

    const limit = new Adw.PreferencesGroup({
        title: 'Largest size',
        description: 'No window gets bigger than the screen beside the dock, less this ' +
            'margin. “100%” below means this size, and so does the maximise button.',
    });
    const margin = new Adw.SpinRow({
        title: 'Margin (pixels)',
        adjustment: new Gtk.Adjustment({lower: 0, upper: 200, step_increment: 4}),
    });
    settings.bind('window-margin', margin, 'value', Gio.SettingsBindFlags.DEFAULT);
    limit.add(margin);
    page.add(limit);

    const fallback = new Adw.PreferencesGroup({
        title: 'Other apps',
        description: 'For apps without a rule and without a remembered size',
    });
    const width = comboRow(settings, 'default-width', 'Width',
        [['app', 'The app’s own size'], ...WIDTHS], WIDTHS);
    const height = comboRow(settings, 'default-height', 'Height', HEIGHTS, HEIGHTS);
    fallback.add(width);
    fallback.add(height);
    const showHeight = () => (height.visible = settings.get_string('default-width') !== 'app');
    settings.connect('changed::default-width', showHeight);
    showHeight();
    page.add(fallback);

    const perApp = new Adw.PreferencesGroup({
        title: 'Per app',
        description: 'Width, then height, of every new window of the app. A rule wins ' +
            'over the remembered size. Dialogs and other pop-ups are left as they are.',
    });
    const add = new Gtk.Button({label: 'Add app…', valign: Gtk.Align.CENTER});
    add.connect('clicked', () => pickApp(window, Object.keys(read(settings)), id =>
        write(settings, {...read(settings), [id]: {...NEW_RULE}})));
    perApp.set_header_suffix(add);
    page.add(perApp);

    // Rows are only rebuilt when apps come or go, not while one is being set.
    let rows = [];
    let shown = null;
    const fill = () => {
        const rules = read(settings);
        const ids = Object.keys(rules);
        if (shown === ids.join('\n'))
            return;
        shown = ids.join('\n');
        rows.forEach(row => perApp.remove(row));
        const installed = new Map(Gio.AppInfo.get_all().map(app => [app.get_id(), app]));
        rows = ids.map(id => {
            const app = installed.get(id);
            const row = new Adw.ActionRow({
                title: GLib.markup_escape_text(app?.get_display_name() ?? id, -1),
            });
            row.add_prefix(appIcon(app));
            const set = (key, value) => {
                const now = read(settings);
                if (Object.hasOwn(now, id))
                    write(settings, {...now, [id]: {...now[id], [key]: value}});
            };
            row.add_suffix(dropDown(WIDTHS, rules[id].width, v => set('width', v)));
            row.add_suffix(dropDown(HEIGHTS, rules[id].height, v => set('height', v)));
            const remove = new Gtk.Button({
                icon_name: 'lemnis-delete-symbolic', tooltip_text: 'Remove the rule',
                valign: Gtk.Align.CENTER, css_classes: ['flat'],
            });
            // Not while the button is still being clicked.
            remove.connect('clicked', () => GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
                const now = read(settings);
                delete now[id];
                write(settings, now);
                return GLib.SOURCE_REMOVE;
            }));
            row.add_suffix(remove);
            perApp.add(row);
            return row;
        });
        if (!rows.length) {
            const empty = new Adw.ActionRow({title: 'No rules yet', sensitive: false});
            perApp.add(empty);
            rows = [empty];
        }
    };
    settings.connect('changed::size-rules', fill);
    fill();
    return page;
}
