import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';

import {Extension, InjectionManager} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {AltClick} from './lib/altClick.js';
import {Arranger} from './lib/arranger.js';
import {Canvas} from './lib/canvas.js';
import {Desktop} from './lib/desktop.js';
import {Docks} from './lib/dock/docks.js';
import {EdgeSnap} from './lib/edgeSnap.js';
import {addResetSize} from './lib/windowMenu.js';
import {WindowSizes} from './lib/windowSizes.js';
import {WheelSize} from './lib/wheelSize.js';
import {Welcome} from './lib/welcome.js';
import {FocusRing} from './lib/focusRing.js';
import * as Geo from './lib/geometry.js';
import {Groups} from './lib/groups.js';
import {HotCorner} from './lib/hotCorner.js';
import {Input} from './lib/input.js';
import {Launcher} from './lib/launcher.js';
import {LayoutMemory} from './lib/memory.js';
import {Minimap} from './lib/minimap.js';
import {OverviewBackdrop} from './lib/overviewBackdrop.js';
import {Motion} from './lib/motion.js';
import {PinBadges} from './lib/pinBadge.js';
import {Widgets} from './lib/widgets/widgets.js';
import {Selection} from './lib/selection.js';
import {BOOKMARKS, DIRECTIONS} from './lib/shortcuts.js';
import {CanvasMenus} from './lib/canvasMenus.js';
import {SingleWorkspace} from './lib/singleWorkspace.js';
import {SuperKey} from './lib/superKey.js';
import {FolderTheme} from './lib/folderTheme.js';
import {lookOf} from './lib/themes.js';
import {MenuStyle} from './lib/menuStyle.js';
import {AlignGuides} from './lib/alignGuides.js';
import {ThemeStyle} from './lib/themeStyle.js';
import {removeToast, showToast} from './lib/toast.js';

const KEY_PAN = 1 / 3;      // of the screen, per key press
const KEY_ZOOM = 1.25;
const GRID_PATTERNS = ['dots', 'lines', 'none'];
const ANIMATION_KINDS = ['none', 'contours', 'matrix', 'silk', 'waves', 'clouds', 'ripple', 'rings', 'ridges'];
const REVEAL_DELAY_MS = 120;
const REVEAL_BELOW = 0.3;   // share of a focused window that must be visible
const REVEAL_PICKED_BELOW = 0.8; // the same, for a window picked by name
// Super is ignored this long after it was used to move the camera.
const SUPER_QUIET = 0.4;    // s
// A press of GNOME's window-move button, let go sooner than this without
// moving, is a click.
const CLICK_MS = 400;
// How long the view must stand still to count as one to go back to.
const VIEW_REST_MS = 700;
// How far beside everything the empty canvas is shown, in canvas pixels.
const sameView = (a, b) => Math.abs(a.x - b.x) < 2 && Math.abs(a.y - b.y) < 2 &&
    Math.abs(a.zoom - b.zoom) < 0.005;
// Edge tiling grabs windows dragged near the screen's edge; auto-maximize
// opens large windows maximised.
const OVERRIDDEN = ['edge-tiling', 'auto-maximize'];
// The key held to move and resize windows with the mouse.
const MODIFIERS = {alt: '<Alt>', super: '<Super>'};

export default class GnomeCanvasExtension extends Extension {
    // The "unlock-dialog" session mode keeps the extension enabled behind the
    // lock screen. Disabling it there would gather all windows back onto the
    // screen and lose the canvas layout at every lock. No input is handled
    // while locked.
    enable() {
        try {
            this._enable();
        } catch (e) {
            // GNOME does not call disable() when enable() fails: what was done
            // so far is undone here.
            this.disable();
            throw e;
        }
    }

