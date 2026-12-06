// Moving GNOME's top bar into the dock. Everything at the bar's right end (the
// system menu, the keyboard layout, recording and accessibility buttons, other
// extensions' indicators) is lent to the dock, the calendar menu opens from the
// dock's clock, and the empty bar is hidden. Nothing is copied or destroyed:
// release() gives it all back, which must happen before the dock goes away.
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import St from 'gi://St';

import {InjectionManager} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

export class TopBar {
    // reveal(button) shows a hidden dock, or a button the user keeps hidden,
    // for a moment, so that a menu asked for by key has somewhere to open from;
    // conceal() hides it again.
    constructor(reveal, conceal) {
        this._reveal = reveal;
        this._conceal = conceal;
        this._watched = null; // the menu a revealed dock is waiting on
        this._tray = null;
        this._clock = null;
        this._side = null;
        this._borrowed = []; // containers, in the bar's order
        this._sides = new Map(); // menu -> the side it opened to
        this._dateSource = null;
        this._injections = null;
        this._waiting = {};
        this._lending = {};
        this._lentTo = null;
        this._laterId = 0;
        this._closedId = 0;
        this._anchorId = 0;
        this._retryId = 0;
    }

    get taken() {
        return !!this._tray;
    }

    // tray: {box, system, extras}: the card, and in it the boxes for the system
    // menu and for every other button. clock: where the calendar opens from. side:
    // the screen edge the dock is at, which menus point to.
    take(tray, clock, side) {
        if (this.taken) {
            this.setSide(side);
            return;
        }
        const {panel} = Main;
        const date = panel.statusArea.dateMenu;
        if (!panel.statusArea.quickSettings || !date?.menu || !panel._rightBox)
            throw new Error('GNOME’s top bar is not as expected');
        this._tray = tray;
        this._clock = clock;
        this._side = side;
        try {
            this._borrow();
            // GNOME and other extensions may add buttons at any time.
            panel._rightBox.connectObject('child-added', () => this._borrowSoon(), this);

            this._dateSource = date.menu.sourceActor;
            date.menu.close();
            date.menu.sourceActor = clock;
            this._point(date.menu);
            date.menu.connectObject('open-state-changed', (_menu, open) => {
                if (open && !this._lentTo)
                    this._clock?.add_style_pseudo_class('active');
                else
                    this._clock?.remove_style_pseudo_class('active');
            }, this);

            this._overrideToggles();
            panel.hide();
        } catch (e) {
            this.release();
            throw e;
        }
    }

    _borrow() {
        const {panel} = Main;
        const date = panel.statusArea.dateMenu?.container;
        const system = panel.statusArea.quickSettings?.container;
        for (const container of panel._rightBox.get_children()) {
            if (container === date)
                continue;
            panel._rightBox.remove_child(container);
            this._tray[container === system ? 'system' : 'extras'].add_child(container);
            if (!this._borrowed.includes(container)) {
                this._borrowed.push(container);
                container.connectObject('destroy', () => {
                    this._borrowed = this._borrowed.filter(c => c !== container);
                }, this);
            }
        }
        for (const menu of this._borrowedMenus()) {
            if (!this._sides.has(menu)) {
                this._point(menu);
                this._anchor(menu);
            }
        }
        this.onBorrowed?.();
    }

    // Not while GNOME is still adding it.
    _borrowSoon() {
        if (this._laterId)
            return;
        this._laterId = global.compositor.get_laters().add(Meta.LaterType.BEFORE_REDRAW, () => {
            this._laterId = 0;
            if (this.taken)
                this._borrow();
            return GLib.SOURCE_REMOVE;
        });
    }

    _borrowedMenus() {
        return Object.values(Main.panel.statusArea)
            .filter(indicator => this._borrowed.includes(indicator?.container))
            .map(indicator => indicator.menu)
            .filter(menu => menu?._boxPointer);
    }

    // Beside the whole card, wherever in it their button stands, so that they
    // cover neither the other buttons nor the dock.
    _anchor(menu) {
        menu.connectObject('open-state-changed', (_menu, open) => {
            if (!open || this._anchorId)
                return;
            // GNOME says the menu is open before it places it by its button.
            this._anchorId = global.compositor.get_laters().add(
                Meta.LaterType.BEFORE_REDRAW, () => {
                    this._anchorId = 0;
                    if (this._tray && menu.isOpen)
                        menu._boxPointer.setPosition(this._tray.box, menu._arrowAlignment);
                    return GLib.SOURCE_REMOVE;
                });
        }, this._sides);
    }

    // Menus open away from the dock's edge.
    _point(menu) {
        if (!this._sides.has(menu)) {
            this._sides.set(menu, menu._boxPointer._userArrowSide);
            menu.connectObject('destroy', () => this._sides.delete(menu), this._sides);
        }
        menu._arrowSide = this._side;
        menu._boxPointer.updateArrowSide(this._side);
    }

    setSide(side) {
        if (!this.taken || side === this._side)
            return;
        this._side = side;
        for (const menu of this._sides.keys()) {
            menu.close();
            this._point(menu);
        }
    }

    // GNOME's keys for these menus do nothing while their button cannot be
    // seen, and the bar's date button never can.
    _overrideToggles() {
        this._injections = new InjectionManager();
        const bar = this;
        const proto = Object.getPrototypeOf(Main.panel);
        this._injections.overrideMethod(proto, 'toggleCalendar', () => function () {
            bar.toggleCalendar();
        });
        this._injections.overrideMethod(proto, 'closeCalendar', () => function () {
            this.statusArea.dateMenu?.menu.close();
        });
        this._injections.overrideMethod(proto, 'toggleQuickSettings', original => function () {
            const system = this.statusArea.quickSettings;
            if (system?.mapped)
                original.call(this);
            else
                bar._whenShown(system, system?.menu, () => original.call(this));
        });
    }

