// The settings window: GNOME's standard extension preferences.
import Adw from 'gi://Adw';
import Gdk from 'gi://Gdk';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Gtk from 'gi://Gtk';

import {ExtensionPreferences} from 'resource:///org/gnome/Shell/Extensions/js/extensions/prefs.js';

import {aboutPage} from './lib/aboutPage.js';
import {backgroundPage} from './lib/backgroundPage.js';
import {colorRow} from './lib/colorRow.js';
import {systemLogo} from './lib/dock/appsIcon.js';
import {listDisks} from './lib/dock/diskList.js';
import {
    BUTTONS, isDisk, isMarker, movePart, normaliseOrder, POSITIONS,  TITLES,
} from './lib/dock/layout.js';
import {cornerKey, CORNER_ACTIONS, CORNERS} from './lib/corners.js';
import {choiceRow, follow, group, numberRow, switchRow} from './lib/rows.js';
import {sizesPage} from './lib/sizesPage.js';
import {themePage} from './lib/themePage.js';
import {shortcutsPage} from './lib/shortcutsPage.js';

export default class GnomeCanvasPreferences extends ExtensionPreferences {
    fillPreferencesWindow(window) {
        const settings = this.getSettings();
        // The window's own icons, in icons/.
        Gtk.IconTheme.get_for_display(window.get_display())
            .add_search_path(`${this.path}/icons`);
        window.add(themePage(settings, this.path));
        window.add(backgroundPage(settings, this.path));
        window.add(this._canvasPage(settings));
        window.add(sizesPage(settings, window));
        window.add(this._dockPage(settings));
        window.add(shortcutsPage(settings, window));
        window.add(aboutPage(window, this.path));
    }

