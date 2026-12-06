// The YouTube widget. The Shell cannot show web pages or play video, so this
// widget is a window of its own (apps/youtube.js), started and placed by
// Lemnis: on the canvas where it was left, or pinned to the screen, and in
// front of every window if asked. Its bar has the same pin, in-front and
// remove buttons as the other widgets'; they are sent here, as lines of JSON.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import {markOwn} from '../ownWindows.js';
import {THEME_KEYS} from '../themes.js';
import {showToast} from '../toast.js';
import {cleanYouTube} from './data.js';

// How long to wait for its window, and for the canvas to have placed it.
const PLACE_TRIES = 100;
const PLACE_MS = 50;
const REMEMBER_MS = 300;
const MIN_SIDE = 160;
// A new widget's height over its width.
const LIST_SHAPE = 560 / 440;
// A video's width over its height, as far as it goes either way.
const RATIO = {least: 0.25, most: 4};
// Should its window stop by itself, it is started again this many times, the
// first after this long and each later twice as long after the one before.
const RESTARTS = 3;
const RESTART_MS = 2000;

// The sign-in, cookies and pages it keeps, gone: when it is removed, here or by
// a change to the settings. The window must be closed first.
export class YouTube {
    constructor(widget, context) {
        this._widget = widget;
        this._context = context;
        this._canvas = context.canvas;
        this._win = null;
        this._process = null;
        this._timers = new Set();
        this._restarts = 0;
        // What is still to be said to it, one line at a time.
        this._queue = [];
        this._writing = false;
        // A video's width over its height, while one is shown; the size the
        // list had before.
        this._ratio = 0;
        this._listSize = null;
        global.display.connectObject(
            'window-created', (_d, win) => this._own(win),
            'grab-op-begin', (_d, win) => {
                if (win && win === this._win)
                    this._grabbed = win.get_frame_rect();
            },
            'grab-op-end', (_d, win) => {
                if (win && win === this._win && this._grabbed) {
                    const before = this._grabbed;
                    this._grabbed = null;
                    this._fitRatio(before);
                }
            }, this);
        for (const key of THEME_KEYS)
            context.settings.connectObject(`changed::${key}`, () => this._sendTheme(), this);
        this._start();
    }

    owns(win) {
        return !!win && win === this._win;
    }

    _start() {
        const script = GLib.build_filenamev([this._context.path, 'apps', 'youtube.js']);
        try {
            this._process = Gio.Subprocess.new(['gjs', '-m', script, this._context.path,
                this._widget.url || '', String(this._widget.width), String(this._widget.height)],
            Gio.SubprocessFlags.STDIN_PIPE | Gio.SubprocessFlags.STDOUT_PIPE);
        } catch (e) {
            console.error(e, 'gnome-canvas: the YouTube widget could not start');
            return;
        }
        this._pid = Number(this._process.get_identifier());
        this._stdin = this._process.get_stdin_pipe();
        this._queue = [];
        this._writing = false;
        this._stdout = new Gio.DataInputStream({base_stream: this._process.get_stdout_pipe()});
        this._read();
        // Should it stop by itself, it is started again a few times; then the
        // widget goes.
        const process = this._process;
        process.wait_async(null, () => {
            if (this._process !== process)
                return;
            this._process = this._stdin = this._stdout = null;
            if (this._restarts >= RESTARTS) {
                showToast('The YouTube widget stopped, and was removed. Add it again to try once more.');
                this._context.close();
                return;
            }
            this._later(RESTART_MS * 2 ** this._restarts++, () => this._start());
        });
        this._sendTheme();
        this._sendState();
    }

    _read() {
        const stdout = this._stdout;
        stdout.read_line_async(GLib.PRIORITY_DEFAULT, null, (_s, result) => {
            let line;
            try {
                [line] = stdout.read_line_finish_utf8(result);
            } catch {
                line = null;
            }
            if (line === null || this._stdout !== stdout)
                return;
            try {
                this._onMessage(JSON.parse(line));
            } catch (e) {
                console.warn(`gnome-canvas: YouTube widget said ${line.slice(0, 200)}: ${e.message}`);
            }
            this._read();
        });
    }

