// The editor: pick a theme, change its colours against the scene, keep it.
import {openPicker, pickColour} from './colourPicker.js';
import {CUSTOM} from '../lib/themes.js';
import {Backdrop, BACKGROUNDS, NO_PREVIEW, schemaDefaults} from './backdrop.js';
import {Scene, SHOWN_FOLDERS} from './scene.js';
import {
    copy, get, isColour, PATHS, readings, same, SECTIONS, set, slug, sourceColours, SOURCES,
} from './model.js';

const $ = selector => document.querySelector(selector);
// Changes not yet saved outlive a closed tab.
const DRAFT = 'lemnis-theme-editor-draft';
// Which background is looked at, and how. Not part of a theme.
const LOOK = 'lemnis-theme-editor-background';
const VIEWS = [['all', 'All windows'], ['dock', 'Dock only'], ['bare', 'Background, true size']];
// Seconds into the animation; the settings' small pictures are made at the first.
const MOMENT = 40;
const MOMENT_STEP = 7.3;

let saved = [];
let revision = '';
// What is being edited. id: of a saved theme, or null. source: the current
// theme it started from. start: the colours Revert goes back to.
let open = null;
let history = [];
let scene = null;
const rows = new Map(); // path -> {row, picker, hex, reset}
let backdrop = null;
// How the scene is looked at; what background it has is the theme's.
let look = {view: 'all', moment: MOMENT};
let drawing = 0;
// 'dev': Lemnis's own themes, saved to themes/curated.json (make themes).
// 'user': the user's, in the settings window, saved to Lemnis's settings.
let mode = 'dev';
const forUser = () => mode === 'user';

function say(text, bad = false) {
    $('#message').textContent = text;
    $('#message').className = bad ? 'bad' : '';
}

async function call(path, body) {
    const response = await fetch(path, body && {
        method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(body),
    });
    const answer = await response.json();
    if (!response.ok)
        throw new Error(answer.error ?? response.statusText);
    return answer;
}

const entryOf = id => saved.find(theme => theme.id === id);
const withoutLook = ({look: _look, ...colours}) => copy(colours);

const dirty = () => open && (!open.id || !same(open.colours, open.start) ||
    $('#name').value.trim() !== open.name);

// Whether there is work that leaving would lose.
const unsaved = () => open && (!same(open.colours, open.start) ||
    open.id && $('#name').value.trim() !== open.name);

const mayLeave = () => !unsaved() ||
    confirm(`Leave “${$('#name').value}” without saving the changes?`);

function show(next) {
    open = next;
    history = [];
    $('#name').value = next.name;
    refresh();
    lists();
}

function openSaved(id) {
    const {name, source, colors, look = {}} = entryOf(id);
    const colours = {...colors, look};
    show({id, name, source, start: copy(colours), colours: copy(colours)});
}

function openSource(id) {
    const name = SOURCES.find(s => s[0] === id)[1];
    const colours = sourceColours(id);
    show({id: null, name, source: id, start: copy(colours), colours});
}

function refresh() {
    const {colours, start} = open;
    scene.paint(colours);
    showLook();
    for (const [path, {picker, hex, reset}] of rows) {
        const value = get(colours, path);
        picker.style.background = value;
        if (openPicker()?.anchor === picker)
            openPicker().update(value);
        if (document.activeElement !== hex)
            hex.value = value;
        hex.classList.remove('bad');
        reset.disabled = value.toLowerCase() === get(start, path).toLowerCase();
    }
    $('#readings').replaceChildren(...readings(colours).map(r => {
        const li = document.createElement('li');
        li.innerHTML = `<span class="sample" style="background:${r.back};color:${r.front}">Aa</span>
            <span class="what">${r.label}</span>
            <span class="${r.ok ? '' : 'low'}">${
                (Math.floor(r.ratio * 10) / 10).toFixed(1)}${r.ok ? '' : ` · below ${r.least}`}</span>`;
        return li;
    }));
    status();
}

