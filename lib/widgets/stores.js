// The folders widgets keep things in: under gnome-canvas in the user's data
// and cache folders. When a widget is removed, its folder goes, without
// holding up the Shell.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

export const dataFolder = (...parts) =>
    GLib.build_filenamev([GLib.get_user_data_dir(), 'gnome-canvas', ...parts]);
export const cacheFolder = (...parts) =>
    GLib.build_filenamev([GLib.get_user_cache_dir(), 'gnome-canvas', ...parts]);

const BATCH = 64;

const call = (start, finish) => new Promise((done, fail) => {
    start((source, result) => {
        try {
            done(finish(source, result));
        } catch (e) {
            fail(e);
        }
    });
});

const gone = e => e?.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.NOT_FOUND);

// Delete a file or a folder with all in it; links themselves, never what they
// point to.
async function remove(file) {
    let info;
    try {
        info = await call(cb => file.query_info_async('standard::type',
            Gio.FileQueryInfoFlags.NOFOLLOW_SYMLINKS, GLib.PRIORITY_LOW, null, cb),
        (f, r) => f.query_info_finish(r));
    } catch (e) {
        if (gone(e))
            return;
        throw e;
    }
    if (info.get_file_type() === Gio.FileType.DIRECTORY) {
        const children = await call(cb => file.enumerate_children_async('standard::name',
            Gio.FileQueryInfoFlags.NOFOLLOW_SYMLINKS, GLib.PRIORITY_LOW, null, cb),
        (f, r) => f.enumerate_children_finish(r));
        for (;;) {
            const infos = await call(cb => children.next_files_async(BATCH, GLib.PRIORITY_LOW,
                null, cb), (c, r) => c.next_files_finish(r));
            if (!infos.length)
                break;
            for (const child of infos)
                await remove(file.get_child(child.get_name()));
        }
        children.close(null);
    }
    try {
        await call(cb => file.delete_async(GLib.PRIORITY_LOW, null, cb),
            (f, r) => f.delete_finish(r));
    } catch (e) {
        if (!gone(e))
            throw e;
    }
}

// Delete one of the widgets' own folders and everything in it. Resolves when
// it is gone; never rejects.
export async function removeFolder(path) {
    const roots = [dataFolder(), cacheFolder()];
    if (!roots.some(root => path.startsWith(`${root}/`)) || path.includes('/../')) {
        console.error(`gnome-canvas: not removing ${path}: not a widget's folder`);
        return;
    }
    try {
        await remove(Gio.File.new_for_path(path));
    } catch (e) {
        console.warn(`gnome-canvas: ${path} could not be removed: ${e.message}`);
    }
}