    // One line at a time: a stream takes no second write while one is going.
    _send(message) {
        if (!this._stdin)
            return;
        this._queue.push(`${JSON.stringify(message)}\n`);
        this._writeNext();
    }

    _writeNext() {
        const stdin = this._stdin;
        if (this._writing || !stdin || !this._queue.length)
            return;
        this._writing = true;
        const bytes = new TextEncoder().encode(this._queue.shift());
        stdin.write_all_async(bytes, GLib.PRIORITY_DEFAULT, null, (_s, result) => {
            if (stdin !== this._stdin)
                return;
            this._writing = false;
            try {
                stdin.write_all_finish(result);
            } catch (e) {
                // Gone: it is started again, or removed.
                this._queue = [];
                return;
            }
            this._writeNext();
        });
    }

    _sendTheme() {
        const t = this._context.theme();
        this._send({type: 'theme', panel: t.panel, text: t.text, accent: t.accent,
            onAccent: t.onAccent});
    }

    _sendState() {
        this._send({type: 'state', pinned: this._widget.pinned, above: this._widget.onTop});
    }

    _onMessage(message) {
        const entry = this._win ? this._canvas.entryFor(this._win) : null;
        switch (message.type) {
        case 'pin':
            if (entry) {
                if (entry.userPinned)
                    this._canvas.unpin(entry);
                else
                    this._canvas.pin(entry);
                this._remember();
            }
            break;
        case 'above':
            this._widget.onTop = !this._widget.onTop;
            this._applyAbove();
            this._context.save();
            break;
        // Closed: the widget goes.
        case 'close':
            this._context.close();
            return;
        case 'ratio': {
            const ratio = Number(message.ratio) || 0;
            this._setRatio(ratio > 0 ? Math.min(Math.max(ratio, RATIO.least), RATIO.most) : 0,
                Math.min(Math.max(Number(message.extra) || 0, 0), 200));
            break;
        }
        case 'url': {
            const url = cleanYouTube(message.url);
            if (url && url !== this._widget.url) {
                this._widget.url = url;
                this._context.save();
            }
            break;
        }
        }
        this._sendState();
    }

    // ---- its window -------------------------------------------------------

    _own(win) {
        if (this._win || !this._pid || win.get_pid() !== this._pid)
            return;
        this._win = win;
        // It is up: should it stop later, it may be started again as often.
        this._restarts = 0;
        markOwn(win);
        win.connectObject(
            'position-changed', () => this._rememberSoon(),
            'size-changed', () => this._rememberSoon(),
            'unmanaged', () => {
                markOwn(win, false);
                this._win = null;
            }, this);
        this._placeWhenReady(0);
    }

    // Once the canvas has taken it in and given it the place it gives new
    // windows: then where it was left.
    _placeWhenReady(tries) {
        const entry = this._win ? this._canvas.entryFor(this._win) : null;
        if ((!entry || entry.arriving) && tries < PLACE_TRIES) {
            this._later(PLACE_MS, () => this._placeWhenReady(tries + 1));
            return;
        }
        if (!entry)
            return;
        const {x, y, width, height, pinned} = this._widget;
        this._placing = true;
        if (pinned)
            this._canvas.pin(entry, {x, y, width, height});
        else
            this._canvas.reshape(entry, {x, y, width, height});
        this._placing = false;
        this._applyAbove();
        this._sendState();
    }

    // ---- a video's shape ---------------------------------------------------
    // A video fills the window: the window takes its shape, and keeps it when
    // sized. Back at the list, the list's size again.

