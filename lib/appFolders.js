// GNOME's own app folders, read and written as its app grid does, so that a
// folder is the same one there and here.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';

const SCHEMA = 'org.gnome.desktop.app-folders';

export class AppFolders {
    // changed(): something about the folders changed, here or elsewhere.
    constructor(changed) {
        this._changed = changed;
        this._settings = new Gio.Settings({schema_id: SCHEMA});
        this._watched = new Map(); // id -> its settings
        this._settings.connectObject('changed::folder-children', () => this._changed(), this);
    }

    _newSettings(id) {
        return new Gio.Settings({
            schema_id: `${SCHEMA}.folder`,
            path: `${this._settings.path}folders/${id}/`,
        });
    }

    _folder(id) {
        let folder = this._watched.get(id);
        if (!folder) {
            folder = this._newSettings(id);
            folder.connectObject('changed', () => this._changed(), this);
            this._watched.set(id, folder);
        }
        return folder;
    }

    _name(folder) {
        const name = folder.get_string('name');
        // GNOME's own folders store the name of a file with the translations.
        const translated = folder.get_boolean('translate')
            ? Shell.util_get_translated_folder_name(name) : null;
        return translated ?? name;
    }

    // The folders that have something in them, in GNOME's order:
    // [{id, name, apps}]. installed: the apps there are to be shown.
    list(installed) {
        const byId = new Map(installed.map(app => [app.get_id(), app]));
        return this._settings.get_strv('folder-children')
            .map(id => {
                const folder = this._folder(id);
                return {id, name: this._name(folder), apps: this._apps(folder, byId)};
            })
            .filter(folder => folder.apps.length > 0);
    }

    // What is listed in it, and what belongs to one of its categories, less
    // what has been taken out.
    _apps(folder, byId) {
        const excluded = new Set(folder.get_strv('excluded-apps'));
        const categories = folder.get_strv('categories');
        const ids = [...folder.get_strv('apps')];
        if (categories.length) {
            for (const [id, app] of byId) {
                const own = app.get_app_info()?.get_categories()?.split(';') ?? [];
                if (own.some(c => c && categories.includes(c)))
                    ids.push(id);
            }
        }
        return [...new Set(ids)].filter(id => !excluded.has(id) && byId.has(id))
            .map(id => byId.get(id));
    }

    create(name, appIds) {
        const id = GLib.uuid_string_random();
        // Written in one go, by an object of its own: one that has been told to
        // delay() keeps delaying.
        const fresh = this._newSettings(id);
        fresh.delay();
        fresh.set_string('name', name);
        fresh.set_strv('apps', appIds);
        fresh.apply();
        this._settings.set_strv('folder-children',
            [...this._settings.get_strv('folder-children'), id]);
        return id;
    }

    add(id, appId) {
        const folder = this._folder(id);
        const apps = folder.get_strv('apps');
        if (!apps.includes(appId))
            folder.set_strv('apps', [...apps, appId]);
        const excluded = folder.get_strv('excluded-apps');
        if (excluded.includes(appId))
            folder.set_strv('excluded-apps', excluded.filter(other => other !== appId));
    }

    // The folder goes with its last app.
    remove(id, appId, installed) {
        const current = this.list(installed).find(f => f.id === id);
        if (current && current.apps.every(app => app.get_id() === appId)) {
            this.dissolve(id);
            return;
        }
        const folder = this._folder(id);
        folder.set_strv('apps', folder.get_strv('apps').filter(other => other !== appId));
        // Or its category would bring it back.
        if (folder.get_strv('categories').length) {
            folder.set_strv('excluded-apps',
                [...new Set([...folder.get_strv('excluded-apps'), appId])]);
        }
    }

    rename(id, name) {
        const folder = this._folder(id);
        folder.set_string('name', name);
        folder.set_boolean('translate', false);
    }

    // Its apps stand by themselves again.
    dissolve(id) {
        this._settings.set_strv('folder-children',
            this._settings.get_strv('folder-children').filter(other => other !== id));
        const folder = this._folder(id);
        folder.disconnectObject(this);
        this._watched.delete(id);
        // With every key reset, nothing of it is left.
        for (const key of folder.settings_schema.list_keys())
            folder.reset(key);
    }

    destroy() {
        this._settings.disconnectObject(this);
        for (const folder of this._watched.values())
            folder.disconnectObject(this);
        this._watched.clear();
    }
}