// The background, at the next frame however often it is asked for.
function redraw() {
    if (!backdrop)
        return;
    drawing ||= requestAnimationFrame(() => {
        drawing = 0;
        const bare = look.view === 'bare';
        const stage = $('#stage');
        // In the scene it is a 1600 x 1000 screen, shrunk with the rest; by
        // itself, one pixel for each of this screen's.
        const [width, height, ratio] = bare
            ? [stage.clientWidth, stage.clientHeight, devicePixelRatio] : [1600, 1000, 1];
        // Exactly as large as its pixels, or the browser resamples it.
        Object.assign(backdrop.canvas.style, bare
            ? {width: `${Math.round(width * ratio) / ratio}px`,
                height: `${Math.round(height * ratio) / ratio}px`}
            : {width: '', height: ''});
        try {
            backdrop.render(open.colours, lookValue('background-animation'), width, height, ratio,
                look.moment);
        } catch (e) {
            say(`The background cannot be drawn: ${e.message}`, true);
        }
    });
}

// Puts the choice of background and view on screen.
function showLook() {
    const bare = look.view === 'bare';
    $('#scene').dataset.view = look.view;
    $('#scene').hidden = bare;
    if (backdrop) {
        const home = bare ? $('#stage') : $('#scene');
        if (backdrop.canvas.parentElement !== home)
            home.prepend(backdrop.canvas);
    }
    const kind = open ? lookValue('background-animation') : 'none';
    for (const button of document.querySelectorAll('[data-background]'))
        button.setAttribute('aria-pressed', button.dataset.background === kind);
    for (const button of document.querySelectorAll('[data-view]:not(#scene)'))
        button.setAttribute('aria-pressed', button.dataset.view === look.view);
    // Of the backgrounds' colours, those the one in view takes stand out.
    const [, name, own] = BACKGROUNDS.find(([id]) => id === kind);
    for (const [path, {row}] of rows) {
        if (/^(art|anim|matrix)\./.test(path))
            row.classList.toggle('unused', own.length > 0 && !own.includes(path));
    }
    $('#uses').textContent = (own.length
        ? `${name} is coloured by the bright rows below, with Background base.` +
            (own[0].startsWith('art') ? '' : ' The grid lies under it.')
        : 'Pick a background to see its colours at work.') +
        (NO_PREVIEW.includes(kind) ? ' It is not drawn here: see it on the desktop.' : '');
    $('#moment').disabled = kind === 'none';
    showLookRows(kind);
    localStorage.setItem(LOOK, JSON.stringify(look));
    if (open)
        redraw();
}

function backgroundChooser() {
    const box = document.createElement('div');
    box.id = 'chooser';
    const buttons = (list, key) => list.map(([id, name]) =>
        `<button data-${key}="${id}">${name}</button>`).join('');
    box.innerHTML = `<div class="choices">${buttons(BACKGROUNDS, 'background')}</div>
        <div class="choices">${buttons(VIEWS, 'view')}</div>
        <button id="moment" title="The same background a few seconds later">Another moment</button>
        <p class="note" id="uses"></p>
        <div id="look-rows"></div>
        <p class="note">The background and these settings are the theme’s; one set on
            the Background page stays the user’s. Still pictures from Lemnis’s own
            shaders, on the background base: speed shows on the desktop only. Shrunk
            with the windows, fine lines look fainter: judge those at true size.</p>`;
    box.querySelector('#look-rows').append(...lookRows());
    box.addEventListener('click', event => {
        const {background, view} = event.target.dataset;
        if (background)
            changeLook('background-animation', background, Symbol());
        else if (view)
            look.view = view;
        else if (event.target.id === 'moment')
            look.moment = (look.moment + MOMENT_STEP) % 3600;
        else
            return;
        showLook();
    });
    return box;
}

