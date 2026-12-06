// The moving background. Each frame costs a redraw of what shows of it, so it is
// capped to a frame rate, leaves out what windows hide, slows to a stop while
// something else moves, and rests whenever it cannot be seen.
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {parseColor} from './color.js';
import {FrameCache} from './frameCache.js';
import {windowOccluders} from './occluders.js';
import {Pace} from './pace.js';
import {PALETTES} from './palettes.js';
import {colourOf, currentTheme, lookOf, THEME_KEYS} from './themes.js';
import {ANIMATIONS, ART_ANIMATIONS} from './shaders.js';
import {Textures} from './textures.js';

const SETTINGS = ['background-animation', 'anim-color', 'anim-color2', 'anim-opacity',
    'anim-speed', 'anim-density', 'anim-fps',
    'matrix-color', 'matrix-color2', 'matrix-opacity', 'matrix-shade',
    'art-palette', 'art-color1', 'art-color2', 'art-color3', 'art-color4', 'art-opacity',
    'anim-freeze-motion', 'anim-skip-hidden',
    ...THEME_KEYS];
// Shader time starts over now and then to keep its precision: when nobody
// can see the jump, once past an hour; and past four hours (still a
// millisecond's precision) whether seen or not.
const TIME_WRAP = {unseen: 3600, always: 4 * 3600};

const now = () => GLib.get_monotonic_time() / 1e6;

export class Animation {
    // onKind() is called when another animation is chosen.
    constructor(parent, settings, onKind) {
        this._settings = settings;
        this._onKind = onKind;
        // The plain background, for the wallpapers that cover it.
        this._base = [0.125, 0.125, 0.145, 1];
        this._kind = 'none';
        // Answers whether a window on the canvas fills that monitor just now.
        this.filled = null;
        this._covered = []; // monitors nobody can see the background of
        this._timerId = 0;
        this._time = 0;
        this._last = 0;
        this._pace = new Pace();
        // Where the windows were at the last frame.
        this._windows = null;
        this._textures = new Textures();
        this._cache = new FrameCache(parent, () => [...this._covered,
            ...(this._settings?.get_boolean('anim-skip-hidden') ? windowOccluders() : [])]);
        for (const key of SETTINGS)
            settings.connectObject(`changed::${key}`, () => this._restyle(), this);
        this._restyle();
    }

    // Whether an abstract wallpaper is showing. These take the place of the
    // plain background, so the grid is drawn over them.
    get isArt() {
        return this._running && ART_ANIMATIONS.includes(this._kind);
    }

    get _running() {
        return this._kind in ANIMATIONS;
    }

    get actor() {
        return this._cache.actor;
    }

    setBase(...base) {
        this._base = base;
        if (this.isArt)
            this._cache.setUniform('u_base', ...base);
    }

    resize(width, height) {
        this._cache.resize(width, height);
    }

    // The view is moving: ease to a stop.
    disturb() {
        this._pace.disturb(now());
    }

    // While GNOME moves or resizes a window.
    hold(held) {
        this._pace.hold(held, now());
    }

    _restyle() {
        const settings = this._settings;
        const kind = lookOf(settings, 'background-animation');
        if (kind !== this._kind) {
            this._kind = kind;
            this._setShader(ANIMATIONS[kind] ?? null);
        }
        this._setColours();
        this._cache.setUniform('u_density', lookOf(settings, 'anim-density') / 100);
        this._cache.setTime(this._time);
        this._schedule();
        if (kind !== this._announced) {
            this._announced = kind;
            this._onKind?.();
        }
    }

    _setShader(shader) {
        let textures = [];
        try {
            textures = this._textures.for(shader?.textures);
        } catch (e) {
            console.error(e, 'gnome-canvas: no texture for the animated background');
            shader = null;
        }
        this._cache.setShader(shader, textures);
    }

