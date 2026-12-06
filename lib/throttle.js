// At most one call every so often, the last one never lost: for writes that
// follow a drag, which can move a hundred times a second. In the Shell and in
// the settings window alike.
import GLib from 'gi://GLib';

export class Throttle {
    constructor(ms, run) {
        this._ms = ms;
        this._run = run;
        this._id = 0;
        this._pending = false;
    }

    // Now if it has not run lately; else once the time is up.
    call() {
        if (this._id) {
            this._pending = true;
            return;
        }
        this._run();
        this._id = GLib.timeout_add(GLib.PRIORITY_DEFAULT, this._ms, () => {
            this._id = 0;
            if (this._pending) {
                this._pending = false;
                this.call();
            }
            return GLib.SOURCE_REMOVE;
        });
    }

    get pending() {
        return this._pending;
    }

    // What is waiting, now.
    flush() {
        if (this._pending) {
            this._pending = false;
            this._run();
        }
    }

    destroy() {
        if (this._id)
            GLib.source_remove(this._id);
        this._id = 0;
        this._pending = false;
    }
}
