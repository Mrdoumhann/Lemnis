// Reading pictures for the widgets: in the background, no bigger than they are
// shown, and never one too big for memory.
import Cogl from 'gi://Cogl';
import GdkPixbuf from 'gi://GdkPixbuf';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';

import {HEAD_BYTES, pictureSize} from './pictureSize.js';

// Sizes pictures are read at: the smallest one at least as big as shown.
const SIZES = [128, 256, 512, 1024, 2048, 4096];
// Pictures with more pixels than this are not opened: a small file can hold a
// picture too big for memory. Each is opened whole before it is made smaller
// (GdkPixbuf does so even for a JPEG here), for a moment three or four bytes a
// pixel.
const MAX_PIXELS = 100e6;
// So many are opened at a time, at most: a board asks for all of its own.
const AT_ONCE = 2;
const waiting = [];
let opening = 0;

// Wait for a turn to open one; false if cancelled meanwhile.
function turn(cancellable) {
    if (opening < AT_ONCE) {
        opening++;
        return Promise.resolve(true);
    }
    return new Promise(done => waiting.push({done, cancellable}));
}

function done() {
    for (;;) {
        const next = waiting.shift();
        if (!next) {
            opening--;
            return;
        }
        if (!next.cancellable?.is_cancelled()) {
            next.done(true);
            return;
        }
        next.done(false);
    }
}

const cogl = () => global.stage.context.get_backend().get_cogl_context();

export const bucket = size => SIZES.find(s => s >= size) ?? SIZES.at(-1);

// A picture's size and kind, from its file's first bytes; from GdkPixbuf for
// kinds not known there. Null if it is not a picture, or one too big to open.
// The stream, if given, is left at its start.
export async function pictureInfo(path, cancellable, stream = null) {
    const call = (start, finish) => new Promise((done, fail) => start((s, r) => {
        try {
            done(finish(s, r));
        } catch (e) {
            fail(e);
        }
    }));
    let info = null;
    try {
        const file = Gio.File.new_for_path(path);
        const input = stream ?? await call(cb => file.read_async(GLib.PRIORITY_DEFAULT,
            cancellable, cb), (f, r) => f.read_finish(r));
        const head = await call(cb => input.read_bytes_async(HEAD_BYTES, GLib.PRIORITY_DEFAULT,
            cancellable, cb), (i, r) => i.read_bytes_finish(r));
        if (stream)
            stream.seek(0, GLib.SeekType.SET, cancellable);
        else
            input.close_async(GLib.PRIORITY_DEFAULT, null, null);
        info = pictureSize(head.toArray());
        // GdkPixbuf opens it whole to say: in turn, as when it is read (a
        // stream given is from readPicture, which has its turn already).
        if (!info) {
            if (!stream && !await turn(cancellable))
                return null;
            try {
                info = await call(cb => GdkPixbuf.Pixbuf.get_file_info_async(path, cancellable, cb),
                    (_s, r) => {
                        const [format, width, height] = GdkPixbuf.Pixbuf.get_file_info_finish(r);
                        return format ? {width, height, kind: format.get_name()} : null;
                    });
            } finally {
                if (!stream)
                    done();
            }
        }
    } catch (e) {
        if (!e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED))
            console.warn(`gnome-canvas: could not read ${path}: ${e.message}`);
        return null;
    }
    if (!info || !(info.width > 0 && info.height > 0))
        return null;
    if (info.width * info.height > MAX_PIXELS) {
        console.warn(`gnome-canvas: ${path} is too big to show (${info.width}×${info.height})`);
        return null;
    }
    return info;
}

// The picture at a path, at most `size` pixels wide and high (and no bigger
// than it is), turned as its camera said. Resolves to {content, width, height}
// with the picture's own full size, or null.
export async function readPicture(path, size, cancellable) {
    if (!await turn(cancellable))
        return null;
    try {
        return await open(path, size, cancellable);
    } finally {
        done();
    }
}

async function open(path, size, cancellable) {
    const file = Gio.File.new_for_path(path);
    let stream;
    try {
        stream = await new Promise((done, fail) => file.read_async(GLib.PRIORITY_DEFAULT,
            cancellable, (f, r) => {
                try {
                    done(f.read_finish(r));
                } catch (e) {
                    fail(e);
                }
            }));
    } catch {
        return null;
    }
    const full = await pictureInfo(path, cancellable, stream);
    if (!full) {
        stream.close_async(GLib.PRIORITY_DEFAULT, null, null);
        return null;
    }
    const scale = Math.min(1, size / Math.max(full.width, full.height));
    return new Promise(resolve => {
        GdkPixbuf.Pixbuf.new_from_stream_at_scale_async(stream,
            Math.max(1, Math.round(full.width * scale)),
            Math.max(1, Math.round(full.height * scale)), true, cancellable,
            (_p, result) => {
                stream.close_async(GLib.PRIORITY_DEFAULT, null, null);
                try {
                    let pixbuf = GdkPixbuf.Pixbuf.new_from_stream_finish(result);
                    pixbuf = pixbuf.apply_embedded_orientation() ?? pixbuf;
                    const w = pixbuf.get_width(), h = pixbuf.get_height();
                    const content = St.ImageContent.new_with_preferred_size(w, h);
                    content.set_bytes(cogl(), pixbuf.read_pixel_bytes(),
                        pixbuf.get_has_alpha() ? Cogl.PixelFormat.RGBA_8888
                            : Cogl.PixelFormat.RGB_888,
                        w, h, pixbuf.get_rowstride());
                    // Turned a quarter, it is as wide as it was high.
                    const turned = (w > h) !== (full.width > full.height) &&
                        full.width !== full.height;
                    resolve({content, width: turned ? full.height : full.width,
                        height: turned ? full.width : full.height});
                } catch (e) {
                    if (!e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED))
                        console.warn(`gnome-canvas: could not read ${path}: ${e.message}`);
                    resolve(null);
                }
            });
    });
}