    _canvasPage(settings) {
        const page = new Adw.PreferencesPage({
            title: 'Canvas', icon_name: 'lemnis-canvas-symbolic',
        });
        const ringRows = [
            colorRow(settings, 'focus-ring-color', 'Ring colour'),
            numberRow(settings, 'focus-ring-width', 'Width', 1, 12),
            numberRow(settings, 'focus-ring-radius', 'Corner radius', 0, 30),
            numberRow(settings, 'focus-ring-opacity', 'Opacity (%)', 10, 100, '', 5),
        ];
        group(page, 'Focus ring', [
            switchRow(settings, 'focus-ring', 'Draw a line around the focused window',
                'Not drawn on fullscreen and tiled windows'),
            ...ringRows,
        ]);
        follow(settings, ['focus-ring'], () =>
            ringRows.forEach(row => (row.sensitive = settings.get_boolean('focus-ring'))));

        group(page, 'Login', [
            switchRow(settings, 'welcome-screen', 'Welcome screen after logging in',
                'A button to the desktop, in place of GNOME’s overview'),
        ]);
        group(page, 'Workspaces', [
            switchRow(settings, 'single-workspace', 'One workspace',
                'Also hides the workspace button at the top left'),
        ]);
        group(page, 'Layout', [
            switchRow(settings, 'edge-snap', 'Size windows at the screen’s edges',
                'Drag to a side for the window’s set size, to the top for the largest'),
            switchRow(settings, 'drag-wheel-size', 'Resize with the wheel while moving',
                'Up is wider, down narrower; hold Alt for taller and shorter'),
            switchRow(settings, 'snap-move', 'Snap to grid when moving',
                'Slides to the nearest line when you let go'),
            switchRow(settings, 'snap-resize', 'Snap to grid when resizing',
                'Applied when you let go'),
            switchRow(settings, 'align-guides', 'Alignment guides',
                'While moving, lines show where it will line up with others'),
            numberRow(settings, 'tidy-gap', 'Gap for arranging and placing', 0, 200,
                'Between windows, in pixels', 4),
            switchRow(settings, 'smart-placement', 'Keep together',
                'New windows and widgets go beside the others, around the first one'),
            switchRow(settings, 'groups-enabled', 'Groups',
                'Right click the empty canvas → New group here'),
        ]);

        const forget = new Gtk.Button({label: 'Forget', valign: Gtk.Align.CENTER});
        forget.connect('clicked', () => settings.set_string('layout-data', '{}'));
        const forgetRow = new Adw.ActionRow({
            title: 'Delete remembered window sizes',
            subtitle: 'Only the app’s id and the window’s rectangle are stored',
        });
        forgetRow.add_suffix(forget);
        group(page, 'Layout memory', [
            switchRow(settings, 'layout-memory', 'Remember window sizes',
                'A reopened app opens at its old size, beside the others; pinned, where it was'),
            forgetRow,
        ]);

        group(page, 'Mouse', [
            choiceRow(settings, 'window-modifier', 'Window key',
                [['super', 'Super'], ['alt', 'Alt']]),
            switchRow(settings, 'click-center', 'Alt + left click centres a window',
                'At 100% zoom. Alt held or dragged stays with the app'),
            choiceRow(settings, 'left-drag', 'Left drag on the empty canvas',
                [['select', 'Selects windows (Shift pans)'],
                    ['pan', 'Pans the canvas (Shift selects)']]),
        ]);
        const cornerNames = {'top-left': 'Top left', 'top-right': 'Top right',
            'bottom-left': 'Bottom left', 'bottom-right': 'Bottom right'};
        group(page, 'Screen corners', [
            ...CORNERS.map(corner => choiceRow(settings, cornerKey(corner),
                cornerNames[corner], CORNER_ACTIONS)),
            choiceRow(settings, 'hot-corner-sensitivity', 'Sensitivity',
                [['low', 'Low: push harder'], ['normal', 'Normal'],
                    ['high', 'High: a light push']]),
            switchRow(settings, 'hot-corner-fullscreen', 'Also over fullscreen windows',
                'Off, games and videos cannot set them off'),
        ], 'Push the pointer into a corner or let it rest there. “Show every window” then lets you click a window to go to it. The corners take the place of GNOME’s hot corner.');
        group(page, 'Keyboard', [
            switchRow(settings, 'bookmarks', 'Bookmarks'),
            switchRow(settings, 'keyboard-nav', 'Move between windows by direction'),
        ], 'Change the keys on the “Shortcuts” page.');
        return page;
    }

    // The first shortcut, Applications: the system's logo, Lemnis's or one's own.
    _appsIconRows(page, settings) {
        const logo = systemLogo();
        const name = GLib.get_os_info('NAME') || 'The system';
        const found = !!logo && Gtk.IconTheme.get_for_display(Gdk.Display.get_default())
            .has_icon(logo);
        const choice = choiceRow(settings, 'dock-apps-icon', 'Icon', [
            ['system', `${name}’s logo`], ['lemnis', 'Lemnis'], ['file', 'A picture of your own'],
        ]);
        const picture = new Adw.ActionRow({title: 'Picture'});
        const choose = new Gtk.Button({label: 'Choose…', valign: Gtk.Align.CENTER});
        picture.add_suffix(choose);
        picture.activatable_widget = choose;
        choose.connect('clicked', () => {
            const images = new Gtk.FileFilter({name: 'Pictures'});
            ['image/png', 'image/svg+xml', 'image/jpeg', 'image/webp']
                .forEach(type => images.add_mime_type(type));
            const filters = new Gio.ListStore({item_type: Gtk.FileFilter});
            filters.append(images);
            const dialog = new Gtk.FileDialog({title: 'Applications tile picture',
                filters, default_filter: images});
            dialog.open(page.get_root(), null, (_d, result) => {
                try {
                    const path = dialog.open_finish(result)?.get_path();
                    if (path)
                        settings.set_string('dock-apps-icon-file', path);
                } catch {
                    // Cancelled.
                }
            });
        });
        follow(settings, ['dock-apps-icon', 'dock-apps-icon-file'], () => {
            const kind = settings.get_string('dock-apps-icon');
            const file = settings.get_string('dock-apps-icon-file');
            picture.visible = kind === 'file';
            picture.subtitle = file ? GLib.path_get_basename(file) : 'None yet: Lemnis’s is shown';
            choice.subtitle = kind === 'system' && !found
                ? 'This system has no logo in the icon theme: Lemnis’s is shown' : '';
        });
        group(page, 'Applications tile', [choice, picture],
            'The first shortcut, which opens every app.');
    }

