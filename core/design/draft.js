// The draft: all of it drawn in Lemnis pixels, a few screen pixels each.
const GROUNDS = {
    Night: {ground: '#14121c', dot: '#3d3753', surface: '#1f1b2b', raised: '#2c2640', line: '#544c70', text: '#ece7f7', dim: '#a097ba', ink: '#100e17'},
    Slate: {ground: '#10161b', dot: '#2f3d47', surface: '#19222a', raised: '#24303a', line: '#465866', text: '#e3edf2', dim: '#8ea3b0', ink: '#0b1013'},
    Moss: {ground: '#10160f', dot: '#33422f', surface: '#1a2318', raised: '#263223', line: '#4b5f45', text: '#e6f0e0', dim: '#97ab8f', ink: '#0b100a'},
    Midnight: {ground: '#0c0c13', dot: '#34344e', surface: '#16161f', raised: '#242433', line: '#4a4a66', text: '#f4f3f8', dim: '#9a98ad', ink: '#08080c'},
    Sheet: {light: true, ground: '#fbfafc', dot: '#cfcad8', surface: '#ffffff', raised: '#eceaf1', line: '#1b1a24', text: '#16151d', dim: '#686477', ink: '#101017'},
    Shell: {light: true, ground: '#c8c4bb', dot: '#a39e93', surface: '#e9e5dc', raised: '#d8d3c8', line: '#4a4742', text: '#1f1e1b', dim: '#645f56', ink: '#1b1a18'},
    Violet: {light: true, ground: '#cdc9d8', dot: '#a8a1bb', surface: '#ebe8f1', raised: '#dad5e5', line: '#5d5579', text: '#262138', dim: '#6a6384', ink: '#262138'},
    Paper: {light: true, ground: '#d9d3c4', dot: '#ada591', surface: '#f3efe4', raised: '#e6e0d0', line: '#8d8571', text: '#2b2720', dim: '#6f6857', ink: '#2b2720'},
};
const ACCENTS = {Lilac: '#baa8e6', Orange: '#ff9e4f', Mint: '#6fdcae', Red: '#f0667a', Blue: '#70b4f5', Yellow: '#f2cf5b', Cherry: '#d8232e', Purple: '#5b4aa6'};
const FONTS = {'Adwaita Sans': 'Adwaita Sans', 'Noto Sans': 'Noto Sans', 'Open Sans': 'Open Sans', 'Cantarell': 'Cantarell', 'DejaVu Sans': 'DejaVu Sans', 'Monospace': 'Adwaita Mono'};
const TEXT = {'Pixel': 'pixel', 'Normal': 'normal'};
const OPTIONS = {
    style: ['Style', {'Line': 'line', 'Classic': 'classic', 'Console': 'console', 'Cartridge': 'cart'}],
    ground: ['Ground', Object.fromEntries(Object.keys(GROUNDS).map(k => [k, k]))],
    accent: ['Accent', Object.fromEntries(Object.keys(ACCENTS).map(k => [k, k]))],
    titles: ['Text: window titles', TEXT],
    menus: ['Text: menus, dock, labels', TEXT],
    reading: ['Text: notes, code, terminal', TEXT],
    font: ['Normal font', FONTS],
    size: ['Normal text size', {'Small': .88, 'Medium': 1, 'Large': 1.14}],
    unit: ['Pixel size', {'1×1': 1, '2×2': 2, '3×3': 3}],
    corner: ['Corners', {'Square': 0, '1 pixel': 1, 'Stepped': 2}],
    edge: ['Frame line', {'Thin': 1, 'Thick': 2}],
    bar: ['Title bar height', {'Low': 13, 'Medium': 15, 'Tall': 19}],
    align: ['Title', {'Centre': 'centre', 'Left': 'left'}],
    mark: ['Window in use', {'Lines': 'lines', 'Dots': 'dots', 'Filled bar': 'filled', 'Corner squares': 'handles', 'Frame only': 'none'}],
    side: ['Window buttons', {'Right': 'right', 'Left': 'left'}],
    shadow: ['Shadow', {'None': 'none', 'Hard': 'hard', 'Dotted': 'dotted'}],
    icons: ['Icons', {'Colour': 'colour', 'One colour': 'mono'}],
    grid: ['Canvas', {'Dots': 'dots', 'Crosses': 'crosses', 'Lines': 'lines', 'Plain': 'plain'}],
    dock: ['Dock', {'Bottom': 'bottom', 'Band': 'band', 'Top': 'top', 'Hidden': 'hidden'}],
    launcher: ['Launcher', {'Closed': false, 'List': true, 'Shelf': 'shelf'}],
    note: ['Notification', {'Shown': true, 'Hidden': false}],
};
const START = {style: 'line', ground: 'Night', accent: 'Lilac', titles: 'pixel', menus: 'pixel', reading: 'normal', font: 'Adwaita Sans', size: 1, unit: 2, corner: 2,
    edge: 1, bar: 15, align: 'centre', mark: 'lines', side: 'right', shadow: 'none', icons: 'colour', grid: 'dots', dock: 'bottom', launcher: false, note: true};
// Whole looks to begin from; what they do not name stays as at the start.
const LOOKS = {
    '16-bit': {style: 'cart', ground: 'Sheet', accent: 'Cherry', corner: 0, align: 'left', mark: 'handles', grid: 'lines', dock: 'band'},
    '16-bit night': {style: 'cart', ground: 'Midnight', accent: 'Cherry', corner: 0, align: 'left', mark: 'handles', grid: 'lines', dock: 'band'},
    '8-bit': {style: 'console', ground: 'Shell', accent: 'Cherry', corner: 1, align: 'left', mark: 'lines', shadow: 'hard', grid: 'plain'},
    'Super': {ground: 'Violet', accent: 'Purple', mark: 'filled', shadow: 'dotted'},
    'Mixed': {},
    'All pixels': {reading: 'pixel'},
    'Normal text': {titles: 'normal', menus: 'normal'},
    'Pixel titles': {menus: 'normal'},
    'Nineties': {style: 'classic', corner: 0, align: 'left', grid: 'plain', titles: 'normal', menus: 'normal', mark: 'filled'},
    'Handheld': {style: 'console', ground: 'Moss', accent: 'Mint', icons: 'mono', reading: 'pixel', shadow: 'hard', grid: 'crosses', align: 'left', mark: 'filled'},
    'Paper': {ground: 'Paper', accent: 'Red', shadow: 'dotted', grid: 'lines'},
};
const set = {...START};
try { const kept = JSON.parse(localStorage.lemnisDraft || '{}'); for (const k in kept) if (k in set && Object.values(OPTIONS[k][1]).includes(kept[k])) set[k] = kept[k]; } catch {}
for (const [k, v] of new URLSearchParams(location.search)) if (k in set)
    set[k] = Object.values(OPTIONS[k][1]).find(o => String(o) === v) ?? set[k];

