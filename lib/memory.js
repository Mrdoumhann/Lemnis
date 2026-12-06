// Remembers where each app's windows were on the canvas, so that they come back
// there when the app is opened again. Only the app's id and the rects are
// stored, in the order the windows were seen; no titles.
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';

import {isRect, loadJson, saveJson} from './store.js';

const SAVE_MS = 1000;
const WINDOWS_PER_APP = 8;

export class LayoutMemory {
    constructor(canvas, settings) {
        this._canvas = canvas;
        this._settings = settings;
        this._claims = new Map(); // entry -> its slot in _data
        this._saveId = 0;
        this._load();
        // "Forget" in the preferences empties the setting.
        settings.connectObject('changed::layout-data', () => {
            if (settings.get_string('layout-data') === '{}') {
                this._data = {};
                this._claims.clear();
            }
        }, this);
        this.schedule();
    }

    _load() {
        this._data = {};
        const saved = loadJson(this._settings, 'layout-data', {});
        for (const [id, slots] of Object.entries(saved)) {
            if (Array.isArray(slots))
                this._data[id] = slots.filter(isRect).slice(0, WINDOWS_PER_APP);
        }
    }

    get _enabled() {
        return this._settings.get_boolean('layout-memory');
    }

    _appId(win) {
        const id = Shell.WindowTracker.get_default().get_window_app(win)?.get_id();
        // "window:N" ids stand for windows without an app and do not last.
        return (id && !id.startsWith('window:') ? id : win.get_wm_class()) || null;
    }

    // Pop-ups go where their owner is, so they have no place to remember.
    _tracked({win, popup}) {
        return !popup && win.get_window_type() === Meta.WindowType.NORMAL &&
            !win.get_transient_for();
    }

    // The first of the app's slots that no open window is using.
    _freeSlot(id) {
        const used = new Set(this._claims.values());
        return this._data[id]?.find(slot => !used.has(slot)) ?? null;
    }

    // The remembered rect for a new window, or null.
    claim(entry) {
        if (!this._enabled || !this._tracked(entry))
            return null;
        const id = this._appId(entry.win);
        const slot = id && this._freeSlot(id);
        if (!slot)
            return null;
        this._claims.set(entry, slot);
        return {...slot};
    }

    forget(entry) {
        this._claims.delete(entry);
    }

    schedule() {
        if (this._saveId || !this._enabled)
            return;
        this._saveId = GLib.timeout_add(GLib.PRIORITY_DEFAULT_IDLE, SAVE_MS, () => {
            // While a window is being moved, once it is let go.
            if (this._canvas.grabbed)
                return GLib.SOURCE_CONTINUE;
            this._saveId = 0;
            this._save();
            return GLib.SOURCE_REMOVE;
        });
    }

    _save() {
        if (!this._enabled)
            return;
        const pinned = this._canvas.userPinnedWindows().filter(e => !e.win.minimized);
        for (const entry of [...this._canvas.arrangedWindows(), ...pinned]) {
            if (!this._tracked(entry))
                continue;
            let slot = this._claims.get(entry);
            if (!slot) {
                const id = this._appId(entry.win);
                if (!id)
                    continue;
                slot = this._freeSlot(id);
                if (!slot) {
                    const slots = Object.hasOwn(this._data, id)
                        ? this._data[id] : (this._data[id] = []);
                    if (slots.length >= WINDOWS_PER_APP)
                        continue;
                    slot = {};
                    slots.push(slot);
                }
                this._claims.set(entry, slot);
            }
            // One pinned to the screen keeps its place there.
            const r = entry.userPinned ? entry.win.get_frame_rect()
                : this._canvas.worldRect(entry);
            Object.assign(slot, {
                x: Math.round(r.x), y: Math.round(r.y),
                width: Math.round(r.width), height: Math.round(r.height),
            });
            if (entry.userPinned)
                slot.pinned = true;
            else
                delete slot.pinned;
        }
        saveJson(this._settings, 'layout-data', this._data);
    }

    // Called before the canvas gathers the windows back onto the screen.
    destroy() {
        if (this._saveId) {
            GLib.source_remove(this._saveId);
            this._saveId = 0;
            this._save();
        }
        this._settings.disconnectObject(this);
        this._claims.clear();
    }
}
