// What is playing, in any app that says so (MPRIS: browsers, music and video
// players): its cover, title and artist, buttons to play, pause and skip, its
// loudness, and a list of links kept to play later. It plays nothing itself: a
// link opens in the app that opens such links. A click on the title brings the
// app forward. The bars under the title move while something plays; they are
// drawn, not heard.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Gvc from 'gi://Gvc';
import Soup from 'gi://Soup?version=3.0';
import St from 'gi://St';

import {MprisSource} from 'resource:///org/gnome/shell/ui/mpris.js';
import {Slider} from 'resource:///org/gnome/shell/ui/slider.js';
import {getMixerControl} from 'resource:///org/gnome/shell/ui/status/volume.js';

import {parseColor} from '../color.js';
import {showToast} from '../toast.js';
import {cleanLink, MAX_LINKS} from './data.js';
import {nameOnHover} from './buttonName.js';

// One for all: GNOME's source has no way to be done with.
let source = null;
let session = null;

const YOUTUBE = /^(?:www\.|m\.|music\.)?(?:youtube\.com|youtu\.be)$/;
const TITLE_TIMEOUT_S = 10;

const COVER = 72;
const BARS = 30;
const BARS_HEIGHT = 40;
const FRAME_MS = 40;
// The height a bar rests at.
const REST = 0.07;
// Parts of names that say nothing about which app it is.
const GENERIC = new Set(['org', 'com', 'net', 'io', 'mpris', 'mediaplayer2', 'instance',
    'desktop', 'gnome', 'kde', 'app', 'player', '']);

// The words in an app's names: "org.mozilla.firefox" and "Firefox" share one.
function nameWords(...names) {
    const words = new Set();
    for (const name of names) {
        for (const word of String(name ?? '').toLowerCase().split(/[^a-z0-9]+/)) {
            if (!GENERIC.has(word) && !/^\d+$/.test(word) && !/^instance\d*/.test(word))
                words.add(word);
        }
    }
    return words;
}

// A title for a link: a file's name; else where it goes, without the scheme
// and "www.".
function linkTitle(url) {
    try {
        const uri = GLib.Uri.parse(url, GLib.UriFlags.NONE);
        const path = uri.get_path();
        if (uri.get_scheme() === 'file')
            return decodeURIComponent(path.split('/').filter(Boolean).at(-1) ?? path);
        const host = (uri.get_host() ?? '').replace(/^www\./, '');
        const query = uri.get_query();
        const rest = `${path === '/' ? '' : path}${query ? `?${query}` : ''}`;
        return `${host}${decodeURIComponent(rest)}` || url;
    } catch {
        return url;
    }
}

// A YouTube link's title, asked of YouTube itself; null for other links or
// when it does not answer.
async function youtubeTitle(url, cancellable) {
    let host;
    try {
        host = GLib.Uri.parse(url, GLib.UriFlags.NONE).get_host() ?? '';
    } catch {
        return null;
    }
    if (!YOUTUBE.test(host))
        return null;
    session ??= new Soup.Session({timeout: TITLE_TIMEOUT_S});
    const ask = `https://www.youtube.com/oembed?format=json&url=${encodeURIComponent(url)}`;
    const message = Soup.Message.new('GET', ask);
    if (!message)
        return null;
    const bytes = await new Promise((resolve, reject) => {
        session.send_and_read_async(message, GLib.PRIORITY_DEFAULT, cancellable, (s, result) => {
            try {
                resolve(s.send_and_read_finish(result));
            } catch (e) {
                reject(e);
            }
        });
    });
    if (message.get_status() !== Soup.Status.OK)
        return null;
    const {title, author_name: author} = JSON.parse(new TextDecoder().decode(bytes.get_data()));
    if (typeof title !== 'string' || !title.trim())
        return null;
    return typeof author === 'string' && author ? `${title} — ${author}` : title;
}