    // anchor: another clock to open it from, on another monitor's dock.
    toggleCalendar(anchor = null) {
        const {menu} = Main.panel.statusArea.dateMenu;
        if (anchor && anchor !== this._clock) {
            this._openFrom(menu, anchor);
            return;
        }
        const toggle = () => {
            menu.toggle();
            if (menu.isOpen)
                menu.actor.navigate_focus(null, St.DirectionType.TAB_FORWARD, false);
        };
        if (menu.isOpen || this._clock?.mapped)
            toggle();
        else
            this._whenShown(this._clock, menu, toggle);
    }

    // The one calendar hangs from that clock until it closes.
    _openFrom(menu, anchor) {
        const wasThere = menu.isOpen && menu.sourceActor === anchor;
        menu.close();
        if (wasThere)
            return;
        this._returnCalendar();
        menu.sourceActor = anchor;
        anchor.add_style_pseudo_class('active');
        this._lentTo = anchor;
        menu.connectObject(
            'open-state-changed', (_menu, open) => {
                if (!open)
                    this._returnCalendar();
            }, this._lending);
        anchor.connectObject('destroy', () => {
            this._lentTo = null;
            menu.close();
            this._returnCalendar();
        }, this._lending);
        menu.open();
        menu.actor.navigate_focus(null, St.DirectionType.TAB_FORWARD, false);
    }

    _returnCalendar() {
        const menu = Main.panel.statusArea.dateMenu?.menu;
        menu?.disconnectObject(this._lending);
        this._lentTo?.disconnectObject(this._lending);
        this._lentTo?.remove_style_pseudo_class('active');
        this._lentTo = null;
        if (menu && this._clock)
            menu.sourceActor = this._clock;
    }

    // A hidden dock is shown until the menu closes. Behind a fullscreen
    // window, like GNOME's own bar, nothing opens.
    _whenShown(actor, menu, then) {
        if (!menu || this._retryId || !this._reveal(actor))
            return;
        let tries = 10;
        this._retryId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 50, () => {
            if (actor.mapped && actor.has_allocation()) {
                then();
                this._concealAfter(menu);
            } else if (--tries > 0) {
                return GLib.SOURCE_CONTINUE;
            } else {
                this._conceal();
            }
            this._retryId = 0;
            return GLib.SOURCE_REMOVE;
        });
    }

    _concealAfter(menu) {
        this._unwatch();
        if (!menu.isOpen) {
            this._conceal();
            return;
        }
        this._watched = menu;
        menu.connectObject('open-state-changed', (_menu, open) => {
            if (open)
                return;
            this._unwatch();
            // Another of the dock's menus may be taking its place.
            this._closedId ||= global.compositor.get_laters().add(
                Meta.LaterType.BEFORE_REDRAW, () => {
                    this._closedId = 0;
                    const next = [Main.panel.statusArea.dateMenu.menu,
                        ...this._borrowedMenus()].find(m => m.isOpen);
                    if (next)
                        this._concealAfter(next);
                    else
                        this._conceal();
                    return GLib.SOURCE_REMOVE;
                });
        }, this._waiting);
    }

    _unwatch() {
        this._watched?.disconnectObject(this._waiting);
        this._watched = null;
    }

    release() {
        if (!this.taken)
            return;
        const {panel} = Main;
        if (this._laterId)
            global.compositor.get_laters().remove(this._laterId);
        if (this._closedId)
            global.compositor.get_laters().remove(this._closedId);
        if (this._anchorId)
            global.compositor.get_laters().remove(this._anchorId);
        if (this._retryId)
            GLib.source_remove(this._retryId);
        this._anchorId = 0;
        this._closedId = 0;
        this._laterId = this._retryId = 0;
        this._unwatch();
        if (this._lentTo)
            panel.statusArea.dateMenu?.menu.close();
        this._returnCalendar();
        panel._rightBox.disconnectObject(this);
        this._injections?.clear();
        this._injections = null;

        for (const [menu, side] of this._sides) {
            menu.disconnectObject(this._sides);
            menu.close();
            menu._arrowSide = side;
            menu._boxPointer.updateArrowSide(side);
            if (menu !== panel.statusArea.dateMenu?.menu && menu.sourceActor)
                menu._boxPointer.setPosition(menu.sourceActor, menu._arrowAlignment);
        }
        this._sides.clear();
        const date = panel.statusArea.dateMenu;
        if (this._dateSource && date?.menu) {
            date.menu.disconnectObject(this);
            date.menu.sourceActor = this._dateSource;
        }
        this._dateSource = null;
        this._clock?.remove_style_pseudo_class('active');

        // Back in their old order. GNOME may have taken some back already.
        let index = 0;
        for (const container of this._borrowed) {
            container.disconnectObject(this);
            const parent = container.get_parent();
            if (parent && (parent === this._tray.system || parent === this._tray.extras)) {
                parent.remove_child(container);
                panel._rightBox.insert_child_at_index(container,
                    Math.min(index, panel._rightBox.get_n_children()));
            }
            index++;
        }
        this._borrowed = [];
        this._tray = this._clock = null;
        panel.show();
    }
}