    _enable() {
        this._settings = this.getSettings();
        const canvas = this._canvas = new Canvas();
        this._motion = new Motion(canvas);
        this._arranger = new Arranger(canvas, this._motion, this._settings);
        this._edgeSnap = new EdgeSnap(canvas, this._settings);
        this._wheelSize = new WheelSize(canvas, this._settings, this._edgeSnap,
            this._arranger);
        this._desktop = new Desktop(canvas, this._settings, menu => this._fillMenu(menu),
            menu => this._fillSelectionMenu(menu));
        this._groups = this._memory = this._ring = this._dock = this._pins = null;
        this._widgets = null;
        this._hotCorner = null;
        this._single = null;
        this._selection = new Selection(canvas, this._desktop.menuActor);
        this._guides = new AlignGuides(canvas, this._settings, this._desktop.menuActor);
        this._input = new Input(canvas, this._motion, this._selection, this._settings);
        // A menu of its own, for the chosen windows only.
        this._input.onSelected = (x, y) => this._desktop.openSelectionMenu(x, y);
        this._altClick = new AltClick(CLICK_MS, win => {
            const entry = this._canvas.entryFor(win);
            if (entry && !entry.pinned && !this._dragging && !Main.overview.visible &&
                !Main.sessionMode.isLocked && Main.modalCount === 0 &&
                this._settings.get_boolean('click-center'))
                this._center(entry);
        });
        this._fit = null;
        this._revealId = 0;
        this._lastClose = 0;
        this._dragging = false;
        this._click = null;

        this._views = {previous: null, current: null};
        this._hiddenPins = null;
        this._viewId = 0;
        canvas.onCameraChanged = () => {
            this._noteView();
            this._desktop.stirred();
            this._desktop.update();
            this._groups?.update();
            this._widgets?.update();
            this._dock?.updateMinimaps();
            this._hotCorner?.refresh();
        };
        canvas.onDrawn = entry => {
            this._ring?.drawn(entry);
            this._pins?.drawn(entry);
        };
        canvas.onPinChanged = () => this._pins?.sync();
        canvas.onArrived = () => this._ring?.sync();
        canvas.onLayoutChanged = () => {
            this._ring?.sync();
            this._dock?.updateMinimaps();
            this._dock?.sync();
            this._memory?.schedule();
            this._hotCorner?.refresh();
        };
        canvas.onWindowRemoved = entry => {
            this._lastClose = GLib.get_monotonic_time();
            this._memory?.forget(entry);
            this._pins?.sync();
        };
        // A remembered place wins over a free one, if it is near the others.
        canvas.placer = (entry, size, monitor) =>
            this._arranger.recall(entry, this._memory?.claim(entry) ?? null, monitor) ??
            this._arranger.place(entry, size, monitor);
        canvas.sizes = new WindowSizes(this._settings, i => canvas.areaFor(i), () => ({
            primary: Main.layoutManager.primaryIndex,
            count: Main.layoutManager.monitors.length,
        }));
        // What was in the middle of the view stays there. Counted from where
        // the camera is going, so that quick changes add up right.
        canvas.onAreaChanged = (dx, dy) => this._motion.flyTo(
            // The camera moves against the way things move on screen.
            Geo.panByScreen(this._motion.destination, -dx, -dy));
        this._desktop.restWhen(monitor => canvas.isFilled(monitor));
        // At 100%, with the window exactly where a window of that size goes.
        canvas.onFilled = (rect, box) =>
            this._motion.flyTo({x: rect.x - box.x, y: rect.y - box.y, zoom: 1});
        canvas.isWidget = win => this._widgets?.isWidgetWindow(win) ?? false;
        canvas.onPlaced = entry => {
            if (entry.win === global.display.focus_window)
                this._revealFocus(REVEAL_PICKED_BELOW, true);
        };

        this._injections = new InjectionManager();
        addResetSize(this._injections, canvas);
        this._backdrop = null;
        try {
            this._backdrop = new OverviewBackdrop(this._injections, this._desktop.actor,
                () => this._desktop?.backdrop ?? []);
        } catch (e) {
            console.error(e, 'gnome-canvas: the overview keeps GNOME’s wallpaper');
        }
        // GNOME's own, unexported: without it, windows off the view animate
        // where they are not seen, and nothing worse.
        const wm = Object.getPrototypeOf(Main.wm);
        if (typeof wm._shouldAnimateActor === 'function') {
            this._injections.overrideMethod(wm, '_shouldAnimateActor',
                original => function (actor, types) {
                    return original.call(this, actor, types) && !canvas.suppressesAnimation(actor);
                });
        } else {
            console.warn('gnome-canvas: GNOME’s window animations have changed; left as they are');
        }

        global.display.connectObject(
            'grab-op-begin', (_d, win, op) => {
                this._desktop.hold(true);
                this._onGrabBegin(win, op);
            },
            'grab-op-end', () => {
                this._desktop.hold(false);
                this._onGrabEnd();
            },
            'notify::focus-window', () => this._onFocusChanged(), this);
        Main.overview.connectObject(
            'showing', () => {
                this._dock?.updateMinimaps();
                this._launcher?.close();
                this._input.endDrag();
                this._motion.stop();
                this._edgeSnap.cancel();
                this._guides.hide();
                this._wheelSize.cancel();
                canvas.setSuspended(true);
            },
            'hidden', () => {
                canvas.setSuspended(false);
                this._ring?.sync();
                this._dock?.updateMinimaps();
                this._onFocusChanged();
            }, this);
        Main.sessionMode.connectObject('updated', () => {
            if (Main.sessionMode.isLocked) {
                this._launcher?.close();
                this._input.endDrag();
                this._motion.stop();
            }
            this._dock?.updateMinimaps();
        }, this);
        global.workspace_manager.connectObject(
            'active-workspace-changed', () => this._dock?.updateMinimaps(), this);
        this._addKeybindings();

        // Changes to the system come last: GNOME does not call disable() if
        // enable() fails, so nothing above may leave them behind.
        this._overrideMutterSettings();
        this._overrideModifier();
        this._settings.connectObject(
            'changed::window-modifier', () => this._overrideModifier(), this);

        this._launcher = this._superKey = null;
        // A stylesheet is one of them: left loaded, it would outlive Lemnis.
        this._themeStyle = null;
        try {
            this._themeStyle = new ThemeStyle(this._settings);
        } catch (e) {
            console.error(e, 'gnome-canvas: the theme could not be applied');
        }
        this._menuStyle = null;
        try {
            this._menuStyle = new MenuStyle(this._settings);
        } catch (e) {
            console.error(e, 'gnome-canvas: GNOME’s menus could not be themed');
        }
        this._folderTheme = null;
        try {
            this._folderTheme = new FolderTheme(this._settings);
        } catch (e) {
            console.error(e, 'gnome-canvas: the folder icons could not be coloured');
        }
        this._settings.connectObject(
            'changed::super-launcher', () => this._syncLauncher(),
            'changed::dock', () => this._syncLauncher(), this);
        this._syncLauncher();
        this._startExtras();
        // Last: GNOME does not call disable() if enable() fails, and nothing
        // may be left lying over the screen.
        this._welcome = new Welcome(this._settings, this.path);
    }