    // Each family of animations keeps its own colours.
    _setColours() {
        const settings = this._settings;
        const colour = (name, value, alpha) => this._cache.setUniform(name,
            ...parseColor(value) ?? [0.5, 0.7, 1], alpha);
        const percent = key => lookOf(settings, key) / 100;
        if (ART_ANIMATIONS.includes(this._kind)) {
            const choice = settings.get_string('art-palette');
            const colours = choice === 'theme' ? currentTheme(settings).art
                : PALETTES[choice]?.colours ??
                    [1, 2, 3, 4].map(i => colourOf(settings, `art-color${i}`));
            colours.forEach((value, i) => colour(`u_color${i ? i + 1 : ''}`, value,
                i ? 1 : percent('art-opacity')));
            this._cache.setUniform('u_base', ...this._base);
            return;
        }
        const prefix = this._kind === 'matrix' ? 'matrix' : 'anim';
        colour('u_color', colourOf(settings, `${prefix}-color`),
            percent(`${prefix}-opacity`));
        colour('u_color2', colourOf(settings, `${prefix}-color2`), 1);
        if (this._kind === 'matrix')
            this._cache.setUniform('u_shade', percent('matrix-shade'));
    }

    _schedule() {
        if (this._timerId)
            GLib.source_remove(this._timerId);
        this._timerId = 0;
        // Without frames nobody would notice a monitor coming back.
        if (this._cache.actor)
            this._leaveOut([]);
        if (!this._running || lookOf(this._settings, 'anim-speed') === 0)
            return;
        this._last = GLib.get_monotonic_time();
        const rate = this._settings.get_int('anim-fps');
        this._cache.setRate(rate);
        const interval = Math.round(1000 / rate);
        this._timerId = GLib.timeout_add(GLib.PRIORITY_DEFAULT_IDLE, interval, () => {
            this._tick();
            return GLib.SOURCE_CONTINUE;
        });
    }

    _tick() {
        const time = GLib.get_monotonic_time();
        const elapsed = Math.min((time - this._last) / 1e6, 0.1);
        this._last = time;
        if (this._hidden) {
            if (this._time > TIME_WRAP.unseen) {
                this._time = 0;
                this._cache.setTime(this._time);
            }
            return;
        }
        const skip = this._settings.get_boolean('anim-skip-hidden');
        const freeze = this._settings.get_boolean('anim-freeze-motion');
        const windows = skip || freeze ? windowOccluders() : [];
        // However a window was moved, opened or closed. Only raised does not
        // count, so their order does not either.
        const seen = windows.map(rect => rect.join()).sort().join(';');
        if (this._windows !== null && seen !== this._windows)
            this.disturb();
        this._windows = seen;
        const factor = freeze ? this._pace.step(time / 1e6, elapsed) : 1;
        if (factor === 0)
            return;
        this._time = (this._time +
            elapsed * factor * lookOf(this._settings, 'anim-speed') / 100) % TIME_WRAP.always;
        this._cache.setTime(this._time);
        this._cache.queue();
    }

    // Nobody can see it, so nothing is drawn.
    get _hidden() {
        if (Main.sessionMode.isLocked || Main.overview.visible)
            return true;
        const covered = this._coveredMonitors();
        const all = covered.length === Main.layoutManager.monitors.length;
        // With every monitor covered nothing is asked for at all.
        this._leaveOut(all ? [] : covered.map(i => {
            const {x, y, width, height} = Main.layoutManager.monitors[i];
            return [x, y, width, height];
        }));
        return all;
    }

    // The monitors not to draw on while others go on.
    _leaveOut(rects) {
        if (String(rects) === String(this._covered))
            return;
        this._covered = rects;
        // One that is back in sight may be out of date, even with the animation
        // standing still.
        this._cache.actor.queue_redraw();
    }

    // The monitors a window fills: fullscreen, maximised, or filled on the
    // canvas. The others go on moving.
    _coveredMonitors() {
        const workspace = global.workspace_manager.get_active_workspace();
        const maximised = new Set(global.get_window_actors()
            .map(actor => actor.meta_window)
            .filter(win => win && !win.minimized &&
                win.get_maximize_flags() === Meta.MaximizeFlags.BOTH &&
                win.located_on_workspace(workspace))
            .map(win => win.get_monitor()));
        return Main.layoutManager.monitors.map((_m, i) => i).filter(i =>
            global.display.get_monitor_in_fullscreen(i) || maximised.has(i) ||
            this.filled?.(i));
    }

    destroy() {
        if (this._timerId)
            GLib.source_remove(this._timerId);
        this._timerId = 0;
        this._settings.disconnectObject(this);
        this._cache.destroy();
        this._cache = this._textures = this._settings = null;
    }
}
