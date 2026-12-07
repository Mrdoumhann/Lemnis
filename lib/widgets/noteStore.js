// The notes, each in a file of its own in ~/.local/share/gnome-canvas/notes
// (for this user only): <id>.json. No widget owns the folder: removing one
// never removes a note. A note goes only when it is deleted from the list.
//
// Written a moment after it changed, by writing a new file and putting it in
// the old one's place, so that a file is always whole. One that cannot be
// read is set aside (<id>.json.unreadable), never written over; nothing is
// written before the notes are read.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {dataFolder} from './stores.js';
import {cleanNote, ID, listed, MAX_NOTES, noteFile} from './notesData.js';

const SAVE_MS = 500;

const folder = () => dataFolder('notes');
const fileOf = id => Gio.File.new_for_path(GLib.build_filenamev([folder(), `${id}.json`]));

const call = (start, finish) => new Promise((done, fail) => {
    start((source, result) => {
        try {
            done(finish(source, result));
        } catch (e) {
            fail(e);
        }
    });
});

export class NoteStore {
    constructor() {
        this._notes = new Map();
        this._dirty = new Set();
        this._writing = new Set();
        this._saveId = 0;
        this._cancellable = new Gio.Cancellable();
        this.ready = false;
        this._listeners = new Set();
    }

    // Told when a note is made, changed or deleted.
    listen(callback) {
        this._listeners.add(callback);
        return () => this._listeners.delete(callback);
    }

    _tell() {
        for (const callback of this._listeners) {
            try {
                callback();
            } catch (e) {
                console.error(e, 'gnome-canvas: a note list failed');
            }
        }
    }

    async load() {
        GLib.mkdir_with_parents(folder(), 0o700);
        const dir = Gio.File.new_for_path(folder());
        const children = await call(cb => dir.enumerate_children_async('standard::name',
            Gio.FileQueryInfoFlags.NOFOLLOW_SYMLINKS, GLib.PRIORITY_DEFAULT, this._cancellable, cb),
        (f, r) => f.enumerate_children_finish(r));
        const names = [];
        for (;;) {
            const infos = await call(cb => children.next_files_async(64, GLib.PRIORITY_DEFAULT,
                this._cancellable, cb), (c, r) => c.next_files_finish(r));
            if (!infos.length)
                break;
            names.push(...infos.map(i => i.get_name()));
        }
        children.close(null);
        for (const name of names) {
            const id = name.match(/^(.+)\.json$/)?.[1];
            if (!id || !ID.test(id))
                continue;
            const file = fileOf(id);
            let note = null;
            try {
                const [, bytes] = await call(cb => file.load_contents_async(this._cancellable, cb),
                    (f, r) => f.load_contents_finish(r));
                const data = JSON.parse(new TextDecoder().decode(bytes));
                note = data?.id === id ? cleanNote(data) : null;
            } catch (e) {
                if (e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED))
                    throw e;
            }
            if (note) {
                this._notes.set(id, note);
            } else {
                // Kept for whoever wants it; a note of that id starts anew.
                try {
                    await call(cb => file.move_async(Gio.File.new_for_path(`${file.get_path()}.unreadable`),
                        Gio.FileCopyFlags.OVERWRITE, GLib.PRIORITY_DEFAULT, this._cancellable, null, cb),
                    (f, r) => f.move_finish(r));
                } catch (e) {
                    console.warn(`gnome-canvas: note ${id} cannot be read: ${e.message}`);
                    // Not written over: no note of that id this time.
                    this._notes.set(id, null);
                }
            }
        }
        this.ready = true;
        this._tell();
    }

    get(id) {
        return this._notes.get(id) ?? null;
    }

    has(id) {
        return this._notes.has(id);
    }

    // Latest changed first; with `words`, those that have them.
    list(words = '') {
        return listed([...this._notes.values()].filter(Boolean), words);
    }

    get full() {
        return this._notes.size >= MAX_NOTES;
    }

    // A note made now, or put here as it is (moved from a widget): resolves
    // once it is written.
    add(fields) {
        if (!this.ready)
            throw new Error('the notes are not read yet');
        const now = Date.now();
        const id = fields.id ?? `note-${GLib.uuid_string_random().slice(0, 8)}`;
        if (this._notes.has(id))
            return Promise.resolve(this._notes.get(id));
        const note = cleanNote({created: now, updated: now, ...fields, id}, now);
        this._notes.set(id, note);
        this._tell();
        return this._write(id).then(() => note);
    }

    // Its text, look or place changed (the note object itself was changed).
    changed(note, {edited = true} = {}) {
        if (!this.ready || this._notes.get(note?.id) !== note)
            return;
        if (edited)
            note.updated = Date.now();
        this._dirty.add(note.id);
        // The list is told when it is written, not at every key.
        if (!this._saveId) {
            this._saveId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, SAVE_MS, () => {
                this._saveId = 0;
                this._flush();
                return GLib.SOURCE_REMOVE;
            });
        }
    }

    _flush() {
        if (this._dirty.size)
            this._tell();
        for (const id of [...this._dirty]) {
            this._dirty.delete(id);
            this._write(id).catch(e =>
                console.error(e, `gnome-canvas: note ${id} could not be written`));
        }
    }

    async _write(id) {
        // One write at a time for a note: changes meanwhile are written after.
        if (this._writing.has(id)) {
            this._dirty.add(id);
            return;
        }
        const note = this._notes.get(id);
        if (!note)
            return;
        this._writing.add(id);
        try {
            const bytes = new GLib.Bytes(new TextEncoder().encode(noteFile(note)));
            await call(cb => fileOf(id).replace_contents_bytes_async(bytes, null, false,
                Gio.FileCreateFlags.PRIVATE | Gio.FileCreateFlags.REPLACE_DESTINATION, null, cb),
            (f, r) => f.replace_contents_finish(r));
        } finally {
            this._writing.delete(id);
        }
        // Deleted while it was being written: the file goes after all.
        if (!this._notes.has(id)) {
            await this._deleteFile(id);
            return;
        }
        if (this._dirty.has(id) && !this._saveId) {
            this._dirty.delete(id);
            await this._write(id);
        }
    }

    // Deleted from the list: gone, file and all.
    async remove(id) {
        if (!this._notes.get(id))
            return;
        this._notes.delete(id);
        this._dirty.delete(id);
        this._tell();
        // Being written: deleted when that is done.
        if (!this._writing.has(id))
            await this._deleteFile(id);
    }

    async _deleteFile(id) {
        try {
            await call(cb => fileOf(id).delete_async(GLib.PRIORITY_DEFAULT, null, cb),
                (f, r) => f.delete_finish(r));
        } catch (e) {
            if (!e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.NOT_FOUND))
                console.error(e, `gnome-canvas: note ${id} could not be deleted`);
        }
    }

    // Lemnis stops: what changed is written now (the Shell goes on).
    destroy() {
        if (this._saveId)
            GLib.source_remove(this._saveId);
        this._saveId = 0;
        if (this.ready)
            this._flush();
        this._cancellable.cancel();
        this._listeners.clear();
    }
}
