// The "Shortcuts" page of the preferences: shows every shortcut, and records a
// new one by pressing it.
import Adw from 'gi://Adw';
import Gdk from 'gi://Gdk';
import Gio from 'gi://Gio';
import Gtk from 'gi://Gtk';

import {SHORTCUTS} from './shortcuts.js';

// Where GNOME keeps its own shortcuts, to warn about clashes.
const GNOME_SCHEMAS = [
    'org.gnome.shell.keybindings',
    'org.gnome.desktop.wm.keybindings',
    'org.gnome.mutter.keybindings',
    'org.gnome.mutter.wayland.keybindings',
    'org.gnome.settings-daemon.plugins.media-keys',
];

const MODIFIER_KEYS = [
    Gdk.KEY_Shift_L, Gdk.KEY_Shift_R, Gdk.KEY_Control_L, Gdk.KEY_Control_R,
    Gdk.KEY_Alt_L, Gdk.KEY_Alt_R, Gdk.KEY_Super_L, Gdk.KEY_Super_R,
    Gdk.KEY_Meta_L, Gdk.KEY_Meta_R, Gdk.KEY_ISO_Level3_Shift,
    Gdk.KEY_Caps_Lock, Gdk.KEY_Num_Lock,
];

// One spelling for each shortcut, however it was written.
export function normalize(accelerator) {
    const [ok, key, mods] = Gtk.accelerator_parse(accelerator);
    return ok && key ? Gtk.accelerator_name(Gdk.keyval_to_lower(key), mods) : null;
}

const canvasKeys = () => SHORTCUTS.flatMap(([, items]) => items);

// Names of GNOME's own settings that use the shortcut.
export function gnomeUses(accelerator) {
    const source = Gio.SettingsSchemaSource.get_default();
    const uses = [];
    for (const id of GNOME_SCHEMAS) {
        const schema = source.lookup(id, true);
        if (!schema)
            continue;
        const settings = new Gio.Settings({settings_schema: schema});
        for (const key of schema.list_keys()) {
            if (schema.get_key(key).get_value_type().dup_string() === 'as' &&
                settings.get_strv(key).some(a => normalize(a) === accelerator))
                uses.push(key);
        }
    }
    return uses;
}

// Why a shortcut might be a bad idea, in words.
export function warnings(settings, key, accelerator) {
    const result = [];
    for (const [other, title] of canvasKeys()) {
        if (other !== key && settings.get_strv(other).some(a => normalize(a) === accelerator))
            result.push(`Used for “${title}” now; it will be removed from there.`);
    }
    const uses = gnomeUses(accelerator);
    if (uses.length) {
        result.push(`GNOME uses this itself (${uses.join(', ')}). ` +
            'It may not work unless you free it in GNOME Settings.');
    }
    const [, , mods] = Gtk.accelerator_parse(accelerator);
    if (!(mods & Gdk.ModifierType.SUPER_MASK)) {
        result.push('No Super in it: these keys will no longer reach any app. ' +
            'Browsers, terminals and editors use keys like these.');
    }
    return result;
}

function assign(settings, key, accelerator) {
    for (const [other] of canvasKeys()) {
        const kept = settings.get_strv(other).filter(a => normalize(a) !== accelerator);
        if (other !== key && kept.length !== settings.get_strv(other).length)
            settings.set_strv(other, kept);
    }
    settings.set_strv(key, [accelerator]);
}

// The shortcut a key press stands for, or null if it cannot be one.
function pressed(display, keyval, keycode, state) {
    const mods = state & Gtk.accelerator_get_default_mod_mask();
    // With Shift held, name the key itself: "1", not "!".
    if (mods & Gdk.ModifierType.SHIFT_MASK) {
        const [ok, plain] = display.translate_key(keycode, 0, 0);
        if (ok)
            keyval = plain;
    }
    if (keyval === Gdk.KEY_ISO_Left_Tab)
        keyval = Gdk.KEY_Tab;
    const strong = Gdk.ModifierType.CONTROL_MASK | Gdk.ModifierType.ALT_MASK |
        Gdk.ModifierType.SUPER_MASK;
    // A plain letter would be taken from every text field.
    if (!(mods & strong) && !(keyval >= Gdk.KEY_F1 && keyval <= Gdk.KEY_F35))
        return null;
    return Gtk.accelerator_name(Gdk.keyval_to_lower(keyval), mods);
}