// ---- colours ----
let C = {};
function colours() {
    const accent = ACCENTS[set.accent];
    if (set.style === 'classic') C = {ground: '#2f6468', dot: '#4c8286', surface: '#c6c3bd', raised: '#c6c3bd', line: '#55524d', text: '#191816', dim: '#57544e',
        ink: '#191816', light: '#f7f5f0', shade: '#85817a', field: '#f7f5f0', accent: mix(accent, '#1b1640', .55), on: '#ffffff'};
    else {
        C = {...GROUNDS[set.ground], accent};
        C.field = C.surface;
        const bright = hex => { const [r, g, b] = rgb(hex); return r * .3 + g * .59 + b * .11; };
        // A pale accent is lost on a light ground.
        if (C.light && bright(accent) > 120) C.accent = mix(accent, '#2b1f40', .45);
        C.on = bright(C.accent) > 135 ? '#17141f' : '#ffffff';
    }
    const css = document.documentElement.style;
    for (const [name, value] of Object.entries(GROUNDS[set.ground])) css.setProperty('--' + name, value);
    css.setProperty('--accent', accent);
}
const ramp = () => [C.ink, mix(C.ink, C.accent, .45), C.accent, mix(C.accent, '#ffffff', .75)];
const cache = new Map();
const picture = (name, colour = C.accent) => {
    const key = [name, colour, set.icons, C.accent, C.ink].join();
    if (!cache.has(key)) cache.set(key, icon(name, colour, set.icons === 'mono' ? ramp() : null));
    return cache.get(key);
};

// ---- a picture in Lemnis pixels, and the ordinary text that goes on it ----
function layer(w, h) {
    const c = canvas(w, h), g = c.getContext('2d');
    return {c, g, w, h, texts: [], big: {}, box(x, y, w, h, colour) { g.fillStyle = colour; g.fillRect(x, y, w, h); }};
}
const measure = canvas(1, 1).getContext('2d');
const fontOf = (px, role, mono) => `${role === 'titles' ? 600 : 400} ${px}px "${mono ? 'Adwaita Mono' : set.font}", ${mono ? 'monospace' : 'sans-serif'}`;
const sizeOf = mono => (mono ? 6.5 : 7) * set.size;
/** How wide a text is in Lemnis pixels, in pixels or in the normal font. */
function wide(s, role = 'menus', mono = false) {
    if (set[role] === 'pixel') return widthOf(s);
    measure.font = fontOf(sizeOf(mono) * 10, role, mono); return Math.ceil(measure.measureText(s).width / 10);
}
function trim(s, room, role, mono) {
    if (wide(s, role, mono) <= room) return s;
    while (s && wide(s + '…', role, mono) > room) s = s.slice(0, -1);
    return s + '…';
}
/** A text as its part of the desktop has it; says where it ends. */
function text(l, s, x, y, colour, role = 'menus', mono = false) {
    if (set[role] === 'pixel') return write(l.g, s, x, y, colour);
    l.texts.push({s, x, y: y + 6.5, colour, role, mono}); return x + wide(s, role, mono) + 1;
}
const read = (l, s, x, y, colour) => text(l, trim(s, l.w - x - 4, 'reading'), x, y, colour, 'reading');
// Away with the pixels of the corners.
const STEPS = {0: [], 1: [[0, 0]], 2: [[0, 0], [1, 0], [0, 1]]};
function corners(l, then) {
    for (const [x, y] of STEPS[set.corner]) for (const [px, py] of [[x, y], [l.w - 1 - x, y], [x, l.h - 1 - y], [l.w - 1 - x, l.h - 1 - y]]) {
        l.g.clearRect(px, py, 1, 1);
    }
    if (then && set.corner === 2) for (const [px, py] of [[1, 1], [l.w - 2, 1], [1, l.h - 2], [l.w - 2, l.h - 2]]) l.box(px, py, 1, 1, then);
}
function bevel(l, x, y, w, h, sunk = false) {
    l.box(x, y, w, 1, sunk ? C.shade : C.light); l.box(x, y, 1, h, sunk ? C.shade : C.light);
    l.box(x, y + h - 1, w, 1, sunk ? C.light : C.shade); l.box(x + w - 1, y, 1, h, sunk ? C.light : C.shade);
}
/** A box that leans, as fast things do. */
function lean(l, x, y, w, h, colour) { for (let i = 0; i < h; i++) l.box(x + Math.floor((h - 1 - i) / 2), y + i, w, 1, colour); }
const BLUE = '#189fe0', BAND = '#7d0b3f';
/** What all that floats is made on: windows, menus, the dock. */
function panel(w, h, edge = C.line, face = C.surface) {
    const l = layer(w, h);
    const e = set.style === 'line' ? set.edge : 1;
    l.box(0, 0, w, h, set.style === 'console' ? C.ink : edge); l.box(e, e, w - 2 * e, h - 2 * e, face);
    if (set.style === 'classic') bevel(l, 1, 1, w - 2, h - 2);
    if (set.style === 'console') { l.box(1, 1, w - 2, h - 2, edge); l.box(2, 2, w - 4, h - 4, face); }
    l.edge = edge;
    return l;
}
let BAR = set.bar;
const HUES = ['#f5822a', '#3fae6a', '#70b4f5', '#f0667a', '#b48cf2', '#f2cf5b'];