export class Media {
    constructor(widget, context) {
        this._widget = widget;
        this._context = context;
        widget.links ??= [];
        source ??= new MprisSource();
        this._player = null;
        this._players = new Set();
        this._active = false;
        this._levels = new Array(BARS).fill(REST);
        this._phases = Array.from({length: BARS}, () => Math.random() * Math.PI * 2);
        this._speeds = Array.from({length: BARS}, () => 2 + Math.random() * 5);
        this._targets = new Array(BARS).fill(REST);
        this._tickId = 0;

        this.actor = new St.BoxLayout({
            style_class: 'gnome-canvas-widget-body gnome-canvas-media',
            orientation: Clutter.Orientation.VERTICAL,
        });
        this._buildTop();
        this._bars = new St.DrawingArea({
            style_class: 'gnome-canvas-media-bars', height: BARS_HEIGHT, x_expand: true,
        });
        this._bars.connect('repaint', area => this._drawBars(area));
        this.actor.add_child(this._bars);
        this._buildControls();
        this._buildList();

        source.connectObject(
            'player-added', (_s, player) => this._watch(player),
            'player-removed', (_s, player) => this._forget(player), this);
        source.players.forEach(player => this._watch(player));

        this._mixer = getMixerControl();
        this._stream = null;
        this._mixer.connectObject(
            'state-changed', () => this._findStream(),
            'stream-added', () => this._findStream(),
            'stream-removed', () => this._findStream(),
            'default-sink-changed', () => this._findStream(), this);
        this._choose();
        this._findStream();
        this._showVolume();
        this.paint();
    }

    _buildTop() {
        const top = new St.BoxLayout({style_class: 'gnome-canvas-media-top'});
        // A cover of any shape fills the square, cut to it: a video's is 16:9.
        this._art = new St.Widget({
            style_class: 'gnome-canvas-media-art', width: COVER, height: COVER,
            layout_manager: new Clutter.BinLayout(),
        });
        this._cover = new St.Icon({
            style_class: 'gnome-canvas-media-cover', icon_size: COVER,
            fallback_icon_name: 'audio-x-generic-symbolic',
        });
        this._art.add_child(this._cover);
        top.add_child(this._art);
        const side = new St.BoxLayout({
            orientation: Clutter.Orientation.VERTICAL, x_expand: true,
            y_align: Clutter.ActorAlign.CENTER, style_class: 'gnome-canvas-media-side',
        });
        this._titleButton = new St.Button({
            style_class: 'gnome-canvas-media-title-button', x_align: Clutter.ActorAlign.START,
            can_focus: false, accessible_name: 'Show the app',
        });
        this._title = new St.Label({style_class: 'gnome-canvas-media-title'});
        this._title.clutter_text.ellipsize = 3; // Pango.EllipsizeMode.END
        this._titleButton.set_child(this._title);
        this._titleButton.connect('clicked', () => this._player?.raise());
        this._artist = new St.Label({style_class: 'gnome-canvas-dim gnome-canvas-media-artist'});
        this._artist.clutter_text.ellipsize = 3;
        side.add_child(this._titleButton);
        side.add_child(this._artist);
        top.add_child(side);
        this.actor.add_child(top);
    }

    _button(box, icon, name, action) {
        const b = new St.Button({
            style_class: 'gnome-canvas-media-button', can_focus: false,
            accessible_name: name, child: new St.Icon({icon_name: icon}),
        });
        b.connect('clicked', () => action());
        nameOnHover(b);
        box.add_child(b);
        return b;
    }

    _buildControls() {
        const row = new St.BoxLayout({style_class: 'gnome-canvas-media-buttons'});
        this._previous = this._button(row, 'media-skip-backward-symbolic', 'Previous',
            () => this._player?.previous());
        this._play = this._button(row, 'media-playback-start-symbolic', 'Play or pause',
            () => this._player?.playPause());
        this._next = this._button(row, 'media-skip-forward-symbolic', 'Next',
            () => this._player?.next());
        row.add_child(new St.Widget({x_expand: true}));
        this._mute = this._button(row, 'audio-volume-high-symbolic', 'Mute',
            () => this._stream?.change_is_muted(!this._stream.is_muted));
        this._volume = new Slider(0);
        this._volume.add_style_class_name('gnome-canvas-media-volume');
        this._volume.y_align = Clutter.ActorAlign.CENTER;
        this._volume.x_expand = false;
        // Its presses and its wheel are its own, not the widget's or the canvas's.
        this._volume.gnomeCanvasOwnPress = true;
        this._volume.gnomeCanvasScrolls = () => true;
        this._volume.connect('notify::value', () => this._setVolume());
        row.add_child(this._volume);
        this._listButton = this._button(row, 'view-list-symbolic', 'Links',
            () => this._toggleList());
        this._listButton.toggle_mode = true;
        this.actor.add_child(row);
    }

