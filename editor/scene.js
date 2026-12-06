// The scene: everything a theme colours, standing open at once. It is coloured
// by the extension's own code; only what the Shell draws by hand (dock boxes,
// minimap, focus ring, groups) is repeated here with the defaults of the
// settings. The grid and the moving backgrounds behind it are backdrop.js's.
import {channels, luminance} from '../lib/themes.js';
import {themeCss} from '../lib/themeCss.js';
import {menuCss} from '../lib/menuCss.js';
import {gtkCss} from '../lib/gtkCss.js';
import {recolourFolder} from '../lib/folderIcons.js';

// The folders shown, of Adwaita's.
export const SHOWN_FOLDERS = ['places/folder', 'places/folder-documents',
    'places/folder-download', 'places/folder-music', 'places/folder-pictures',
    'places/user-home'];

const times = (n, make) => Array.from({length: n}, (_, i) => make(i)).join('');

// data-menu: the selectors of GNOME's whose colours an element takes, the
// later over the earlier, as the states of a button are.
const menu = (...selectors) => `data-menu="${selectors.join('|')}"`;
const P = '.panel-menu';
const button = (...states) => menu(`${P} .button`, ...states.map(s => `${P} .button${s}`));
// Switched on, GNOME has rules for quick toggles; off, they are plain buttons.
const toggle = (on, hover = false) => (on
    ? menu(`${P} .button`, `${P} .quick-toggle:checked`,
        ...hover ? [`${P} .quick-toggle:hover:checked`] : [])
    : button(...hover ? [':hover'] : []));
const item = (root, state) => menu(`${root} .popup-menu-item`,
    ...state ? [`${root} .popup-menu-item${state}`] : []);
const content = root => menu(`.popup-menu${root}`, `${root} .popup-menu-content`);
const separator = root => `<div class="sep" ${menu(
    `${root} .popup-separator-menu-item .popup-separator-menu-item-separator`)}></div>`;
const day = (...classes) => menu(`${P} .calendar .calendar-day`,
    ...classes.map(c => `${P} .calendar .calendar-day${c}`));

const bar = (percent, kind = '') => `<div class="gnome-canvas-bar"><div
    class="gnome-canvas-bar-fill ${kind}" style="width:${percent}%"></div></div>`;
const meter = (name, percent, kind) => `<div class="col" style="gap:3px">
    <div class="row"><span class="grow">${name}</span><span class="gnome-canvas-dim">${percent} %</span></div>
    ${bar(percent, `gnome-canvas-fill-${kind}`)}</div>`;
const tile = (name, dot, extra = '') => `<div class="gnome-canvas-card gnome-canvas-tile ${extra}">
    <div class="appicon"></div><span>${name}</span>
    <div class="gnome-canvas-app-dot ${dot}" style="${dot === 'none' ? 'visibility:hidden' : ''}"></div></div>`;

const group = (x, y, w, h, hue, name) => `<div class="abs" data-group="${hue}"
    style="left:${x}px;top:${y}px;width:${w}px;height:${h}px">
    <div class="gnome-canvas-group-title" data-part="title">${name}</div>
    <div data-part="body" style="height:${h - 28}px"></div></div>`;