function frame(win) {
    const {w, h, title} = win, used = win === focused, l = panel(w, h, used && set.style !== 'classic' ? C.accent : C.line);
    const left = set.side === 'left', filled = set.mark === 'filled' && used, ty = Math.floor((BAR - 7) / 2) + 1, by = Math.floor((BAR - 11) / 2) + 1;
    const e = set.style === 'line' ? set.edge : set.style === 'console' ? 2 : 3;
    const from = (left ? 31 : 7) + (set.style === 'cart' ? 4 : 0), to = left ? w - 7 : w - 31;
    const name = trim(title, set.align === 'centre' ? w - 64 : to - from - 4, 'titles'), tw = wide(name, 'titles');
    const tx = set.align === 'centre' ? Math.round((w - tw) / 2) : from;
    const bar = set.style === 'line' ? (filled ? C.accent : C.surface) : set.style === 'classic' ? (used ? C.accent : C.shade) : used ? C.accent : mix(C.line, C.surface, C.light ? .3 : .15);
    const cart = set.style === 'cart', ink = cart ? '#ffffff' : set.style === 'line' ? (filled ? C.on : used ? C.text : C.dim) : set.style === 'classic' ? (used ? C.on : '#e4e1da') : used ? C.on : C.light ? '#ffffff' : C.text;
    if (cart) {
        const tab = used ? C.accent : '#5a5866';
        l.box(1, 1, w - 2, BAR, '#101017');
        lean(l, tx - 8, 1, tw + 10, BAR, tab);
        for (let i = 0; i < 3; i++) lean(l, tx + tw + 6 + i * 5, 1, 3 - i, BAR, tab);
        if (set.align === 'centre') for (let i = 0; i < 3; i++) lean(l, tx - 12 - i * 5, 1, 3 - i, BAR, tab);
    } else if (set.style === 'classic') l.box(3, 3, w - 6, BAR - 3, bar);
    else { l.box(e, e, w - 2 * e, BAR - e, bar); l.box(1, BAR, w - 2, 1, set.style === 'console' ? C.ink : used ? C.accent : C.line); }
    // Beside the title, the mark of the window in use.
    if (used && (set.mark === 'lines' || set.mark === 'dots')) {
        const tone = set.style === 'cart' ? '#4a4858' : mix(bar, set.style === 'line' ? C.accent : C.on, set.style === 'line' ? .55 : .35);
        for (const [a, b] of [[from - 2, tx - 6], [tx + tw + (set.style === 'cart' ? 28 : 6), to + 2]]) for (let y = ty - 1; y < ty + 8; y += 2) {
            if (b - a < 4) continue;
            if (set.mark === 'lines') l.box(a, y, b - a, 1, tone); else for (let x = a + (y - ty + 1) / 2 % 2; x < b; x += 2) l.box(x, y, 1, 1, tone);
        }
    }
    text(l, name, tx, ty, ink, 'titles');
    win.buttons = left ? [['close', 4], ['fill', 16]] : [['close', w - 15], ['fill', w - 27]];
    for (const [what, x] of win.buttons) {
        const over = hover && hover.win === win && hover.part === what;
        if (set.style === 'classic') { l.box(x, by, 11, 10, C.surface); bevel(l, x, by, 11, 10, over); symbolIn(l, what, x, by - 1, C.text); }
        else {
            if (over) l.box(x, by, 11, 11, what === 'close' ? '#d8475c' : set.style === 'console' || filled ? C.ink : C.line);
            symbolIn(l, what, x, by, over ? '#ffffff' : ink);
        }
    }
    const top = BAR + 1, side = set.style === 'line' ? set.edge : set.style === 'cart' ? 1 : set.style === 'classic' ? 3 : 2;
    win.body(l, side, top, w - 2 * side, h - top - side);
    if (set.style === 'classic') bevel(l, side - 1, top - 1, w - 2 * side + 2, h - top - side + 2, true);
    corners(l, set.style === 'console' ? C.ink : l.edge);
    return l;
}
function symbolIn(l, name, x, y, colour) { symbol(l.g, name, x + 2, y + 2, colour); }