    _dockPage(settings) {
        const page = new Adw.PreferencesPage({
            title: 'Dock', icon_name: 'lemnis-dock-symbolic',
        });

        group(page, 'Lemnis dock', [
            switchRow(settings, 'dock', 'Use Lemnis dock',
                'Takes the place of GNOME’s top bar: the system menu, clock and app ' +
                'tray move into the dock. Off, GNOME’s top bar and any dock you use ' +
                'stay as they are. The lock screen always has GNOME’s bar'),
        ]);
        // Everything below is the dock's.
        const dockGroups = [];
        const add = page.add.bind(page);
        page.add = g => {
            add(g);
            dockGroups.push(g);
        };

        // One row per part, in the dock's order: move it, or switch it off.
        const parts = new Adw.PreferencesGroup({
            title: 'Parts',
            description: 'Three sections: the start (top), the middle of the dock ' +
                'and the end (bottom). Along the top or bottom of the screen the ' +
                'start is at the right. Cards can also be dragged in the dock itself',
        });
        page.add(parts);
        let rows = [];
        const fill = () => {
            rows.forEach(row => parts.remove(row));
            const order = normaliseOrder(settings.get_strv('dock-order'));
            // Disk cards are moved from their own menus in the dock.
            rows = order.filter(id => !isDisk(id)).map(id => {
                const row = new Adw.ActionRow({title: TITLES[id]});
                for (const [icon, step] of [['lemnis-up-symbolic', -1], ['lemnis-down-symbolic', 1]]) {
                    const next = movePart(order, id, step, other => !isDisk(other));
                    const button = new Gtk.Button({
                        icon_name: icon, valign: Gtk.Align.CENTER,
                        sensitive: next !== order, css_classes: ['flat'],
                    });
                    // Not while the button is still being clicked.
                    button.connect('clicked', () => GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
                        settings.set_strv('dock-order', next);
                        return GLib.SOURCE_REMOVE;
                    }));
                    row.add_suffix(button);
                }
                // The system buttons have a switch each, below.
                if (!isMarker(id) && id !== 'system') {
                    const on = new Gtk.Switch({valign: Gtk.Align.CENTER});
                    settings.bind(`dock-${id}`, on, 'active', Gio.SettingsBindFlags.DEFAULT);
                    row.add_suffix(on);
                }
                parts.add(row);
                return row;
            });
        };
        follow(settings, ['dock-order'], fill);

        group(page, 'System buttons', BUTTONS.map(([name, title, note]) => {
            const row = new Adw.SwitchRow({title, subtitle: note});
            row.active = !settings.get_strv('dock-buttons-hidden').includes(name);
            row.connect('notify::active', () => {
                const off = settings.get_strv('dock-buttons-hidden').filter(n => n !== name);
                settings.set_strv('dock-buttons-hidden',
                    row.active ? off : [...off, name]);
            });
            settings.connect('changed::dock-buttons-hidden', () => {
                const on = !settings.get_strv('dock-buttons-hidden').includes(name);
                if (row.active !== on)
                    row.active = on;
            });
            return row;
        }), 'GNOME’s buttons in the dock. Each shows only while GNOME has a use for it');

        this._diskRows(page, settings);

        group(page, 'Monitors', [
            switchRow(settings, 'dock-all-monitors', 'Show the dock on all monitors',
                'When off, only on the primary one. GNOME’s own buttons stay on the ' +
                'primary; a clock on another opens the same calendar'),
        ], 'Which monitor is primary, and where each one is, is set in GNOME Settings.');

        group(page, 'Place and size', [
            choiceRow(settings, 'dock-position', 'Position', POSITIONS),
            choiceRow(settings, 'dock-state', 'Dock',
                [['open', 'Open'], ['narrow', 'Narrow, icons only'], ['closed', 'Hidden']]),
            numberRow(settings, 'dock-width', 'Dock width', 220, 480,
                'When open at the left or right. Along the top or bottom the dock ' +
                'is always a thin strip', 4),
            choiceRow(settings, 'dock-tile', 'Shortcut tiles',
                [['small', 'As many as fit in a row'], ['large', 'One wide card per row']]),
        ]);

        this._appsIconRows(page, settings);

        group(page, 'App menu', [
            switchRow(settings, 'super-launcher', 'The Super key opens the app menu',
                'Lemnis’s menu of every app, as the Applications tile does. When off, ' +
                'or without the dock, the Super key is GNOME’s again'),
        ]);

        group(page, 'Sizes', [
            numberRow(settings, 'dock-widget-scale', 'Widget size (%)', 70, 160,
                'The system buttons, clock, disk and performance cards', 5),
            numberRow(settings, 'dock-app-icon-size', 'Shortcut icons', 24, 96,
                'Apps and folders; their boxes fit around them', 2),
            numberRow(settings, 'dock-tray-icon-size', 'System button icons', 12, 32,
                'Network, sound, power and the other buttons moved from the top bar, ' +
                'at 100% widget size'),
        ]);

        group(page, 'Boxes', [
            colorRow(settings, 'dock-box-color', 'Box colour'),
            numberRow(settings, 'dock-box-opacity', 'Box opacity (%)', 0, 100,
                '0: no boxes'),
            numberRow(settings, 'dock-box-radius', 'Corner rounding', 0, 24),
            numberRow(settings, 'dock-card-padding', 'Space inside the boxes', 0, 24,
                'The narrow dock and the strip use less where it would not fit'),
        ], 'One look for the system buttons, widgets, shortcuts and minimap');

        const look = [
            colorRow(settings, 'dock-color', 'Dock colour'),
            numberRow(settings, 'dock-opacity', 'Opacity (%)', 0, 100,
                '0: fully transparent'),
        ];
        group(page, 'Look', [
            switchRow(settings, 'dock-custom-color', 'Custom colour and transparency'),
            ...look,
        ]);
        follow(settings, ['dock-custom-color'], () => look.forEach(row => {
            row.sensitive = settings.get_boolean('dock-custom-color');
        }));

        group(page, 'Minimap', [switchRow(settings, 'minimap', 'Minimap',
            'Shown in the dock')]);
        follow(settings, ['dock'], () => dockGroups.forEach(g => {
            g.sensitive = settings.get_boolean('dock');
        }));
        return page;
    }

    // Every disk has a card of its own; switched off ones can come back here.
    _diskRows(page, settings) {
        const disks = new Adw.PreferencesGroup({
            title: 'Disk cards',
            description: 'A newly plugged-in disk gets a card until you switch it off',
        });
        page.add(disks);
        const monitor = Gio.VolumeMonitor.get();
        for (const {key, name} of listDisks(monitor)) {
            const row = new Adw.SwitchRow({
                title: name, use_markup: false,
                active: !settings.get_strv('dock-disks-hidden').includes(key),
            });
            row.connect('notify::active', () => {
                const others = settings.get_strv('dock-disks-hidden').filter(k => k !== key);
                settings.set_strv('dock-disks-hidden',
                    row.active ? others : [...others, key]);
            });
            settings.connect('changed::dock-disks-hidden', () => {
                row.active = !settings.get_strv('dock-disks-hidden').includes(key);
            });
            disks.add(row);
        }
    }
}
