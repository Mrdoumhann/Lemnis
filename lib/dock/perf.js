// Processor, memory, graphics cards and network, every two seconds, and only
// while the card can be seen. A click opens them as graphs over the last two
// minutes.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';

import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import {meterColours} from '../themes.js';
import {Graph, remember} from './graph.js';
import {readText} from './io.js';
import {cardPadding, cardStyle} from './layout.js';
import * as Parse from './parse.js';

const SECONDS = 2;
const PADDING = 18; // the card's width not taken by a bar, before any setting
const STRIP_METER = 62; // a meter's width along the top or bottom
const FONT = {open: 13, compact: 12, narrow: 11, strip: 11}; // at 100%

// A name, a value and a thin bar. Narrow, the name and the value are short and
// stand on top of each other.
class Meter {
    // kind: which of the colours it has. shortName: the name in the narrow dock.
    constructor(title, kind, shortName = title) {
        this._shortName = shortName;
        this.actor = new St.BoxLayout({
            style_class: 'gnome-canvas-meter', orientation: Clutter.Orientation.VERTICAL,
        });
        this._head = new St.BoxLayout();
        this.title = new St.Label({x_expand: true});
        this.value = new St.Label({style_class: 'gnome-canvas-dim'});
        this._head.add_child(this.title);
        this._head.add_child(this.value);
        this._track = new St.Widget({style_class: 'gnome-canvas-bar', height: 5});
        this._fill = new St.Widget({
            style_class: `gnome-canvas-bar-fill gnome-canvas-fill-${kind}`, height: 5,
        });
        this._track.add_child(this._fill);
        this.actor.add_child(this._head);
        this.actor.add_child(this._track);
        this._name = title;
        this._text = '';
        this._width = 100;
        this._share = 0;
        this._narrow = false;
        this.kind = kind;
        this.history = [];
        this.text = '';
    }

    get name() {
        return this._name;
    }

    destroy() {
        this.actor.destroy();
        this.actor = this._head = this.title = this.value = this._track = this._fill = null;
    }

    set(share, text) {
        remember(this.history, share ?? 0);
        this.text = this._text = text;
        this._share = share ?? 0;
        this._show();
    }

    // stacked: the name over the value, for the narrow dock.
    resize(width, narrow, stacked = narrow) {
        this._width = this._track.width = width;
        this._narrow = narrow;
        this._head.orientation = stacked
            ? Clutter.Orientation.VERTICAL : Clutter.Orientation.HORIZONTAL;
        const align = stacked ? Clutter.ActorAlign.CENTER : Clutter.ActorAlign.FILL;
        this.title.x_align = this.value.x_align = align;
        this._show();
    }

    _show() {
        const share = Math.min(Math.max(this._share, 0), 1);
        this.title.text = this._narrow ? this._shortName : this._name;
        this.value.text = this._narrow && this._text ? `${Math.round(share * 100)}%` : this._text;
        this._fill.width = Math.round(this._width * share);
    }
}

// One nvidia-smi that keeps reporting, rather than a new one every time, and
// one for every dock that shows it: each line goes to all that listen. It
// stops when the last stops listening.
const nvidia = {listeners: new Set(), process: null, cancel: null};

function listenNvidia(path, listener) {
    nvidia.listeners.add(listener);
    if (!nvidia.process) {
        try {
            const process = nvidia.process = Gio.Subprocess.new([path,
                '--query-gpu=index,name,utilization.gpu,memory.used,memory.total,temperature.gpu',
                '--format=csv,noheader,nounits', `--loop=${SECONDS}`],
            Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_SILENCE);
            const stream = new Gio.DataInputStream({base_stream: process.get_stdout_pipe()});
            const cancel = nvidia.cancel = new Gio.Cancellable();
            const next = () => stream.read_line_async(GLib.PRIORITY_DEFAULT, cancel,
                (source, result) => {
                    let line;
                    try {
                        [line] = source.read_line_finish_utf8(result);
                    } catch {
                        return;
                    }
                    if (line === null || cancel.is_cancelled())
                        return;
                    const gpu = Parse.nvidiaLine(line);
                    nvidia.listeners.forEach(l => l(gpu));
                    next();
                });
            next();
        } catch (e) {
            nvidia.process = null;
            console.error(e, 'gnome-canvas: nvidia-smi failed');
        }
    }
    return () => {
        nvidia.listeners.delete(listener);
        if (nvidia.listeners.size)
            return;
        nvidia.cancel?.cancel();
        nvidia.process?.force_exit();
        nvidia.process = nvidia.cancel = null;
    };
}

