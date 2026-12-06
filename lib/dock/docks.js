// The docks: one on GNOME's primary monitor, which can stand in for the top
// bar, and, if wanted, one more on each of the others. They share every setting
// and look alike; only the first has GNOME's own buttons.
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {Dock} from './dock.js';

const SETTING = 'dock-all-monitors';

export class Docks {
    // create: the arguments every dock takes. createMinimap(slot, monitor())
    // makes a dock's minimap, or null.
    constructor(settings, create, createMinimap) {
        this._settings = settings;
        this._create = create;
        this._createMinimap = createMinimap;
        this._others = []; // {dock, minimap}
        this._main = null;
        const dock = new Dock(...create);
        this._main = {dock, minimap: null};
        this._main.minimap = this._minimapFor(dock);
        settings.connectObject(`changed::${SETTING}`, () => this._rebuild(), this);
        // Connected before any other dock is: those are gone before they could
        // hear of a monitor that is no longer there.
        Main.layoutManager.connectObject('monitors-changed', () => this._rebuild(), this);
        this._rebuild();
    }

    _minimapFor(dock) {
        try {
            return this._createMinimap(dock.minimapSlot, () => dock.monitorIndex);
        } catch (e) {
            console.error(e, 'gnome-canvas: minimap failed');
            return null;
        }
    }

    _rebuild() {
        this._drop();
        if (!this._settings.get_boolean(SETTING))
            return;
        const {monitors, primaryIndex} = Main.layoutManager;
        for (let i = 0; i < monitors.length; i++) {
            if (i === primaryIndex)
                continue;
            try {
                const dock = new Dock(...this._create, {
                    monitor: () => i,
                    openCalendar: anchor => this._main.dock.openCalendarAt(anchor),
                });
                this._others.push({dock, minimap: this._minimapFor(dock)});
            } catch (e) {
                console.error(e, `gnome-canvas: no dock on monitor ${i}`);
            }
        }
    }

    _drop() {
        for (const {dock, minimap} of this._others) {
            minimap?.destroy();
            dock.destroy();
        }
        this._others = [];
    }

    get _all() {
        return [this._main, ...this._others];
    }

    // A window or the view changed.
    updateMinimaps() {
        for (const {minimap} of this._all)
            minimap?.update();
    }

    sync() {
        for (const {dock} of this._all)
            dock.sync();
    }

    cycleState() {
        this._main.dock.cycleState();
    }

    destroy() {
        this._settings.disconnectObject(this);
        Main.layoutManager.disconnectObject(this);
        this._drop();
        this._main.minimap?.destroy();
        this._main.dock.destroy();
        this._main = null;
    }
}