    _startExtras() {
        const start = (name, create) => {
            try {
                return create();
            } catch (e) {
                console.error(e, `gnome-canvas: ${name} failed`);
                return null;
            }
        };
        const canvas = this._canvas;
        this._memory = start('layout memory', () => new LayoutMemory(canvas, this._settings));
        this._groups = start('groups', () =>
            new Groups(canvas, this._motion, this._desktop.layer, this._settings, this.path));
        this._widgets = start('widgets', () => new Widgets(canvas, this._motion,
            this._desktop.widgetLayer, this._settings, this.path));
        if (this._widgets)
            this._widgets.onMove = (rect, widget) => this._guideFor(rect, widget);
        if (this._widgets) {
            // Windows and widgets keep together: each knows where the other is.
            this._arranger.widgetRects = () => this._widgets?.rects ?? [];
            this._widgets.placer = this._arranger;
        }
        if (this._groups)
            this._groups.onMove = (rect, group, entries = []) => this._guideFor(rect, group, ...entries);
        // Last: it changes GNOME's settings.
        this._single = start('single workspace', () => new SingleWorkspace(this._settings));
        this._ring = start('focus ring', () => new FocusRing(canvas, this._settings));
        this._pins = start('pins', () => new PinBadges(canvas, this.path,
            entry => canvas.unpin(entry)));
        this._migrateCorner();
        this._hotCorner = start('hot corner', () => new HotCorner(canvas, this._motion,
            this._settings, () => this._frameAll(), entry => {
                Main.activateWindow(entry.win);
                this._center(entry);
            }, action => this._cornerAction(action), {
                start: () => this._arranger.reveal(),
                end: () => this._arranger.unreveal(),
                // Back where it was, and the view there.
                pick: entry => {
                    const rect = this._arranger.revealedFrom(entry) ?? canvas.worldRect(entry);
                    this._arranger.unreveal();
                    Main.activateWindow(entry.win);
                    const area = canvas.areaFor(canvas.monitorOf(entry));
                    this._motion.flyTo(Geo.cameraForWindow(rect, area), area);
                },
            }));
        this._startDock = () => start('dock', () => new Docks(this._settings, [
            this._settings, this.path,
            () => this.openPreferences(), appId => canvas.expectWindow(appId),
            // As the canvas starts, and behind the lock screen, the view stays
            // where it is; locking also leaves window sizes alone.
            (first, forLock) => canvas.holdPlaces(!first && !forLock, !forLock),
            (app, win) => (win ? this._showWindow(win) : this._showApp(app)),
            () => this._showAllApps(),
        ], (slot, monitor) => new Minimap(canvas, this._motion, this._settings,
            () => this._groups?.rects ?? [], slot, monitor)));
        this._syncDock();
        this._settings.connectObject('changed::dock', () => this._syncDock(), this);
        if (this._groups)
            this._groups.onChanged = () => this._dock?.updateMinimaps();
    }