// ---- what is in the windows ----
const code = [
    [['fn ', 1], ['draw', 2], ['(&self, g: &mut Grid) {', 0]],
    [['    // One picture for any size', 3]],
    [['    let', 1], [' step = self.unit * ', 0], ['2', 4], [';', 0]],
    [['    for', 1], [' (x, y) ', 0], ['in', 1], [' self.dots() {', 0]],
    [['        g.', 0], ['fill', 2], ['(x * step, y * step, step);', 0]],
    [['    }', 0]], [['    println!', 2], ['(', 0], ['"İğne, çöl, şafak"', 5], [');', 0]], [['}', 0]],
];
const bodies = {
    editor(l, x, y, w, h) {
        l.box(x, y, w, h, set.style === 'classic' ? '#f7f5f0' : C.surface);
        l.box(x, y, 17, h, set.style === 'classic' ? '#e4e1da' : C.raised);
        const dark = set.style !== 'classic' && !C.light;
        const tone = dark ? [C.text, '#c79bf2', '#70b4f5', C.dim, '#ff9e4f', '#8fdc8a'] : ['#2b2720', '#7a2fa8', '#1d5fa8', '#77705f', '#b4520c', '#2d7a35'];
        code.forEach((parts, i) => {
            const ty = y + 5 + i * 12;
            if (ty + 9 > y + h) return;
            text(l, String(i + 1), x + 14 - wide(String(i + 1), 'reading', true), ty, set.style === 'classic' ? '#8a867e' : C.dim, 'reading', true);
            if (set.reading === 'pixel') { let tx = x + 22; for (const [s, k] of parts) for (const c of s) { if (tx > x + w - 8) break; tx = write(l.g, c, tx, ty, tone[k]); } }
            else l.texts.push({parts: parts.map(([s, k]) => [s, tone[k]]), x: x + 22, y: ty + 6.5, role: 'reading', mono: true});
        });
    },
    terminal(l, x, y, w, h) {
        l.box(x, y, w, h, '#0e0d13');
        const a = ['Cherry', 'Purple'].includes(set.accent) ? mix(ACCENTS[set.accent], '#ffffff', .4) : ACCENTS[set.accent];
        const line = (parts, i) => { let tx = x + 5; for (const [s, c] of parts) tx = text(l, s, tx, y + 6 + i * 11, c, 'reading', true); return tx; };
        line([['> ', a], ['lemnis --about', '#f5f2fb']], 0);
        ICONS.terminal && l.g.drawImage(picture('settings'), x + 6, y + 18);
        [['desktop', 'Lemnis'], ['pixels', `${set.unit}×${set.unit}`], ['memory', '47 MB']].forEach(([k, v], i) => {
            text(l, k, x + 46, y + 18 + i * 11, a, 'reading', true); text(l, v, x + 92, y + 18 + i * 11, '#d9d3e8', 'reading', true);
        });
        ['#e0475b', '#f5822a', '#ffd25e', '#3fae6a', '#67c6f2', '#7b54c9', '#f29ac0', '#f5f2fb'].forEach((c, i) => l.box(x + 46 + i * 9, y + 53, 8, 6, c));
        const end = line([['> ', a]], 6); l.box(end, y + 71, 5, 8, '#f5f2fb');
    },
    files(l, x, y, w, h) {
        l.box(x, y, w, h, C.field); l.box(x, y, 52, h, C.raised); if (set.style !== 'classic') l.box(x + 52, y, 1, h, C.line);
        ['Home', 'Pictures', 'Music', 'Downloads'].forEach((s, i) => {
            if (i === 1) { l.box(x + 2, y + 5 + i * 13, 48, 12, C.accent); }
            text(l, trim(s, 44, 'menus'), x + 5, y + 7 + i * 13, i === 1 ? C.on : C.text);
        });
        [['folder', 'Çizimler'], ['folder', 'Trips'], ['folder', 'İkonlar'], ['images', 'dusk.png'], ['file', 'notes.txt'], ['video', 'walk.mkv']].forEach(([kind, s], i) => {
            const cx = x + 57 + (i % 3) * 55, cy = y + 4 + Math.floor(i / 3) * 49;
            l.g.drawImage(picture(kind, set.style === 'classic' ? '#f2cf5b' : C.accent), cx + 10, cy);
            text(l, trim(s, 51, 'menus'), cx + 26 - Math.round(wide(trim(s, 51, 'menus')) / 2), cy + 35, C.text);
        });
    },
    images(l, x, y, w, h) {
        const sky = set.icons === 'mono' ? [...[.15, .35, .55, .75].map(t => mix(C.ink, C.accent, t)), mix(C.accent, '#ffffff', .7), mix(C.ink, C.accent, .3), C.ink]
            : ['#2c2557', '#5a3a86', '#a8518f', '#ee7b6d', '#ffb86b', '#fff0b3', '#4a2f66', '#1d1733'];
        l.g.drawImage(landscape(w, h, sky), x, y);
    },
    blender(l, x, y, w, h) {
        // An app's own inside: Lemnis gives it the frame and no more.
        l.box(x, y, w, h, '#3b3b3b'); l.box(x, y, w, 10, '#232323'); l.box(x + w - 46, y + 10, 46, h - 10, '#2b2b2b');
        l.texts.push({s: 'File   Edit   Render   Window   Help', x: x + 6, y: y + 7, colour: '#dddddd', small: true});
        l.foreign = {x, y: y + 10, w: w - 47, h: h - 11};
        for (let i = 0; i < 7; i++) { l.box(x + w - 42, y + 15 + i * 12, 38, 8, i === 1 ? '#4772b3' : '#3d3d3d'); }
    },
    note(l, x, y, w) {
        read(l, 'Buy film for the old camera', x + 6, y + 7, '#2b2416'); read(l, 'Call Ayşe about Saturday', x + 6, y + 20, '#2b2416');
        read(l, 'Görev: ikonları 32×32 çiz', x + 6, y + 33, '#2b2416'); l.box(x + 6, y + 47, w - 12, 1, '#b8984a'); read(l, 'Two done, one to go', x + 6, y + 53, '#6e5a2a');
    },
};
const windows = [
    {title: 'dusk.png', x: 26, y: 24, w: 178, h: 128, body: bodies.images},
    {title: 'Blender', x: 222, y: 18, w: 232, h: 152, body: bodies.blender},
    {title: 'Files', x: 474, y: 34, w: 224, h: 120, body: bodies.files},
    {title: 'Terminal', x: 40, y: 172, w: 196, h: 104, body: bodies.terminal},
    {title: 'grid.rs — Editor', x: 254, y: 188, w: 220, h: 122, body: bodies.editor},
];
let focused = windows[4], hover = null;

// ---- widgets on the canvas ----
const widgets = [
    {x: 494, y: 172, w: 204, h: 76, draw() {
        const l = layer(this.w, this.h); l.box(0, 0, this.w, this.h, '#8a6a22'); l.box(1, 1, this.w - 2, this.h - 2, '#f6d878'); bodies.note(l, 0, 0, this.w); corners(l, '#8a6a22'); return l;
    }},
    {x: 494, y: 262, w: 92, h: 46, draw() {
        const l = panel(this.w, this.h), s = '14:32';
        if (set.menus === 'pixel') {
            const small = canvas(widthOf(s), 9); write(small.getContext('2d'), s, 0, 0, C.text);
            l.g.imageSmoothingEnabled = false; l.g.drawImage(small, Math.round((this.w - small.width * 3) / 2), 6, small.width * 3, 27);
        } else l.texts.push({s, x: this.w / 2, y: 26, colour: C.text, role: 'titles', size: 24, centre: true});
        text(l, 'Wed 16 Dec', Math.round((this.w - wide('Wed 16 Dec')) / 2), 33, C.dim); corners(l, l.edge); return l;
    }},
    {x: 602, y: 262, w: 96, h: 46, draw() {
        const l = panel(this.w, this.h);
        [['CPU', .22], ['MEM', .46], ['GPU', .12]].forEach(([s, v], i) => {
            text(l, s, 6, 7 + i * 12, C.dim);
            for (let k = 0; k < 15; k++) l.box(29 + k * 4, 7 + i * 12, 3, 7, k / 15 < v ? C.accent : set.style === 'classic' ? C.shade : C.raised);
        });
        corners(l, l.edge); return l;
    }},
];

