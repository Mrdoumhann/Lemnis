// The dock at an edge of the screen: cards the user can switch off and reorder,
// and the minimap. It is part of the screen, not of the canvas: GNOME keeps its
// room out of the work area. At the sides it can be open, narrowed to icons, or
// closed to a handle at the screen's edge; along the top or bottom it is a thin
// strip of icons, or closed. It can stand in for GNOME's top bar.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import St from 'gi://St';

import * as DND from 'resource:///org/gnome/shell/ui/dnd.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import {parseColor} from '../color.js';
import {colourOf, currentTheme, THEME_KEYS} from '../themes.js';

import {Clock} from './clock.js';
import {Disk} from './disks.js';
import {DockTray} from './dockTray.js';
import {listDisks} from './diskList.js';
import {
    boxCss, BUTTONS, cardStyle, DEFAULT_ORDER, DISK, isDisk, isHorizontal,
    isMarker, movePart, moveTo, narrowSpace, nextState, normaliseOrder, POSITIONS,
    shownState, sizeMode, stripSpace, TITLES, withDisks, zoneAt, ZONES, zonesOf,
} from './layout.js';
import {Menus} from './menu.js';
import {Perf} from './perf.js';
import {Places} from './places.js';
import {Running} from './running.js';
import {onSurface, onSurfaceClick} from './surface.js';
import {TopBar} from './topBar.js';
import {ZoneLayout} from './zoneLayout.js';

const MARGIN = 16;
const GAP = 12;
const NARROW_MARGIN = 8;
const SIZE_KEYS = ['dock-tray-icon-size', 'dock-app-icon-size', 'dock-widget-scale',
    'dock-card-padding', 'dock-box-color', 'dock-box-opacity', 'dock-box-radius',
    ...THEME_KEYS];
const STRIP_MARGIN = 4; // above and below the boxes in the strip
const HANDLE = {thin: 14, long: 72};
const SIDES = {
    right: St.Side.RIGHT, left: St.Side.LEFT, top: St.Side.TOP, bottom: St.Side.BOTTOM,
};
// Header buttons and the handle's arrow: towards the edge hides.
const ARROWS = {
    right: ['go-last-symbolic', 'pan-start-symbolic'],
    left: ['go-first-symbolic', 'pan-end-symbolic'],
    top: ['go-top-symbolic', 'pan-down-symbolic'],
    bottom: ['go-bottom-symbolic', 'pan-up-symbolic'],
};
// Below this height the cards are drawn tighter.
const COMPACT_BELOW = 940;
// The cards switched by a setting of their own. `disks` switches the disk cards
// on and off, and has none itself; the system buttons are there while the dock
// replaces the top bar.
const PARTS = DEFAULT_ORDER.filter(id => !isMarker(id) && id !== 'disks' && id !== 'system');
const DISK_SIGNALS = ['volume-added', 'volume-removed', 'volume-changed',
    'mount-added', 'mount-removed', 'drive-connected', 'drive-disconnected'];