    // extra: how tall its bar is, above the video.
    _setRatio(ratio, extra) {
        if (!this._win)
            return;
        const f = this._win.get_frame_rect();
        if (ratio > 0) {
            // Reopened on a video, it is that shape already: the list then
            // gets the shape a new widget has.
            this._extra = extra;
            if (!this._ratio) {
                const shaped = Math.abs(f.width / (f.height - extra) - ratio) < 0.03 * ratio;
                this._listSize = shaped
                    ? {width: f.width, height: Math.round(f.width * LIST_SHAPE)}
                    : {width: f.width, height: f.height};
            }
            this._ratio = ratio;
            this._fitRatio(null);
        } else if (this._ratio) {
            this._ratio = 0;
            if (this._listSize)
                this._resize(this._listSize.width, this._listSize.height);
            this._listSize = null;
        }
    }

    // before: its size before the user sized it. The side changed most stays.
    _fitRatio(before) {
        if (!this._win || !this._ratio)
            return;
        const f = this._win.get_frame_rect();
        const byWidth = !before ||
            Math.abs(f.width - before.width) / before.width >=
            Math.abs(f.height - before.height) / Math.max(before.height - (this._extra ?? 0), 1);
        const extra = this._extra ?? 0;
        let width = f.width;
        let video = Math.round(width / this._ratio);
        if (!byWidth) {
            video = Math.max(f.height - extra, 1);
            width = Math.round(video * this._ratio);
        }
        // Not too small on either side.
        const grow = Math.max(1, MIN_SIDE / width, MIN_SIDE / video);
        width = Math.round(width * grow);
        const height = Math.round(video * grow) + extra;
        if (width !== f.width || height !== f.height)
            this._resize(width, height);
    }

    // Its corner at the top left stays where it is.
    _resize(width, height) {
        const entry = this._win ? this._canvas.entryFor(this._win) : null;
        if (!entry)
            return;
        if (entry.pinned) {
            const f = this._win.get_frame_rect();
            this._win.move_resize_frame(true, f.x, f.y, width, height);
        } else {
            const {x, y} = this._canvas.worldRect(entry);
            this._canvas.reshape(entry, {x, y, width, height});
        }
    }

    _applyAbove() {
        if (!this._win)
            return;
        if (this._widget.onTop)
            this._win.make_above();
        else
            this._win.unmake_above();
    }

    _rememberSoon() {
        if (this._placing || this._rememberId)
            return;
        this._rememberId = this._later(REMEMBER_MS, () => {
            this._rememberId = 0;
            this._remember();
        });
    }

    // Where it is now, kept as a widget's place.
    _remember() {
        const entry = this._win ? this._canvas.entryFor(this._win) : null;
        if (!entry || entry.arriving)
            return;
        const pinned = !!entry.userPinned;
        const rect = pinned ? this._win.get_frame_rect() : this._canvas.worldRect(entry);
        Object.assign(this._widget, {x: Math.round(rect.x), y: Math.round(rect.y),
            width: Math.round(rect.width), height: Math.round(rect.height), pinned});
        this._context.save();
    }

    // Out of the way with the other widgets, and back.
    setHidden(hidden) {
        if (!this._win)
            return;
        if (hidden)
            this._win.minimize();
        else
            this._win.unminimize();
    }

    _later(ms, callback) {
        const id = GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => {
            this._timers.delete(id);
            callback();
            return GLib.SOURCE_REMOVE;
        });
        this._timers.add(id);
        return id;
    }

    // The widget is removed: its window closed, then what it kept deleted.
    // Resolves once it is all gone.
    destroy() {
        if (this._rememberId)
            this._remember();
        for (const id of this._timers)
            GLib.source_remove(id);
        this._timers.clear();
        global.display.disconnectObject(this);
        this._context.settings.disconnectObject(this);
        this._win?.disconnectObject(this);
        if (this._win)
            markOwn(this._win, false);
        this._win = null;
        this._stdout = null;
        try {
            this._stdin?.close(null);
        } catch {
            // Gone already.
        }
        this._stdin = null;
        this._process?.force_exit();
        this._process = null;
    }
}
