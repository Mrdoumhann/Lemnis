// Only run by make.sh, inside its own headless Shell: photographs each moving
// background by itself and ends that Shell.
import GdkPixbuf from 'gi://GdkPixbuf';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const KINDS = ['silk', 'waves', 'clouds', 'ripple', 'rings', 'ridges', 'contours', 'matrix'];
const SIZE = [240, 136]; // twice what the settings show, for scaled screens
const MOMENT = 40; // seconds into the animation

const sleep = ms => new Promise(done => GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => {
    done();
    return GLib.SOURCE_REMOVE;
}));

export default class Thumbnails {
    enable() {
        const out = GLib.getenv('LEMNIS_THUMBNAILS');
        if (!out || this._started)
            return;
        this._started = true;
        this._run(out).then(() => console.log('thumbnails: done'))
            .catch(e => console.error(e, 'thumbnails: failed'))
            .finally(() => global.context.terminate());
    }

    async _run(out) {
        await sleep(3000);
        Main.overview.hide();
        await sleep(1000);
        const lemnis = Main.extensionManager.lookup('lemnis@mrdoumhann.github.io').stateObj;
        const settings = lemnis.getSettings();
        const animation = lemnis._desktop._animation;
        settings.set_string('background-pattern', 'none');
        settings.set_int('anim-speed', 0);
        // The faint ones would not show at this size.
        settings.set_int('anim-opacity', 100);
        // Only the background: no panel, dock or anything else over it.
        for (const actor of Main.uiGroup.get_children()) {
            if (actor !== global.window_group)
                actor.hide();
        }
        for (const kind of KINDS) {
            settings.set_string('background-animation', kind);
            settings.set_int('anim-density', 100);
            const cache = animation._cache;
            animation._time = MOMENT;
            cache.setTime(MOMENT);
            cache.actor.queue_redraw();
            await sleep(600);
            const whole = `${GLib.get_user_cache_dir()}/${kind}.png`;
            const stream = Gio.File.new_for_path(whole).replace(null, false, 0, null);
            await new Promise((done, fail) => new Shell.Screenshot().screenshot(false,
                stream, (shot, result) => {
                    try {
                        shot.screenshot_finish(result);
                        done();
                    } catch (e) {
                        fail(e);
                    }
                }));
            stream.close(null);
            // PNG: gdk-pixbuf's JPEG writer here loses the colours.
            GdkPixbuf.Pixbuf.new_from_file(whole)
                .scale_simple(...SIZE, GdkPixbuf.InterpType.HYPER)
                .savev(`${out}/${kind}.png`, 'png', [], []);
        }
    }

    disable() {}
}