export class Dock {
    // expectWindow(appId): an app is about to show a window the dock asked for.
    // spaceWillChange(first, forLock): the room the dock or the top bar takes is
    // about to change; forLock if only for the lock screen.
    // showApp(app) brings an app to the user, starting it if needed;
    // showAllApps() opens the list of every app.
    // place: {monitor(), openCalendar(anchor)}. Without a monitor of its own it
    // is the dock on GNOME's primary one, the only one that can stand in for
    // the top bar: GNOME has one of each of its buttons. openCalendar is how
    // another dock asks for that one's calendar.
    constructor(settings, extensionPath, openPreferences, expectWindow, spaceWillChange,
        showApp, showAllApps, place = {}) {
        this._settings = settings;
        this._monitorOf = place.monitor ?? null;
        this._askCalendar = place.openCalendar ?? null;
        this._openPreferences = openPreferences;
        this._spaceWillChange = spaceWillChange;
        this._taken = null; // the edge and room last taken
        this._reserving = null;
        // Menus open away from the dock's edge.
        this._menus = new Menus(() => SIDES[this.position]);
        this._parts = new Map();
        this._expectWindow = expectWindow;
        this._diskMonitor = Gio.VolumeMonitor.get();
        this._diskId = 0;
        this._factories = {
            clock: () => new Clock(anchor => this._openCalendar(anchor)),
            shortcuts: () => new Places(settings, this._menus, extensionPath, expectWindow,
                showApp, () => this._hiddenDisks(), key => this._showDisk(key), showAllApps),
            running: () => new Running(settings, this._menus, {expectWindow, showApp},
                () => this._syncShown()),
            perf: () => new Perf(this._menus, () => currentTheme(this._settings)),
        };

        // GNOME hides the holder over fullscreen windows; we hide the panel.
        this._holder = new St.Widget();
        // GNOME going away takes the dock first, then runs what waits: nothing
        // is left to wait, and GNOME's buttons are not watched.
        this._holder.connect('destroy', () => this._stopWaiting());
        this._panel = new St.BoxLayout({
            style_class: 'gnome-canvas-column', reactive: true,
            orientation: Clutter.Orientation.VERTICAL,
        });
        this._header = new St.BoxLayout({
            style_class: 'gnome-canvas-header', x_align: Clutter.ActorAlign.CENTER,
        });
        this._narrowButton = this._headerButton(() => this._setState(
            this.state === 'narrow' ? 'open' : 'narrow'));
        this._closeButton = this._headerButton(() => this._setState('closed'));
        this._closeButton.accessible_name = 'Hide the dock';
        this._header.add_child(this._narrowButton);
        this._header.add_child(this._closeButton);
        // Where the top bar's buttons go while the dock replaces it.
        this._tray = new St.BoxLayout({
            style_class: 'gnome-canvas-card gnome-canvas-tray', x_align: Clutter.ActorAlign.CENTER,
            visible: false,
            // Said outright: the buttons inside would ask for the spare room.
            x_expand: false, y_expand: false,
        });
        // The buttons that come and go (sharing, recording, keyboard, other
        // extensions') stand together, apart from the system menu.
        this._extras = new St.BoxLayout({
            style_class: 'gnome-canvas-extras', x_align: Clutter.ActorAlign.CENTER,
            y_align: Clutter.ActorAlign.CENTER, visible: false,
        });
        this._system = new St.BoxLayout();
        // The two share a row while they fit in one.
        for (const group of [this._extras, this._system])
            group.connect('notify::width', () => this._fitTraySoon());
        this._fitId = 0;
        this._buttonStyles = new Map(); // GNOME's button -> the style it had
        this._tray.add_child(this._extras);
        this._tray.add_child(this._system);
        this._extras.connect('child-removed', () => this._syncShown());
        this._watching = {}; // owns the watch on the borrowed buttons
        this._hid = new Set(); // containers hidden because the user wants
        // A hidden part on show for a moment, so that its menu has somewhere to
        // open from.
        this._peekPart = null;
        // The buttons are a card like the others, but GNOME's: never destroyed.
        this._systemPart = {actor: this._tray, setActive() {}, destroy() {}};
        this._drag = null; // {id, mark} while a card is being dragged
        this._topBar = new TopBar(actor => this._reveal(actor), () => this._conceal());
        // A hidden dock on show for a moment. It takes no room, so no window
        // moves or changes size for it.
        this._peek = false;
        this._topBar.onBorrowed = () => {
            this._roundButtons();
            this._watchButtons();
            this._orientTray();
        };
        this._barFailed = false;
        this._zoneLayout = new ZoneLayout();
        this._column = new St.Widget({layout_manager: this._zoneLayout, y_expand: true});
        // The three sections, in the order they are seen.
        this._zones = ZONES.map(() => new St.BoxLayout({
            orientation: Clutter.Orientation.VERTICAL,
        }));
        this._zones.forEach(zone => this._column.add_child(zone));
        this.minimapSlot = new St.Bin();
        this._zones[0].add_child(this._tray);
        this._zones[2].add_child(this.minimapSlot);
        this._panel.add_child(this._header);
        this._panel.add_child(this._column);
        // Cards dragged over the dock are dropped into it.
        this._panel._delegate = {
            handleDragOver: (source, _actor, x, y) => this._dragOver(source, x, y),
            acceptDrop: (source, _actor, x, y) => this._drop(source, x, y),
        };
        this._holder.add_child(this._panel);
        this._panel.connect('button-press-event', (_a, event) => this._onPanelPress(event));

        // What is left of a closed column.
        this._handle = new St.Button({
            style_class: 'gnome-canvas-handle', can_focus: true,
            accessible_name: 'Show the dock', visible: false,
            child: new St.Icon({icon_size: 12}),
        });
        this._handle.connect('clicked',
            () => this._setState(settings.get_string('dock-reopen')));
        Main.layoutManager.addTopChrome(this._handle,
            {affectsStruts: false, trackFullscreen: true});
        this._raise(this._handle);

        this._column.connect('notify::mapped', () => this._syncActive());
        this._watchMenu('system', this._tray);
        this._makeDraggable('system', this._tray);
        onSurfaceClick(this._tray, () => this._onlyButton?.menu?.toggle());
        this._onlyButton = null; // the one button the card holds, if only one
        settings.connectObject('changed::dock-buttons-hidden', () => {
            this._syncShown();
            this._layout();
        }, this);
        for (const id of [...PARTS, 'disks', 'disks-hidden'])
            settings.connectObject(`changed::dock-${id}`, () => this._build(), this);
        for (const signal of DISK_SIGNALS)
            this._diskMonitor.connectObject(signal, () => this._buildSoon(), this);
        // A theme changes many of them at once: laid out once, before the
        // next frame.
        for (const key of SIZE_KEYS)
            settings.connectObject(`changed::${key}`, () => this._layoutSoon(), this);
        settings.connectObject(
            'changed::dock-order', () => this._arrange(),
            'changed::dock-state', () => {
                this._peek = false;
                this._layout();
            },
            'changed::minimap', () => this._layout(),
            'changed::dock-width', () => this._layout(),
            'changed::dock-position', () => {
                this._menus.close();
                this._arrange();
                this._layout();
            },
            'changed::dock-custom-color', () => this._restyle(),
            'changed::dock-color', () => this._restyle(),
            'changed::dock-opacity', () => this._restyle(), this);
        for (const key of THEME_KEYS)
            settings.connectObject(`changed::${key}`, () => this._restyle(), this);
        Main.layoutManager.connectObject('monitors-changed', () => this._layout(), this);
        Main.layoutManager.panelBox.connectObject('notify::height', () => this._layout(), this);
        global.display.connectObject('workareas-changed', () => this._layout(), this);
        // On the lock screen GNOME has its bar and its buttons back. It was
        // connected first, so it has already rearranged them.
        Main.sessionMode.connectObject('updated', () => {
            this._modeChanging = true;
            this._build();
            this._modeChanging = false;
            this.sync();
        }, this);
        Main.overview.connectObject(
            'showing', () => this._onOverview(true), 'hidden', () => this._onOverview(false),
            this);
        this._restyle();
        this._build();
    }