// ---- what stays on the screen ----
const DOCK = ['search', 'files', 'browser', 'terminal', 'editor', 'blender', 'images', 'video', 'settings'];
const NAMES = {files: 'Files', browser: 'Browser', terminal: 'Terminal', editor: 'Editor', blender: 'Blender', images: 'Images', video: 'Video', settings: 'Settings', notes: 'Notes', search: 'Search'};
let dockFrom = 0;
function dock() {
    const band = set.dock === 'band', row = DOCK.length * 38 + 88, y0 = band ? 15 : 0;
    const l = band ? layer(Math.ceil(W / set.unit), 57) : panel(row, 42), cx = dockFrom = band ? Math.round((l.w - row) / 2) : 0;
    const ink = band ? '#ffffff' : C.text, dim = band ? '#a9a6b8' : C.dim, accent = band ? mix(C.accent, '#ffffff', .25) : C.accent;
    if (band) {
        l.box(0, 15, l.w, 42, '#101017'); l.box(0, 0, l.w, 15, BAND);
        for (let x = 10 - l.w % 20; x < l.w; x += 20) l.box(x, 15, 1, 42, '#1f1f2b');
        // It fades out in dots, as there were no shades between.
        for (let x = 0; x < 120; x++) for (let y = 0; y < 15; y++) if (BAYER[y % 4][x % 4] / 16 > x / 120) { l.box(x, y, 1, 1, '#101017'); l.box(l.w - 1 - x, y, 1, 1, '#101017'); }
        const s = focused.title; text(l, s, Math.round((l.w - wide(s, 'titles')) / 2), 4, '#ffffff', 'titles');
    }
    DOCK.forEach((name, i) => {
        const x = cx + 5 + i * 38;
        if (hover && hover.dock === i) { if (band) squares(l, x, y0 + 4, 34, 34); else l.box(x - 1, 3, 36, 36, set.style === 'classic' ? C.light : C.raised); }
        if (name === 'search') { l.g.imageSmoothingEnabled = false; const s = canvas(10, 10); symbol(s.getContext('2d'), 'search', 0, 0, accent); l.g.drawImage(s, x + 7, y0 + 11, 20, 20); }
        else l.g.drawImage(picture(name), x + 1, y0 + 4);
        if ([1, 3, 4, 5, 6].includes(i)) l.box(x + 15, y0 + 38, 4, 2, accent);
    });
    const x = cx + row - 78; l.box(x, y0 + 5, 1, 32, band ? '#4a4858' : set.style === 'classic' ? C.shade : C.line);
    symbol(l.g, 'wifi', x + 8, y0 + 10, ink); symbol(l.g, 'sound', x + 26, y0 + 10, ink); symbol(l.g, 'bell', x + 45, y0 + 9, set.note ? accent : ink);
    text(l, '14:32', x + 8, y0 + 25, ink); text(l, '16 Dec', x + 37, y0 + 25, dim);
    if (!band) corners(l, l.edge); return l;
}
/** The mark of what is chosen: a line around it, a square on each corner. */
function squares(l, x, y, w, h) {
    l.box(x, y, w, 1, BLUE); l.box(x, y + h - 1, w, 1, BLUE); l.box(x, y, 1, h, BLUE); l.box(x + w - 1, y, 1, h, BLUE);
    for (const px of [x - 2, x + w - 3]) for (const py of [y - 2, y + h - 3]) l.box(px, py, 5, 5, BLUE);
}
const SHELF = [['blender', '3D modelling'], ['browser', 'The web'], ['files', 'Your files'], ['editor', 'Text and code'], ['images', 'Pictures'],
    ['video', 'Films and clips'], ['terminal', 'The command line'], ['settings', 'How Lemnis looks and works'], ['notes', 'All your notes']];
let card = 0;
function shelf() {
    const l = layer(322, 176), dark = !C.light || set.style === 'classic';
    l.box(0, 0, l.w, l.h, '#101017'); l.box(1, 20, l.w - 2, l.h - 37, dark ? '#16161f' : '#fbfafc');
    for (let x = 10; x < l.w; x += 20) l.box(x, 1, 1, 157, dark ? '#24243a' : '#e2dee9'); for (let x = 10; x < l.w; x += 20) l.box(x, 1, 1, 19, '#24243a');
    for (let y = 30; y < 158; y += 20) l.box(1, y, l.w - 2, 1, dark ? '#24243a' : '#e2dee9');
    lean(l, 12, 3, 62, 14, C.accent); for (let i = 0; i < 3; i++) lean(l, 78 + i * 6, 3, 4 - i, 14, C.accent); text(l, 'All apps', 22, 7, C.on, 'titles');
    const s = 'Search  b', sw = wide(s) + 22; for (let i = 0; i < 3; i++) lean(l, l.w - sw - 34 + i * 6, 3, 2 + i, 14, '#1c7a3c'); lean(l, l.w - sw - 14, 3, sw, 14, '#1c7a3c'); text(l, s, l.w - sw + 2, 7, '#ffffff');
    SHELF.forEach(([name], i) => {
        const x = 14 + (i % 5) * 57, y = 28 + Math.floor(i / 5) * 65, hue = ['#f5a83a', '#3f8fd8', '#8f6ad0', '#e4e0ec', '#49b58a', '#d8435a', '#3a394a', '#c9bfe0', '#7c5a38'][i];
        l.box(x, y, 46, 57, '#101017'); l.box(x + 1, y + 1, 44, 55, set.icons === 'mono' ? C.accent : hue); l.box(x + 1, y + 1, 44, 9, '#101017'); l.box(x + 1, y + 1, 3, 9, C.accent);
        for (let k = 0; k < 3; k++) lean(l, x + 30 + k * 4, y + 3, 2, 5, '#6a677a');
        for (let a = 0; a < 44; a++) for (let b = 0; b < 16; b++) if (BAYER[b % 4][a % 4] / 16 < b / 22) l.box(x + 1 + a, y + 40 + b, 1, 1, mix(set.icons === 'mono' ? C.accent : hue, '#101017', .45));
        l.g.drawImage(picture(name), x + 7, y + 15);
        if (i === card) squares(l, x - 2, y - 2, 50, 61);
    });
    const pink = dark ? '#c0568c' : '#f3a3cc';
    ['...#...', '..###..', '.#####.', '#######', '..###..', '..###..'].forEach((r, y) => [...r].forEach((c, x) => { if (c === '#') { l.box(303 + x * 2, 34 + y * 2, 2, 2, pink); l.box(303 + x * 2, 146 - y * 2, 2, 2, pink); } }));
    l.box(1, 158, l.w - 2, 17, BAND); for (let x = 0; x < 60; x++) for (let y = 0; y < 17; y++) if (BAYER[y % 4][x % 4] / 16 > x / 60) { l.box(1 + x, 158 + y, 1, 1, '#101017'); l.box(l.w - 2 - x, 158 + y, 1, 1, '#101017'); }
    const [name, about] = SHELF[card], line = `${name === 'notes' ? 'Notes' : NAMES[name]} — ${about}`; text(l, line, Math.round((l.w - wide(line)) / 2), 163, '#ffffff');
    return l;
}
function launcher() {
    const l = panel(232, 130, set.style === 'classic' ? C.line : C.accent);
    l.box(6, 6, 220, 18, set.style === 'classic' ? C.field : C.raised); if (set.style === 'classic') bevel(l, 6, 6, 220, 18, true);
    symbol(l.g, 'search', 11, 10, C.accent); const e = text(l, 'b', 27, 11, C.text); l.box(e + 1, 10, 1, 10, C.accent);
    ['blender', 'browser', 'notes'].forEach((name, i) => {
        const y = 28 + i * 33;
        if (!i) l.box(6, y - 1, 220, 33, C.accent);
        l.g.drawImage(picture(name), 10, y); text(l, NAMES[name] === 'Notes' ? 'Notebook' : NAMES[name], 50, y + 7, i ? C.text : C.on);
        text(l, ['3D modelling', 'The web', 'All notes'][i], 50, y + 19, i ? C.dim : mix(C.on, C.accent, .25));
    });
    corners(l, l.edge); return l;
}
function notification() {
    const l = panel(178, 42); l.g.drawImage(picture('images'), 5, 5);
    text(l, 'Screenshot saved', 43, 8, C.text); read(l, 'It is in your Pictures folder', 43, 22, C.dim); corners(l, l.edge); return l;
}
let menu = null;
const ITEMS = [['search', 'Open an app…'], ['plus', 'Add a widget'], ['grid', 'Tidy windows'], null, ['pin', 'Pin here'], ['bin', 'Close all']];
function menuPicture() {
    const l = panel(112, ITEMS.length * 13 + 2, C.line); let y = 4;
    menu.rows = [];
    for (const item of ITEMS) {
        if (!item) { l.box(3, y + 2, l.w - 6, 1, set.style === 'classic' ? C.shade : C.line); y += 6; continue; }
        const over = hover && hover.item === item[1];
        if (over) l.box(2, y - 1, l.w - 4, 13, C.accent);
        symbol(l.g, item[0], 7, y + 2, over ? C.on : C.accent); text(l, item[1], 22, y + 2, over ? C.on : C.text);
        menu.rows.push([y - 1, y + 12, item[1]]); y += 13;
    }
    corners(l, l.edge); return l;
}