    _buildList() {
        this._list = new St.BoxLayout({
            style_class: 'gnome-canvas-media-list', orientation: Clutter.Orientation.VERTICAL,
            visible: false,
        });
        this._rows = new St.BoxLayout({orientation: Clutter.Orientation.VERTICAL, x_expand: true});
        this._rowsScroll = new St.ScrollView({
            style_class: 'gnome-canvas-media-rows',
            hscrollbar_policy: St.PolicyType.NEVER,
            vscrollbar_policy: St.PolicyType.AUTOMATIC,
            overlay_scrollbars: true, x_expand: true,
            child: this._rows,
        });
        const adjustment = this._rowsScroll.vadjustment;
        this._rowsScroll.gnomeCanvasScrolls = () => adjustment.upper > adjustment.page_size + 1;
        this._list.add_child(this._rowsScroll);
        const actions = new St.BoxLayout({style_class: 'gnome-canvas-media-list-actions'});
        const action = (icon, label, act) => {
            const b = new St.Button({
                style_class: 'gnome-canvas-media-action', can_focus: false, x_expand: true,
                child: new St.BoxLayout({
                    style_class: 'gnome-canvas-media-action-box',
                    x_align: Clutter.ActorAlign.CENTER,
                }),
            });
            b.child.add_child(new St.Icon({icon_name: icon}));
            b.child.add_child(new St.Label({text: label, y_align: Clutter.ActorAlign.CENTER}));
            b.connect('clicked', act);
            actions.add_child(b);
            return b;
        };
        action('edit-paste-symbolic', 'Paste link', () => this._pasteLink());
        this._addPlaying = action('list-add-symbolic', 'Add what plays',
            () => this._addPlayingLink());
        this._list.add_child(actions);
        this.actor.add_child(this._list);
        this._fillList();
    }

    // ---- players --------------------------------------------------------

    _watch(player) {
        if (this._players.has(player))
            return;
        this._players.add(player);
        player.connectObject('changed', () => {
            // The one that changed last, unless another is playing.
            this._last = player;
            this._choose();
        }, this);
        this._choose();
    }

    _forget(player) {
        player.disconnectObject(this);
        this._players.delete(player);
        if (this._last === player)
            this._last = null;
        this._choose();
    }

    // The one playing; else the one that changed last; else any.
    _choose() {
        const players = [...this._players].filter(p => p.canPlay);
        const chosen = players.find(p => p.status === 'Playing') ??
            (players.includes(this._last) ? this._last : players[0]) ?? null;
        const changed = chosen !== this._player;
        this._player = chosen;
        if (changed)
            this._findStream();
        this._show();
        this._animate();
    }

    get _playing() {
        return this._player?.status === 'Playing';
    }

    // Where the playing track is, if the app says.
    _playingUrl() {
        try {
            const url = this._player?._playerProxy?.Metadata?.['xesam:url']?.deepUnpack();
            return typeof url === 'string' && url ? url : null;
        } catch {
            return null;
        }
    }

    _show() {
        const player = this._player;
        const enabled = !!player;
        for (const b of [this._previous, this._play, this._next, this._titleButton])
            b.reactive = enabled;
        this._previous.opacity = player?.canGoPrevious ? 255 : 90;
        this._next.opacity = player?.canGoNext ? 255 : 90;
        this._addPlaying.reactive = !!this._playingUrl();
        this._addPlaying.opacity = this._addPlaying.reactive ? 255 : 110;
        if (!player) {
            this._title.text = 'Nothing playing';
            this._artist.text = 'Music and videos that play show here';
            this._showArt(null);
            this._cover.gicon = null;
            this._cover.icon_name = 'audio-x-generic-symbolic';
            this._play.child.icon_name = 'media-playback-start-symbolic';
            return;
        }
        this._title.text = player.trackTitle || player.app?.get_name() || 'Playing';
        this._artist.text = (player.trackArtists ?? []).join(', ');
        this._play.child.icon_name = this._playing
            ? 'media-playback-pause-symbolic' : 'media-playback-start-symbolic';
        const url = player.trackCoverUrl;
        this._showArt(url || null);
        if (!url) {
            this._cover.gicon = player.app?.get_icon() ?? null;
            if (!this._cover.gicon)
                this._cover.icon_name = 'audio-x-generic-symbolic';
        }
    }

