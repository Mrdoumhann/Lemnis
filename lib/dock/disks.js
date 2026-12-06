// The card of one disk. A click opens it, mounting it first if needed.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';

import {ShellMountOperation} from 'resource:///org/gnome/shell/ui/shellMountOperation.js';

import {showToast} from '../toast.js';
import {listDisks} from './diskList.js';
import {cardPadding, cardStyle} from './layout.js';
import {openUri} from './open.js';
import {dockScrollView} from './scroll.js';
import {onSurfaceClick} from './surface.js';

const USAGE_SECONDS = 30;
const MONITOR_SIGNALS = ['volume-added', 'volume-removed', 'volume-changed',
    'mount-added', 'mount-removed', 'mount-changed',
    'drive-connected', 'drive-disconnected', 'drive-changed'];
const NAME_FONT = 14.7; // the text's size at 100%
const ICON = 36; // and the icon's, however narrow the dock
// What a strip's box has besides the icon: the row's padding and the bar.
const STRIP_ROW = 12;

export class Disk {
    // menu(source, fill) opens the card's menu, with fill's entries first.
    constructor(key, menus, menu, expectWindow) {
        this._key = key;
        this._menus = menus;
        this._menu = menu;
        this._openUri = uri => openUri(uri, expectWindow);
        this.actor = new St.BoxLayout({
            style_class: 'gnome-canvas-card gnome-canvas-disk',
            orientation: Clutter.Orientation.VERTICAL,
        });
        onSurfaceClick(this.actor, () => {
            if (this._rows[0])
                this._open(this._rows[0].place);
        });
        this._scroll = dockScrollView();
        this._list = new St.BoxLayout({
            style_class: 'gnome-canvas-disks', orientation: Clutter.Orientation.VERTICAL,
        });
        this._scroll.set_child(this._list);
        this.actor.add_child(this._scroll);
        this._rows = [];
        this._timerId = 0;
        this._rebuildId = 0;
        this._width = 256;
        this._mode = 'open';
        this._metrics = {scale: 1, padding: 6};
        this._cancel = new Gio.Cancellable();
        this._monitor = Gio.VolumeMonitor.get();
        for (const signal of MONITOR_SIGNALS)
            this._monitor.connectObject(signal, () => this._rebuildSoon(), this);
        this._rebuild();
    }

    setSize(width, mode, metrics) {
        this._width = width;
        this._mode = mode;
        this._metrics = metrics;
        this._narrow = mode === 'narrow' || mode === 'strip';
        // Icons over their bars sit in the middle of the box, as the apps' do.
        for (const actor of [this._scroll, this._list]) {
            actor.y_expand = this._narrow;
            actor.y_align = this._narrow ? Clutter.ActorAlign.CENTER : Clutter.ActorAlign.FILL;
        }
        this.actor.style = cardStyle(metrics, mode, NAME_FONT);
        // Never squeezed to less than one whole row.
        const row = this._narrow ? this._iconSize + STRIP_ROW
            : Math.round(42 * metrics.scale) + 12;
        this._scroll.style = `min-height: ${row}px;`;
        this._rebuild();
    }