const HTML = `
${group(20, 16, 560, 440, 0, 'Group · Hue 1')}
<span class="caption" style="left:330px;top:22px">GNOME app · with “Colour GNOME apps” on</span>
<div class="abs" data-ring style="left:34px;top:56px;width:532px;height:386px">
<div class="gtk" style="width:100%;height:100%;border-radius:inherit">
    <div class="side col" style="gap:2px"><div class="on">General</div><div>Network</div>
        <div>Appearance</div><div>Sound</div></div>
    <div class="grow col" style="gap:0">
        <div class="bar">Settings</div>
        <div class="body col">
            <div class="card row"><span class="grow">Night light</span><div class="switch"></div></div>
            <div class="card">Text in a card, with a <span class="link">link in the accent</span>.</div>
            <div class="view">$ make test<br>geometry: all tests passed</div>
            <div class="row" style="justify-content:flex-end"><span class="btn">Cancel</span>
                <span class="btn suggested">Apply</span></div>
        </div>
    </div>
    <div class="popover" style="right:12px;top:44px"><div>New window</div><div>Preferences</div></div>
</div></div>

<span class="caption" style="left:600px;top:8px">System menu</span>
<div class="abs gmenu col panel-surface" ${content(P)} style="left:600px;top:28px;width:350px">
    <div class="row"><span class="round" ${button()}>⚙</span><span class="round" ${button(':hover')}>🔒</span>
        <span class="grow"></span><span class="round" ${button()}>⏻</span></div>
    <div class="row">🔊<div class="slider" data-slider="${P} .slider"><i></i></div></div>
    <div style="display:grid;grid-template-columns:1fr 1fr;gap:8px">
        <div class="toggle" ${toggle(true)}>Wi-Fi</div><div class="toggle" ${toggle(true, true)}>Bluetooth · hover</div>
        <div class="toggle" ${toggle(false)}>Night Light</div><div class="toggle" ${toggle(false, true)}>Dark · hover</div>
    </div>
    ${separator(P)}
    <div class="item" ${item(P)}>Power Mode</div>
    <div class="item" ${item(P, ':hover')}>Sound output · hover</div>
    <div class="row item" ${item(P)}><span class="grow">Do Not Disturb</span>
        <span class="gswitch" ${menu(`${P} .toggle-switch`)}></span>
        <span class="gswitch checked" ${menu(`${P} .toggle-switch`, `${P} .toggle-switch:checked`)}></span></div>
</div>

<span class="caption" style="left:968px;top:8px">Calendar and notifications</span>
<div class="abs gmenu col" ${content(P)} style="left:968px;top:28px;width:300px">
    <div class="msg" ${menu(`${P} .message`)}><b>Download finished</b>lemnis.zip is in Downloads</div>
    <div class="msg" ${menu(`${P} .message`, `${P} .message:hover`)}><b>Meeting · hover</b>Starts in 10 minutes</div>
    <div class="center" style="font-weight:bold">‹ &nbsp; November &nbsp; ›</div>
    <div class="days" ${menu(`${P} .calendar`)}>
        ${times(28, i => `<span ${i === 17 ? day('.calendar-today') : i === 19 ? day(':selected')
            : i === 11 ? day(':hover') : day()}>${i + 1}</span>`)}
    </div>
    <div class="msg" ${menu(`${P} .events-button`)}><b>Today</b>No events</div>
</div>

<span class="caption" style="left:600px;top:508px">Window menu</span>
<div class="abs window-menu-box col" ${content('.window-menu')} style="left:600px;top:528px;gap:1px">
    <div class="item" ${item('.window-menu')}>Minimize</div>
    <div class="item" ${item('.window-menu', ':hover')}>Maximize · hover</div>
    <div class="item" ${item('.window-menu')}>Move</div>
    ${separator('.window-menu')}
    <div class="item" ${item('.window-menu')}>Close</div>
</div>

<span class="caption" style="left:806px;top:508px">Dock’s right-click menu</span>
<div class="abs gnome-canvas-menu" style="left:806px;top:528px">
    <div class="popup-menu-content col" style="gap:1px">
        <div class="popup-menu-item">Open</div><div class="popup-menu-item hover">New window · hover</div>
        <div class="popup-menu-item">Add to shortcuts</div><div class="popup-menu-item insensitive">Unavailable</div>
        <div class="popup-menu-item">Quit</div>
    </div>
</div>

<span class="caption" style="left:20px;top:476px">App menu</span>
<div class="abs gnome-canvas-launcher" style="left:20px;top:496px;border-style:solid">
    <div class="gnome-canvas-launcher-search">Search apps…</div>
    <div style="display:grid;grid-template-columns:repeat(6,1fr);gap:6px">
        ${['Files', 'Terminal', 'Browser', 'Music', 'Photos'].map((n, i) =>
            `<div class="gnome-canvas-launcher-app ${i === 1 ? 'selected' : ''}"><div class="appicon" style="margin:0 auto 6px;width:40px;height:40px"></div>${n}</div>`).join('')}
        <div class="gnome-canvas-launcher-app gnome-canvas-launcher-folder"><div class="appicon" style="margin:0 auto 6px;width:40px;height:40px"></div>Folder</div>
    </div>
</div>

${group(990, 414, 270, 140, 1, 'Group · Hue 2')}
<span class="caption" style="left:600px;top:770px">Selection, snapping, notes</span>
<div class="abs gnome-canvas-selected" style="left:600px;top:794px;width:130px;height:80px"></div>
<div class="abs gnome-canvas-selection-band" style="left:746px;top:794px;width:130px;height:80px"></div>
<div class="abs tile-preview gnome-canvas-snap-preview" style="left:892px;top:794px;width:130px;height:80px;border-radius:10px"></div>
<div class="abs gnome-canvas-toast" style="left:600px;top:896px">Group created: Work</div>
<div class="abs gnome-canvas-size-badge row" style="left:810px;top:894px">
    <div class="gnome-canvas-size-screen"><div class="gnome-canvas-size-part"></div></div>60 × 70 %</div>

<span class="caption" style="left:1040px;top:780px">Group hues · performance</span>
<div class="abs col" style="left:1040px;top:802px;width:240px;gap:6px">
    <div class="row" id="hues" style="gap:6px"></div>
    <div class="gnome-canvas-card col" style="padding:10px 12px">
        <svg id="graph" viewBox="0 0 216 70" width="216" height="70"></svg></div>
</div>

<span class="caption" style="left:20px;top:676px">Files · folders with “Colour folder icons” on</span>
<div class="abs gtk" style="left:20px;top:698px;width:560px;height:178px;flex-direction:column">
    <div class="bar">Home</div>
    <div id="folders" style="display:grid;grid-template-columns:repeat(6,1fr);gap:6px;
        padding:16px 12px"></div>
</div>

<span class="caption" style="left:20px;top:900px">Moving backgrounds start with</span>
<div class="abs col" style="left:20px;top:922px;width:330px;gap:4px;font-size:13px">
    <div class="row"><span style="width:70px" data-ink>Animation</span><div class="strip grow" data-strip="anim"></div></div>
    <div class="row"><span style="width:70px" data-ink>Rain</span><div class="strip grow" data-strip="matrix"></div></div>
    <div class="row"><span style="width:70px" data-ink>Art</span><div class="strip grow" data-strip="art"></div></div>
</div>

<div class="abs gnome-canvas-handle" style="left:1292px;top:470px;display:flex;align-items:center;justify-content:center">›</div>
<div class="abs gnome-canvas-column" style="left:1308px;top:0;width:292px;height:1000px">
    <div class="gnome-canvas-card gnome-canvas-tray row center"><span class="panel-button">🔍</span>
        <span class="panel-button hover">hover</span><span class="panel-button checked">▾ 🔊 ⏻</span></div>
    <div class="gnome-canvas-card gnome-canvas-clock"><div class="gnome-canvas-clock-date">Monday, 30 November</div>
        <div class="gnome-canvas-clock-time">14:25</div></div>
    <div class="gnome-canvas-card gnome-canvas-disks col">
        <div class="row"><span class="grow">System</span><span class="gnome-canvas-dim">212 GB free</span></div>${bar(48)}
        <div class="row"><span class="grow">Data</span><span class="gnome-canvas-dim">nearly full</span></div>${bar(86, 'gnome-canvas-fill-high')}
        <div class="row"><span class="grow">Backup</span><span class="gnome-canvas-dim">full</span></div>${bar(97, 'gnome-canvas-fill-full')}
        <div class="gnome-canvas-add">+ Add a place…</div></div>
    <div class="tiles">${tile('Files', 'short')}${tile('Terminal', 'gnome-canvas-in-use')}${tile('Browser', 'none', 'hover-tile')}</div>
    <div class="tiles">${tile('Music', 'short')}${tile('Notes', 'short')}</div>
    <div class="gnome-canvas-card gnome-canvas-perf col">
        ${meter('CPU', 34, 'cpu')}${meter('Memory', 61, 'ram')}${meter('Graphics', 22, 'gpu')}${meter('Network', 47, 'net')}</div>
    <div style="flex:1"></div>
    <canvas id="minimap" width="276" height="150"></canvas>
</div>`;