// ---- onto the screen ----
const view = document.getElementById('view'), screen = view.getContext('2d');
const camera = {x: 0, y: 0, zoom: 1}; let goal = null, dirty = true, W = 0, H = 0;
/** Whole steps as they are. Between them: grown to the next whole step, then
 *  made smaller, so that only the very edge of a pixel is soft. */
function put(l, x, y, s) {
    const w = l.w * s, h = l.h * s;
    if (x > W || y > H || x + w < 0 || y + h < 0) return;
    const whole = Math.abs(s - Math.round(s)) < 1e-3;
    if (whole) { screen.imageSmoothingEnabled = false; x = Math.round(x); y = Math.round(y); screen.drawImage(l.c, x, y, Math.round(w), Math.round(h)); }
    else {
        const k = Math.ceil(s);
        if (!l.big[k]) { const b = canvas(l.w * k, l.h * k), g = b.getContext('2d'); g.imageSmoothingEnabled = false; g.drawImage(l.c, 0, 0, b.width, b.height); l.big = {[k]: b}; }
        screen.imageSmoothingEnabled = true; screen.imageSmoothingQuality = 'high'; screen.drawImage(l.big[k], x, y, w, h);
    }
    if (l.foreign) scene3d(x + l.foreign.x * s, y + l.foreign.y * s, l.foreign.w * s, l.foreign.h * s);
    if (!l.texts.length) return;
    screen.save(); screen.beginPath(); screen.rect(x, y, w - 2 * s, h); screen.clip();
    for (const t of l.texts) {
        screen.font = fontOf((t.size || (t.small ? 6 : sizeOf(t.mono))) * s, t.role, t.mono); screen.textAlign = t.centre ? 'center' : 'left';
        let tx = x + t.x * s;
        for (const [str, colour] of t.parts || [[t.s, t.colour]]) { screen.fillStyle = colour; screen.fillText(str, tx, y + t.y * s); tx += screen.measureText(str).width; }
    }
    screen.restore();
}
function scene3d(x, y, w, h) {
    const g = screen; g.save(); g.beginPath(); g.rect(x, y, w, h); g.clip(); g.lineWidth = 1; g.strokeStyle = '#505050';
    for (let i = -12; i <= 12; i++) { g.beginPath(); g.moveTo(x + w / 2 + i * w * .07, y + h * .3); g.lineTo(x + w / 2 + i * w * .3, y + h); g.stroke(); }
    for (let i = 0; i < 9; i++) { const t = y + h * (.3 + .7 * (i / 8) ** 1.8); g.beginPath(); g.moveTo(x, t); g.lineTo(x + w, t); g.stroke(); }
    const c = [x + w * .48, y + h * .56], r = h * .25, at = (a, b) => [c[0] + a * r, c[1] + b * r];
    const face = (points, colour) => { g.beginPath(); points.forEach(p => g.lineTo(...p)); g.closePath(); g.fillStyle = colour; g.fill(); g.strokeStyle = '#ffa040'; g.lineWidth = Math.max(1, h / 130); g.stroke(); };
    face([at(0, -1.1), at(1.1, -.65), at(0, -.15), at(-1.1, -.65)], '#b5b5b5'); face([at(-1.1, -.65), at(0, -.15), at(0, 1.05), at(-1.05, .5)], '#8a8a8a'); face([at(1.1, -.65), at(0, -.15), at(0, 1.05), at(1.05, .5)], '#6b6b6b');
    g.restore();
}
function ground(s) {
    screen.fillStyle = C.ground; screen.fillRect(0, 0, W, H); screen.fillStyle = C.dot;
    let step = 20; while (step * s < 22) step *= 2;
    const size = Math.max(1, Math.round(s)), x0 = Math.floor(camera.x / step) * step, y0 = Math.floor(camera.y / step) * step;
    if (set.grid === 'plain') return;
    if (set.grid === 'lines') {
        screen.fillStyle = mix(C.ground, C.dot, .5);
        for (let y = y0; (y - camera.y) * s < H; y += step) screen.fillRect(0, Math.round((y - camera.y) * s), W, size);
        for (let x = x0; (x - camera.x) * s < W; x += step) screen.fillRect(Math.round((x - camera.x) * s), 0, size, H);
        return;
    }
    for (let y = y0; (y - camera.y) * s < H; y += step) for (let x = x0; (x - camera.x) * s < W; x += step) {
        const px = Math.round((x - camera.x) * s), py = Math.round((y - camera.y) * s);
        if (set.grid === 'crosses') { screen.fillRect(px - size, py, size * 3, size); screen.fillRect(px, py - size, size, size * 3); }
        else screen.fillRect(px, py, size, size);
    }
}
const weave = canvas(2, 2);
function dotted(colour, s) {
    const g = weave.getContext('2d'); g.clearRect(0, 0, 2, 2); g.fillStyle = colour; g.fillRect(0, 0, 1, 1); g.fillRect(1, 1, 1, 1);
    const p = screen.createPattern(weave, 'repeat'), k = Math.max(1, Math.round(s)); p.setTransform(new DOMMatrix().scale(k)); screen.imageSmoothingEnabled = false; return p;
}
function shadow(o, s) {
    if (set.shadow === 'none') return;
    const dark = set.style === 'classic' || C.light ? mix(C.ground, '#000000', .45) : mix(C.ground, '#000000', .75);
    screen.fillStyle = set.shadow === 'hard' ? dark : dotted(dark, s); screen.fillRect(Math.round((o.x - camera.x + 4) * s), Math.round((o.y - camera.y + 4) * s), Math.round(o.w * s), Math.round(o.h * s));
}
const fixed = {};
function draw() {
    const s = set.unit * camera.zoom, u = set.unit;
    ground(s);
    for (const o of [...widgets, ...windows]) { o.pic ||= o.body ? frame(o) : o.draw(); shadow(o, s); const x = (o.x - camera.x) * s, y = (o.y - camera.y) * s; put(o.pic, x, y, s);
        if (o === focused && set.mark === 'handles') {
            // As large on the screen at any zoom.
            const q = 5 * u, t = u, w = o.w * s, h = o.h * s, [a, b, c, d] = [x - t, y - t, x + w, y + h].map(Math.round); screen.fillStyle = BLUE;
            screen.fillRect(a, b, c - a + t, t); screen.fillRect(a, d, c - a + t, t); screen.fillRect(a, b, t, d - b + t); screen.fillRect(c, b, t, d - b + t);
            for (const px of [a - 2 * u, c - 2 * u]) for (const py of [b - 2 * u, d - 2 * u]) screen.fillRect(px, py, q, q);
        }
    }
    const place = (name, l, x, y) => { fixed[name] = {x, y, w: l.w * u, h: l.h * u}; put(l, x, y, u); };
    for (const k in fixed) delete fixed[k];
    const top = set.dock === 'top'; if (set.dock !== 'hidden') { const d = dock(), band = set.dock === 'band'; place('dock', d, band ? 0 : Math.round((W - d.w * u) / 2), top ? 6 * u : H - d.h * u - (band ? 0 : 6 * u)); }
    if (set.note) { const n = notification(); place('note', n, W - n.w * u - 6 * u, top ? 54 * u : 6 * u); }
    if (set.launcher) { const l = set.launcher === 'shelf' ? shelf() : launcher(); place('launcher', l, Math.round((W - l.w * u) / 2), Math.round((H - l.h * u) * .36)); }
    if (menu) { const m = menuPicture(); menu.x = Math.min(menu.x, W - m.w * u); menu.y = Math.min(menu.y, H - m.h * u); place('menu', m, menu.x, menu.y); }
}
function stale() { for (const o of [...widgets, ...windows]) o.pic = null; dirty = true; }
function show() {
    const all = [...widgets, ...windows], x = Math.min(...all.map(o => o.x)), y = Math.min(...all.map(o => o.y));
    const w = Math.max(...all.map(o => o.x + o.w)) - x, h = Math.max(...all.map(o => o.y + o.h)) - y, room = H - (set.dock === 'hidden' ? 0 : (set.dock === 'band' ? 72 : 60) * set.unit);
    const zoom = Math.min(1, (W - 40) / w / set.unit, (room - 20) / h / set.unit), s = zoom * set.unit;
    Object.assign(camera, {zoom, x: x + w / 2 - W / 2 / s, y: y + h / 2 - (set.dock === 'top' ? H - room / 2 : room / 2) / s}); goal = null; dirty = true;
}
function resize() {
    const r = devicePixelRatio || 1; W = view.width = Math.round(view.clientWidth * r); H = view.height = Math.round(view.clientHeight * r); dirty = true;
}
function tick() {
    if (goal) {
        const before = camera.zoom, t = Math.abs(goal.zoom - before) < before * .002 ? 1 : .25, next = before + (goal.zoom - before) * t;
        const a = 1 / before / set.unit, b = 1 / next / set.unit; camera.x += goal.x * (a - b); camera.y += goal.y * (a - b); camera.zoom = next;
        if (t === 1) goal = null; dirty = true;
    }
    if (dirty) { dirty = false; draw(); }
    requestAnimationFrame(tick);
}