// The theme's background settings (LOOK in lib/userThemes.js): its own, or the default.
const ART_KINDS = ['silk', 'waves', 'clouds', 'ripple', 'rings', 'ridges'];
const SIMPLE_KINDS = ['contours'];
const LOOK_ROWS = [
    ['background-pattern', 'Grid', [['dots', 'Dots'], ['lines', 'Lines'], ['none', 'None']]],
    ['grid-opacity', 'Grid opacity (%)', [0, 100, 1], 'grid'],
    ['grid-weight', 'Dot / line weight (%)', [40, 300, 10], 'grid'],
    ['art-opacity', 'Opacity (%)', [0, 100, 5], ART_KINDS],
    ['anim-opacity', 'Opacity (%)', [0, 100, 5], SIMPLE_KINDS],
    ['matrix-opacity', 'Text opacity (%)', [0, 100, 5], ['matrix']],
    ['matrix-shade', 'Darken the base (%)', [0, 100, 5], ['matrix']],
    ['anim-speed', 'Speed (%)', [0, 300, 10], 'moving'],
    ['anim-density', 'Density (%)', [25, 300, 5], 'moving'],
];
const lookControls = new Map();

const lookValue = key => open.colours.look?.[key] ?? backdrop?._defaults?.[key] ??
    {'background-animation': 'none', 'background-pattern': 'dots'}[key];

function changeLook(key, value, tag) {
    if (lookValue(key) === value && open.colours.look?.[key] !== undefined)
        return;
    if (tag !== lastTag || !history.length)
        history.push(copy(open.colours));
    lastTag = tag;
    open.colours.look = {...open.colours.look, [key]: value};
    refresh();
}

function lookRows() {
    return LOOK_ROWS.map(([key, label, range]) => {
        const row = document.createElement('div');
        row.className = 'look';
        if (typeof range[0] === 'string' || Array.isArray(range[0])) {
            row.innerHTML = `<label>${label}</label><div class="choices">${range.map(([id, name]) =>
                `<button data-look="${id}">${name}</button>`).join('')}</div>
                <button class="back" title="Back to where it started">↺</button>`;
            row.querySelector('.choices').addEventListener('click', event => {
                if (event.target.dataset.look)
                    changeLook(key, event.target.dataset.look, Symbol());
            });
        } else {
            const [lower, upper, step] = range;
            row.innerHTML = `<label>${label}</label>
                <input type="range" min="${lower}" max="${upper}" step="${step}" aria-label="${label}">
                <output></output>
                <button class="back" title="Back to where it started">↺</button>`;
            let drag = 0;
            const input = row.querySelector('input');
            input.addEventListener('input', () => changeLook(key, Number(input.value), `${key}:${drag}`));
            input.addEventListener('change', () => drag++);
        }
        row.querySelector('.back').addEventListener('click', () => {
            const before = open.start.look?.[key];
            history.push(copy(open.colours));
            lastTag = null;
            const next = {...open.colours.look};
            if (before === undefined)
                delete next[key];
            else
                next[key] = before;
            open.colours.look = next;
            refresh();
        });
        lookControls.set(key, row);
        return row;
    });
}

function showLookRows(kind) {
    if (!open)
        return;
    const grid = lookValue('background-pattern') !== 'none';
    for (const [key, , range, when] of LOOK_ROWS) {
        const row = lookControls.get(key);
        if (!row)
            continue;
        row.hidden = when === 'grid' ? !grid : when === 'moving' ? kind === 'none'
            : Array.isArray(when) ? !when.includes(kind) : false;
        const value = lookValue(key);
        if (Array.isArray(range[0])) {
            for (const button of row.querySelectorAll('[data-look]'))
                button.setAttribute('aria-pressed', button.dataset.look === value);
        } else {
            const input = row.querySelector('input');
            if (document.activeElement !== input)
                input.value = value;
            row.querySelector('output').textContent = value;
        }
        row.querySelector('.back').disabled = open.colours.look?.[key] === open.start.look?.[key];
    }
}

function status() {
    const from = SOURCES.find(s => s[0] === open.source)?.[1];
    $('#state').textContent = !open.id ? `Not saved yet · starts from ${from}`
        : dirty() ? 'Changed, not saved' : 'Saved';
    $('#save').disabled = !dirty();
    $('#save-copy').disabled = !open.id;
    $('#revert').disabled = !unsaved();
    $('#undo').disabled = !history.length;
    if (forUser())
        $('#custom').disabled = !open.id || unsaved();
    if (unsaved()) {
        localStorage.setItem(DRAFT, JSON.stringify({...open, name: $('#name').value,
            savedName: open.name}));
    } else {
        localStorage.removeItem(DRAFT);
    }
}