export class Perf {
    // theme() gives the theme of the moment, for the graphs.
    constructor(menus, theme) {
        this._menus = menus;
        this._theme = theme;
        this.actor = new St.Button({
            style_class: 'gnome-canvas-card gnome-canvas-perf-card',
            can_focus: true, accessible_name: 'Performance graphs',
        });
        this.actor.connect('clicked', () => this._openGraphs());
        this._content = new St.BoxLayout({
            style_class: 'gnome-canvas-perf', orientation: Clutter.Orientation.VERTICAL,
            x_expand: true,
        });
        this.actor.set_child(this._content);
        this._graphs = null; // the open popup's
        this._netHistory = {received: [], sent: []};
        this._width = 256 - PADDING;
        this._meters = new Map();
        this._timerId = 0;
        this._cancel = null;
        this._leaveNvidia = null;
        this._cpu = null;
        this._traffic = null;
        this._nm = null;

        this._meter('cpu', 'CPU', 'cpu');
        this._meter('ram', 'RAM', 'ram');
        this._gpus = new St.BoxLayout({
            style_class: 'gnome-canvas-perf', orientation: Clutter.Orientation.VERTICAL,
        });
        this._content.add_child(this._gpus);
        const net = this._net = new St.BoxLayout({orientation: Clutter.Orientation.VERTICAL});
        this._netName = new St.Label({text: 'Network'});
        this._netRate = new St.Label({style_class: 'gnome-canvas-dim'});
        net.add_child(this._netName);
        net.add_child(this._netRate);
        this._content.add_child(net);
        // Other cards that report their load in sysfs (AMD's do).
        this._cards = this._findCards();
        this._nvidiaPath = GLib.find_program_in_path('nvidia-smi');
        this._loadNetworkNames();
    }

    _meter(id, title, kind, parent = this._content, shortName = title) {
        let meter = this._meters.get(id);
        if (!meter) {
            meter = new Meter(title, kind, shortName);
            meter.resize(this._width, this._narrow, this._narrow && !this._horizontal);
            this._meters.set(id, meter);
            parent.add_child(meter.actor);
        }
        return meter;
    }

    // In a strip the meters stand side by side.
    setSize(width, mode, metrics) {
        const horizontal = mode === 'strip';
        const narrow = mode === 'narrow' || horizontal;
        this.actor.style = cardStyle(metrics, mode, FONT[mode]);
        this._narrow = narrow;
        this._horizontal = horizontal;
        const orientation = horizontal
            ? Clutter.Orientation.HORIZONTAL : Clutter.Orientation.VERTICAL;
        this._content.orientation = this._gpus.orientation = orientation;
        this._net.visible = !narrow;
        this._width = horizontal ? Math.round(STRIP_METER * metrics.scale)
            : width - 2 * cardPadding(metrics.padding, mode)[1] - 2;
        this._meters.forEach(
            meter => meter.resize(this._width, narrow, narrow && !horizontal));
    }

    _findCards() {
        const cards = [];
        for (let i = 0; i < 8; i++) {
            const device = `/sys/class/drm/card${i}/device`;
            if (!GLib.file_test(`${device}/gpu_busy_percent`, GLib.FileTest.EXISTS))
                continue;
            let screen = false;
            try {
                screen = new TextDecoder().decode(
                    GLib.file_get_contents(`${device}/boot_vga`)[1]).trim() === '1';
            } catch {
                // Not every card says.
            }
            cards.push({
                id: `card${i}`, device, screen, title: screen ? 'GPU · display' : 'GPU',
            });
        }
        return cards;
    }