// ---- the mouse ----
const at = e => { const r = devicePixelRatio || 1, b = view.getBoundingClientRect(); return [(e.clientX - b.x) * r, (e.clientY - b.y) * r]; };
const within = (o, x, y) => o && x >= o.x && y >= o.y && x < o.x + o.w && y < o.y + o.h;
function find(x, y) {
    const u = set.unit, m = fixed.menu;
    if (within(m, x, y)) { const row = menu.rows.find(([a, b]) => (y - m.y) / u >= a && (y - m.y) / u < b); return {on: 'menu', item: row && row[2]}; }
    if (set.launcher === 'shelf' && within(fixed.launcher, x, y)) {
        const cx = (x - fixed.launcher.x) / u - 14, cy = (y - fixed.launcher.y) / u - 28, i = Math.floor(cy / 65) * 5 + Math.floor(cx / 57);
        return {on: 'launcher', card: cx >= 0 && cy >= 0 && cx < 285 && cx % 57 < 46 && cy % 65 < 57 && SHELF[i] ? i : undefined};
    }
    for (const name of ['launcher', 'note']) if (within(fixed[name], x, y)) return {on: name};
    if (within(fixed.dock, x, y)) { const i = Math.floor(((x - fixed.dock.x) / u - dockFrom - 4) / 38); return {on: 'dock', dock: i >= 0 && i < DOCK.length ? i : -1}; }
    const s = u * camera.zoom, p = {x: camera.x + x / s, y: camera.y + y / s};
    const win = windows.findLast(o => within(o, p.x, p.y));
    if (win) {
        const dx = p.x - win.x, dy = p.y - win.y, b = dy < BAR && win.buttons.find(([, bx]) => dx >= bx && dx < bx + 11);
        return {on: 'win', win, part: b ? b[0] : dy < BAR ? 'bar' : 'body'};
    }
    const widget = widgets.findLast(o => within(o, p.x, p.y));
    return widget ? {on: 'win', win: widget, part: 'bar'} : {on: 'canvas'};
}
let drag = null;
view.onpointermove = e => {
    const [x, y] = at(e);
    if (drag) { const s = set.unit * camera.zoom, dx = (x - drag.x) / s, dy = (y - drag.y) / s; drag.x = x; drag.y = y;
        if (drag.win) { drag.win.x += dx; drag.win.y += dy; } else { camera.x -= dx; camera.y -= dy; } dirty = true; return; }
    const now = find(x, y), old = hover; hover = now; if (now.card !== undefined) card = now.card;
    for (const h of [old, now]) if (h && h.win && h.win.body && (old || {}).part !== now.part) h.win.pic = null;
    view.style.cursor = now.on === 'canvas' ? 'grab' : 'default'; dirty = true;
};
view.onpointerdown = e => {
    const [x, y] = at(e), f = find(x, y); view.setPointerCapture(e.pointerId);
    if (menu && f.on !== 'menu') menu = null;
    if (e.button === 2) { menu = {x, y, rows: []}; dirty = true; return; }
    if (f.on === 'dock') { if (f.dock === 0) choose('launcher', set.launcher ? false : set.dock === 'band' ? 'shelf' : true); return; }
    if (f.on === 'note') return choose('note', false);
    if (f.on === 'menu') { if (f.item) menu = null; if (f.item === 'Open an app…') choose('launcher', set.dock === 'band' ? 'shelf' : true); dirty = true; return; }
    if (f.on === 'launcher') return choose('launcher', false);
    if (set.launcher) choose('launcher', false);
    if (f.win && f.win.body) { const was = focused; focused = f.win; was && (was.pic = null); f.win.pic = null; windows.push(windows.splice(windows.indexOf(f.win), 1)[0]); }
    if (f.part === 'bar') { drag = {win: f.win, x, y}; f.win.x = Math.round(f.win.x); } else if (f.on === 'canvas') { drag = {x, y}; goal = null; view.style.cursor = 'grabbing'; }
    dirty = true;
};
view.onpointerup = () => { if (drag && drag.win) { drag.win.x = Math.round(drag.win.x); drag.win.y = Math.round(drag.win.y); } drag = null; dirty = true; };
view.oncontextmenu = e => e.preventDefault();
view.addEventListener('wheel', e => {
    e.preventDefault(); const [x, y] = at(e); let zoom = Math.max(.2, Math.min(4, (goal ? goal.zoom : camera.zoom) * 1.15 ** -Math.sign(e.deltaY)));
    // Near a whole step of the pixels, that step.
    const s = zoom * set.unit, near = Math.round(s); if (near && Math.abs(s - near) < near * .065) zoom = near / set.unit;
    goal = {zoom, x, y};
}, {passive: false});