const rgba = (hex, alpha) => `rgba(${channels(hex)}, ${alpha})`;

// "selector, selector { a: b; }" blocks, as menuCss writes them, by selector.
function bySelector(css) {
    const found = new Map();
    for (const [, head, body] of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
        const declarations = body.split(';').map(d => d.trim()).filter(Boolean)
            .map(d => [d.slice(0, d.indexOf(':')), d.slice(d.indexOf(':') + 1)
                .replace('!important', '').trim()]);
        for (const selector of head.split(',').map(s => s.trim())) {
            if (!found.has(selector))
                found.set(selector, []);
            found.get(selector).push(...declarations);
        }
    }
    return found;
}

// St's states the browser does not know, as classes.
const forBrowser = css => css
    .replace(/:(focus-app|selected|insensitive|drop|checked|active)\b/g, '.$1')
    .replace(/:hover\b/g, ':is(:hover, .hover)');

export class Scene {
    // gnome: {dark, light}, the Shell's two stylesheets. shapes: stylesheet.css.
    // folders: {name: Adwaita's picture of it}, of SHOWN_FOLDERS.
    constructor(root, style, gnome, shapes, folders = {}) {
        this._root = root;
        this._style = style;
        this._gnome = gnome;
        this._shapes = shapes;
        root.innerHTML = HTML;
        this._folders = Object.entries(folders);
        root.querySelector('#folders').innerHTML = this._folders.map(([name]) =>
            `<div class="col center" style="gap:2px;align-items:center"><img width="72" height="72" alt=""
                data-folder="${name}"><span data-ink style="font-size:13px">${
                name.split('/')[1].replace(/^(folder|user)-?/, '') || 'folder'}</span></div>`).join('');
        // Selectors the scene asked GNOME's sheet for and did not find.
        this.missing = [];
    }