// tag: changes with the same tag in a row are one step to undo, as when a
// colour is dragged in the picker.
let lastTag = null;

function change(path, value, tag) {
    if (get(open.colours, path).toLowerCase() === value.toLowerCase())
        return;
    if (tag !== lastTag || !history.length)
        history.push(copy(open.colours));
    lastTag = tag;
    set(open.colours, path, value.toLowerCase());
    refresh();
}

function undo() {
    if (!history.length)
        return;
    open.colours = history.pop();
    lastTag = null;
    refresh();
}

function controls() {
    $('#controls').replaceChildren(...SECTIONS.map(([title, folded, colours]) => {
        const section = document.createElement('details');
        section.open = !folded;
        section.innerHTML = `<summary>${title}</summary>`;
        if (title === 'Background')
            section.append(backgroundChooser());
        for (const [path, label, use = ''] of colours) {
            const row = document.createElement('div');
            row.className = 'colour';
            row.innerHTML = `<button class="swatch" aria-label="${label}" title="Pick a colour"></button>
                <label>${label}<small>${use}</small></label>
                <input type="text" spellcheck="false" maxlength="7" aria-label="${label}, hex">
                <button title="Back to where it started">↺</button>`;
            const [picker, , hex, reset] = row.children;
            let drag = 0;
            picker.addEventListener('click', () => {
                if (openPicker()?.anchor === picker)
                    return openPicker().close();
                const c = open.colours;
                pickColour(picker, get(c, path), [...c.series, '#ffffff', c.base, c.backdrop],
                    value => change(path, value, `${path}:${drag}`), () => drag++);
            });
            hex.addEventListener('input', () => {
                const text = hex.value.trim().replace(/^#?/, '#');
                hex.classList.toggle('bad', !isColour(text));
                if (isColour(text))
                    change(path, text, `${path}:typed:${drag}`);
            });
            hex.addEventListener('blur', () => {
                drag++;
                refresh();
            });
            reset.addEventListener('click', () => change(path, get(open.start, path), Symbol()));
            rows.set(path, {row, picker, hex, reset});
            section.append(row);
        }
        return section;
    }));
}

const chips = c => `<span class="chips">${[c.base, c.panel, c.popup, c.text, c.accent,
    ...c.series.slice(0, 4)].map(colour => `<i style="background:${colour}"></i>`).join('')}</span>`;

function themeItem(name, colours, current, pick, actions = []) {
    const li = document.createElement('li');
    li.className = `theme${current ? ' current' : ''}`;
    const main = document.createElement('button');
    main.className = 'pick';
    main.title = name;
    main.innerHTML = `<span></span>${chips(colours)}`;
    main.firstElementChild.textContent = name;
    main.addEventListener('click', pick);
    li.append(main);
    for (const [text, title, run, enabled = true] of actions) {
        const button = document.createElement('button');
        button.className = 'small';
        button.textContent = text;
        button.title = title;
        button.disabled = !enabled;
        button.addEventListener('click', run);
        li.append(button);
    }
    return li;
}

function lists() {
    $('#saved-count').textContent = saved.length ? `(${saved.length})` : '';
    $('#saved').replaceChildren(...saved.map((theme, i) => themeItem(
        theme.name, theme.colors, open?.id === theme.id,
        () => open.id !== theme.id && mayLeave() && openSaved(theme.id), [
            ['↑', 'Move up', () => move(i, -1), i > 0],
            ['↓', 'Move down', () => move(i, 1), i < saved.length - 1],
            ['✕', 'Delete', () => remove(theme)],
        ])));
    if (!saved.length)
        $('#saved').innerHTML = '<li class="empty">None yet. Pick one below and save it.</li>';
    const wanted = $('#search').value.trim().toLowerCase();
    $('#sources').replaceChildren(...SOURCES.filter(([, name]) =>
        name.toLowerCase().includes(wanted)).map(([id, name]) => themeItem(
        name, sourceColours(id), !open?.id && open?.source === id,
        () => mayLeave() && openSource(id))));
}

// Writes the whole list; the page takes it over only once it is on disk.
async function store(next) {
    const answer = await call('/api/themes', {themes: next, revision});
    revision = answer.revision;
    saved = next;
}

async function attempt(work) {
    try {
        await work();
    } catch (e) {
        say(e.message, true);
    }
}

function move(i, by) {
    attempt(async () => {
        const next = [...saved];
        next.splice(i + by, 0, ...next.splice(i, 1));
        await store(next);
        lists();
    });
}

function remove(theme) {
    if (!confirm(`Delete the saved theme “${theme.name}”?`))
        return;
    attempt(async () => {
        await store(saved.filter(t => t.id !== theme.id));
        // Still on screen, now as something not saved.
        if (open.id === theme.id) {
            open.id = null;
            open.source ??= 'lemnis';
            status();
        }
        lists();
        say(forUser() ? `Deleted “${theme.name}”.`
            : `Deleted “${theme.name}”. themes/curated.json.bak has the list as it was.`);
    });
}

function freeName(name) {
    const taken = saved.map(t => t.name.toLowerCase());
    let free = name;
    for (let n = 2; taken.includes(free.toLowerCase()); n++)
        free = `${name} ${n}`;
    return free;
}

function save(asCopy) {
    attempt(async () => {
        let name = $('#name').value.trim();
        if (!name)
            throw new Error('The theme needs a name.');
        const id = asCopy ? null : open.id;
        if (asCopy)
            name = freeName(name);
        if (saved.some(t => t.id !== id && t.name.toLowerCase() === name.toLowerCase()))
            throw new Error(`There is a saved theme called “${name}” already.`);
        const entry = {
            id: id ?? slug(name, saved.map(t => t.id), forUser() ? 'user-' : ''),
            name, source: open.source, colors: withoutLook(open.colours),
            look: copy(open.colours.look ?? {}),
        };
        await store(id ? saved.map(t => (t.id === id ? entry : t)) : [...saved, entry]);
        openSaved(entry.id);
        say(forUser()
            ? `Saved “${name}”. It is in the theme list; “Use this theme” puts it on.`
            : `Saved “${name}” to themes/curated.json. It is in the next package ` +
                '(make pack).');
    });
}

// The open theme, saved, is the one Lemnis uses.
function useTheme() {
    attempt(async () => {
        await call('/api/use', {id: open.id});
        say(`Lemnis now uses “${open.name}”.`);
    });
}

function toCustom() {
    if (forUser())
        return useTheme();
    if (!confirm('This overwrites your Custom theme’s colours in the installed Lemnis and ' +
        'switches it to Custom.\n\nWhat was there before the first time is kept in ' +
        '.dev/custom-before-theme-editor.json.\n\nMoving-background colours are not part ' +
        'of Custom.'))
        return;
    attempt(async () => {
        const values = Object.fromEntries(CUSTOM.map(([key, token]) => [key,
            typeof token === 'number' ? open.colours.series[token] : open.colours[token]]));
        await call('/api/custom', {values});
        say('Copied to Custom. A running Lemnis should show it right away, otherwise after ' +
            'the next login. GNOME apps follow once Lemnis’s settings are opened (and the ' +
            'apps reopened). Colours you set on other settings pages stay on top.');
    });
}

async function start() {
    const text = async path => {
        const response = await fetch(path);
        if (!response.ok)
            throw new Error(`${path} could not be read`);
        return response.text();
    };
    const [dark, light, shapes, schema, kept, config, ...folders] = await Promise.all([
        text('/gnome-shell-dark.css'), text('/gnome-shell-light.css'),
        text('/stylesheet.css'), text('/schema.xml'), call('/api/themes'),
        call('/api/config').catch(() => ({mode: 'dev'})),
        ...SHOWN_FOLDERS.map(name => text(`/adwaita/${name}.svg`).catch(() => null))]);
    ({themes: saved, revision} = kept);
    mode = config.mode === 'user' ? 'user' : 'dev';
    if (forUser()) {
        document.title = 'Theme editor';
        $('#title').textContent = 'Your themes';
        $('#saved-title').textContent = 'Saved';
        $('#saved-note').textContent =
            'In Lemnis’s theme list after its own. Start from one of Lemnis’s below.';
        $('#sources-title').textContent = 'Start from Lemnis’s';
        $('#search').placeholder = 'Search Lemnis’s themes';
        $('#custom').textContent = 'Use this theme';
        $('#custom').title = 'Save first; then Lemnis takes its colours';
    }
    scene = new Scene($('#scene'), $('#theme-css'), {dark, light}, shapes,
        Object.fromEntries(SHOWN_FOLDERS.map((name, i) => [name, folders[i]])
            .filter(([, svg]) => svg)));
    controls();
    try {
        backdrop = new Backdrop(schemaDefaults(schema));
    } catch (e) {
        say(`The backgrounds cannot be shown: ${e.message}`, true);
    }
    const query = new URLSearchParams(location.search);
    try {
        look = {...look, ...JSON.parse(localStorage.getItem(LOOK))};
    } catch {
        // A broken choice is no choice.
    }
    // For looking at one directly: ?background=<id>&view=<id>
    look.view = query.get('view') ?? look.view;
    if (!VIEWS.some(([id]) => id === look.view))
        look.view = 'all';
    if (!Number.isFinite(look.moment))
        look.moment = MOMENT;
    showLook();

    // The scene is drawn at one size and fitted to the room there is.
    const stage = $('#stage');
    new ResizeObserver(() => {
        const {clientWidth: w, clientHeight: h} = stage;
        const k = Math.min((w - 24) / 1600, h / 1000);
        $('#scene').style.transform = `translate(${(w - 1600 * k) / 2}px, 0) scale(${k})`;
        if (look.view === 'bare' && open)
            redraw();
    }).observe(stage);

    $('#search').addEventListener('input', lists);
    $('#name').addEventListener('input', status);
    $('#save').addEventListener('click', () => save(false));
    $('#save-copy').addEventListener('click', () => save(true));
    $('#revert').addEventListener('click', () => {
        history.push(copy(open.colours));
        lastTag = null;
        open.colours = copy(open.start);
        $('#name').value = open.name;
        refresh();
    });
    $('#undo').addEventListener('click', undo);
    $('#custom').addEventListener('click', toCustom);
    document.addEventListener('keydown', event => {
        if (!event.ctrlKey && !event.metaKey)
            return;
        const key = event.key.toLowerCase();
        if (key === 's') {
            event.preventDefault();
            if (!$('#save').disabled)
                save(false);
        } else if (key === 'z' && event.target.type !== 'search' && event.target.type !== 'text') {
            event.preventDefault();
            undo();
        }
    });

    // For looking at a theme directly: ?theme=<id of a current theme>
    const asked = new URLSearchParams(location.search).get('theme');
    let draft = null;
    try {
        draft = JSON.parse(localStorage.getItem(DRAFT));
        // Kept before themes had a folder colour: the accent, as it was then.
        for (const colours of [draft?.colours, draft?.start])
            colours && (colours.folder ??= colours.accent, colours.backdrop ??= colours.base,
                colours.look ??= {});
    } catch {
        // A broken draft is no draft.
    }
    if (SOURCES.some(s => s[0] === asked)) {
        openSource(asked);
    } else if (draft?.colours && PATHS.every(p => isColour(get(draft.colours, p) ?? '')) &&
        (!draft.id || entryOf(draft.id))) {
        show({...draft, name: draft.savedName});
        $('#name').value = draft.name;
        status();
        say('Your unsaved changes from last time are back.');
    } else if (saved.length) {
        openSaved(saved[0].id);
    } else {
        openSource('lemnis');
    }
    document.body.dataset.ready = scene.missing.join(' ; ') || 'ok';
}

start().catch(e => {
    say(`The editor could not start: ${e.message}`, true);
    document.body.dataset.ready = `failed: ${e.message}`;
});
