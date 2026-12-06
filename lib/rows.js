// Rows of the settings window, bound to a setting.
import Adw from 'gi://Adw';
import Gio from 'gi://Gio';
import Gtk from 'gi://Gtk';

import {isOwn, lookOf, THEME_KEYS} from './themes.js';

export function choiceRow(settings, key, title, choices) {
    const row = new Adw.ComboRow({
        title,
        model: Gtk.StringList.new(choices.map(c => c[1])),
        selected: Math.max(choices.findIndex(c => c[0] === settings.get_string(key)), 0),
    });
    const at = () => Math.max(choices.findIndex(c => c[0] === settings.get_string(key)), 0);
    row.connect('notify::selected', () => {
        // Choosing what already shows would make the value one's own.
        if (choices[row.selected][0] !== settings.get_string(key))
            settings.set_string(key, choices[row.selected][0]);
    });
    settings.connect(`changed::${key}`, () => (row.selected = at()));
    return row;
}

export function switchRow(settings, key, title, subtitle = '') {
    const row = new Adw.SwitchRow({title, subtitle});
    settings.bind(key, row, 'active', Gio.SettingsBindFlags.DEFAULT);
    return row;
}

export function numberRow(settings, key, title, lower, upper, subtitle = '', step = 1) {
    const row = new Adw.SpinRow({
        title, subtitle,
        adjustment: new Gtk.Adjustment({lower, upper, step_increment: step, page_increment: step * 5}),
    });
    settings.bind(key, row, 'value', Gio.SettingsBindFlags.DEFAULT);
    return row;
}

export function group(page, title, rows, description = '') {
    const g = new Adw.PreferencesGroup({title, description});
    rows.forEach(row => g.add(row));
    page.add(g);
    return g;
}

// Run `update` now and whenever one of the keys changes.
export function follow(settings, keys, update) {
    keys.forEach(key => settings.connect(`changed::${key}`, update));
    update();
}

// A button that gives a setting back to the theme: shown while it is one's own.
export function followButton(settings, key) {
    const back = new Gtk.Button({
        icon_name: 'lemnis-reset-symbolic', tooltip_text: 'Follow the theme',
        valign: Gtk.Align.CENTER, css_classes: ['flat'],
    });
    back.connect('clicked', () => settings.reset(key));
    follow(settings, [key], () => (back.visible = isOwn(settings, key)));
    return back;
}

// Rows for what a theme also says of the background: they show the theme's
// value until one is chosen here, which is then one's own.
export function lookChoiceRow(settings, key, title, choices) {
    const at = () => Math.max(choices.findIndex(c => c[0] === lookOf(settings, key)), 0);
    const row = new Adw.ComboRow({
        title, model: Gtk.StringList.new(choices.map(c => c[1])), selected: at(),
    });
    row.connect('notify::selected', () => {
        if (choices[row.selected][0] !== lookOf(settings, key))
            settings.set_string(key, choices[row.selected][0]);
    });
    follow(settings, [key, ...THEME_KEYS], () => {
        if (row.selected !== at())
            row.selected = at();
    });
    row.add_suffix(followButton(settings, key));
    return row;
}

export function lookNumberRow(settings, key, title, lower, upper, subtitle = '', step = 1) {
    const row = new Adw.SpinRow({
        title, subtitle,
        adjustment: new Gtk.Adjustment({lower, upper, step_increment: step,
            page_increment: step * 5}),
    });
    row.value = lookOf(settings, key);
    row.connect('notify::value', () => {
        if (row.value !== lookOf(settings, key))
            settings.set_int(key, row.value);
    });
    follow(settings, [key, ...THEME_KEYS], () => {
        if (row.value !== lookOf(settings, key))
            row.value = lookOf(settings, key);
    });
    row.add_suffix(followButton(settings, key));
    return row;
}
