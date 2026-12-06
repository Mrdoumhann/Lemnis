// GNOME's overview shows the wallpaper (behind the workspaces and in each of
// them), not Lemnis's canvas. While Lemnis runs, that wallpaper is a still
// picture of the canvas's background instead, taken as the overview opens:
// the same look on both sides of Super. Only GNOME's picture in memory is
// changed, never the wallpaper setting; it is loaded again when Lemnis stops.
import Clutter from 'gi://Clutter';
import GDesktopEnums from 'gi://GDesktopEnums';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Mtk from 'gi://Mtk';
import Shell from 'gi://Shell';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

Gio._promisify(Shell.Screenshot, 'composite_to_stream');

const STYLE = GDesktopEnums.BackgroundStyle.ZOOM;

export class OverviewBackdrop {
    // backdrop(): the actors that draw the canvas's background (kept in the
    // picture); everything else on screen is left out of it.
    constructor(injections, desktopActor, backdrop) {
        this._desktopActor = desktopActor;
        this._backdrop = backdrop;
        this._changed = new Set();
        // GNOME 49 and 50 take a wallpaper only from a file: the picture is
        // written to a private folder that goes with the session, under two
        // names in turn (GNOME keeps each name's picture until told).
        this._folder = GLib.build_filenamev([GLib.get_user_runtime_dir(), 'lemnis']);
        this._turn = 0;
        this._writing = null;
        const self = this;
        // Every way into the overview (Super, the hot corner, a swipe) goes
        // through it, while the windows are still shown.
        injections.overrideMethod(Main.layoutManager, 'showOverview',
            original => function (...args) {
                if (!this._inOverview) {
                    try {
                        self._capture();
                    } catch (e) {
                        console.error(e, 'gnome-canvas: the overview keeps GNOME’s wallpaper');
                    }
                }
                return original.apply(this, args);
            });
    }

    // GNOME's wallpapers, one shared by every monitor unless it is a
    // slideshow; the overview's workspaces draw the same ones.
    _wallpapers() {
        const sources = new Set((Main.layoutManager._bgManagers ?? [])
            .map(m => m._backgroundSource).filter(Boolean));
        return [...sources].flatMap(s => Object.values(s._backgrounds ?? {}))
            .filter(bg => typeof bg?.set_texture === 'function' ||
                typeof bg?.set_file === 'function');
    }

    // GNOME 50 added the colour state: gjs gives the parameters' names.
    _paint(rect, scale) {
        this._withColourState ??=
            /color_state/.test(String(Clutter.Stage.prototype.paint_to_content));
        return this._withColourState
            ? global.stage.paint_to_content(rect, scale, null, Clutter.PaintFlag.NO_CURSORS)
            : global.stage.paint_to_content(rect, scale, Clutter.PaintFlag.NO_CURSORS);
    }

    _capture() {
        const monitor = Main.layoutManager.primaryMonitor;
        const wallpapers = this._wallpapers();
        if (!monitor || !wallpapers.length)
            return;
        const keep = new Set(this._backdrop());
        const hidden = [];
        const leaveOut = actor => {
            if (actor.visible) {
                actor.set_opacity_override(0);
                hidden.push(actor);
            }
        };
        const {uiGroup, _backgroundGroup: backgroundGroup} = Main.layoutManager;
        uiGroup.get_children().filter(a => a !== global.window_group).forEach(leaveOut);
        global.window_group.get_children().filter(a => a !== backgroundGroup).forEach(leaveOut);
        this._desktopActor.get_children().filter(a => !keep.has(a)).forEach(leaveOut);
        let content;
        try {
            const rect = new Mtk.Rectangle({
                x: monitor.x, y: monitor.y, width: monitor.width, height: monitor.height,
            });
            // In the stage's own colour space, which the wallpaper is then given.
            content = this._paint(rect, monitor.geometry_scale ?? 1);
        } finally {
            hidden.forEach(actor => actor.set_opacity_override(-1));
        }
        const texture = content?.get_texture();
        if (!texture)
            return;
        if (typeof wallpapers[0].set_texture === 'function') {
            for (const wallpaper of wallpapers) {
                wallpaper.set_texture(texture, STYLE, null);
                this._changed.add(wallpaper);
            }
        } else {
            this._writeAndSet(texture).catch(e =>
                console.error(e, 'gnome-canvas: the overview keeps GNOME’s wallpaper'));
        }
    }

    _file(turn) {
        return Gio.File.new_for_path(GLib.build_filenamev([this._folder,
            `overview-${turn}.png`]));
    }

    // Shown once written: the first time GNOME's wallpaper shows a moment
    // before it, after that the last picture does.
    async _writeAndSet(texture) {
        if (this._writing)
            return;
        this._writing = texture;
        try {
            GLib.mkdir_with_parents(this._folder, 0o700);
            this._turn = 1 - this._turn;
            const file = this._file(this._turn);
            Meta.BackgroundImageCache.get_default().purge(file);
            const stream = file.replace(null, false, Gio.FileCreateFlags.PRIVATE, null);
            await Shell.Screenshot.composite_to_stream(texture, -1, -1, -1, -1, 1,
                null, 0, 0, 1, stream);
            stream.close(null);
            if (!this._folder)
                return;
            for (const wallpaper of this._wallpapers()) {
                wallpaper.set_file(file, STYLE);
                this._changed.add(wallpaper);
            }
        } finally {
            this._writing = null;
        }
    }

    // GNOME loads its wallpaper again, fading into it.
    destroy() {
        const current = new Set(this._wallpapers());
        for (const wallpaper of this._changed) {
            if (current.has(wallpaper))
                wallpaper.emit('bg-changed');
        }
        this._changed.clear();
        for (const turn of [0, 1]) {
            const file = this._file(turn);
            try {
                Meta.BackgroundImageCache.get_default().purge(file);
                file.delete(null);
            } catch {
                // Never written.
            }
        }
        this._folder = null;
    }
}