    paint(t) {
        const root = this._root;
        // Lemnis's shapes and colours, kept to the scene.
        this._style.textContent =
            `#scene {\n${this._shapes}\n${forBrowser(themeCss(t))}\n}`;
        root.style.backgroundColor = t.backdrop;
        root.style.color = t.text;
        this._menus(t);
        for (const [, name, value] of gtkCss(t, 'gtk-4.0').matchAll(/(--[\w-]+):\s*([^;]+);/g)) {
            for (const window of root.querySelectorAll('.gtk'))
                window.style.setProperty(name, value);
        }
        this._drawn(t);
    }

    _menus(t) {
        // As menuStyle.js chooses between GNOME's two sheets.
        const wanted = luminance(t.popup) > luminance(t.text) ? 'light' : 'dark';
        const rules = bySelector(menuCss(this._gnome[wanted], t));
        this.missing = [];
        const take = selector => {
            if (!rules.has(selector))
                this.missing.push(selector);
            return rules.get(selector) ?? [];
        };
        const merged = selectors => Object.fromEntries(selectors.flatMap(take));
        for (const element of this._root.querySelectorAll('[data-menu]')) {
            for (const property of element.painted ?? [])
                element.style.removeProperty(property);
            const declarations = merged(element.dataset.menu.split('|'));
            element.painted = Object.keys(declarations);
            for (const [property, value] of Object.entries(declarations))
                element.style.setProperty(property, value);
        }
        for (const slider of this._root.querySelectorAll('[data-slider]')) {
            const d = merged([slider.dataset.slider]);
            slider.style.background = d['-barlevel-background-color'] ?? rgba(t.text, 0.1);
            slider.firstElementChild.style.background =
                d['-barlevel-active-background-color'] ?? t.accent;
        }
    }