    // The cover as the square's picture, cropped to it; the app's icon when
    // there is none.
    _showArt(url) {
        if (url === this._coverUrl)
            return;
        this._coverUrl = url;
        const safe = url && !/["\\\n]/.test(url);
        this._art.style = safe
            ? `background-image: url("${url}"); background-size: cover; ` +
              'background-position: center;'
            : null;
        this._cover.visible = !safe;
    }

    // ---- loudness -------------------------------------------------------

    // The app's own sound if it can be told apart, else the speakers'.
    _findStream() {
        if (this._mixer?.get_state() !== Gvc.MixerControlState.READY) {
            this._useStream(null);
            return;
        }
        const player = this._player;
        let stream = null;
        if (player) {
            const words = nameWords(player.app?.get_id(), player.app?.get_name(),
                player._busName?.replace('org.mpris.MediaPlayer2.', ''));
            stream = this._mixer.get_sink_inputs().find(s => {
                const own = nameWords(s.get_application_id(), s.get_name(), s.get_icon_name());
                return [...own].some(word => words.has(word));
            }) ?? null;
        }
        this._useStream(stream ?? this._mixer.get_default_sink());
    }

    _useStream(stream) {
        if (stream === this._stream)
            return;
        this._stream?.disconnectObject(this);
        this._stream = stream;
        stream?.connectObject(
            'notify::volume', () => this._showVolume(),
            'notify::is-muted', () => this._showVolume(), this);
        this._showVolume();
    }

    _showVolume() {
        const stream = this._stream;
        this._mute.reactive = this._volume.reactive = !!stream;
        this._volume.opacity = this._mute.opacity = stream ? 255 : 110;
        const max = this._mixer?.get_vol_max_norm() || 1;
        const level = stream && !stream.is_muted ? stream.volume / max : 0;
        this._syncing = true;
        this._volume.value = Math.min(level, 1);
        this._syncing = false;
        this._mute.child.icon_name = !stream || stream.is_muted || level <= 0
            ? 'audio-volume-muted-symbolic'
            : level < 1 / 3 ? 'audio-volume-low-symbolic'
                : level < 2 / 3 ? 'audio-volume-medium-symbolic' : 'audio-volume-high-symbolic';
        this._mute.accessible_name = stream?.is_muted ? 'Unmute' : 'Mute';
    }

    _setVolume() {
        const stream = this._stream;
        if (this._syncing || !stream)
            return;
        const value = this._volume.value;
        stream.volume = value * this._mixer.get_vol_max_norm();
        stream.push_volume();
        if (stream.is_muted !== value <= 0)
            stream.change_is_muted(value <= 0);
    }

    // ---- the bars -------------------------------------------------------

    setActive(active) {
        this._active = active;
        this._animate();
    }

    // Moving while something plays and the widget is seen; settling after.
    _animate() {
        const moving = this._active && (this._playing || this._levels.some(l => l > REST + 0.01));
        if (moving && !this._tickId) {
            this._tickId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, FRAME_MS, () => {
                this._step();
                if (this._active && (this._playing || this._levels.some(l => l > REST + 0.01)))
                    return GLib.SOURCE_CONTINUE;
                this._tickId = 0;
                return GLib.SOURCE_REMOVE;
            });
        } else if (!moving && this._tickId) {
            GLib.source_remove(this._tickId);
            this._tickId = 0;
        }
        this._bars.queue_repaint();
    }

    _step() {
        const t = GLib.get_monotonic_time() / 1e6;
        const playing = this._playing;
        // A beat about twice a second, and a slower swell.
        const beat = Math.exp(-((t % 0.47) / 0.09));
        const swell = 0.8 + 0.2 * Math.sin(t * 0.9);
        for (let i = 0; i < BARS; i++) {
            if (!playing) {
                this._targets[i] = REST;
            } else if (Math.random() < 0.3) {
                // Lower notes are stronger, as in most music; each bar now
                // and then jumps to a new height.
                const low = 1 - i / BARS * 0.5;
                const wave = 0.5 + 0.5 * Math.sin(t * this._speeds[i] + this._phases[i]);
                this._targets[i] = REST + (0.1 + 0.55 * Math.random() ** 1.4 + 0.25 * wave) *
                    swell * low;
            }
            // The beat lifts the low end at once.
            const target = Math.min(this._targets[i] +
                (playing ? 0.35 * beat * Math.max(0, 1 - i / (BARS * 0.4)) : 0), 1);
            const level = this._levels[i];
            const ease = target > level ? 0.55 : 0.16;
            this._levels[i] = Math.min(Math.max(level + (target - level) * ease, REST), 1);
        }
        this._bars.queue_repaint();
    }

    _drawBars(area) {
        const cr = area.get_context();
        const [width, height] = area.get_surface_size();
        const [from, to] = this._barColours ?? [[0.4, 0.6, 0.9], [0.7, 0.4, 0.8]];
        const slot = width / BARS;
        const barWidth = Math.max(slot * 0.55, 2);
        const radius = barWidth / 2;
        for (let i = 0; i < BARS; i++) {
            const p = i / (BARS - 1);
            cr.setSourceRGBA(...from.map((v, k) => v + (to[k] - v) * p), 0.9);
            // Out from the middle, as a wave is drawn.
            const h = Math.max(this._levels[i] * height, barWidth);
            const x = i * slot + (slot - barWidth) / 2;
            const y = (height - h) / 2;
            cr.newSubPath();
            cr.arc(x + radius, y + radius, radius, Math.PI, 0);
            cr.arc(x + radius, y + h - radius, radius, 0, Math.PI);
            cr.closePath();
            cr.fill();
        }
        cr.$dispose();
    }

