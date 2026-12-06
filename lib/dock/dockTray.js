// The dock's card of system buttons, borrowed from GNOME's top bar while the
// dock replaces it: laid out to fit, rounded, some hidden by choice, and a
// card with one button acting as that button. Methods of Dock (dock.js), here
// so that each file holds one thing.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {BUTTONS, innerRadius} from './layout.js';

const TRAY_GAP = 4; // between the two groups of system buttons

export class DockTray {
    _orientTray() {
        const narrow = this.state === 'narrow' && !this.horizontal;
        const orientation = narrow
            ? Clutter.Orientation.VERTICAL : Clutter.Orientation.HORIZONTAL;
        this._system.orientation = this._extras.orientation = orientation;
        this._fitTray();
        if (!this._topBar.taken)
            return;
        this._roundButtons();
        const system = Main.panel.statusArea.quickSettings;
        // Its icons stand on top of each other in the narrow dock, as do those
        // of the buttons that have two things side by side.
        if (system?._indicators)
            this._styleSystem(system, orientation, true);
        this._orientStops(orientation);
        this._fitTraySoon();
    }

    // In the strip the two groups are in a row and in the narrow dock in a
    // column. In the open dock they share a row if there is width for both.
    _fitTray() {
        if (this._stopped)
            return;
        let row = this.horizontal;
        if (!row && this.state !== 'narrow') {
            const natural = actor => actor.get_preferred_width(-1)[1];
            const sides = this._tray.get_stage()
                ? this._tray.get_theme_node().get_horizontal_padding() + 2 : 0;
            row = !this._extras.visible || natural(this._extras) + TRAY_GAP +
                natural(this._system) <= this.width - sides;
        }
        const orientation = row
            ? Clutter.Orientation.HORIZONTAL : Clutter.Orientation.VERTICAL;
        if (this._tray.orientation !== orientation)
            this._tray.orientation = orientation;
        // In a row with the others the system menu goes to the far end, so the
        // room to spare is between the two. Alone it is in the middle.
        const apart = row && !this.horizontal && this._extras.visible &&
            this._system.visible;
        this._system.x_expand = row && !this.horizontal;
        this._system.x_align = apart ? Clutter.ActorAlign.END : Clutter.ActorAlign.FILL;
    }

    // Not while the widths are being worked out.
    _fitTraySoon() {
        if (this._stopped)
            return;
        this._fitId ||= global.compositor.get_laters().add(Meta.LaterType.BEFORE_REDRAW, () => {
            this._fitId = 0;
            this._fitTray();
            return GLib.SOURCE_REMOVE;
        });
    }

    // GNOME's buttons get the same corners as everything else in the dock.
    _roundButtons() {
        const style = `border-radius: ${innerRadius(this.metrics.radius)}px;`;
        for (const group of [this._system, this._extras]) {
            for (const {child: button} of group.get_children()) {
                if (!button)
                    continue;
                if (!this._buttonStyles.has(button)) {
                    this._buttonStyles.set(button, button.style);
                    button.connectObject('destroy',
                        () => this._buttonStyles.delete(button), this._buttonStyles);
                }
                button.style = style;
            }
        }
    }

    _restoreButtons() {
        for (const [button, style] of this._buttonStyles) {
            button.disconnectObject(this._buttonStyles);
            button.style = style;
        }
        this._buttonStyles.clear();
    }

    _orientStops(orientation) {
        for (const name of ['screenRecording', 'screenSharing']) {
            const box = Main.panel.statusArea[name]?._box;
            if (box)
                box.orientation = orientation;
        }
    }

    // A borrowed button's name in the top bar, as BUTTONS has them.
    _roleOf(container) {
        const [role] = BUTTONS.find(([name]) =>
            Main.panel.statusArea[name]?.container === container) ?? ['other'];
        return role;
    }

    get _borrowed() {
        return [...this._system.get_children(), ...this._extras.get_children()];
    }

    // GNOME shows and hides its buttons as it needs them.
    _watchButtons() {
        for (const container of this._borrowed) {
            for (const actor of [container, container.child].filter(Boolean)) {
                actor.disconnectObject(this._watching);
                actor.connectObject(
                    'notify::visible', () => this._syncShown(), this._watching);
            }
        }
        this._syncShown();
    }

    // What of the card, and of the clock, there is to see: what the user has
    // not switched off, plus what is on show for a moment.
    _syncShown() {
        if (!this._tray || this._syncing || this._stopped)
            return;
        this._syncing = true;
        const off = this._settings.get_strv('dock-buttons-hidden');
        for (const container of this._borrowed) {
            const role = this._roleOf(container);
            if (off.includes(role) && role !== this._peekPart) {
                this._hid.add(container);
                container.visible = false;
            } else if (this._hid.delete(container)) {
                container.visible = container.child?.visible ?? true;
            }
        }
        for (const group of [this._system, this._extras]) {
            group.visible = group.get_children()
                .some(c => c.visible && (c.child?.visible ?? true));
        }
        this._tray.visible = this._topBar.taken &&
            (this._system.visible || this._extras.visible);
        this._syncOnlyButton();
        const clock = this._parts.get('clock')?.widget.actor;
        if (clock) {
            clock.visible = this._settings.get_boolean('dock-clock') ||
                this._peekPart === 'clock';
        }
        this._syncing = false;
        this._fitTraySoon();
    }

    // With a single button in it, the card is that button: all of it lights up
    // and takes the click.
    _syncOnlyButton() {
        const seen = this._borrowed.filter(c => c.visible && (c.child?.visible ?? true));
        const button = seen.length === 1 ? seen[0].child : null;
        // Those with a colour of their own, a warning, keep it to themselves.
        const only = button?.menu && !['screenSharing', 'screenRecording']
            .includes(this._roleOf(seen[0])) ? button : null;
        if (only === this._onlyButton)
            return;
        this._onlyButton?.menu?.disconnectObject(this._tray);
        this._tray.remove_style_pseudo_class('active');
        this._onlyButton = only;
        if (only) {
            this._tray.add_style_class_name('gnome-canvas-solo');
            only.menu.connectObject('open-state-changed', (_menu, open) => {
                if (open)
                    this._tray.add_style_pseudo_class('active');
                else
                    this._tray.remove_style_pseudo_class('active');
            }, this._tray);
        } else {
            this._tray.remove_style_class_name('gnome-canvas-solo');
        }
    }

    _forgetOnlyButton() {
        this._onlyButton?.menu?.disconnectObject(this._tray);
        this._onlyButton = null;
        this._tray.remove_style_class_name('gnome-canvas-solo');
        this._tray.remove_style_pseudo_class('active');
    }

    // Give GNOME's buttons back as they were.
    _unwatchButtons() {
        for (const container of this._borrowed) {
            container.disconnectObject(this._watching);
            container.child?.disconnectObject(this._watching);
        }
        for (const container of this._hid)
            container.visible = container.child?.visible ?? true;
        this._hid.clear();
    }

    _styleSystem(system, orientation, inDock) {
        system._indicators.orientation = orientation;
        system._indicators.x_align = inDock
            ? Clutter.ActorAlign.CENTER : Clutter.ActorAlign.FILL;
        system.container.x_expand = inDock && !this.horizontal;
    }
}