    // Several signals arrive together when something is plugged in.
    _rebuildSoon() {
        if (this._rebuildId)
            return;
        this._rebuildId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 200, () => {
            this._rebuildId = 0;
            this._rebuild();
            return GLib.SOURCE_REMOVE;
        });
    }

    _places() {
        return listDisks(this._monitor).filter(place => place.key === this._key);
    }

    get title() {
        return this._rows[0]?.place.name ?? 'disk';
    }

    _rebuild() {
        // Its row is about to go; a menu of another card stays.
        this._menus.closeFor(this.actor);
        this._list.destroy_all_children();
        this._rows = this._places().map(place => this._row(place));
        this._refreshUsage();
    }

    _canEject(place) {
        return !!(place.volume?.can_eject() || place.mount?.can_eject() ||
            (place.removable && place.mount?.can_unmount()));
    }

    // The width inside the card.
    get _inside() {
        return this._width - 2 * cardPadding(this._metrics.padding, this._mode)[1] - 2;
    }

    // As large as in the wide dock, if the box has room: in a strip it is the
    // height that is limited, elsewhere the width.
    get _iconSize() {
        const size = Math.round(ICON * this._metrics.scale);
        if (this._mode !== 'strip')
            return Math.min(size, this._narrow ? this._inside - 4 : size);
        const [v] = cardPadding(this._metrics.padding, this._mode);
        return Math.min(size, (this._metrics.stripBox ?? Infinity) - 2 * v - 2 - STRIP_ROW);
    }

    // In the narrow dock and the strip: the icon over its bar.
    _iconRow(place) {
        // In a strip there is no width to keep to.
        const room = this._mode === 'strip' ? Infinity : this._inside - 4;
        const iconSize = this._iconSize;
        const open = new St.Button({
            style_class: 'gnome-canvas-row', can_focus: true, accessible_name: place.name,
            x_align: Clutter.ActorAlign.CENTER,
            button_mask: St.ButtonMask.ONE | St.ButtonMask.THREE,
        });
        const content = new St.BoxLayout({
            style_class: 'gnome-canvas-disk-icon', orientation: Clutter.Orientation.VERTICAL,
        });
        // A disk that is not mounted looks the same; only its bar is missing.
        content.add_child(new St.Icon({gicon: place.icon, icon_size: iconSize}));
        const {track, fill, barWidth} = this._bar(Math.min(iconSize + 4, room));
        content.add_child(track);
        open.set_child(content);
        open.connect('clicked', (_b, clicked) => {
            if (clicked === Clutter.BUTTON_SECONDARY)
                this._rowMenu(open, place);
            else
                this._open(place);
        });
        this._list.add_child(open);
        return {place, track, fill, barWidth};
    }

    // The card's menu, from its surface.
    openMenu() {
        if (this._rows[0])
            this._rowMenu(this.actor, this._rows[0].place);
        else
            this._menu(this.actor);
    }

    _rowMenu(button, place) {
        this._menu(button, menu => {
            menu.addAction('Open', () => this._open(place));
            if (this._canEject(place))
                menu.addAction('Eject', () => this._eject(place));
        });
    }

    _bar(width) {
        const track = new St.Widget({
            style_class: 'gnome-canvas-bar', width, height: 4,
            x_align: Clutter.ActorAlign.CENTER, visible: false,
        });
        const fill = new St.Widget({style_class: 'gnome-canvas-bar-fill', height: 4});
        track.add_child(fill);
        return {track, fill, barWidth: width};
    }

    _row(place) {
        if (this._narrow)
            return this._iconRow(place);
        const line = new St.BoxLayout();
        const open = new St.Button({
            style_class: 'gnome-canvas-row', x_expand: true, can_focus: true,
            accessible_name: place.name,
            button_mask: St.ButtonMask.ONE | St.ButtonMask.THREE,
        });
        const content = new St.BoxLayout({style_class: 'gnome-canvas-row-content', x_expand: true});
        const iconSize = Math.round(ICON * this._metrics.scale);
        content.add_child(new St.Icon({gicon: place.icon, icon_size: iconSize}));
        const text = new St.BoxLayout({
            orientation: Clutter.Orientation.VERTICAL, x_expand: true,
            y_align: Clutter.ActorAlign.CENTER,
        });
        // Less the row's own padding, the icon, the gap and the eject button.
        const barWidth = Math.max(
            this._inside - 22 - iconSize - (this._canEject(place) ? 30 : 0), 60);
        const name = new St.Label({text: place.name, style: `max-width: ${barWidth}px;`});
        const detail = new St.Label({
            style_class: 'gnome-canvas-dim', style: `max-width: ${barWidth}px;`,
            text: place.root ? place.detail ?? '' : 'Not mounted · click to mount',
        });
        const {track, fill} = this._bar(barWidth);
        track.x_align = Clutter.ActorAlign.START;
        for (const actor of [name, detail, track])
            text.add_child(actor);
        content.add_child(text);
        open.set_child(content);
        open.connect('clicked', (_b, clicked) => {
            if (clicked === Clutter.BUTTON_SECONDARY)
                this._rowMenu(open, place);
            else
                this._open(place);
        });
        line.add_child(open);

        if (this._canEject(place)) {
            const eject = new St.Button({
                style_class: 'gnome-canvas-icon-button',
                y_align: Clutter.ActorAlign.CENTER, accessible_name: 'Eject',
                child: new St.Icon({icon_name: 'media-eject-symbolic', icon_size: 16}),
            });
            eject.connect('clicked', () => this._eject(place));
            line.add_child(eject);
        }
        this._list.add_child(line);
        return {place, detail, track, fill, barWidth};
    }

    // Asynchronous: a network share that stopped answering must not freeze the
    // Shell.
    _refreshUsage() {
        for (const row of this._rows) {
            row.place.root?.query_filesystem_info_async('filesystem::size,filesystem::free',
                GLib.PRIORITY_DEFAULT, this._cancel, (file, result) => {
                    let info;
                    try {
                        info = file.query_filesystem_info_finish(result);
                    } catch {
                        return;
                    }
                    if (!this._rows.includes(row))
                        return;
                    const size = info.get_attribute_uint64('filesystem::size');
                    const free = info.get_attribute_uint64('filesystem::free');
                    if (!size)
                        return;
                    const share = 1 - free / size;
                    // GNOME's own units, as in Files and Disks.
                    if (row.detail) {
                        row.detail.text =
                            `${GLib.format_size(free)} free of ${GLib.format_size(size)}`;
                    }
                    row.fill.width = Math.round(row.barWidth * share);
                    row.fill.style_class = `gnome-canvas-bar-fill${share > 0.95
                        ? ' gnome-canvas-fill-full' : share > 0.85
                            ? ' gnome-canvas-fill-high' : ''}`;
                    row.track.visible = true;
                });
        }
    }

    _open(place) {
        if (place.uri) {
            this._openUri(place.uri);
            return;
        }
        const operation = new ShellMountOperation(place.volume);
        place.volume.mount(Gio.MountMountFlags.NONE, operation.mountOp, null,
            (volume, result) => {
                try {
                    volume.mount_finish(result);
                    const mount = volume.get_mount();
                    if (mount)
                        this._openUri(mount.get_root().get_uri());
                } catch (e) {
                    // Cancelled password dialogs are not worth a message.
                    if (!e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.FAILED_HANDLED))
                        showToast(`Could not mount: ${e.message}`);
                } finally {
                    operation.close();
                }
            });
    }

    _eject({volume, mount}) {
        const target = mount?.can_eject() ? mount : volume?.can_eject() ? volume : mount;
        const eject = target.can_eject();
        const operation = new ShellMountOperation(target);
        const done = (object, result) => {
            try {
                if (eject)
                    object.eject_with_operation_finish(result);
                else
                    object.unmount_with_operation_finish(result);
                showToast('It is safe to remove the device');
            } catch (e) {
                showToast(`Could not eject: ${e.message}`);
            } finally {
                operation.close();
            }
        };
        if (eject)
            target.eject_with_operation(Gio.MountUnmountFlags.NONE, operation.mountOp, null, done);
        else
            target.unmount_with_operation(Gio.MountUnmountFlags.NONE, operation.mountOp, null, done);
    }

    setActive(active) {
        if (this._timerId)
            GLib.source_remove(this._timerId);
        this._timerId = 0;
        if (!active)
            return;
        this._refreshUsage();
        this._timerId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, USAGE_SECONDS, () => {
            this._refreshUsage();
            return GLib.SOURCE_CONTINUE;
        });
    }

    destroy() {
        this.setActive(false);
        if (this._rebuildId)
            GLib.source_remove(this._rebuildId);
        this._rebuildId = 0;
        this._cancel.cancel();
        this._monitor.disconnectObject(this);
        this._rows = [];
        this.actor.destroy();
    }
}
