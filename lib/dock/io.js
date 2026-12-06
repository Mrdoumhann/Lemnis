// A file's text, without blocking the Shell.
import Gio from 'gi://Gio';

export function readText(path, cancellable) {
    return new Promise((resolve, reject) => {
        Gio.File.new_for_path(path).load_contents_async(cancellable, (file, result) => {
            try {
                resolve(new TextDecoder().decode(file.load_contents_finish(result)[1]));
            } catch (e) {
                reject(e);
            }
        });
    });
}