function record(parent, settings, key, title) {
    const label = new Gtk.Label({
        label: 'Press the new keys\n\nEsc: cancel    Backspace: remove the shortcut',
        wrap: true, justify: Gtk.Justification.CENTER,
    });
    const buttons = new Gtk.Box({spacing: 12, halign: Gtk.Align.CENTER, visible: false});
    const cancel = new Gtk.Button({label: 'Cancel'});
    const confirm = new Gtk.Button({label: 'Assign anyway', css_classes: ['suggested-action']});
    buttons.append(cancel);
    buttons.append(confirm);
    const content = new Gtk.Box({
        orientation: Gtk.Orientation.VERTICAL, spacing: 18,
        margin_top: 24, margin_bottom: 24, margin_start: 24, margin_end: 24,
        valign: Gtk.Align.CENTER, vexpand: true,
    });
    content.append(new Gtk.Label({label: title, wrap: true, css_classes: ['title-3']}));
    content.append(label);
    content.append(buttons);
    const dialog = new Gtk.Window({
        title: 'Shortcut', modal: true, transient_for: parent,
        default_width: 440, default_height: 260, child: content,
    });

    let waiting = null; // a shortcut that needs a yes first
    cancel.connect('clicked', () => dialog.close());
    confirm.connect('clicked', () => {
        assign(settings, key, waiting);
        dialog.close();
    });
    const keys = new Gtk.EventControllerKey({propagation_phase: Gtk.PropagationPhase.CAPTURE});
    keys.connect('key-pressed', (_c, keyval, keycode, state) => {
        // While asking, keys work the buttons.
        if (waiting)
            return false;
        if (MODIFIER_KEYS.includes(keyval))
            return true;
        const plain = !(state & Gtk.accelerator_get_default_mod_mask());
        if (plain && keyval === Gdk.KEY_Escape) {
            dialog.close();
        } else if (plain && keyval === Gdk.KEY_BackSpace) {
            settings.set_strv(key, []);
            dialog.close();
        } else {
            const accelerator = pressed(dialog.get_display(), keyval, keycode, state);
            if (!accelerator) {
                label.label = 'Press it together with Ctrl, Alt or Super.';
                return true;
            }
            const problems = warnings(settings, key, accelerator);
            if (!problems.length) {
                assign(settings, key, accelerator);
                dialog.close();
            } else {
                waiting = accelerator;
                const [, code, mods] = Gtk.accelerator_parse(accelerator);
                label.label = `${Gtk.accelerator_get_label(code, mods)}\n\n` +
                    problems.join('\n\n');
                buttons.visible = true;
            }
        }
        return true;
    });
    dialog.add_controller(keys);
    // So that GNOME hands over shortcuts it would otherwise act on itself.
    dialog.connect('map', () => dialog.get_surface()?.inhibit_system_shortcuts?.(null));
    dialog.connect('close-request', () => {
        dialog.get_surface()?.restore_system_shortcuts?.();
        return false;
    });
    dialog.present();
}

function shortcutRow(settings, parent, key, title) {
    const row = new Adw.ActionRow({title, activatable: true});
    const shown = new Gtk.Label({css_classes: ['dim-label']});
    const reset = new Gtk.Button({
        icon_name: 'lemnis-reset-symbolic', tooltip_text: 'Reset to default',
        valign: Gtk.Align.CENTER, css_classes: ['flat'],
    });
    row.add_suffix(shown);
    row.add_suffix(reset);
    const update = () => {
        const names = settings.get_strv(key).map(accelerator => {
            const [ok, code, mods] = Gtk.accelerator_parse(accelerator);
            return ok ? Gtk.accelerator_get_label(code, mods) : accelerator;
        });
        shown.label = names.join(', ') || 'None';
        reset.sensitive = settings.get_user_value(key) !== null;
    };
    settings.connect(`changed::${key}`, update);
    update();
    row.connect('activated', () => record(parent, settings, key, title));
    reset.connect('clicked', () => {
        // The default may have been given to another action meanwhile.
        const [first] = settings.get_default_value(key).deepUnpack();
        settings.reset(key);
        const accelerator = first && normalize(first);
        for (const [other] of canvasKeys()) {
            if (other !== key && accelerator) {
                const kept = settings.get_strv(other).filter(a => normalize(a) !== accelerator);
                if (kept.length !== settings.get_strv(other).length)
                    settings.set_strv(other, kept);
            }
        }
    });
    return row;
}

export function shortcutsPage(settings, window) {
    const page = new Adw.PreferencesPage({
        title: 'Shortcuts', icon_name: 'lemnis-shortcuts-symbolic',
    });
    SHORTCUTS.forEach(([title, items], i) => {
        const group = new Adw.PreferencesGroup({
            title,
            description: i ? '' : 'Click a row to change it. The Super key alone opens ' +
                'the app menu; turn that off on the “Canvas” page.',
        });
        items.forEach(([key, name]) => group.add(shortcutRow(settings, window, key, name)));
        page.add(group);
    });
    return page;
}