// ---- the choices ----
const box = document.getElementById('controls');
function changed(refit) {
    for (const w of windows) w.h += set.bar - BAR;
    BAR = set.bar; localStorage.lemnisDraft = JSON.stringify(set); colours(); buttons(); stale(); if (refit) show();
}
function choose(key, value) { set[key] = value; changed(key === 'unit' || key === 'dock'); }
/** What was chosen, to paste in the chat. */
const summary = () => 'Lemnis: ' + Object.entries(OPTIONS).filter(([k]) => k !== 'launcher' && k !== 'note')
    .map(([k, [title, values]]) => `${title} = ${Object.keys(values).find(n => values[n] === set[k])}`).join('; ');
function row(title, list) {
    const h = document.createElement('h2'), r = document.createElement('div'); h.textContent = title; r.className = 'row';
    for (const [name, key, then, on] of list) {
        const b = document.createElement('button'); b.textContent = name; b.dataset.key = key; if (on !== undefined) b.setAttribute('aria-pressed', on); b.onclick = () => then(b); r.append(b);
    }
    box.append(h, r); return r;
}
function buttons() {
    const had = document.activeElement?.dataset?.key; box.textContent = '';
    const same = look => Object.keys(START).every(k => ['launcher', 'note'].includes(k) || set[k] === ({...START, ...look})[k]);
    row('Begin from', Object.entries(LOOKS).map(([name, look]) => [name, 'look' + name, () => { const {launcher, note} = set; Object.assign(set, START, look, {launcher, note}); changed(true); }, same(look)]));
    for (const [key, [title, values]] of Object.entries(OPTIONS)) {
        const h = document.createElement('h2'), r = document.createElement('div'); h.textContent = title; r.className = 'row';
        for (const [name, value] of Object.entries(values)) {
            const b = document.createElement('button'); b.dataset.key = key + value; b.setAttribute('aria-pressed', set[key] === value);
            if (key === 'accent') { b.className = 'swatch'; b.style.setProperty('--c', ACCENTS[name]); b.title = name; b.setAttribute('aria-label', name); } else b.textContent = name;
            b.onclick = () => choose(key, value); r.append(b);
        }
        box.append(h, r);
    }
    row('View', [['Show all', 0], ['50%', .5], ['100%', 1], ['200%', 2]].map(([name, zoom]) => [name, 'view' + zoom, () => { if (zoom) goal = {zoom, x: W / 2, y: H / 2}; else show(); }]));
    box.querySelector(`[data-key="${had}"]`)?.focus();
}
const copy = document.getElementById('copy'), chosen = document.getElementById('chosen');
copy.onclick = async () => {
    chosen.value = summary(); chosen.hidden = false; chosen.select();
    let done = false; try { await navigator.clipboard.writeText(chosen.value); done = true; } catch { done = document.execCommand('copy'); }
    copy.textContent = done ? 'Copied' : 'Press Ctrl+C'; setTimeout(() => copy.textContent = 'Copy my choices', 1800);
};
for (const w of windows) w.h += BAR - 15;
colours(); buttons(); resize(); show(); addEventListener('resize', resize); tick();
