// How fast the moving background runs, from 1 (its own speed) to 0 (still). It
// glides to a stop while something else on screen moves, and back afterwards,
// gently at both ends. No GNOME imports.

const STOP = 0.6;    // s from full speed to still
const START = 0.9;   // s back to full speed
const QUIET = 0.25;  // s without movement before it goes on

export class Pace {
    constructor() {
        this.factor = 1;
        // How far along between still and full speed, evenly in time.
        this._along = 1;
        this._moved = -Infinity;
        this._held = false;
    }

    // Something moved just now (seconds).
    disturb(now) {
        this._moved = now;
    }

    // Something is being moved and may pause without being let go.
    hold(held, now) {
        this._held = held;
        this._moved = now;
    }

    // The factor after `elapsed` more seconds.
    step(now, elapsed) {
        const still = this._held || now - this._moved < QUIET;
        this._along = still
            ? Math.max(this._along - elapsed / STOP, 0)
            : Math.min(this._along + elapsed / START, 1);
        // An S curve: the speed neither jumps nor stops short.
        this.factor = this._along * this._along * (3 - 2 * this._along);
        return this.factor;
    }
}