    _drawn(t) {
        const root = this._root;
        // The dock's boxes: white-or-text at 5 %, as boxCss() gives them.
        for (const card of root.querySelectorAll('.gnome-canvas-column .gnome-canvas-card')) {
            card.style.backgroundColor = rgba(t.text, card.classList.contains('hover-tile') ? 0.12 : 0.05);
            card.style.borderColor = rgba(t.text, 0.1);
        }
        const ring = root.querySelector('[data-ring]');
        ring.style.cssText += `;border:3px solid ${rgba(t.accent, 0.9)};border-radius:17px`;
        for (const view of root.querySelectorAll('[data-group]')) {
            const hue = t.series[view.dataset.group];
            const title = view.querySelector('[data-part=title]');
            title.style.cssText = `background:${rgba(hue, 0.75)};color:${readable(hue)}`;
            const body = view.querySelector('[data-part=body]');
            body.style.cssText += `;background:${rgba(hue, 0.09)};border:2px solid ${rgba(hue, 0.7)};` +
                'border-radius:0 0 12px 12px';
        }
        root.querySelector('#hues').innerHTML = t.series.map((hue, i) =>
            `<div class="grow center gnome-canvas-group-title" style="display:flex;border-radius:8px;
                background:${rgba(hue, 0.75)};color:${readable(hue)}">${i + 1}</div>`).join('');
        const lines = [[0, [40, 34, 44, 20, 30, 24, 38]], [4, [30, 28, 26, 27, 22, 21, 20]],
            [1, [60, 55, 58, 48, 52, 40, 46]], [2, [66, 62, 40, 52, 63, 56, 64]]];
        root.querySelector('#graph').innerHTML = lines.map(([hue, points]) =>
            `<polyline fill="none" stroke="${t.series[hue]}" stroke-width="2" points="${
                points.map((y, i) => `${i * 36},${y}`).join(' ')}"/>`).join('');
        for (const strip of root.querySelectorAll('[data-strip]'))
            strip.innerHTML = t[strip.dataset.strip].map(c => `<i style="background:${c}"></i>`).join('');
        for (const [name, svg] of this._folders) {
            root.querySelector(`[data-folder="${name}"]`).src =
                `data:image/svg+xml,${encodeURIComponent(recolourFolder(svg, t.folder))}`;
        }
        for (const label of root.querySelectorAll('[data-ink]'))
            label.style.color = t.text;
        this._minimap(t);
    }

    _minimap(t) {
        const cr = this._root.querySelector('#minimap').getContext('2d');
        cr.clearRect(0, 0, 276, 150);
        cr.beginPath();
        cr.roundRect(0.5, 0.5, 275, 149, 12);
        cr.fillStyle = rgba(t.text, 0.05);
        cr.fill();
        cr.strokeStyle = rgba(t.text, 0.1);
        cr.stroke();
        const outline = (x, y, w, h, line, fill) => {
            cr.fillStyle = fill;
            cr.fillRect(x, y, w, h);
            cr.strokeStyle = line;
            cr.strokeRect(x + 0.5, y + 0.5, w - 1, h - 1);
        };
        outline(22, 22, 110, 70, rgba(t.accent, 0.6), rgba(t.accent, 0.12));
        outline(34, 34, 52, 40, rgba(t.text, 0.95), rgba(t.accent, 0.65));
        outline(92, 40, 32, 28, rgba(t.text, 0.45), rgba(t.textWeak, 0.35));
        outline(170, 80, 60, 40, rgba(t.text, 0.45), rgba(t.textWeak, 0.35));
        outline(18, 14, 180, 100, rgba(t.warn, 0.95), rgba(t.warn, 0.07));
    }
}

// As groups.js writes on a hue.
function readable(hue) {
    const [x, white, dark] = [hue, '#ffffff', '#17171c'].map(luminance);
    const ratio = (a, b) => (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
    return ratio(x, white) >= ratio(x, dark) ? '#ffffff' : '#17171c';
}