    get primary() {
        return !this._monitorOf;
    }

    get monitorIndex() {
        return this._monitorOf?.() ?? Main.layoutManager.primaryIndex;
    }

    // Whether the dock should be standing in for the top bar just now.
    get _replacing() {
        return this.primary && !this._barFailed && !Main.sessionMode.isLocked;
    }

    // As the replacement for the bar, the dock stays in GNOME's overview,
    // except at the bottom, where GNOME draws its own row of apps.
    get _inOverview() {
        return this._topBar.taken && this.position !== 'bottom';
    }

    _onOverview(showing) {
        if (this._topBar.taken) {
            for (const actor of [this._holder, this._handle]) {
                if (actor.get_parent() !== Main.layoutManager.uiGroup)
                    continue;
                if (showing) {
                    Main.layoutManager.uiGroup.set_child_above_sibling(
                        actor, Main.layoutManager.overviewGroup);
                } else {
                    this._raise(actor);
                }
            }
        }
        this.sync();
    }

    _restyle() {
        const settings = this._settings;
        let style = null;
        if (settings.get_boolean('dock-custom-color')) {
            const rgb = parseColor(colourOf(settings, 'dock-color'))
                .map(v => Math.round(v * 255));
            const alpha = settings.get_int('dock-opacity') / 100;
            style = `background-color: rgba(${rgb.join(', ')}, ${alpha.toFixed(2)});`;
        }
        this._panel.style = this._handle.style = style;
    }

    // From `anchor`, a clock of another dock. False if this one has no
    // calendar to lend.
    openCalendarAt(anchor) {
        if (Main.sessionMode.isLocked || !this._topBar.taken)
            return false;
        this._topBar.toggleCalendar(anchor);
        return true;
    }

    _openCalendar(anchor) {
        if (this._askCalendar?.(anchor)) {
            anchor.remove_style_pseudo_class('hover');
        } else if (!Main.sessionMode.isLocked && this._topBar.taken) {
            this._topBar.toggleCalendar();
            anchor.remove_style_pseudo_class('hover');
        } else {
            Main.panel.toggleCalendar();
        }
    }

    // Make a hidden dock, or a hidden part of it, visible. False if it cannot
    // be seen just now.
    _reveal(actor) {
        if (Main.sessionMode.isLocked ||
            global.display.get_monitor_in_fullscreen(this.monitorIndex))
            return false;
        if (this.state === 'closed') {
            this._peek = true;
            this._layout();
        }
        const part = actor === Main.panel.statusArea.quickSettings ? 'quickSettings'
            : actor === this._parts.get('clock')?.widget.actor ? 'clock' : null;
        if (part !== this._peekPart) {
            this._peekPart = part;
            this._syncShown();
        }
        return true;
    }

    _conceal() {
        if (this._peekPart) {
            this._peekPart = null;
            this._syncShown();
        }
        if (!this._peek)
            return;
        this._peek = false;
        this._layout();
    }

    _syncTopBar(side) {
        if (!this._replacing || !this._parts.has('clock')) {
            this._topBar.release();
        } else {
            try {
                this._topBar.take(
                    {box: this._tray, system: this._system, extras: this._extras},
                    this._parts.get('clock').widget.actor, side);
            } catch (e) {
                console.error(e, 'gnome-canvas: the top bar stays');
                this._barFailed = true;
            }
        }
        this._syncShown();
    }

    // Above the windows, but below the top bar's menus, GNOME's overview and
    // dialogs, which open over this corner.
    _raise(actor) {
        Main.layoutManager.uiGroup.set_child_above_sibling(actor, global.window_group);
    }

    _headerButton(clicked) {
        const button = new St.Button({
            style_class: 'gnome-canvas-icon-button', can_focus: true,
            child: new St.Icon({icon_size: 14}),
        });
        button.connect('clicked', clicked);
        return button;
    }

    get position() {
        return this._settings.get_string('dock-position');
    }

    get horizontal() {
        return isHorizontal(this.position);
    }

    get state() {
        const saved = this._settings.get_string('dock-state');
        return shownState(this._peek && saved === 'closed'
            ? this._settings.get_string('dock-reopen') : saved, this.position);
    }

    cycleState() {
        this._setState(nextState(this._settings.get_string('dock-state'), this.position));
    }