    // Lemnis's dock, in the place of GNOME's top bar, or none: GNOME's bar and
    // any dock of the user's own stay as they are.
    _syncDock() {
        const wanted = this._settings.get_boolean('dock');
        if (wanted && !this._dock) {
            this._dock = this._startDock();
        } else if (!wanted && this._dock) {
            try {
                this._dock.destroy();
            } catch (e) {
                console.error(e, 'gnome-canvas: the dock did not close cleanly');
            }
            this._dock = null;
        }
    }

    // A view comes to rest: the one before it is the previous view.
    // Called for each frame the camera moves: one timer, waiting on until the
    // camera has rested long enough.
    _noteView() {
        this._viewMoved = GLib.get_monotonic_time();
        if (this._viewId)
            return;
        const wait = ms => GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => {
            const rested = (GLib.get_monotonic_time() - this._viewMoved) / 1000;
            if (rested < VIEW_REST_MS) {
                this._viewId = wait(Math.ceil(VIEW_REST_MS - rested));
                return GLib.SOURCE_REMOVE;
            }
            this._viewId = 0;
            const now = {...this._canvas.camera};
            const {current} = this._views;
            if (!current || !sameView(current, now))
                this._views = {previous: current, current: now};
            return GLib.SOURCE_REMOVE;
        });
        this._viewId = wait(VIEW_REST_MS);
    }

    // Widgets and pinned windows out of the way, and back. Only the windows
    // minimised here come back: not ones the user minimised.
    _toggleWidgets() {
        if (this._hiddenPins) {
            for (const win of this._hiddenPins) {
                if (this._canvas.entryFor(win))
                    win.unminimize();
            }
            this._hiddenPins = null;
            this._widgets?.setHidden(false);
            return;
        }
        const wins = this._canvas.userPinnedWindows()
            .filter(e => !e.win.minimized).map(e => e.win);
        wins.forEach(win => win.minimize());
        this._hiddenPins = wins;
        this._widgets?.setHidden(true);
    }

    _frameAll() {
        this._arranger.frameAll([...this._groups?.rects ?? [], ...this._widgets?.rects ?? []]);
    }

    // The extras: if one fails, the canvas keeps working without it.

    _syncLauncher() {
        // A part of Lemnis's dock: without it, the Super key is GNOME's.
        const wanted = this._settings.get_boolean('super-launcher') &&
            this._settings.get_boolean('dock');
        try {
            if (wanted && !this._superKey) {
                this._launcher = new Launcher(app => this._showApp(app));
                this._superKey = new SuperKey(() => this._onSuper());
            } else if (!wanted) {
                this._removeLauncher();
            }
        } catch (e) {
            console.error(e, 'gnome-canvas: app menu failed');
            this._removeLauncher();
        }
    }

    _removeLauncher() {
        this._superKey?.destroy();
        this._launcher?.destroy();
        this._superKey = this._launcher = null;
    }

    // The button at the start of the top bar's icons.
    _showAllApps() {
        if (!this._launcher || (!Main.overview.visible && !this._launcher.toggle()))
            Main.overview.showApps();
        else if (Main.overview.visible)
            Main.overview.hide();
    }

    _onSuper() {
        if (Main.sessionMode.isLocked ||
            GLib.get_monotonic_time() / 1e6 - this._input.lastSuperUse < SUPER_QUIET)
            return;
        // Opened from the hot corner or Activities: Super still closes it.
        if (Main.overview.visible)
            Main.overview.hide();
        else if (!this._launcher.toggle())
            // Never leave Super doing nothing.
            Main.overview.toggle();
    }

    // Activate a window picked from the top bar or the app menu, and fly to it
    // unless most of it is already in view.
    _showWindow(win) {
        Main.activateWindow(win);
        this._revealFocus(REVEAL_PICKED_BELOW, true);
    }

    _showApp(app) {
        const [win] = app.get_windows();
        if (win)
            this._showWindow(win);
        else
            app.activate();
    }

    // Each part is undone on its own: one that fails must not leave the
    // others, least of all the windows' transforms and GNOME's own settings.
    //
    // Lemnis stays on while the screen is locked (the unlock-dialog session
    // mode): turning it off would undo the canvas and heap every window in one
    // place at each lock, losing where they were. While locked it shows nothing
    // and does nothing: its keybindings work only in Shell.ActionMode.NORMAL,
    // the dock gives GNOME's top bar back (Main.sessionMode 'updated'), and the
    // canvas is behind the lock screen.
    disable() {
        const step = (what, undo) => {
            try {
                undo();
            } catch (e) {
                console.error(e, `gnome-canvas: ${what} could not be undone`);
            }
        };
        step('the view timer', () => {
            if (this._viewId)
                GLib.source_remove(this._viewId);
            this._viewId = 0;
        });
        // First, so that nothing below can leave it up.
        step('the welcome', () => this._welcome?.destroy());
        this._welcome = null;
        step('the settings', () => this._settings?.disconnectObject(this));
        // Windows put out of the way with the widgets come back.
        step('hidden windows', () => {
            for (const win of this._hiddenPins ?? []) {
                if (this._canvas?.entryFor(win))
                    win.unminimize();
            }
        });
        this._hiddenPins = null;
        // Saved while the windows are still where the user put them.
        step('the memory', () => this._memory?.destroy());
        step('the dock', () => this._dock?.destroy());
        this._dock = null;
        // First: while it is open it holds all input.
        step('the hot corner', () => this._hotCorner?.destroy());
        this._hotCorner = null;
        step('the groups', () => this._groups?.destroy());
        step('the widgets', () => this._widgets?.destroy());
        this._widgets = null;
        step('the focus ring', () => this._ring?.destroy());
        step('the pins', () => this._pins?.destroy());
        step('the single workspace', () => this._single?.destroy());
        this._single = null;
        this._memory = this._groups = this._ring = this._pins = null;
        step('the toast', () => removeToast());
        step('the launcher', () => this._removeLauncher());
        step('the theme', () => this._themeStyle?.destroy());
        this._themeStyle = null;
        step('the menu style', () => this._menuStyle?.destroy());
        this._menuStyle = null;
        step('the folder colours', () => this._folderTheme?.destroy());
        this._folderTheme = null;
        step('the shortcuts', () => {
            for (const name of this._keys ?? [])
                Main.wm.removeKeybinding(name);
        });
        step('the signals', () => {
            global.display.disconnectObject(this);
            Main.overview.disconnectObject(this);
            Main.sessionMode.disconnectObject(this);
            global.workspace_manager.disconnectObject(this);
        });
        step('the overview’s wallpaper', () => this._backdrop?.destroy());
        this._backdrop = null;
        step('the injections', () => this._injections?.clear());
        step('the reveal timer', () => {
            if (this._revealId)
                GLib.source_remove(this._revealId);
            this._revealId = 0;
        });
        step('alt-click', () => this._altClick?.destroy());
        step('the input', () => this._input?.destroy());
        step('the motion', () => this._motion?.destroy());
        step('the arranger', () => this._arranger?.destroy());
        step('wheel sizing', () => this._wheelSize?.destroy());
        step('edge snapping', () => this._edgeSnap?.destroy());
        step('the guides', () => this._guides?.destroy());
        // The windows back as GNOME has them, and GNOME's settings as they were.
        step('the canvas', () => this._canvas?.destroy());
        step('the desktop', () => this._desktop?.destroy());
        step('the Mutter settings', () => this._mutter && this._restoreMutterSettings());
        step('the window modifier', () => this._wmPrefs && this._restoreModifier());
        this._keys = this._injections = this._input = this._motion = null;
        this._desktop = this._canvas = this._settings = this._arranger = null;
        this._edgeSnap = this._wheelSize = this._guides = null;
        this._selection = this._altClick = null;
        this._mutter = this._wmPrefs = null;
    }

    // Switched off while the canvas is on. The user's own values are kept in
    // our settings, which survive a crash or logout that skips disable(); a
    // value is only saved when none is saved yet.
    _overrideMutterSettings() {
        this._mutter = new Gio.Settings({schema_id: 'org.gnome.mutter'});
        for (const key of OVERRIDDEN) {
            if (this._settings.get_string(`saved-${key}`) === '') {
                const value = this._mutter.get_user_value(key);
                this._settings.set_string(`saved-${key}`,
                    value ? String(value.get_boolean()) : 'default');
            }
            this._mutter.set_boolean(key, false);
        }
    }

    _restoreMutterSettings() {
        for (const key of OVERRIDDEN) {
            const saved = this._settings.get_string(`saved-${key}`);
            if (saved === 'default')
                this._mutter.reset(key);
            else if (saved !== '')
                this._mutter.set_boolean(key, saved === 'true');
            this._settings.reset(`saved-${key}`);
        }
    }

    // Saved and restored like the Mutter settings above.
    _overrideModifier() {
        this._wmPrefs ??= new Gio.Settings({schema_id: 'org.gnome.desktop.wm.preferences'});
        const key = 'mouse-button-modifier';
        if (this._settings.get_string(`saved-${key}`) === '') {
            const value = this._wmPrefs.get_user_value(key);
            // The user's own value may be '', so it is stored with a prefix.
            this._settings.set_string(`saved-${key}`,
                value ? `value:${value.get_string()[0]}` : 'default');
        }
        this._wmPrefs.set_string(key,
            MODIFIERS[this._settings.get_string('window-modifier')]);
    }

    _restoreModifier() {
        const key = 'mouse-button-modifier';
        const saved = this._settings.get_string(`saved-${key}`);
        if (saved === 'default')
            this._wmPrefs.reset(key);
        else if (saved.startsWith('value:'))
            this._wmPrefs.set_string(key, saved.slice('value:'.length));
        this._settings.reset(`saved-${key}`);
    }

    // While GNOME moves a window, what is seen follows the pointer at any zoom.
    _onGrabBegin(win, op) {
        this._motion.stop();
        this._motion.finishGlide();
        this._canvas.grabbed = true;
        this._grabbedEntry = this._canvas.entryFor(win);
        if (op !== Meta.GrabOp.MOVING && op !== Meta.GrabOp.MOVING_UNCONSTRAINED) {
            if (op !== Meta.GrabOp.KEYBOARD_MOVING) {
                const resized = this._grabbedEntry;
                if (resized && !resized.pinned)
                    resized.resizedFrom = this._canvas.worldRect(resized);
                this._arranger.resizeBegan(resized);
            }
            return;
        }
        const entry = this._canvas.entryFor(win);
        if (!entry)
            return;
        // Pinned to the screen: GNOME moves it; it lines up as the others do.
        if (entry.pinned) {
            if (this._arranger.snapsPinned(entry)) {
                this._pinnedMove = entry;
                this._motion.follow(() =>
                    this._guideFor(this._arranger.pinnedRect(entry), entry));
            }
            return;
        }
        this._click = this._clickCandidate(entry);
        this._dragging = true;
        this._canvas.hold(entry);
        // Moved with the pointer only: a move from the keyboard returned above.
        this._edgeSnap.begin(entry);
        this._wheelSize.begin(entry);
        // The pointer can move while the real window is held back at an edge.
        this._motion.follow(() => {
            this._canvas.updateHold();
            this._wheelSize.update();
            this._edgeSnap.update();
            // Going to an edge of the screen has its own box instead.
            this._guideFor(this._canvas.has(entry) && !this._edgeSnap.active
                ? this._canvas.worldRect(entry) : null, entry);
        });
    }

    // Alignment guides for what is being moved: a window (its entry), a
    // widget (its data) or a group and the windows in it; rect is where it is
    // on the canvas, or null when the lines go. It lines up with every window,
    // widget and group seen, those pinned to the screen too, as the canvas
    // sees them.
    _guideFor(rect, ...moving) {
        if (!rect) {
            this._guides.hide();
            return;
        }
        const canvas = this._canvas;
        const skip = new Set(moving);
        const workspace = global.workspace_manager.get_active_workspace();
        const others = [
            ...canvas.placedWindows().filter(e => !skip.has(e)).map(e => canvas.worldRect(e)),
            ...canvas.userPinnedWindows().filter(e => !skip.has(e) && !e.win.minimized &&
                e.win.located_on_workspace(workspace) && this._arranger.snapsPinned(e))
                .map(e => this._arranger.pinnedRect(e)),
            ...(this._widgets?.allRects(skip) ?? []),
            ...(this._groups?.rects ?? []).filter(g => !skip.has(g)).map(Groups.outline),
        ];
        this._guides.update(rect, others, this._settings.get_boolean('snap-move'));
    }

    // Mutter starts a modifier+drag move already on the press and keeps the event
    // to itself, so a Super+click is only known once the move ends.
    _clickCandidate(entry) {
        const [x, y, mods] = global.get_pointer();
        const modifier = global.display.get_compositor_modifiers();
        if (!this._settings.get_boolean('click-center') ||
            !modifier || (mods & modifier) !== modifier)
            return null;
        return {entry, x, y, time: GLib.get_monotonic_time(),
            from: this._canvas.worldRect(entry)};
    }

    _isClick(click) {
        const [x, y, mods] = global.get_pointer();
        // The button is still down if the move was cancelled with Escape.
        return !(mods & Clutter.ModifierType.BUTTON1_MASK) &&
            GLib.get_monotonic_time() - click.time < CLICK_MS * 1000 &&
            Math.hypot(x - click.x, y - click.y) < St.Settings.get().drag_threshold;
    }

    _onGrabEnd() {
        const click = this._click;
        this._click = null;
        this._canvas.grabbed = false;
        const grabbed = this._grabbedEntry;
        this._grabbedEntry = null;
        if (grabbed && this._canvas.has(grabbed)) {
            if (grabbed.resizedFrom)
                grabbed.resizedTo = this._canvas.worldRect(grabbed);
            this._canvas.limitSoon(grabbed);
        }
        const pinned = this._pinnedMove;
        this._pinnedMove = null;
        if (pinned) {
            this._motion.follow(null);
            this._guides.hide();
            this._arranger.pinnedMoved(pinned);
        }
        if (this._dragging) {
            this._dragging = false;
            this._motion.follow(null);
            this._guides.hide();
            // A turn of the wheel makes it more than a click.
            const clicked = !!click && !this._wheelSize.used && this._isClick(click);
            // The last move may not have had its frame yet.
            this._edgeSnap.update();
            const entry = this._canvas.release();
            if (entry && clicked && entry === click.entry) {
                this._edgeSnap.cancel();
                this._wheelSize.cancel();
                // Undo the pointer's jitter, which counts for more when
                // zoomed out, and do not snap.
                this._canvas.moveEntry(entry, click.from.x, click.from.y);
                this._center(entry);
            } else {
                const snapped = this._edgeSnap.end();
                if (!this._wheelSize.end(snapped) && !snapped && entry)
                    this._arranger.moved(entry);
            }
        }
        this._arranger.grabEnded();
        this._motion.settleSoon();
    }

    // A window picked with Alt+Tab, the dock or the overview may be anywhere on
    // the canvas: fly there.
    _onFocusChanged() {
        this._arranger.focusChanged(this._focusedEntry());
        this._revealFocus(REVEAL_BELOW, false);
    }

    // `picked`: the user chose the window by name, so a click elsewhere or an
    // earlier window closing does not stop the flight.
    _revealFocus(below, picked) {
        if (this._revealId)
            GLib.source_remove(this._revealId);
        this._revealId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, REVEAL_DELAY_MS, () => {
            this._revealId = 0;
            const t = GLib.get_monotonic_time();
            const [, , mods] = global.get_pointer();
            if (Main.overview.visible || Main.sessionMode.isLocked || this._dragging ||
                (mods & Clutter.ModifierType.BUTTON1_MASK) ||
                // Clicked on directly, or only focused because another closed.
                (!picked && (t / 1e6 - this._input.lastWindowPress < 0.5 ||
                    t - this._lastClose < 5e5)))
                return GLib.SOURCE_REMOVE;
            const entry = this._focusedEntry();
            if (entry && !entry.pinned &&
                this._canvas.shownShare(this._canvas.screenRect(entry)) < below)
                this._center(entry);
            return GLib.SOURCE_REMOVE;
        });
    }

    _focusedEntry() {
        return this._canvas.entryFor(global.display.focus_window);
    }

    // On the monitor it is seen on; out of sight, on the user's.
    _center(entry) {
        const canvas = this._canvas;
        const area = canvas.areaFor(canvas.monitorOf(entry));
        this._motion.flyTo(Geo.cameraForWindow(canvas.worldRect(entry), area), area);
    }

    // Show every window. Pressed again while still looking at that view, the
    // same key goes back.
    _toggleFit() {
        const {camera, overviewArea} = this._canvas;
        const near = (a, b) => Math.abs(a.x - b.x) < 2 && Math.abs(a.y - b.y) < 2 &&
            Math.abs(a.zoom - b.zoom) < 0.005;
        if (this._fit && near(camera, this._fit.to)) {
            this._motion.flyTo(this._fit.from);
            this._fit = null;
            return;
        }
        const rects = [...this._canvas.placedWindows().map(e => this._canvas.worldRect(e)),
            ...this._groups?.rects ?? [], ...this._widgets?.rects ?? []];
        if (!rects.length)
            return;
        const to = Geo.fitCamera(Geo.boundingBox(rects), overviewArea);
        this._fit = {from: {...camera}, to};
        this._motion.flyTo(to);
    }

    _addKeybindings() {
        this._keys = [];
        const bind = (name, handler) => {
            Main.wm.addKeybinding(name, this._settings, Meta.KeyBindingFlags.NONE,
                Shell.ActionMode.NORMAL, handler);
            this._keys.push(name);
        };
        const pan = (x, y) => () => {
            const {camera, currentArea: area} = this._canvas;
            this._motion.flyTo(Geo.panByScreen(
                camera, x * area.width * KEY_PAN, y * area.height * KEY_PAN));
        };
        bind('canvas-pan-left', pan(-1, 0));
        bind('canvas-pan-right', pan(1, 0));
        bind('canvas-pan-up', pan(0, -1));
        bind('canvas-pan-down', pan(0, 1));
        bind('canvas-toggle-overview', () => this._toggleFit());
        bind('canvas-go-home', () => {
            this._motion.flyTo({x: 0, y: 0, zoom: 1});
        });
        bind('canvas-center-focused', () => {
            const entry = this._focusedEntry();
            if (entry && !entry.pinned) {
                    this._center(entry);
            }
        });
        bind('canvas-zoom-reset', () => {
            const {currentArea: area} = this._canvas;
            this._motion.zoomTo(1,
                area.x + area.width / 2, area.y + area.height / 2);
        });
        const flip = (keys, label) => () => {
            const on = !keys.some(key => this._settings.get_boolean(key));
            keys.forEach(key => this._settings.set_boolean(key, on));
            showToast(`${label}: ${on ? 'on' : 'off'}`);
        };
        const cycle = (key, values) => () => this._settings.set_string(key,
            values[(values.indexOf(lookOf(this._settings, key)) + 1) % values.length]);
        const zoom = factor => () => {
            const {currentArea: area} = this._canvas;
            this._motion.zoomBy(factor,
                area.x + area.width / 2, area.y + area.height / 2);
        };
        bind('canvas-zoom-in', zoom(KEY_ZOOM));
        bind('canvas-zoom-out', zoom(1 / KEY_ZOOM));
        bind('canvas-toggle-minimap', flip(['minimap'], 'Minimap'));
        bind('canvas-toggle-dock', () => this._dock?.cycleState());
        bind('canvas-toggle-focus-ring', flip(['focus-ring'], 'Focus ring'));
        bind('canvas-toggle-snap', flip(['snap-move', 'snap-resize'], 'Grid snapping'));
        bind('canvas-cycle-grid', cycle('background-pattern', GRID_PATTERNS));
        bind('canvas-cycle-animation', cycle('background-animation', ANIMATION_KINDS));
        bind('canvas-undo-tidy', () => this._arranger.undoTidy());
        bind('canvas-new-group', () => {
            const [x, y] = global.get_pointer();
            this._groups?.add(x, y);
        });
        bind('canvas-app-menu', () => this._showAllApps());
        bind('canvas-preferences', () => this.openPreferences());
        bind('canvas-tidy', () => this._arranger.tidy());
        for (const direction of DIRECTIONS)
            bind(`canvas-focus-${direction}`, () => this._arranger.navigate(direction));
        for (const n of BOOKMARKS) {
            bind(`canvas-bookmark-go-${n}`, () => this._arranger.goBookmark(n));
            bind(`canvas-bookmark-set-${n}`, () => this._arranger.saveBookmark(n));
        }
        bind('canvas-toggle-nocull', () => {
            const on = this._canvas.toggleNoCulling();
            Main.notify('Lemnis', `Redraw fallback: ${on ? 'on' : 'off'}`);
        });
    }
}

// The menus' and the corners' methods are in lib/canvasMenus.js.
for (const name of Object.getOwnPropertyNames(CanvasMenus.prototype)) {
    if (name !== 'constructor') {
        Object.defineProperty(GnomeCanvasExtension.prototype, name,
            Object.getOwnPropertyDescriptor(CanvasMenus.prototype, name));
    }
}