    // The theme's accent, going into its fifth hue.
    paint() {
        const theme = this._context.theme();
        this._barColours = [parseColor(theme.accent).slice(0, 3),
            parseColor(theme.series[4]).slice(0, 3)];
        this._bars.queue_repaint();
    }

    // ---- links ----------------------------------------------------------

    _toggleList() {
        this._list.visible = this._listButton.checked;
    }

    _fillList() {
        this._rows.destroy_all_children();
        const links = this._widget.links;
        if (!links.length) {
            this._rows.add_child(new St.Label({
                text: 'Links you keep show here', style_class: 'gnome-canvas-dim gnome-canvas-media-empty',
            }));
        }
        links.forEach((link, index) => {
            const row = new St.BoxLayout({style_class: 'gnome-canvas-media-row'});
            const open = new St.Button({
                style_class: 'gnome-canvas-media-link', can_focus: false, x_expand: true,
                accessible_name: `Open ${link.title}`,
            });
            const label = new St.Label({text: link.title, x_expand: true,
                x_align: Clutter.ActorAlign.START});
            label.clutter_text.ellipsize = 3;
            open.set_child(label);
            open.connect('clicked', () => this._open(link));
            row.add_child(open);
            const remove = new St.Button({
                style_class: 'gnome-canvas-media-button gnome-canvas-media-remove',
                can_focus: false, accessible_name: 'Remove link',
                child: new St.Icon({icon_name: 'window-close-symbolic'}),
            });
            nameOnHover(remove);
            remove.connect('clicked', () => {
                this._widget.links.splice(index, 1);
                this._linksChanged();
            });
            row.add_child(remove);
            this._rows.add_child(row);
        });
    }

    _linksChanged() {
        this._fillList();
        this._context.save();
    }

    _keep(link) {
        const links = this._widget.links;
        if (links.some(l => l.url === link.url)) {
            showToast('That link is in the list already');
            return false;
        }
        if (links.length >= MAX_LINKS) {
            showToast(`The list keeps ${MAX_LINKS} links`);
            return false;
        }
        links.push(link);
        this._linksChanged();
        return true;
    }

    _pasteLink() {
        St.Clipboard.get_default().get_text(St.ClipboardType.CLIPBOARD, (_c, text) => {
            const url = text?.trim().split(/\s+/)[0] ?? '';
            const link = cleanLink({url, title: linkTitle(url)});
            if (!link) {
                showToast('Copy a link first, then paste it here');
                return;
            }
            if (this._keep(link))
                this._nameLink(link);
        });
    }

    // Its real name, when the site says it.
    async _nameLink(link) {
        this._cancellable ??= new Gio.Cancellable();
        try {
            const title = await youtubeTitle(link.url, this._cancellable);
            const named = title && cleanLink({url: link.url, title});
            if (!named || !this._widget.links.includes(link))
                return;
            link.title = named.title;
            this._linksChanged();
        } catch (e) {
            if (!e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED))
                console.warn(`gnome-canvas: no title for a link: ${e.message}`);
        }
    }

    _addPlayingLink() {
        const url = this._playingUrl();
        if (!url)
            return;
        const player = this._player;
        const artists = (player?.trackArtists ?? []).filter(Boolean).join(', ');
        const title = [player?.trackTitle, artists].filter(Boolean).join(' — ') || linkTitle(url);
        const link = cleanLink({url, title});
        if (link)
            this._keep(link);
    }

    _open(link) {
        // Kept before links were checked as they are now.
        if (!cleanLink(link)) {
            showToast(`Could not open ${link.title}`);
            return;
        }
        try {
            Gio.AppInfo.launch_default_for_uri(link.url,
                global.create_app_launch_context(0, -1));
        } catch (e) {
            showToast(`Could not open ${link.title}`);
            console.error(e, 'gnome-canvas: a link did not open');
        }
    }

    destroy() {
        this._cancellable?.cancel();
        this._cancellable = null;
        if (this._tickId)
            GLib.source_remove(this._tickId);
        this._tickId = 0;
        source?.disconnectObject(this);
        this._mixer?.disconnectObject(this);
        this._stream?.disconnectObject(this);
        this._stream = this._mixer = null;
        for (const player of this._players)
            player.disconnectObject(this);
        this._players.clear();
        this._player = this._last = null;
    }
}