    // Wi-Fi's name and signal, if NetworkManager's library is there.
    async _loadNetworkNames() {
        try {
            const {default: NM} = await import('gi://NM');
            NM.Client.new_async(null, (_source, result) => {
                try {
                    const client = NM.Client.new_finish(result);
                    if (this.actor)
                        this._nm = {NM, client};
                } catch (e) {
                    console.error(e, 'gnome-canvas: no network names');
                }
            });
        } catch (e) {
            console.error(e, 'gnome-canvas: no network names');
        }
    }

    _networkTitle(iface) {
        const device = this._nm?.client.get_device_by_iface(iface);
        const point = device?.get_active_access_point?.();
        const ssid = point?.get_ssid();
        if (ssid) {
            return `Wi-Fi · ${this._nm.NM.utils_ssid_to_utf8(ssid.get_data())} ` +
                `· ${point.get_strength()}%`;
        }
        return GLib.file_test(`/sys/class/net/${iface}/wireless`, GLib.FileTest.EXISTS)
            ? 'Wi-Fi' : `Network · ${iface}`;
    }

    setActive(active) {
        if (active === !!this._timerId)
            return;
        if (!active) {
            this._stop();
            return;
        }
        this._cancel = new Gio.Cancellable();
        // Old counters would give a wrong first rate, and old graphs a gap that
        // does not show.
        this._cpu = this._traffic = null;
        this._meters.forEach(meter => (meter.history.length = 0));
        this._netHistory.received.length = this._netHistory.sent.length = 0;
        this._startNvidia();
        const tick = () => this._tick(this._cancel).catch(e => {
            if (!e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED))
                console.error(e, 'gnome-canvas: reading performance failed');
        });
        tick();
        this._timerId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, SECONDS, () => {
            tick();
            return GLib.SOURCE_CONTINUE;
        });
    }

    _stop() {
        if (this._timerId)
            GLib.source_remove(this._timerId);
        this._timerId = 0;
        this._cancel?.cancel();
        this._cancel = null;
        this._leaveNvidia?.();
        this._leaveNvidia = null;
    }

    async _tick(cancel) {
        const [stat, meminfo, route, dev] = await Promise.all(
            ['/proc/stat', '/proc/meminfo', '/proc/net/route', '/proc/net/dev']
                .map(path => readText(path, cancel)));
        if (cancel.is_cancelled())
            return;

        const cpu = Parse.cpuTimes(stat);
        if (this._cpu) {
            const share = Parse.cpuShare(this._cpu, cpu);
            this._meter('cpu').set(share, `${Math.round(share * 100)}%`);
        }
        this._cpu = cpu;

        const ram = Parse.memory(meminfo);
        this._meter('ram').set(ram.used / ram.total,
            `${Parse.formatBytes(ram.used)} / ${Parse.formatBytes(ram.total)}`);

        const iface = Parse.defaultInterface(route);
        const now = iface && Parse.traffic(dev, iface);
        const time = GLib.get_monotonic_time() / 1e6;
        if (!now) {
            this._netName.text = 'No network';
            this._netRate.text = '';
        } else {
            this._netName.text = this._networkTitle(iface);
            const last = this._traffic;
            if (last?.iface === iface && time > last.time) {
                const rate = key => Parse.formatBytes(
                    Math.max(now[key] - last[key], 0) / (time - last.time));
                this._netRate.text = `↓ ${rate('received')}/s    ↑ ${rate('sent')}/s`;
                for (const key of ['received', 'sent']) {
                    remember(this._netHistory[key],
                        Math.max(now[key] - last[key], 0) / (time - last.time));
                }
            }
        }
        this._traffic = now && {...now, iface, time};

        for (const card of this._cards) {
            const read = name => readText(`${card.device}/${name}`, cancel)
                .then(Number).catch(() => null);
            const [load, used, total] = await Promise.all(
                ['gpu_busy_percent', 'mem_info_vram_used', 'mem_info_vram_total'].map(read));
            if (cancel.is_cancelled())
                return;
            const meter = this._meter(card.id, card.title, 'gpu', this._gpus,
                card.screen ? 'Disp' : 'GPU');
            // The card that draws the screen is always last.
            if (card.screen && this._gpus.last_child !== meter.actor)
                this._gpus.set_child_above_sibling(meter.actor, null);
            const memory = used !== null && total
                ? ` · ${Parse.formatBytes(used)}` : '';
            meter.set((load ?? 0) / 100, load === null ? '—' : `${load}%${memory}`);
        }
        this._updateGraphs();
    }

    _startNvidia() {
        this._leaveNvidia?.();
        this._leaveNvidia = null;
        if (this._nvidiaPath)
            this._leaveNvidia = listenNvidia(this._nvidiaPath, gpu => this._showNvidia(gpu));
    }

    _showNvidia(gpu) {
        if (!gpu)
            return;
        const meter = this._meter(`nvidia${gpu.index}`, `GPU · ${gpu.name}`,
            'gpu', this._gpus, 'GPU');
        const parts = [gpu.load === null ? '—' : `${Math.round(gpu.load * 100)}%`];
        if (gpu.used !== null)
            parts.push(Parse.formatBytes(gpu.used));
        if (gpu.temperature !== null)
            parts.push(`${Math.round(gpu.temperature)}°C`);
        meter.set(gpu.load, parts.join(' · '));
        this._updateGraphs();
    }

    _openGraphs() {
        this._menus.open(this.actor, menu => {
            // Nothing to choose, but not greyed out either.
            const item = new PopupMenu.PopupBaseMenuItem(
                {activate: false, hover: false, can_focus: false});
            const box = new St.BoxLayout({
                style_class: 'gnome-canvas-graphs', orientation: Clutter.Orientation.VERTICAL,
            });
            item.add_child(box);
            menu.addMenuItem(item);
            box.add_child(new St.Label({
                style_class: 'gnome-canvas-graph-note', text: 'Last 2 minutes',
            }));
            const popup = this._graphs = {box, rows: new Map(), net: null};
            box.connect('destroy', () => {
                if (this._graphs === popup)
                    this._graphs = null;
            });
            this._updateGraphs();
        });
    }

    // The graphs in a box of one's own, the first child of which is a heading,
    // as the system monitor widget shows them. null takes them away.
    showGraphsIn(box) {
        this._graphs = box ? {box, rows: new Map(), net: null} : null;
        this._updateGraphs();
    }

    // Meters appear as their first readings arrive, so rows may be added.
    _updateGraphs() {
        const popup = this._graphs;
        if (!popup)
            return;
        // In the card's order.
        const meters = [this._meters.get('cpu'), this._meters.get('ram'),
            ...this._gpus.get_children().map(
                actor => [...this._meters.values()].find(m => m.actor === actor))];
        const colours = meterColours(this._theme());
        meters.forEach((meter, index) => {
            let graph = popup.rows.get(meter);
            if (!graph) {
                graph = new Graph(meter.name, [colours[meter.kind]]);
                popup.rows.set(meter, graph);
                // After the heading.
                popup.box.insert_child_at_index(graph.actor, index + 1);
            }
            graph.show(meter.text, [meter.history], 1);
        });
        if (!popup.net) {
            popup.net = new Graph('Network', [colours.net, colours.cpu]);
            popup.box.add_child(popup.net.actor);
            popup.netNote = new St.Label({style_class: 'gnome-canvas-graph-note'});
            popup.net.actor.add_child(popup.netNote);
        }
        const {received, sent} = this._netHistory;
        // Rates have no top of their own: the graph's is the highest seen.
        const top = Math.max(...received, ...sent, 10 * 1024);
        popup.net.title.text = this._netName.text;
        popup.netNote.text =
            `First line: download · second: upload · full height ${Parse.formatBytes(top)}/s`;
        popup.net.show(this._netRate.text, [received, sent], top);
    }

    destroy() {
        this._stop();
        this._meters.forEach(meter => meter.destroy());
        this._meters.clear();
        this._nm = null;
        this.actor.destroy();
        this.actor = null;
    }
}