    _setState(state) {
        this._menus.close();
        this._later(() => {
            // Hiding a dock that is only peeking changes no setting.
            this._conceal();
            this._settings.set_string('dock-state', state);
        });
    }

    // Not while a button or menu item is still being clicked: it may go away.
    _later(change) {
        this._cancelStateChange();
        this._stateId = GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
            this._stateId = 0;
            change();
            return GLib.SOURCE_REMOVE;
        });
    }

    _cancelStateChange() {
        if (this._stateId)
            GLib.source_remove(this._stateId);
        this._stateId = 0;
    }

    // Whether there is anything to show at all.
    get _used() {
        return this._replacing || this._parts.size > 0 || this._settings.get_boolean('minimap');
    }

    get metrics() {
        const settings = this._settings;
        return {
            scale: settings.get_int('dock-widget-scale') / 100,
            padding: settings.get_int('dock-card-padding'),
            icon: settings.get_int('dock-app-icon-size'),
            tray: settings.get_int('dock-tray-icon-size'),
            radius: settings.get_int('dock-box-radius'),
            box: boxCss({
                rgb: parseColor(colourOf(settings, 'dock-box-color')),
                edge: parseColor(currentTheme(settings).text),
                opacity: settings.get_int('dock-box-opacity'),
                radius: settings.get_int('dock-box-radius'),
            }),
        };
    }

    // How much of the screen the dock takes: its width, or its height.
    get space() {
        if (!this._used || this.state === 'closed')
            return 0;
        const shortcuts = this._hasTiles;
        if (this.horizontal)
            return stripSpace(this.metrics, shortcuts);
        return this.state === 'narrow'
            ? narrowSpace(this.metrics, shortcuts) : this.width + 2 * MARGIN;
    }

    // Whether there are cards of app tiles to make room for.
    get _hasTiles() {
        return this._parts.has('shortcuts') || this._parts.has('running');
    }

    // Right click on the column itself, not on a card.
    _onPanelPress(event) {
        const target = global.stage.get_event_actor(event);
        // Anything else must go on: stopping a press here would cancel the
        // click of a button in the column.
        if (event.get_button() !== Clutter.BUTTON_SECONDARY ||
            ![this._panel, this._column, ...this._zones].includes(target))
            return Clutter.EVENT_PROPAGATE;
        this._openColumnMenu();
        return Clutter.EVENT_STOP;
    }

    _openColumnMenu() {
        this._menus.openAtPointer(this._panel, menu => {
            if (!this.horizontal) {
                menu.addAction(
                    this.state === 'narrow' ? 'Widen the dock' : 'Narrow the dock',
                    () => this._setState(this.state === 'narrow' ? 'open' : 'narrow'));
            }
            menu.addAction('Hide the dock', () => this._setState('closed'));
            for (const [title, show] of this._hiddenParts())
                menu.addAction(`Show ${title}`, show);
            for (const {key, name} of this._hiddenDisks())
                menu.addAction(`Add disk: ${name}`, () => this._showDisk(key));
            menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
            for (const [position, title] of POSITIONS) {
                if (position !== this.position) {
                    menu.addAction(`Move to the ${title.toLowerCase()}`,
                        () => this._later(() =>
                            this._settings.set_string('dock-position', position)));
                }
            }
            menu.addAction('Dock settings', () => this._openPreferences());
        });
    }

    // What has been switched off, and how to switch it on again.
    _hiddenParts() {
        const settings = this._settings;
        const cards = [...PARTS, 'disks', 'minimap']
            .map(id => [id, id === 'minimap' ? 'minimap' : `dock-${id}`])
            .filter(([, key]) => !settings.get_boolean(key))
            .map(([id, key]) => [TITLES[id] ?? 'Minimap',
                () => settings.set_boolean(key, true)]);
        const off = this._replacing ? settings.get_strv('dock-buttons-hidden') : [];
        const buttons = BUTTONS.filter(([name]) => off.includes(name))
            .map(([name, title]) => [title, () => settings.set_strv('dock-buttons-hidden',
                settings.get_strv('dock-buttons-hidden').filter(n => n !== name))]);
        return [...buttons, ...cards];
    }

    get compact() {
        return !!this._height && this._height < COMPACT_BELOW;
    }

    get width() {
        return this._settings.get_int('dock-width');
    }

    part(id) {
        return this._parts.get(id)?.widget ?? null;
    }

    // Several signals arrive together when something is plugged in.
    _buildSoon() {
        if (this._diskId)
            return;
        this._diskId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 200, () => {
            this._diskId = 0;
            this._build();
            return GLib.SOURCE_REMOVE;
        });
    }

    _hiddenDisks() {
        const hidden = this._settings.get_strv('dock-disks-hidden');
        return this._settings.get_boolean('dock-disks')
            ? listDisks(this._diskMonitor).filter(d => hidden.includes(d.key)) : [];
    }

    _showDisk(key) {
        this._settings.set_strv('dock-disks-hidden',
            this._settings.get_strv('dock-disks-hidden').filter(k => k !== key));
    }

    // The cards there should be, and how to make each.
    _wanted() {
        // Replacing the bar, the clock is made even when switched off, for
        // GNOME's calendar to open from.
        const wanted = new Map(PARTS.filter(id => this._settings.get_boolean(`dock-${id}`) ||
            (id === 'clock' && this._replacing)).map(id => [id, this._factories[id]]));
        if (this._replacing)
            wanted.set('system', () => this._systemPart);
        if (this._settings.get_boolean('dock-disks')) {
            const hidden = this._settings.get_strv('dock-disks-hidden');
            for (const {key} of listDisks(this._diskMonitor)) {
                const id = `${DISK}${key}`;
                if (!hidden.includes(key)) {
                    wanted.set(id, () => new Disk(key, this._menus,
                        (_source, fill) => this.openPartMenu(id, fill), this._expectWindow));
                }
            }
        }
        return wanted;
    }

    _build() {
        const wanted = this._wanted();
        for (const [id, {widget}] of this._parts) {
            if (wanted.has(id))
                continue;
            this._menus.close();
            // The calendar must not be left hanging from it.
            if (id === 'clock' || id === 'system')
                this._releaseTopBar();
            // A disk can be unplugged while its card is being dragged.
            if (this._drag?.id === id) {
                this._clearMark();
                this._drag = null;
            }
            widget.destroy();
            this._parts.delete(id);
        }
        const added = [];
        for (const [id, create] of wanted) {
            if (this._parts.has(id))
                continue;
            // One card failing must not take the others with it.
            try {
                const widget = create();
                // The system buttons' card is always the same one.
                if (id !== 'system') {
                    this._watchMenu(id, widget.actor);
                    this._makeDraggable(id, widget.actor);
                    this._zones[0].add_child(widget.actor);
                }
                this._parts.set(id, {widget});
                added.push(widget);
            } catch (e) {
                console.error(e, `gnome-canvas: dock ${id} failed`);
            }
        }
        this._arrange();
        this._layout();
        this._syncActive();
    }

    // Lend GNOME's top bar its buttons again. Windows keep their places.
    _releaseTopBar() {
        if (!this._topBar.taken)
            return;
        this._spaceWillChange(false, this._modeChanging);
        const system = Main.panel.statusArea.quickSettings;
        if (system?._indicators)
            this._styleSystem(system, Clutter.Orientation.HORIZONTAL, false);
        this._orientStops(Clutter.Orientation.HORIZONTAL);
        this._restoreButtons();
        this._forgetOnlyButton();
        this._peekPart = null;
        this._unwatchButtons();
        this._topBar.release();
        this._tray.visible = false;
    }

    _order() {
        return withDisks(normaliseOrder(this._settings.get_strv('dock-order')),
            [...this._parts.keys()].filter(isDisk));
    }

    // The three sections in the order they are seen. Along the top or bottom
    // that is backwards, so that what is at the top of a side dock, the clock
    // and the system buttons, ends up in the right-hand corner.
    _seen() {
        const zones = zonesOf(this._order());
        const seen = ZONES.map(name => zones[name]);
        return this.horizontal ? seen.reverse().map(ids => ids.reverse()) : seen;
    }

    _arrange() {
        this._seen().forEach((ids, zone) => {
            const box = this._zones[zone];
            let index = 0;
            for (const id of ids) {
                const actor = this._parts.get(id)?.widget.actor;
                if (!actor)
                    continue;
                if (actor.get_parent() !== box) {
                    actor.get_parent().remove_child(actor);
                    box.add_child(actor);
                }
                box.set_child_at_index(actor, index++);
            }
            // Its + stands on the side the room is: before the shortcuts that
            // are at the far end.
            if (ids.includes('shortcuts'))
                this.part('shortcuts')?.setGrowsBack(zone === 2);
        });
        // The minimap stays last in the last section.
        const slot = this.minimapSlot;
        if (slot.get_parent() !== this._zones[2]) {
            slot.get_parent().remove_child(slot);
            this._zones[2].add_child(slot);
        }
        this._zones[2].set_child_above_sibling(slot, null);
    }

    // Any card can be dragged to another place in the dock. What follows the
    // pointer is a picture of it: GNOME's buttons stay where they are.
    _makeDraggable(id, actor) {
        const draggable = DND.makeDraggable(actor, {dragActorOpacity: 200});
        actor._delegate = {
            dockPart: id,
            getDragActor: () => new Clutter.Clone({
                source: actor, width: actor.width, height: actor.height,
            }),
            getDragActorSource: () => actor,
        };
        // The system buttons open on a press, so their card is only dragged by
        // its own surface.
        draggable.startGesture.connect('may-recognize', gesture =>
            id !== 'system' || !this._onBorrowedButton(
                ...gesture.get_point_begin_event().get_coords()));
        draggable.connect('drag-begin', () => {
            this._menus.close();
            // Or letting go would also click what was pressed.
            for (const button of this._buttonsAt(actor,
                draggable._dragStartX, draggable._dragStartY))
                button.fake_release();
            this._drag = {id, mark: null};
            actor.opacity = 90;
        });
        const ended = () => {
            actor.opacity = 255;
            this._clearMark();
            this._drag = null;
        };
        draggable.connect('drag-cancelled', ended);
        draggable.connect('drag-end', ended);
    }

    _buttonsAt(actor, x, y) {
        const found = [];
        for (let a = global.stage.get_actor_at_pos(Clutter.PickMode.REACTIVE, x, y);
            a; a = a.get_parent()) {
            if (a instanceof St.Button)
                found.push(a);
            if (a === actor)
                break;
        }
        return found;
    }

    _onBorrowedButton(x, y) {
        for (let a = global.stage.get_actor_at_pos(Clutter.PickMode.REACTIVE, x, y);
            a && a !== this._tray; a = a.get_parent()) {
            if (a instanceof PanelMenu.ButtonBox)
                return true;
        }
        return false;
    }

    // Where a part dragged to (x, y) in the dock would go: the section as seen
    // and the place in it, and the same in the saved order's terms.
    _dropPlace(x, y) {
        const horizontal = this.horizontal;
        const [px, py] = this._panel.get_transformed_position();
        const p = horizontal ? px + x : py + y;
        const extent = actor => {
            const [ax, ay] = actor.get_transformed_position();
            const [w, h] = actor.get_transformed_size();
            return horizontal ? [ax, ax + w] : [ay, ay + h];
        };
        const seen = this._seen().map(ids => ids.filter(id => id !== this._drag.id &&
            this._parts.get(id)?.widget.actor.visible));
        const spans = seen.map(ids => {
            if (!ids.length)
                return null;
            const sides = ids.map(id => extent(this._parts.get(id).widget.actor));
            return [Math.min(...sides.map(s => s[0])), Math.max(...sides.map(s => s[1]))];
        });
        const zone = zoneAt(p, spans, ...extent(this._column));
        const ids = seen[zone];
        const index = ids.filter(id => {
            const [from, to] = extent(this._parts.get(id).widget.actor);
            return (from + to) / 2 < p;
        }).length;
        return {
            zone, next: ids[index] ?? null,
            section: ZONES[horizontal ? 2 - zone : zone],
            // In the saved order's terms the strip runs the other way.
            before: (horizontal ? ids[index - 1] : ids[index]) ?? null,
        };
    }

    _dragOver(source, x, y) {
        if (!this._drag || source?.dockPart !== this._drag.id)
            return DND.DragMotionResult.CONTINUE;
        const {zone, next} = this._dropPlace(x, y);
        this._drag.mark ??= new St.Widget({style_class: 'gnome-canvas-drop'});
        const {mark} = this._drag;
        const box = this._zones[zone];
        const actor = next ? this._parts.get(next).widget.actor
            : zone === 2 && !this.horizontal ? this.minimapSlot : null;
        const index = actor ? box.get_children().filter(c => c !== mark).indexOf(actor) : -1;
        mark.set_size(this.horizontal ? 4 : -1, this.horizontal ? -1 : 4);
        if (mark.get_parent() !== box) {
            mark.get_parent()?.remove_child(mark);
            box.add_child(mark);
        }
        if (index < 0)
            box.set_child_above_sibling(mark, null);
        else
            box.set_child_at_index(mark, index);
        return DND.DragMotionResult.MOVE_DROP;
    }

    _drop(source, x, y) {
        if (!this._drag || source?.dockPart !== this._drag.id)
            return false;
        const {id} = this._drag;
        const {section, before} = this._dropPlace(x, y);
        this._clearMark();
        const order = moveTo(this._order(), id, section, before);
        // After the drag has let go of its card.
        this._later(() => this._settings.set_strv('dock-order', order));
        return true;
    }

    _clearMark() {
        this._drag?.mark?.destroy();
        if (this._drag)
            this._drag.mark = null;
    }

    // Right click on a card's own surface; its buttons keep their clicks.
    _watchMenu(id, actor) {
        actor.reactive = true;
        actor.connect('button-press-event', (_a, event) => {
            if (event.get_button() !== Clutter.BUTTON_SECONDARY || !onSurface(actor, event))
                return Clutter.EVENT_PROPAGATE;
            // A card may have entries of its own to put first.
            const widget = this._parts.get(id)?.widget;
            if (widget?.openMenu)
                widget.openMenu();
            else
                this.openPartMenu(id);
            return Clutter.EVENT_STOP;
        });
    }

    // fill(menu) puts the card's own entries first.
    openPartMenu(id, fill = null) {
        const part = this._parts.get(id);
        if (!part)
            return;
        const shown = other => isMarker(other) ||
            !!this._parts.get(other)?.widget.actor.visible;
        this._menus.openAtPointer(part.widget.actor, menu => {
            if (fill) {
                fill(menu);
                menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
            }
            const steps = this.horizontal
                ? [['Move left', 1], ['Move right', -1]]
                : [['Move up', -1], ['Move down', 1]];
            for (const [title, step] of steps) {
                const order = this._order();
                const next = movePart(order, id, step, shown);
                const item = menu.addAction(title,
                    () => this._settings.set_strv('dock-order', next));
                item.setSensitive(next !== order);
            }
            if (isDisk(id)) {
                const key = id.slice(DISK.length);
                menu.addAction(`Remove ${part.widget.title} from the dock`,
                    () => this._settings.set_strv('dock-disks-hidden', [...new Set(
                        [...this._settings.get_strv('dock-disks-hidden'), key])]));
            } else if (id === 'system') {
                menu.addAction('Hide the system menu',
                    () => this._settings.set_strv('dock-buttons-hidden',
                        [...this._settings.get_strv('dock-buttons-hidden'), 'quickSettings']));
            } else {
                menu.addAction(`Hide ${TITLES[id]}`,
                    () => this._settings.set_boolean(`dock-${id}`, false));
            }
            menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
            menu.addAction('Dock settings', () => this._openPreferences());
        });
    }

    _layoutSoon() {
        if (this._layoutLater)
            return;
        this._layoutLater = global.compositor.get_laters().add(Meta.LaterType.BEFORE_REDRAW, () => {
            this._layoutLater = 0;
            this._layout();
            return GLib.SOURCE_REMOVE;
        });
    }

    _layout() {
        const monitor = Main.layoutManager.monitors[this.monitorIndex];
        // When GNOME quits it takes the stage apart, monitors and all, before
        // Lemnis is stopped.
        if (!monitor || this._layingOut || !this._handle?.child)
            return;
        const {position, horizontal, state} = this;
        if (state !== 'closed' && !horizontal &&
            this._settings.get_string('dock-reopen') !== state)
            this._settings.set_string('dock-reopen', state);
        const space = this.space;
        const taken = `${position} ${this._peek ? 0 : space}`;
        const barChanges = this._topBar.taken !== (this._replacing && this._parts.has('clock'));
        if (taken !== this._taken || barChanges) {
            const first = this._taken === null;
            this._taken = taken;
            this._spaceWillChange(first, this._modeChanging);
        }
        // Hiding the bar changes its height, which asks for another layout.
        this._layingOut = true;
        if (!this._replacing)
            this._releaseTopBar();
        else
            this._syncTopBar(SIDES[position]);
        this._layingOut = false;

        // Measured from the screen's edges, never the work area: that already
        // leaves the dock out.
        // GNOME's bar is on the primary monitor only.
        const bar = Main.panel.visible &&
            this.monitorIndex === Main.layoutManager.primaryIndex
            ? Main.layoutManager.panelBox.height : 0;
        const top = monitor.y + bar;
        const height = monitor.height - bar;
        const right = monitor.x + monitor.width;
        const bottom = monitor.y + monitor.height;
        const rect = {
            left: [monitor.x, top, space, height],
            right: [right - space, top, space, height],
            top: [monitor.x, top, monitor.width, space],
            bottom: [monitor.x, bottom - space, monitor.width, space],
        }[position];
        this._reserve(space > 0 ? (this._peek ? 'over' : 'beside') : null);
        if (space > 0) {
            const [x, y, w, h] = rect;
            // GNOME only counts a strip that reaches the screen's edge, so under
            // a visible top bar the holder starts behind it.
            const above = position === 'top' ? bar : 0;
            this._holder.set_position(x, y - above);
            this._holder.set_size(w, h + above);
            this._panel.set_position(0, above);
            this._panel.set_size(w, h);
        }

        const [arrow, handleArrow] = ARROWS[position];
        const handleWidth = horizontal ? HANDLE.long : HANDLE.thin;
        const handleHeight = horizontal ? HANDLE.thin : HANDLE.long;
        this._handle.child.icon_name = handleArrow;
        this._handle.set_size(handleWidth, handleHeight);
        this._handle.set_position(...{
            left: [monitor.x, top + Math.round((height - handleHeight) / 2)],
            right: [right - handleWidth, top + Math.round((height - handleHeight) / 2)],
            top: [monitor.x + Math.round((monitor.width - handleWidth) / 2), top],
            bottom: [monitor.x + Math.round((monitor.width - handleWidth) / 2),
                bottom - handleHeight],
        }[position]);

        const narrow = state === 'narrow';
        const margin = narrow ? NARROW_MARGIN : MARGIN;
        // A card's width; along the top or bottom, the width of a small one.
        const metrics = this.metrics;
        const width = narrow
            ? narrowSpace(metrics, this._hasTiles) - 2 * NARROW_MARGIN
            : this.width;
        const mode = sizeMode(this.compact, narrow, horizontal);
        // The system buttons are a card like the others. Their style is in em:
        // the icons are as large as asked at 13px, and grow with the widgets.
        this._tray.style = cardStyle(metrics, mode, metrics.tray * 13 / 16);
        this._height = height;
        this._closeButton.child.icon_name = arrow;
        this._narrowButton.visible = !horizontal;
        const widen = position === 'left' ? 'go-next-symbolic' : 'go-previous-symbolic';
        const squeeze = position === 'left' ? 'go-previous-symbolic' : 'go-next-symbolic';
        this._narrowButton.child.icon_name = narrow ? widen : squeeze;
        this._narrowButton.accessible_name = narrow ? 'Widen the dock' : 'Narrow the dock';
        const gap = this.compact || horizontal || narrow ? 8 : GAP;
        this._orient(horizontal, width, margin, gap);
        for (const [name, on] of [['compact', this.compact && !horizontal],
            ['narrow', narrow], ['strip', horizontal],
            ...POSITIONS.map(([p]) => [`at-${p}`, p === position])]) {
            for (const actor of [this._panel, this._handle]) {
                if (on)
                    actor.add_style_class_name(`gnome-canvas-${name}`);
                else
                    actor.remove_style_class_name(`gnome-canvas-${name}`);
            }
        }
        // After the classes: what fits in a row depends on their style.
        this._orientTray();
        this._arrange();
        // The lists scroll, so the column squeezes them when it runs short.
        for (const {widget} of this._parts.values()) {
            widget.actor.width = horizontal ? -1 : width;
            // In the strip every box is as high as the others.
            widget.actor.y_align = Clutter.ActorAlign.FILL;
            widget.setSize?.(width, mode, horizontal
                ? {...metrics, stripBox: space - 2 * STRIP_MARGIN - 1} : metrics);
        }
        this.minimapSlot.visible = !horizontal;
        this._syncShown();
        this.onResized?.();
        this.sync();
    }

    // Turn the dock's boxes into a column or a row.
    _orient(horizontal, width, margin, gap) {
        const orientation = horizontal
            ? Clutter.Orientation.HORIZONTAL : Clutter.Orientation.VERTICAL;
        const centre = Clutter.ActorAlign.CENTER;
        const fill = Clutter.ActorAlign.FILL;
        this._panel.orientation = orientation;
        for (const zone of this._zones) {
            zone.orientation = orientation;
            zone.style = `spacing: ${gap}px;`;
        }
        this._header.x_align = horizontal ? fill : centre;
        this._header.y_align = horizontal ? centre : fill;
        this._zoneLayout.horizontal = horizontal;
        this._zoneLayout.gap = gap;
        this._zoneLayout.layout_changed();
        this._column.x_expand = horizontal;
        this._column.y_expand = !horizontal;
        this._column.width = horizontal ? -1 : width;
        this._column.x_align = horizontal ? fill : centre;
        // In the strip the boxes keep their distance from its edges. In the
        // style: St sets margins from it whenever the theme changes.
        const edge = horizontal ? STRIP_MARGIN : 0;
        this._column.style = `margin: ${edge}px ${horizontal ? margin : 0}px ` +
            `${horizontal ? edge : margin}px 0;`;
    }

    // GNOME takes the room out of the work area for as long as the column is
    // part of the screen's chrome.
    // how: 'beside' the work area, 'over' it without taking room, or null.
    _reserve(how) {
        if (how === this._reserving)
            return;
        if (this._reserving)
            Main.layoutManager.removeChrome(this._holder);
        this._reserving = how;
        if (how) {
            Main.layoutManager.addTopChrome(this._holder,
                {affectsStruts: how === 'beside', trackFullscreen: true});
            this._raise(this._holder);
        }
    }

    sync() {
        if (!this._height)
            return;
        const shown = !Main.sessionMode.isLocked &&
            (this._inOverview || !Main.overview.visible);
        if (this._panel.visible !== shown)
            this._panel.visible = shown;
        const handle = shown && this._used && this.state === 'closed' &&
            !global.display.get_monitor_in_fullscreen(this.monitorIndex);
        if (this._handle.visible !== handle)
            this._handle.visible = handle;
    }

    // Cards that cannot be seen do no work.
    _syncActive() {
        const active = this._column.mapped;
        if (!active)
            this._menus.close();
        for (const {widget} of this._parts.values())
            widget.setActive(active);
    }

    _stopWaiting() {
        this._stopped = true;
        if (this._layoutLater)
            global.compositor.get_laters().remove(this._layoutLater);
        if (this._fitId)
            global.compositor.get_laters().remove(this._fitId);
        this._layoutLater = this._fitId = 0;
        for (const container of this._borrowed ?? []) {
            container.disconnectObject(this._watching);
            container.child?.disconnectObject(this._watching);
        }
    }

    destroy() {
        this.onResized = null;
        if (this._layoutLater)
            global.compositor.get_laters().remove(this._layoutLater);
        this._layoutLater = 0;
        this._settings.disconnectObject(this);
        Main.layoutManager.disconnectObject(this);
        Main.layoutManager.panelBox.disconnectObject(this);
        global.display.disconnectObject(this);
        Main.sessionMode.disconnectObject(this);
        Main.overview.disconnectObject(this);
        this._menus.close();
        // Before anything is destroyed: GNOME's buttons are inside.
        this._topBar.onBorrowed = null;
        this._releaseTopBar();
        if (this._fitId)
            global.compositor.get_laters().remove(this._fitId);
        this._fitId = 0;
        for (const {widget} of this._parts.values())
            widget.destroy();
        this._parts.clear();
        this._cancelStateChange();
        if (this._diskId)
            GLib.source_remove(this._diskId);
        this._diskId = 0;
        this._diskMonitor.disconnectObject(this);
        this._reserve(null);
        Main.layoutManager.removeChrome(this._handle);
        this._handle.destroy();
        this._holder.destroy();
        this._holder = this._panel = this._column = this._tray = this._handle = null;
        this._system = this._extras = this._zones = this._zoneLayout = null;
    }
}

// The system buttons' methods are in dockTray.js.
for (const name of Object.getOwnPropertyNames(DockTray.prototype)) {
    if (name !== 'constructor') {
        Object.defineProperty(Dock.prototype, name,
            Object.getOwnPropertyDescriptor(DockTray.prototype, name));
    }
}
