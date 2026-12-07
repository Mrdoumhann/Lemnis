// Run: gjs -m tests/geometry.test.js
import {gtkCss, withImport, withoutImport} from '../lib/gtkCss.js';
import {MENU_ROOTS, menuCss} from '../lib/menuCss.js';
import {themeCss} from '../lib/themeCss.js';
import {PALETTES as ART} from '../lib/palettes.js';
import {
    colourOf, contrast, currentTheme, CUSTOM, effectiveColour, followsTheme, OWN_KEYS,
    DEFAULT_THEME, themeById, themeId, THEMES, luminance
} from '../lib/themes.js';
import {SAVED} from '../lib/savedThemes.js';
import {FOLDER_ICONS, recolourFolder} from '../lib/folderIcons.js';
import {checkUserThemes, LOOK, readUserThemes, wholeLook} from '../lib/userThemes.js';
import {currentLook, LOOK_KEYS, lookOf, currentTheme as current2, TAKEN_NAMES, themeId as themeId2, themeList, userThemes} from '../lib/themes.js';
import {SOURCES, sourceTheme} from '../tools/theme-editor/sources.js';
import * as Geo from '../lib/geometry.js';
import {cornerMonitors, monitorOfRect, shownShare, spanArea} from '../lib/monitors.js';
import {formatColor, parseColor} from '../lib/color.js';
import * as Arrange from '../lib/arrange.js';
import {
    cardPadding, DEFAULT_ORDER, movePart, moveTo, narrowSpace, nextState, normaliseOrder,
    placeZones, stripSpace, tileGeometry, withDisks, zoneAt, zonesOf,
} from '../lib/dock/layout.js';
import * as Parse from '../lib/dock/parse.js';
import {stableOrder} from '../lib/dock/appOrder.js';
import * as Sizes from '../lib/sizes.js';
import {hsvToRgb, rgbToHsv} from '../lib/picker.js';
import * as Regions from '../lib/regions.js';
import {cornerKey, CORNER_ACTIONS, CORNERS, migrateCorner} from '../lib/corners.js';
import {cleanLink, cleanWidgets, MAX_LINKS, MAX_TEXT, newWidget} from '../lib/widgets/data.js';
import {cleanNote, listed, migrate, preview} from '../lib/widgets/notesData.js';
import {clusterSpot, middleOf, spotNear} from '../lib/cluster.js';
import {Pace} from '../lib/pace.js';
import * as Clip from '../lib/widgets/clipHistory.js';
import * as NoteText from '../lib/widgets/noteText.js';
import * as Textures from '../lib/textureData.js';
import {pictureSize} from '../lib/widgets/pictureSize.js';
import {BACKGROUNDS} from '../editor/backdrop.js';
import GdkPixbuf from 'gi://GdkPixbuf';

let failures = 0;
const round = v => JSON.stringify(v, (_k, n) =>
    typeof n === 'number' ? Math.round(n * 1000) / 1000 + 0 : n);
function check(name, actual, expected) {
    if (round(actual) !== round(expected)) {
        failures++;
        printerr(`FAIL ${name}: got ${round(actual)}, expected ${round(expected)}`);
    }
}

const area = {x: 0, y: 32, width: 1920, height: 1048};
const rect = (x, y, width = 800, height = 600) => ({x, y, width, height});
const home = {x: 0, y: 0, zoom: 1};
const cam = {x: -500, y: 900, zoom: 0.4};

check('round trip', Geo.screenToWorld(cam, ...Geo.worldToScreen(cam, 123, -456)), [123, -456]);
check('home is native', Geo.actorTransform(home, 300, 200, 0, 0), {x: 0, y: 0, scale: 1});
check('native after rehome', Geo.actorTransform({x: 70, y: -20, zoom: 1}, 300, 200, 70, -20),
    {x: 0, y: 0, scale: 1});
const t = Geo.actorTransform(cam, 300, 200, 1000, 2000);
check('actor lands on screen position', [300 + t.x, 200 + t.y],
    Geo.worldToScreen(cam, 1300, 2200));

check('frame around windows',
    Arrange.frameAround(rect(105, -95, 500, 300), 40, 40, {width: 240, height: 160}),
    {x: 40, y: -160, width: 640, height: 440});
check('small frame keeps the minimum',
    Arrange.frameAround(rect(0, 0, 10, 10), 1, 1, {width: 240, height: 160}),
    {x: -1, y: -1, width: 240, height: 160});

check('a side dock has three states', ['open', 'narrow', 'closed']
    .map(s => nextState(s, 'left')), ['narrow', 'closed', 'open']);
check('a strip has two states', ['open', 'narrow', 'closed']
    .map(s => nextState(s, 'top')), ['closed', 'closed', 'narrow']);
check('disk places are kept', normaliseOrder(['disk:a', ...DEFAULT_ORDER]),
    ['disk:a', ...DEFAULT_ORDER]);
check('new disk cards go where disks are',
    withDisks(['clock', 'disk:b', 'disks', 'perf', 'disk:gone'], ['disk:a', 'disk:b']),
    ['clock', 'disk:b', 'disk:a', 'disks', 'perf', 'disk:gone']);
check('an order without a middle gets the shortcuts there',
    normaliseOrder(['clock', 'disks', 'spacer', 'shortcuts', 'perf']), DEFAULT_ORDER);
check('dock order is repaired', zonesOf(normaliseOrder(['perf', 'x', 'perf', 'clock'])),
    {start: ['system', 'perf', 'disks', 'clock'], middle: ['shortcuts', 'running'], end: []});
check('sections cannot be the wrong way round',
    normaliseOrder(['spacer', 'clock', 'middle']).filter(id => id === 'middle' || id === 'spacer'),
    ['middle', 'spacer']);
check('dock sections', zonesOf(DEFAULT_ORDER),
    {start: ['system', 'clock', 'disks'], middle: ['shortcuts', 'running'], end: ['perf']});
check('an order from before the running apps gets them after the shortcuts',
    zonesOf(normaliseOrder(['clock', 'system', 'disks', 'middle', 'perf', 'spacer',
        'shortcuts'])).end, ['shortcuts', 'running']);
check('running apps stay where they were put',
    zonesOf(normaliseOrder(['running', 'middle', 'shortcuts', 'spacer'])).start
        .includes('running'), true);
check('running apps keep their places; new ones join at the end',
    stableOrder(['a', 'b', 'c'], ['d', 'c', 'a']), ['a', 'c', 'd']);
check('a part steps into the next section',
    zonesOf(movePart(DEFAULT_ORDER, 'perf', -1)).middle, ['shortcuts', 'running', 'perf']);
check('dock part steps over hidden ones',
    movePart(DEFAULT_ORDER, 'disks', -1, id => id !== 'clock'),
    ['disks', 'system', 'clock', 'middle', 'shortcuts', 'running', 'spacer', 'perf']);
check('first dock part cannot go up', movePart(DEFAULT_ORDER, 'system', -1), DEFAULT_ORDER);
check('sections cannot pass each other',
    movePart(['clock', 'middle', 'spacer'], 'middle', 1), ['clock', 'middle', 'spacer']);
check('move to the end of a section', zonesOf(moveTo(DEFAULT_ORDER, 'clock', 'middle')),
    {start: ['system', 'disks'], middle: ['shortcuts', 'running', 'clock'], end: ['perf']});
check('move before a part', zonesOf(moveTo(DEFAULT_ORDER, 'perf', 'start', 'clock')).start,
    ['system', 'perf', 'clock', 'disks']);
check('move to the last section', zonesOf(moveTo(DEFAULT_ORDER, 'system', 'end')).end,
    ['perf', 'system']);

const size = (natural, min = natural) => ({min, natural});
check('the middle is centred whatever the ends take',
    placeZones(1000, [size(300), size(100), size(50)], 10, 500),
    [[0, 300], [450, 100], [950, 50]]);
check('the middle gives way to a large end',
    placeZones(1000, [size(600), size(100), size(50)], 10, 500),
    [[0, 600], [610, 100], [950, 50]]);
check('short of room, each gives up its share',
    placeZones(400, [size(300, 100), size(100), size(220, 20)], 10, 200),
    [[0, 180], [190, 100], [300, 100]]);
check('an empty section takes nothing',
    placeZones(500, [size(0), size(100), size(0)], 10, 250), [[0, 0], [200, 100], [500, 0]]);

check('dropped on cards', [zoneAt(50, [[0, 100], null, [900, 1000]], 0, 1000),
    zoneAt(950, [[0, 100], null, [900, 1000]], 0, 1000)], [0, 2]);
check('an empty middle takes the middle third',
    [200, 500, 800].map(p => zoneAt(p, [[0, 100], null, [900, 1000]], 0, 1000)), [0, 1, 2]);
check('beside the middle cards the room is halved',
    [150, 350, 650, 850].map(p => zoneAt(p, [[0, 100], [450, 550], [900, 1000]], 0, 1000)),
    [0, 1, 1, 2]);

const stat = a => `cpu  ${a.join(' ')} 0 0\ncpu0 1 1 1 1`;
check('cpu share', Parse.cpuShare(Parse.cpuTimes(stat([100, 0, 100, 700, 100, 0, 0, 0])),
    Parse.cpuTimes(stat([200, 0, 200, 1200, 100, 0, 0, 0]))), 2 / 7);
check('memory', Parse.memory('MemTotal: 1000 kB\nMemFree: 1 kB\nMemAvailable:  400 kB\n'),
    {total: 1024000, used: 614400});
check('default route has the lowest metric', Parse.defaultInterface(
    'Iface D G F R U Metric\neth0 00000000 1 3 0 0 700\nwlan0 00000000 1 3 0 0 600\n'),
'wlan0');
check('traffic', Parse.traffic('head\n  wlan0: 10 1 0 0 0 0 0 0 20 2 0 0 0 0 0 0\n', 'wlan0'),
    {received: 10, sent: 20});
check('nvidia', Parse.nvidiaLine('0, NVIDIA GeForce RTX 5090, 7, 1024, 32607, [N/A]'),
    {index: '0', name: 'RTX 5090', load: 0.07, used: 1024 ** 3, total: 32607 * 1024 ** 2,
        temperature: null});
check('bytes', [Parse.formatBytes(0), Parse.formatBytes(1536), Parse.formatBytes(999 * 1024 ** 3)],
    ['0 B', '1.5 KB', '999 GB']);

const wide = rect(0, 0, 1920, 1080);
const small = rect(1920, 0, 1600, 900);
check('the monitor most of a window is on', [
    monitorOfRect(rect(1800, 100, 400, 300), [wide, small]),
    monitorOfRect(rect(100, 100), [wide, small]),
    monitorOfRect(rect(9000, 0), [wide, small])], [1, 0, -1]);
check('seen across two monitors counts as seen',
    shownShare(rect(1520, 100, 800, 600), [wide, small]), 1);
check('half off the screens', shownShare(rect(3120, 100, 800, 600), [wide, small]), 0.5);
check('one monitor shows everything in its work area',
    spanArea([wide], [area], 0), area);
check('side by side: the width of both, the height they share',
    spanArea([wide, small], [rect(0, 32, 1632, 1048), small], 0), rect(0, 32, 3520, 868));
check('stacked: the height of both',
    spanArea([wide, rect(0, 1080, 1920, 1080)],
        [wide, rect(0, 1080, 1920, 1080)], 0), rect(0, 0, 1920, 2160));
check('monitors that only touch at a corner are not joined',
    spanArea([wide, rect(1920, 1080, 1600, 900)],
        [wide, rect(1920, 1080, 1600, 900)], 0), wide);
check('one monitor has the hot corner', cornerMonitors([wide], 0, 'top-left'), [0]);
check('no corner where the pointer passes on to the next monitor',
    [cornerMonitors([wide, small], 0, 'top-left'),
        cornerMonitors([wide, small], 1, 'top-left'),
        cornerMonitors([wide, small], 0, 'top-right'),
        cornerMonitors([wide, small], 1, 'top-right')],
    [[0], [0, 1], [0, 1], [1]]);

const under = Geo.screenToWorld(cam, 640, 360);
check('zoom anchored', Geo.screenToWorld(Geo.zoomAt(cam, 640, 360, 0.8), 640, 360), under);
check('zoom max', Geo.zoomAt(cam, 0, 0, 9).zoom, Geo.MAX_ZOOM);
check('zoom min', Geo.zoomAt(cam, 0, 0, 0.0001).zoom, Geo.MIN_ZOOM);
check('pan scales with zoom', Geo.panByScreen(cam, 40, -80), {x: -400, y: 700, zoom: 0.4});
check('snap', Geo.snapCamera({x: 1.4, y: -2.6, zoom: 0.999}), {x: 1, y: -3, zoom: 1});
check('no snap', Geo.snapCamera(cam), cam);

const screenOf = (c, r) => {
    const [x, y] = Geo.worldToScreen(c, r.x, r.y);
    return rect(x, y, r.width * c.zoom, r.height * c.zoom);
};
const far = rect(5000, -3000);
check('centres window', screenOf(Geo.cameraForWindow(far, area), far), rect(560, 256));
const huge = rect(100, 100, 3000, 2000);
check('huge keeps corner', screenOf(Geo.cameraForWindow(huge, area), huge),
    rect(0, 32, 3000, 2000));
const box = Geo.boundingBox([rect(-4000, 0), rect(4000, 2000)]);
check('bbox', box, rect(-4000, 0, 8800, 2600));
const fit = screenOf(Geo.fitCamera(box, area), box);
check('fit is inside', Geo.fitsInside(fit, area), true);
check('fit never enlarges', Geo.fitCamera(rect(0, 0, 100, 100), area).zoom, 1);

check('flight start', Geo.mixCamera(cam, home, 0, area), cam);
check('flight end', Geo.mixCamera(cam, home, 1, area), home);
check('visible', Geo.visibleShare(rect(100, 100), area), 1);
check('invisible', Geo.visibleShare(rect(3000, 100), area), 0);
check('clamp', Geo.clampIntoArea(rect(-900, 4000), area), {x: 0, y: 480});
check('grid near', Geo.gridSpacing(1), 40);
check('grid far', Geo.gridSpacing(0.1), 320);

check('colour parse', parseColor('#ff8000'), [1, 128 / 255, 0]);
check('colour invalid', parseColor('red'), null);
check('colour format', formatColor(1, 128 / 255, 0), '#ff8000');

check('grid custom base', Geo.gridSpacing(0.5, 16), 64);

check('snap value', [Arrange.snapValue(59, 40), Arrange.snapValue(61, 40), Arrange.snapValue(-1, 40)], [40, 80, 0]);
check('snap move', Arrange.snapMove(rect(-101, 22), 40), {x: -120, y: 40});
check('snap resize right edge only',
    Arrange.snapResize(rect(13, 17, 500, 300), rect(13, 17, 538, 300), 40), rect(13, 17, 547, 300));
check('snap resize left edge keeps right',
    Arrange.snapResize(rect(13, 17, 500, 300), rect(-30, 17, 543, 300), 40), rect(-40, 17, 553, 300));
check('snap resize never collapses',
    Arrange.snapResize(rect(0, 0, 100, 100), rect(0, 0, 5, 100), 40), rect(0, 0, 40, 100));

// Tidying many random layouts: no overlaps, the same middle.
let seed = 7;
const random = n => {
    seed = (seed * 1103515245 + 12345) % 2147483648;
    return Math.floor(seed / 2147483648 * n);
};
let clean = true;
let centred = true;
for (let run = 0; run < 300; run++) {
    const rects = Array.from({length: 1 + random(12)}, () =>
        rect(random(6000) - 3000, random(4000) - 2000, 200 + random(1400), 150 + random(900)));
    const placed = Arrange.tidy(rects, 24).map((p, i) => ({...rects[i], ...p}));
    placed.forEach((a, i) => placed.slice(i + 1).forEach(b => {
        clean &&= !Arrange.overlaps(a, b, 23);
    }));
    const a = Arrange.bounds(rects), b = Arrange.bounds(placed);
    centred &&= Math.abs(a.x + a.width / 2 - b.x - b.width / 2) <= 1 &&
        Math.abs(a.y + a.height / 2 - b.y - b.height / 2) <= 1;

    const size = {width: 300 + random(900), height: 200 + random(600)};
    const spot = Arrange.findFreeSpot(rects, size, rects[0], 24);
    clean &&= !rects.some(r => Arrange.overlaps({...spot, ...size}, r, 23));
}
check('tidy and free spot never overlap', clean, true);

// Spreading windows to show them all: none over another after, sizes kept,
// and those not covering anything left where they are.
{
    let apart = true, still = true, near = true;
    for (let run = 0; run < 300; run++) {
        // Heaps of windows over each other, as on a busy canvas.
        const rects = Array.from({length: 1 + random(16)}, () =>
            rect(random(1600), random(900), 300 + random(1200), 200 + random(800)));
        const placed = Arrange.spread(rects, 24).map((p, i) => ({...rects[i], ...p}));
        placed.forEach((a, i) => placed.slice(i + 1).forEach(b => {
            apart &&= !Arrange.overlaps(a, b, 23);
        }));
        const was = Arrange.bounds(rects), now = Arrange.bounds(placed);
        near &&= now.width * now.height <= 9 * was.width * was.height;
    }
    const free = [rect(0, 0, 400, 300), rect(1000, 0, 400, 300), rect(0, 800, 400, 300)];
    still = JSON.stringify(Arrange.spread(free, 24)) ===
        JSON.stringify(free.map(({x, y}) => ({x, y})));
    check('spread: no window over another', apart, true);
    check('spread: windows apart already stay', still, true);
    // A heap of four the size of a screen: two rows of two, not one long row.
    const heap = [rect(100, 100, 700, 450), rect(140, 130, 600, 400),
        rect(180, 160, 800, 500), rect(220, 190, 500, 350)];
    const box = Arrange.bounds(Arrange.spread(heap, 24, 16 / 9).map((p, i) => ({...heap[i], ...p})));
    check('spread: a heap is shown large, near the screen\'s shape',
        box.width / box.height > 1 && box.width / box.height < 3, true);
    check('spread: stays near where they were', near, true);
    check('spread: one right over another goes beside it',
        Arrange.spread([rect(0, 0, 400, 300), rect(0, 0, 400, 300)], 20),
        [{x: -210, y: 0}, {x: 210, y: 0}]);
}
check('tidy keeps the middle', centred, true);
const row = Arrange.tidy([rect(900, 10, 400, 300), rect(0, 0, 400, 300)], 20);
check('tidy keeps order', row[1].x < row[0].x && row[0].y === row[1].y, true);
{
    const rects = [rect(900, 400, 400, 300), rect(0, 0, 300, 200), rect(500, -600, 200, 500)];
    const line = Arrange.lineUp(rects, 20);
    check('line up goes left to right, gap apart, tops in line', line,
        [{x: 720, y: -200}, {x: 180, y: -200}, {x: 500, y: -200}]);
    check('line up of none', Arrange.lineUp([], 20), []);
    {
        const column = Arrange.stack([
            {x: 300, y: 200, width: 100, height: 50},
            {x: 0, y: 0, width: 200, height: 100},
        ], 10);
        check('stack: top one first, lefts in line', column,
            [{x: 100, y: 155}, {x: 100, y: 45}]);
        check('stack of none', Arrange.stack([], 20), []);
        const moving = {x: 100, y: 300, width: 200, height: 100};
        const lines = Arrange.guides(moving, [
            {x: 100, y: 0, width: 50, height: 50}, // left edges in line
            {x: 1000, y: 1000, width: 10, height: 10}, // nothing
        ], 1);
        check('guides: one line for the left edges', lines,
            [{vertical: true, at: 100, from: 0, to: 400}]);
        const middles = Arrange.guides(moving, [{x: 400, y: 320, width: 50, height: 60}], 1);
        check('guides: no line for middles in line', middles, []);
    }
}
check('tidy nothing', Arrange.tidy([], 20), []);
check('free spot on empty canvas',
    Arrange.findFreeSpot([], {width: 100, height: 100}, rect(0, 0, 500, 300), 20), {x: 200, y: 100});
check('free spot goes right',
    Arrange.findFreeSpot([rect(0, 0)], {width: 800, height: 600}, rect(0, 0), 20), {x: 820, y: 0});

{
    const f = Arrange.frameAround(rect(100, 300, 400, 300), 40, 40, {width: 100, height: 100}, 32);
    check('a frame with a title has the title top on the grid', (f.y - 32) % 40 === 0 && f.y <= 260, true);
    check('and still holds what it is around', f.y + f.height >= 640, true);
}
{
    const home = rect(0, 0, 1920, 1080);
    check('a remembered place near home is kept',
        Arrange.recalled(rect(-680, 120, 2528, 1320), [home], 540), true);
    check('one far off is not',
        Arrange.recalled(rect(-3240, -3040, 1264, 1320), [home], 540), false);
    check('one near another window is kept',
        Arrange.recalled(rect(4200, 0, 800, 600), [home, rect(3000, 0, 1000, 800)], 540), true);
}

const around = [rect(0, 0), rect(1000, 50), rect(2500, 0), rect(0, 900), rect(-1200, -100)];
check('neighbour right', Arrange.neighbor(around, around[0], 'right'), 1);
check('neighbour left', Arrange.neighbor(around, around[0], 'left'), 4);
check('neighbour down', Arrange.neighbor(around, around[0], 'down'), 3);
check('no neighbour', Arrange.neighbor(around, around[2], 'right'), -1);

const map = Arrange.mapTransform(rect(-1000, -500, 4000, 2000), 240, 150, 10);
check('map is inside', Geo.fitsInside(Arrange.toMap(map, rect(-1000, -500, 4000, 2000)),
    rect(0, 0, 240.001, 150.001)), true);
check('map round trip', Arrange.fromMap(map, ...Object.values(Arrange.toMap(map, rect(321, 654))).slice(0, 2)), [321, 654]);

check('hsv red', hsvToRgb(0, 1, 1), [1, 0, 0]);
check('hsv green', hsvToRgb(1 / 3, 1, 1), [0, 1, 0]);
check('hsv blue', hsvToRgb(2 / 3, 1, 1), [0, 0, 1]);
let roundTrips = true;
for (let i = 0; i < 4096; i++) {
    const rgb = [i >> 8, (i >> 4) & 15, i & 15].map(v => v / 15);
    roundTrips &&= hsvToRgb(...rgbToHsv(...rgb)).every((v, j) => Math.abs(v - rgb[j]) < 1e-9);
}
check('hsv round trips', roundTrips, true);

{
    // The user's screen: the work area beside the open dock, then without it.
    const box = Sizes.maxBox({x: 0, y: 32, width: 4832, height: 1408}, 32);
    check('max box', box, {x: 32, y: 64, width: 4768, height: 1344});
    check('max box, dock closed', Sizes.maxBox({x: 0, y: 32, width: 5120, height: 1408}, 32),
        {x: 32, y: 64, width: 5056, height: 1344});
    check('preset half full', Sizes.presetSize(box, {width: 'half', height: 'full'}),
        {width: 2384, height: 1344});
    check('preset three quarters of both',
        Sizes.presetSize(box, {width: 'three-quarters', height: 'three-quarters'}),
        {width: 3576, height: 1008});
    check('the sizes offered', [Sizes.WIDTHS.map(w => w[1]), Sizes.HEIGHTS.map(h => h[1])],
        [['100%', '75%', '50%', '25%'], ['100%', '75%', '50%', '25%']]);
    check('a former size is read as the nearest', [
        Sizes.presetSize(box, {width: 'fifth', height: 'third'}),
        Sizes.presetSize(box, {width: 'third', height: 'full'}),
    ], [{width: 1192, height: 672}, {width: 1192, height: 1344}]);
    check('one width at a time, and no further than the ends', [
        [900, 1], [900, -1], [392, 1], [1176, 1], [1170, 1], [1568, 1], [392, -1], [300, -1],
        [1568, -1],
    ].map(([width, direction]) => Sizes.stepWidth(width, 1568, direction).size),
    [1176, 784, 784, 1568, 1568, 1568, 392, 392, 1176]);
    check('heights the same way', [
        [1016, -1], [762, -1], [508, -1], [254, -1], [508, 1], [762, 1], [1016, 1], [900, -1],
        [400, 1], [254, 1],
    ].map(([height, direction]) => Sizes.stepHeight(height, 1016, direction).size),
    [762, 508, 254, 254, 762, 1016, 1016, 762, 508, 508]);
    const area = {x: 32, y: 32, width: 1568, height: 1016};
    check('let go, a full-height window comes within the screen', [
        Sizes.keepInBox(500, 1016, area, 1), Sizes.keepInBox(-90, 1016, area, 1),
        Sizes.keepInBox(200, 1016, area, 0.5), Sizes.keepInBox(900, 1016, area, 0.5),
    ], [32, 32, 200, 540]);
    check('a shorter one stays where it fits', [
        Sizes.keepInBox(300, 508, area, 1), Sizes.keepInBox(900, 508, area, 1),
        Sizes.keepInBox(700, 508, area, 0.5), Sizes.keepInBox(900, 508, area, 0.5),
    ], [300, 540, 700, 794]);
    check('no preset for the app size', Sizes.presetSize(box, {width: 'app', height: 'full'}), null);
    const natural = {width: 6000, height: 700};
    const sizes = {
        natural, box, rule: {width: 100, height: 110}, remembered: {width: 200, height: 210},
        fallback: {width: 300, height: 310},
    };
    check('rule first', Sizes.openingSize(sizes), {width: 100, height: 110});
    check('then remembered', Sizes.openingSize({...sizes, rule: null}),
        {width: 200, height: 210});
    check('then the default', Sizes.openingSize({...sizes, rule: null, remembered: null}),
        {width: 300, height: 310});
    check('then the app, limited', Sizes.openingSize({natural, box}),
        {width: 4768, height: 700});
    check('rules', Sizes.parseRules(
        '{"a": {"width": "third", "height": "half"}, "b": {"width": "huge", "height": "full"}}'),
    {a: {width: 'quarter', height: 'half'}});
    check('broken rules', Sizes.parseRules('nonsense'), {});
}

{
    const metrics = {scale: 1, padding: 6, icon: 40, tray: 16};
    check('default narrow dock and strip', [narrowSpace(metrics, true), stripSpace(metrics, true)],
        [72, 64]);
    check('tiles hug their icons', tileGeometry(metrics, 'open', 256, 8, false),
        {columns: 3, width: 80, height: 84});
    check('wide tiles', tileGeometry(metrics, 'open', 256, 8, true).columns, 1);
    const large = {...metrics, icon: 96, padding: 24};
    check('large icons, one in a narrow card',
        tileGeometry(large, 'open', 220, 8, false).columns, 1);
    check('narrow dock makes room', narrowSpace(large, true), 122);
    check('strip makes room', stripSpace(large, true), 120);
    check('without shortcuts they do not', [narrowSpace(large, false), stripSpace(large, false)],
        [72, 56]);
    check('tight forms limit the padding', ['open', 'narrow', 'strip']
        .map(mode => cardPadding(24, mode)), [[24, 26], [6, 4], [2, 8]]);
}

// The background's regions.
{
    const {area, hiding, subtract, subtractAll, uncovered} = Regions;
    check('a hole that misses', subtract([0, 0, 10, 10], [20, 0, 5, 5]), [[0, 0, 10, 10]]);
    check('a hole in the middle leaves four pieces',
        [subtract([0, 0, 10, 10], [2, 3, 4, 5]).length,
            area(subtract([0, 0, 10, 10], [2, 3, 4, 5]))], [4, 80]);
    check('all covered', subtract([2, 2, 3, 3], [0, 0, 10, 10]), []);
    // Pieces never overlap and add up, whatever the holes.
    const holes = [[10, 10, 50, 40], [40, 30, 50, 50], [-5, 70, 30, 60]];
    const left = uncovered(100, 100, holes);
    let wrong = 0;
    for (let y = 0; y < 100; y++) {
        for (let x = 0; x < 100; x++) {
            const inside = ([hx, hy, w, h]) => x >= hx && x < hx + w && y >= hy && y < hy + h;
            if (left.filter(inside).length !== (holes.some(inside) ? 0 : 1))
                wrong++;
        }
    }
    check('every pixel is in exactly one piece or hidden', wrong, 0);
    check('only the largest windows count',
        area(uncovered(100, 100, [[0, 0, 10, 10], [50, 50, 20, 20]], 1)), 9600);
    check('nothing left to draw', subtractAll([[0, 0, 5, 5]], [[0, 0, 5, 5]]), []);
    // A moment drawn a strip at a time.
    const {interleave, takeStrip} = Regions;
    check('a strip: the rows that fit', takeStrip([[0, 0, 100, 50]], 1000),
        [[[0, 0, 100, 10]], [[0, 10, 100, 40]]]);
    check('a strip: at least a row', takeStrip([[0, 0, 100, 50]], 10),
        [[[0, 0, 100, 1]], [[0, 1, 100, 49]]]);
    check('a strip: what fits whole, then rows', takeStrip([[0, 0, 10, 10], [0, 10, 100, 50]], 300),
        [[[0, 0, 10, 10], [0, 10, 100, 2]], [[0, 12, 100, 48]]]);
    check('a strip: no sliver of a row after a whole one', takeStrip([[0, 0, 10, 10], [0, 10, 100, 50]], 150),
        [[[0, 0, 10, 10]], [[0, 10, 100, 50]]]);
    check('a strip: all of it', takeStrip([[0, 0, 10, 10], [20, 0, 10, 10]], 500),
        [[[0, 0, 10, 10], [20, 0, 10, 10]], []]);
    check('a strip: nothing left', takeStrip([], 500), [[], []]);
    check('bands, a turn each', interleave([[0, 0, 10, 50]], 10, 2),
        [[0, 0, 10, 10], [0, 20, 10, 10], [0, 40, 10, 10], [0, 10, 10, 10], [0, 30, 10, 10]]);
    // Strips, one after the other, cover it all once.
    {
        let work = interleave([[0, 0, 300, 70], [0, 70, 120, 30]], 24, 5);
        let covered = 0;
        let strips = 0;
        const drawn = [];
        while (work.length) {
            const [taken, left] = takeStrip(work, Math.ceil(24600 / 5));
            covered += area(taken);
            drawn.push(...taken);
            strips++;
            work = left;
        }
        check('strips cover it once', [covered, area(subtractAll([[0, 0, 300, 70], [0, 70, 120, 30]], drawn)), strips <= 6],
            [24600, 0, true]);
    }

    check('a window hides less than its frame',
        hiding([10.4, 20.6, 200, 100], 16), [27, 37, 167, 67]);
    check('a tiny one hides nothing', hiding([0, 0, 60, 300], 16), null);
}
// Easing to a stop and back.
{
    const pace = new Pace();
    check('at its own speed', pace.step(10, 0.033), 1);
    let at = 10;
    const run = seconds => {
        for (const end = at + seconds; at < end; at += 0.033)
            pace.step(at, 0.033);
        return pace.factor;
    };
    pace.disturb(at);
    check('slows gently at first', run(0.06) > 0.9 && pace.factor < 1, true);
    for (let i = 0; i < 30; i++) {
        pace.disturb(at);
        run(0.03);
    }
    check('still while things move', pace.factor, 0);
    check('goes on after a quiet moment', run(1.4), 1);
    pace.hold(true, at);
    check('held is still, however long', run(3), 0);
    pace.hold(false, at);
    check('and goes on when let go', run(1.4), 1);
}
// Snapping to the edges.
{
    const area = {x: 0, y: 0, width: 1600, height: 1000};
    const box = Sizes.maxBox(area, 32);
    check('edges', [[0, 500], [1599, 500], [800, 0], [800, 500], [0, 0], [-40, 500]]
        .map(([x, y]) => Sizes.snapSide(x, y, area)),
    ['left', 'right', 'top', null, 'left', 'left']);
    check('the top takes all there is', Sizes.snapSlot('top', {width: 300, height: 200}, box),
        box);
    check('a side keeps the size, against that side', [
        Sizes.snapSlot('left', {width: 768, height: 936}, box),
        Sizes.snapSlot('right', {width: 600, height: 400}, box),
    ], [{x: 32, y: 32, width: 768, height: 936}, {x: 968, y: 300, width: 600, height: 400}]);
    const left = Sizes.snapSlot('left', {width: 768, height: 936}, box);
    check('at 100% the box is the slot', ['left', 'right', 'top'].map(side => {
        const slot = Sizes.snapSlot(side, {width: 600, height: 400}, box);
        return JSON.stringify(Sizes.snapSeen(side, slot, box, 1)) === JSON.stringify(slot);
    }), [true, true, true]);
    check('from further away it is smaller, and keeps to its edge', [
        Sizes.snapSeen('left', left, box, 0.5),
        Sizes.snapSeen('right', left, box, 0.5),
        Sizes.snapSeen('top', box, box, 0.5),
    ], [{x: 32, y: 266, width: 384, height: 468}, {x: 1184, y: 266, width: 384, height: 468},
        {x: 416, y: 266, width: 768, height: 468}]);
    check('never more than there is', Sizes.snapSlot('right', {width: 4000, height: 4000}, box),
        {x: 32, y: 32, width: 1536, height: 936});
}
// The textures.
{
    const glyphs = Textures.glyphData();
    check('the glyph texture has dots and gaps', [glyphs.length,
        glyphs.some((v, i) => i % 4 === 0 && v === 255),
        glyphs.some((v, i) => i % 4 === 0 && v === 0)],
    [Textures.ATLAS_WIDTH * 7 * 4, true, true]);
}

// Themes.
{
    const fake = (values, own = {}) => ({
        get_string: key => own[key] ?? values[key] ?? '',
        get_user_value: key => (key in own ? own[key] : null),
    });
    // Of the formula only: a saved theme was judged by eye and is never refused
    // for what a number says.
    check('every starting point: text and accent can be seen', SOURCES.filter(([id]) => {
        const theme = sourceTheme(id);
        return contrast(theme.text, theme.base) < 4.5 || contrast(theme.accent, theme.panel) < 3 ||
            theme.series.length !== 6 || new Set(theme.series).size !== 6;
    }), []);
    check('Lemnis as first made moves backgrounds as the old default did',
        sourceTheme('lemnis').art, ART.sunrise.colours);
    check('Nord takes its bright blue',
        [sourceTheme('nord').base, sourceTheme('nord').accent], ['#2e3440', '#81a1c1']);
    check('the palettes and Lemnis’s two to start from, no name twice',
        [SOURCES.length, new Set(SOURCES.map(t => t[0])).size,
            new Set(SOURCES.map(t => t[1])).size], [79, 79, 79]);

    const [, kept] = imports.gi.GLib.file_get_contents('themes/curated.json');
    const stored = JSON.parse(new TextDecoder().decode(kept)).themes;
    check('the themes offered are the saved ones, in their order, then Custom', THEMES,
        [...stored.map(t => [t.id, t.name]), ['custom', 'Custom']]);
    // Saved before there was a folder colour: the accent stands in.
    const asSaved = t => ({folder: t.colors.accent, backdrop: t.colors.base, ...t.colors});
    check('each with its colours as saved', stored.filter(t => {
        const theme = themeById(t.id), saved = asSaved(t);
        return Object.keys(saved).length !== Object.keys(theme).length ||
            Object.keys(saved).some(key => round(theme[key]) !== round(saved[key]));
    }).map(t => t.name), []);
    const tokens = Object.keys(sourceTheme('lemnis')).sort();
    check('each has all that a theme has', SAVED.filter(({colors}) => {
        const values = Object.values(colors).flat();
        return round(Object.keys(colors).sort()) !== round(tokens) ||
            colors.series.length !== 6 || colors.anim.length !== 2 ||
            colors.matrix.length !== 2 || colors.art.length !== 4 ||
            !values.every(v => /^#[0-9a-f]{6}$/i.test(v));
    }).map(t => t.name), []);
    check('no id or name twice, and none is Custom’s',
        [new Set(THEMES.map(t => t[0])).size, new Set(THEMES.map(t => t[1])).size],
        [SAVED.length + 1, SAVED.length + 1]);
    check('one that is not offered comes out as the default', [
        themeId('no-such-theme'), themeById('no-such-theme') === themeById(DEFAULT_THEME),
        themeId('custom'), themeId(SAVED.at(-1).id),
        SAVED.some(t => t.id === DEFAULT_THEME),
    ], [DEFAULT_THEME, true, 'custom', SAVED.at(-1).id, true]);
    const first = SAVED[0].id;
    check('a colour follows the theme until it is one’s own', [
        colourOf(fake({theme: first}), 'focus-ring-color'),
        colourOf(fake({theme: first}, {'focus-ring-color': '#ebaa3c'}), 'focus-ring-color'),
        colourOf(fake({theme: first}, {'focus-ring-color': 'nonsense'}), 'focus-ring-color'),
    ], [themeById(first).accent, '#ebaa3c', themeById(first).accent]);
    check('a custom theme is its three colours', (({base, text, accent}) => [base, text, accent])(
        currentTheme(fake({theme: 'custom', 'theme-custom-base': '#101010',
            'theme-custom-text': '#eeeeee', 'theme-custom-accent': '#ff8800'}))),
    ['#101010', '#eeeeee', '#ff8800']);
    const mine = values => currentTheme(fake({theme: 'custom', ...values}));
    check('an unset custom colour follows base and text',
        [mine({'theme-custom-base': '#303030'}).panel,
            mine({'theme-custom-base': '#303030', 'theme-custom-panel': '#112233'}).panel],
        ['#252525', '#112233']);
    const all = Object.fromEntries(CUSTOM.map(([key], i) =>
        [key, `#${(0x101010 + i * 0x0a0b0c).toString(16).padStart(6, '0')}`]));
    check('every custom colour reaches the theme', CUSTOM.filter(([key, token]) => {
        const theme = mine(all);
        return (typeof token === 'number' ? theme.series[token] : theme[token]) !== all[key];
    }).map(c => c[0]), []);
    check('the animations start from the custom signals and hues', (({anim, matrix}) =>
        [anim, matrix[0]])(mine({'theme-custom-ok': '#123456', 'theme-custom-series5': '#654321'})),
    [['#62a0ea', '#654321'], '#123456']);
    check('a custom colour’s row shows what it comes to, whatever theme is on',
        effectiveColour(fake({theme: first}), 'theme-custom-series2'), '#57e389');
    const [, bytes] = imports.gi.GLib.file_get_contents(
        'schemas/org.gnome.shell.extensions.gnome-canvas.gschema.xml');
    const schema = new TextDecoder().decode(bytes);
    check('the schema has every custom colour, and takes any theme', [
        CUSTOM.filter(([key]) => !schema.includes(`name="${key}"`)),
        /name="theme" type="s"><choices>/.test(schema),
    ], [[], false]);
    check('every corner offers what the settings list, and nothing else',
        CORNERS.map(corner => {
            const key = new RegExp(`name="${cornerKey(corner)}" type="s"><choices>(.*?)</choices>`)
                .exec(schema)?.[1] ?? '';
            return [...key.matchAll(/value="([^"]+)"/g)].map(m => m[1]).join(',');
        }), CORNERS.map(() => CORNER_ACTIONS.map(([id]) => id).join(',')));
    check('the old corner setting becomes one corner showing every window', [
        migrateCorner('off'), migrateCorner('bottom-right'),
    ], [
        {'top-left': 'none', 'top-right': 'none', 'bottom-left': 'none', 'bottom-right': 'none'},
        {'top-left': 'none', 'top-right': 'none', 'bottom-left': 'none',
            'bottom-right': 'show-all'},
    ]);
    check('widgets: what is broken is left out, the rest kept as it should be',
        cleanWidgets([
            {id: 'a', kind: 'note', x: 10.4, y: 20, width: 50, height: 5000, text: 'x'.repeat(MAX_TEXT + 9), pinned: 1},
            {id: 'a', kind: 'clock', x: 0, y: 0},
            {id: 'b', kind: 'clock', x: 0, y: NaN},
            {id: 'c', kind: 'weather', x: 0, y: 0},
            {id: 'd', kind: 'media', x: 1, y: 2, pinned: true},
            {id: 'e', kind: 'media', x: 3, y: 4},
            null, 'note',
        ]).map(w => [w.id, w.kind, w.x, w.width, w.height, w.pinned, w.text?.length ?? null]),
        [['a', 'note', 10, 160, 2000, false, MAX_TEXT], ['d', 'media', 1, 380, 0, true, null]]);
    check('widgets: a new note widget points at its note', newWidget('note', 1.6, 2, 'n'),
        {id: 'n', kind: 'note', x: 2, y: 2, width: 260, height: 220, pinned: false,
            onTop: false, noteId: 'n'});
    check('widgets: a note widget keeps only where it is and which note it shows', cleanWidgets([
        {id: 'w', kind: 'note', x: 0, y: 0, width: 300, height: 200, noteId: 'note-1',
            text: 'old', colour: 'theme:1'},
        {id: 'v', kind: 'note', x: 0, y: 0, noteId: '../x', text: 'kept'},
    ]).map(w => [w.noteId, w.text, w.colour]), [['note-1', undefined, undefined], [undefined, 'kept', 'theme:0']]);
    check('widgets: one list of notes', cleanWidgets([
        {id: 'a', kind: 'notes', x: 0, y: 0}, {id: 'b', kind: 'notes', x: 1, y: 1},
    ]).map(w => [w.id, w.width, w.height]), [['a', 300, 420]]);
    {
        const old = [
            {id: 'note-a', kind: 'note', x: 1, y: 2, width: 400, height: 300, pinned: true,
                onTop: false, text: 'Model Yükleme\n./model.sh', colour: 'theme:2', textSize: 17,
                spans: [[0, 5, 'bold']]},
            {id: 'note-b', kind: 'note', x: 5, y: 6, width: 260, height: 220, pinned: false,
                onTop: false, text: '', colour: 'theme:3'},
            {id: 'c', kind: 'clock', x: 0, y: 0, width: 380, height: 0, pinned: false, onTop: false},
        ];
        const moved = migrate(old, new Set(['note-b']), 1000);
        check('notes: a note widget of before becomes a note, its text and look with it',
            moved.notes, [{id: 'note-a', text: 'Model Yükleme\n./model.sh', colour: 'theme:2',
                created: 1000, updated: 1000, spans: [[0, 5, 'bold']], textSize: 17}]);
        check('notes: and its widget only points at it, where it was',
            moved.widgets.map(w => [w.id, w.noteId, w.x, w.width, w.pinned, w.text]),
            [['note-a', 'note-a', 1, 400, true, undefined], ['note-b', 'note-b', 5, 260, false, undefined],
                ['c', undefined, 0, 380, false, undefined]]);
        check('notes: moved once only', migrate(moved.widgets, new Set(['note-a', 'note-b'])).notes, []);
    }
    check('notes: a note from a file is used only as it should be', [
        cleanNote({id: 'n1', text: 'x', colour: 'red', created: 5, updated: 7,
            place: {x: 1.4, y: 2, width: 3, height: 4, pinned: 1}}),
        cleanNote({id: '../etc', text: 'x'}), cleanNote(null),
        cleanNote({id: 'n2', text: 7, updated: 'x'}, 9).text,
    ], [{id: 'n1', text: 'x', colour: 'theme:3', created: 5, updated: 7,
        place: {x: 1, y: 2, width: 3, height: 4, pinned: false, onTop: false}}, null, null, '']);
    check('notes: latest changed first, and found by their words',
        [listed([{id: 'a', text: 'Kedi', updated: 1}, {id: 'b', text: 'köpek', updated: 3},
            {id: 'c', text: 'Kedi maması', updated: 2}]).map(n => n.id),
        listed([{id: 'a', text: 'Kedi', updated: 1}, {id: 'c', text: 'kedi maması', updated: 2}],
            ' kedi ').length],
        [['b', 'c', 'a'], 2]);
    check('notes: a card shows the first lines', [preview('a\nb\nc', 2), preview('x'.repeat(10), 6, 4)],
        ['a\nb', 'xxxx…']);
    check('widgets: images keep a folder, a mode and how long a slide stays', cleanWidgets([
        {id: 'i', kind: 'images', x: 0, y: 0, width: 10, height: 900, folder: '/home/a/Refs',
            mode: 'board', interval: 0.2, onTop: true},
        {id: 'j', kind: 'images', x: 0, y: 0, folder: 'relative', mode: 'zoom', interval: 'x'},
    ]).map(w => [w.width, w.height, w.folder, w.mode, w.interval, w.onTop]),
    [[220, 900, '/home/a/Refs', 'board', 1, true], [440, 320, '', 'single', 5, false]]);
    check('widgets: only YouTube pages are opened again', cleanWidgets([
        {id: 'y', kind: 'youtube', x: 0, y: 0, url: 'https://m.youtube.com/watch?v=abc'},
    ])[0].url, 'https://m.youtube.com/watch?v=abc');
    check('widgets: nowhere else', cleanWidgets([
        {id: 'y', kind: 'youtube', x: 0, y: 0, url: 'https://evil.example/m.youtube.com/'},
    ])[0].url, '');
    check('widgets: the player keeps whole links only', cleanWidgets([{id: 'm', kind: 'media',
        x: 0, y: 0, links: [{url: 'https://example.com/a', title: ' Song '}, {url: 'no scheme'},
            {url: 'https://x.org/' + 'y'.repeat(3000)}, null, {url: ' file:///home/a.mp3 '}]}])[0].links,
    [{title: 'Song', url: 'https://example.com/a'},
        {title: 'file:///home/a.mp3', url: 'file:///home/a.mp3'}]);
    check('widgets: at most so many links, and none from a broken list', [
        cleanWidgets([{id: 'm', kind: 'media', x: 0, y: 0, links: Array.from({length: 80},
            (_, i) => ({url: `https://e.com/${i}`}))}])[0].links.length,
        cleanWidgets([{id: 'm', kind: 'media', x: 0, y: 0, links: 'x'}])[0].links,
        newWidget('media', 0, 0, 'm').links, cleanLink({url: 'javascript'}),
    ], [MAX_LINKS, [], [], null]);
    check('widgets: links are web pages, files or Spotify songs only', [
        'https://a.org/x', 'HTTP://a.org', 'file:///m/a.flac', 'spotify:track:1', 'javascript:x()',
        'ssh://host', 'vscode://file/x', 'ms-msdt:x', 'https://',
    ].map(url => !!cleanLink({url})), [true, true, true, true, false, false, false, false, false]);
    check('widgets: the clipboard keeps whether it is paused, once', cleanWidgets([
        {id: 'c1', kind: 'clipboard', x: 0, y: 0, paused: true},
        {id: 'c2', kind: 'clipboard', x: 0, y: 0},
    ]).map(w => [w.id, w.paused, w.width, w.height]), [['c1', true, 340, 420]]);
    const t = (id, text, extra = {}) => ({id, kind: 'text', text, hash: `h-${text}`, pinned: false,
        time: 0, ...extra});
    check('clipboard: unstarred ones go a day after they were copied', (() => {
        const day = Clip.KEEP_MS, now = 10 * day;
        const {list, dropped} = Clip.expireHistory([t('a', 'new', {time: now - 1000}),
            t('b', 'old', {time: now - day - 1}), t('c', 'starred', {time: 0, pinned: true}),
            t('d', 'no time', {time: 0})], now);
        return [list.map(e => e.id), dropped.map(e => e.id)];
    })(), [['a', 'c'], ['b', 'd']]);
    check('clipboard: copied again, it comes to the top, once',
        Clip.addEntry([t('a', 'one'), t('b', 'two')], t('c', 'two', {time: 5})).list
            .map(e => [e.id, e.time]), [['b', 5], ['a', 0]]);
    {
        let list = [t('p', 'kept', {pinned: true})];
        let dropped = [];
        for (let i = 0; i < Clip.MAX_KEPT + 3; i++) {
            const r = Clip.addEntry(list, t(`n${i}`, `text ${i}`));
            list = r.list;
            dropped.push(...r.dropped);
        }
        check('clipboard: the oldest go, the starred stay',
            [list.length, list.some(e => e.id === 'p'), dropped.map(e => e.id)],
            [Clip.MAX_KEPT + 1, true, ['n0', 'n1', 'n2']]);
        check('clipboard: clearing keeps the starred',
            Clip.clearHistory(list).list.map(e => e.id), ['p']);
    }
    check('clipboard: what is broken is left out', Clip.cleanHistory([
        t('a', 'x'), t('a', 'y'), {id: '../x', kind: 'text', text: 'z', hash: 'h'},
        {id: 'i', kind: 'image', hash: 'hi'}, {id: 'v', kind: 'video', hash: 'hv'},
        t('l', 'x'.repeat(Clip.MAX_TEXT + 1)), null,
    ]).map(e => e.id), ['a', 'i']);
    check('clipboard: every word is looked for',
        Clip.filterHistory([t('a', 'Hello World'), t('b', 'hello there'),
            {id: 'i', kind: 'image', hash: 'h'}], 'world HELLO').map(e => e.id), ['a']);
    check('clipboard: starred first', Clip.ordered([t('a', '1'), t('b', '2', {pinned: true})])
        .map(e => e.id), ['b', 'a']);
    check('the settings keep the widgets', /name="widgets-data" type="s"/.test(schema), true);
    check('all that can be one’s own is reset together',
        OWN_KEYS.every(key => key === 'art-palette' || followsTheme(key) || LOOK_KEYS.includes(key)),
        true);
    const css = themeCss(sourceTheme('synthwave'));
    check('the rules use the theme', [css.includes('#03edf9'), css.includes('#62a0ea'),
        /undefined|NaN|\[object/.test(css)], [true, false, false]);
}
// Folder icons.
{
    const svg = '<path fill="#62a0ea"/><path fill="#438de6"/><path fill="#c0d5ea"/>' +
        '<path fill="#9a9996"/><stop stop-color="#AFD4FF"/>';
    const fills = text => text.match(/#[0-9a-f]{6}/gi);
    check('in Adwaita’s own blue a folder is as it was',
        fills(recolourFolder(svg, '#62a0ea')).map(c => c.toLowerCase()),
        fills(svg).map(c => c.toLowerCase()));
    const [main, dark, light, grey, pale] = fills(recolourFolder(svg, '#d08010'));
    const lum = c => luminance(c);
    check('the folder takes the colour, its shades follow, grey stays', [
        main, lum(dark) < lum(main), lum(light) > lum(main), lum(pale) > lum(main), grey,
    ], ['#d08010', true, true, true, '#9a9996']);
    check('a colour too light or dark still gives colours',
        ['#ffffff', '#000000', '#dfc8d6'].every(c =>
            fills(recolourFolder(svg, c)).every(f => /^#[0-9a-f]{6}$/.test(f))), true);
    check('nonsense leaves the picture alone', recolourFolder(svg, 'blue'), svg);
    check('every saved theme has a folder colour',
        SAVED.filter(t => !/^#[0-9a-f]{6}$/i.test(t.colors.folder)).map(t => t.name), []);
    check('the folder icons are named as Adwaita’s folders are',
        FOLDER_ICONS.every(n => /^(places|status)\/[a-z-]+$/.test(n)), true);
}
// The user's own themes.
{
    const colours = {...SAVED[1].colors, accent: '#123456'};
    const mine = (id, name, colors = colours) => ({id, name, source: 'purple', colors});
    const fake = values => ({get_string: key => values[key] ?? '', get_user_value: () => null});
    const list = [mine('user-one', 'One'), mine('user-two', 'Two')];
    const settings = fake({'user-themes': JSON.stringify(list), theme: 'user-two'});
    check('a theme of the user’s is offered after Lemnis’s, before Custom',
        themeList(settings).slice(-3), [['user-one', 'One'], ['user-two', 'Two'], ['custom', 'Custom']]);
    check('and is the one in use when chosen', current2(settings).accent, '#123456');
    check('a theme’s background settings are its own; one set by hand wins; else the default', (() => {
        const looked = {...mine('user-look', 'Look'), look: {'background-animation': 'silk', 'anim-speed': 40}};
        const values = {'user-themes': JSON.stringify([looked]), theme: 'user-look'};
        const own = new Set();
        const gv = {'background-animation': 'none', 'anim-speed': 100, 'grid-opacity': 22};
        const s = {get_string: k => values[k] ?? '', get_user_value: k => (own.has(k) ? {} : null),
            get_value: k => ({recursiveUnpack: () => gv[k]})};
        const before = [lookOf(s, 'background-animation'), lookOf(s, 'anim-speed'), lookOf(s, 'grid-opacity')];
        own.add('anim-speed');
        return [...before, lookOf(s, 'anim-speed'), currentLook(fake({theme: 'custom'}))];
    })(), ['silk', 40, 22, 100, {}]);
    check('only right background values are kept', wholeLook({'background-animation': 'nope',
        'anim-speed': 999, 'grid-opacity': 50, 'art-opacity': 1.5, other: 1, 'background-pattern': 'lines'}),
        {'background-pattern': 'lines', 'grid-opacity': 50});
    check('the Background page’s picker and the look agree', LOOK['background-animation'].length, 9);
    check('a theme’s background base is its own, apart from its base', (() => {
        const apart = {...mine('user-apart', 'Apart'), colors: {...colours, backdrop: '#010203'}};
        const own = fake({'user-themes': JSON.stringify([apart]), theme: 'user-apart'});
        return [colourOf(own, 'background-color'), current2(own).base];
    })(), ['#010203', colours.base]);
    check('one saved before there was a background base takes its base',
        readUserThemes(JSON.stringify([{...mine('user-old', 'Old'),
            colors: {...colours, backdrop: undefined}}]))[0]?.colors.backdrop, colours.base);
    check('a removed one gives the default',
        [themeId2('user-gone', settings), current2(fake({theme: 'user-gone'})) === themeById(DEFAULT_THEME)],
        [DEFAULT_THEME, true]);
    check('without settings a user id is not known', themeId2('user-one'), DEFAULT_THEME);
    check('a name of Lemnis’s, or Custom, is refused', [
        checkUserThemes([mine('user-x', SAVED[0].name)], TAKEN_NAMES) instanceof Error,
        checkUserThemes([mine('user-x', 'custom')], TAKEN_NAMES) instanceof Error,
        checkUserThemes([mine('user-a', 'Same'), mine('user-b', 'same')], TAKEN_NAMES) instanceof Error,
    ], [true, true, true]);
    check('an id must be the user’s', [
        checkUserThemes([mine(SAVED[0].id, 'Mine')]) instanceof Error,
        checkUserThemes([mine('user-a', 'A'), mine('user-a', 'B')]) instanceof Error,
    ], [true, true]);
    check('a theme short of a colour is refused',
        checkUserThemes([mine('user-a', 'A', {...colours, folder: undefined})]) instanceof Error, true);
    check('read, the whole ones of a broken list stay, and nothing throws', [
        readUserThemes(JSON.stringify([mine('user-a', 'A'), {id: 'user-b'}, mine('user-c', 'C')]))
            .map(t => t.id),
        readUserThemes('{nonsense'), readUserThemes(''), readUserThemes('{"a": 1}'),
    ], [['user-a', 'user-c'], [], [], []]);
    check('a broken setting leaves the desktop its default',
        current2(fake({'user-themes': '[{', theme: 'user-a'})) === themeById(DEFAULT_THEME), true);
    check('the user’s themes are read again when the setting changes', (() => {
        const values = {'user-themes': '[]'};
        const first = userThemes(fake(values)).length;
        values['user-themes'] = JSON.stringify(list);
        return [first, userThemes(fake(values)).length];
    })(), [0, 2]);
}
// The user's gtk.css.
{
    const theirs = '@charset "utf-8";\nwindow { color: red; }\n';
    const added = withImport(theirs);
    check('our line goes after @charset and ahead of their rules',
        added.indexOf('lemnis.css') > 0 && added.indexOf('lemnis.css') < added.indexOf('window'),
        true);
    check('adding twice changes nothing', withImport(added), added);
    check('taking it out gives their file back', withoutImport(added), theirs);
    check('a file made for it goes with it', withoutImport(withImport(null)), null);
    check('unless they have written in it since',
        withoutImport(`${withImport(null)}a {}\n`), 'a {}\n');
    check('an empty file of theirs stays', withoutImport(withImport('')), '');
    check('a file without our line is left', withoutImport(theirs), theirs);
    const four = gtkCss(sourceTheme('nord'), 'gtk-4.0');
    const three = gtkCss(sourceTheme('nord'), 'gtk-3.0');
    check('each GTK gets its own way of naming colours', [
        four.includes('--window-bg-color: #2e3440;'),
        three.includes('@define-color window_bg_color #2e3440;')], [true, true]);
}

{
    // A piece in the shape of GNOME's stylesheet.
    const gnome = `/* header */
.popup-menu { color: #ffffff; }
.popup-menu-content, .candidate-popup-content {
  padding: 6px; background-color: #36363a; }
.quick-toggle:checked { color: -st-accent-fg-color; background-color: -st-accent-color; }
.quick-toggle:hover { background-color: st-lighten(st-mix(#ffffff, #36363a, 9%), 8%); }
.a { box-shadow: 0 2px 4px 0 rgba(0, 0, 0, 0.2) !important; border: 1px solid transparent; }
.b { color: #ff7800; background-color: st-transparentize(#ffffff, 0.5); }
stage { color: #ffffff; }
.dash-background { background-color: #36363a; }
.c { spacing: 4px; }`;
    const theme = {popup: '#101020', text: '#e0e0f0', accent: '#ff00aa', onAccent: '#000000'};
    const out = menuCss(gnome, theme);
    const block = selector => out.split('\n}').find(b => b.includes(`.panel-menu ${selector}`)) ?? '';
    check('menus: the surface and its text are the theme’s',
        [block('.popup-menu-content').includes('background-color: #101020'),
            block('.popup-menu,').includes('color: #e0e0f0')], [true, true]);
    check('menus: the accent and what is on it',
        ['color: #000000', 'background-color: #ff00aa']
            .map(d => block('.quick-toggle:checked').includes(d)), [true, true]);
    check('menus: GNOME’s shading becomes a step from the surface to the text',
        /background-color: #(?!101020)[0-9a-f]{6};/.test(block('.quick-toggle:hover')), true);
    check('menus: shadows, transparent and !important stay',
        ['rgba(0, 0, 0, 0.2) !important', 'solid transparent']
            .map(d => block('.a').includes(d)), [true, true]);
    check('menus: a warning keeps its colour, white seen through is the text seen through',
        ['color: #ff7800', 'rgba(224, 224, 240, 0.5)']
            .map(d => block('.b').includes(d)), [true, true]);
    check('menus: only colour rules, only for menus', [
        out.includes('.dash'), out.includes('spacing'), out.includes('padding'),
        out.split('\n').filter(l => /[,{]$/.test(l))
            .every(l => MENU_ROOTS.some(root => l.includes(root))),
    ], [false, false, false, true]);
    check('menus: a root’s own rule is met on the root too',
        out.includes('.popup-menu-content.panel-menu'), true);
    const light = menuCss(gnome, {...theme, popup: '#f0f0f0', text: '#202020'});
    const hover = /\.quick-toggle:hover[^}]*background-color: (#[0-9a-f]{6})/.exec(light)?.[1];
    check('menus: on a light theme a hover is darker, not lost in white',
        luminance(hover) < luminance('#f0f0f0'), true);
    // GNOME's light sheet: dark text, set on the menu and not on its surface.
    const pale = menuCss(`.popup-menu { color: #222226; }
.popup-menu-content { background-color: #fafafb; }
.calendar-day { color: #222226; }
.quick-toggle:hover { background-color: #e0e0e2; }
.dimmed { background-color: #c8c8cc; }`, theme);
    const of = selector => new RegExp(`\\.panel-menu \\${selector}\\b[^}]*color: (#[0-9a-f]{6})`)
        .exec(pale)?.[1];
    check('menus: from the light sheet, text is the theme’s text and not past its surface',
        [of('.calendar-day'), /NaN|undefined|Infinity/.test(pale)], ['#e0e0f0', false]);
    check('menus: from the light sheet, a darker surface is a step towards the text',
        [luminance(of('.quick-toggle:hover')) > luminance(theme.popup),
            luminance(of('.dimmed')) > luminance(of('.quick-toggle:hover'))], [true, true]);
    // A later rule that takes a shadow or a border away, naming no colour.
    const bare = menuCss(`.popup-menu-content { background-color: #36363a; }
.calendar { box-shadow: 0 1px 2px 0 rgba(0, 0, 0, 0.03); border: 1px solid #424247; }
.calendar { box-shadow: none; border-width: 0; margin: 2px; }`, theme);
    check('menus: what takes a shadow or a border away is said again, after it', [
        bare.indexOf('box-shadow: none') > bare.indexOf('rgba(0, 0, 0, 0.03)'),
        bare.indexOf('border-width: 0') > bare.indexOf('border: 1px'),
        bare.includes('margin'),
    ], [true, true, false]);
    check('menus: nothing is left for St to work out',
        /st-(mix|lighten|darken|transparentize)|-st-accent|NaN|undefined/.test(out), false);
}


{
    const saved = (type, w, h) => {
        const pixbuf = GdkPixbuf.Pixbuf.new(GdkPixbuf.Colorspace.RGB, false, 8, w, h);
        pixbuf.fill(0x336699ff);
        return pixbuf.save_to_bufferv(type, [], [])[1];
    };
    const bytes = (...parts) => Uint8Array.from(parts.flat());
    const le16 = n => [n & 255, n >> 8];
    const le24 = n => [n & 255, n >> 8 & 255, n >> 16];
    const text = t => [...t].map(c => c.charCodeAt(0));
    const gif = bytes(text('GIF89a'), le16(640), le16(480), Array(20).fill(0));
    const webp = bytes(text('RIFF'), [0, 0, 0, 0], text('WEBPVP8X'), [10, 0, 0, 0, 0, 0, 0, 0],
        le24(4095), le24(2047), Array(4).fill(0));
    const huge = saved('png', 4, 4);
    huge.set([0, 0, 0x75, 0x30, 0, 0, 0x75, 0x30], 16);
    check('pictures: sizes from their first bytes', [
        pictureSize(saved('png', 321, 123)), pictureSize(saved('jpeg', 300, 200)),
        pictureSize(saved('bmp', 17, 9)), pictureSize(gif), pictureSize(webp), pictureSize(huge),
    ], [
        {width: 321, height: 123, kind: 'other'}, {width: 300, height: 200, kind: 'jpeg'},
        {width: 17, height: 9, kind: 'other'}, {width: 640, height: 480, kind: 'other'},
        {width: 4096, height: 2048, kind: 'other'}, {width: 30000, height: 30000, kind: 'other'},
    ]);
    // Any bytes at all: an answer or null, never an error.
    let thrown = null;
    let seed = 12345;
    const random = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
    const starts = [saved('png', 5, 5), saved('jpeg', 5, 5), saved('bmp', 5, 5), gif, webp];
    for (let i = 0; i < 20000 && !thrown; i++) {
        const base = starts[i % starts.length];
        const data = Uint8Array.from(base.subarray(0, Math.floor(random() * (base.length + 1))));
        for (let n = Math.floor(random() * 8); n > 0 && data.length; n--)
            data[Math.floor(random() * data.length)] = Math.floor(random() * 256);
        try {
            const size = pictureSize(data);
            if (size !== null && !(size.width > 0 && size.height > 0))
                thrown = `a size of nothing from ${Array.from(data.subarray(0, 32))}`;
        } catch (e) {
            thrown = `${e} from ${Array.from(data.subarray(0, 32))}`;
        }
    }
    check('pictures: any bytes give a size or nothing, never an error', thrown, null);
    check('pictures: not a picture, or cut short', [
        pictureSize(bytes(text('hello world, this is not a picture'))),
        pictureSize(saved('jpeg', 300, 200).subarray(0, 26)), pictureSize(null),
    ], [null, null, null]);
}

check('themes: the editor offers every background a theme may have',
    BACKGROUNDS.map(([id]) => id).sort(), [...LOOK['background-animation']].sort());

{
    const N = NoteText;
    const enter = (text, at = text.length) => N.newLine(text, at);
    check('note: Enter makes a new line', enter('ab', 1), {text: 'a\nb', cursor: 2});
    check('note: Enter keeps the indent', enter('    ab'), {text: '    ab\n    ', cursor: 11});
    check('note: a bullet goes on', enter('• one'), {text: '• one\n• ', cursor: 8});
    check('note: a numbered list counts on', enter('  9. nine'), {text: '  9. nine\n  10. ', cursor: 16});
    check('note: a ticked box makes an open one', enter('☑ done'), {text: '☑ done\n☐ ', cursor: 9});
    check('note: Enter on an empty bullet ends the list', enter('• a\n• '), {text: '• a\n', cursor: 4});
    check('note: a # is only a letter', enter('# Title'), {text: '# Title\n', cursor: 8});
    check('note: Tab moves the lines chosen in, and back',
        [N.indent('a\nb\nc', 0, 3), N.indent('    a\n  b', 0, 9, true)],
        [{text: '    a\n    b\nc', start: 0, end: 11}, {text: 'a\nb', start: 0, end: 3}]);
    check('note: Tab moves the cursor with its line', N.indent('• ab', 3, 3), {text: '    • ab', start: 7, end: 7});
    check('note: Shift+Tab with the cursor', N.indent('    ab', 6, 6, true), {text: 'ab', start: 2, end: 2});
    check('note: a box ticked and not', [
        N.toggleBox('☐ a', 3).text, N.toggleBox('  ☑ a', 0).text, N.toggleBox('a', 1), N.toggleBox('• a', 3),
    ], ['☑ a', '  ☐ a', {text: '☐ a', cursor: 3}, {text: '☐ a', cursor: 3}]);
    check('note: only a box at a line start is ticked by a click',
        [N.boxAt('☐ a', 0), N.boxAt('☐ a', 1), N.boxAt('a ☐', 2), N.boxAt('x\n  ☑', 5)], [0, 0, -1, 4]);
    check('note: lines made a list, and back', [
        N.toggleLines('a\nb', 0, 3, 'bullet').text, N.toggleLines('a\nb', 0, 3, 'number').text,
        N.toggleLines('• a\n• b', 0, 7, 'bullet').text, N.toggleLines('a', 1, 1, 'box'),
        N.toggleLines('• a\nb', 0, 5, 'number').text, N.isList('☐ a\n☑ b', 0, 7, 'box'),
    ], ['• a\n• b', '1. a\n2. b', 'a\nb', {text: '☐ a', start: 3, end: 3}, '1. a\n2. b', true]);
    check('note: spans follow what is typed', [
        N.spansInserted([[2, 5, 'bold']], 5, 'x'), N.spansInserted([[2, 5, 'bold']], 5, 'x', () => false),
        N.spansInserted([[2, 5, 'bold']], 2, 'xy'), N.spansInserted([[2, 5, 'bold']], 3, 'x'),
        N.spansInserted([[2, 5, 'heading']], 5, '\n'),
    ], [[[2, 6, 'bold']], [[2, 5, 'bold']], [[4, 7, 'bold']], [[2, 6, 'bold']], [[2, 5, 'heading']]]);
    check('note: and what is taken out', [
        N.spansDeleted([[2, 5, 'bold']], 0, 1), N.spansDeleted([[2, 5, 'bold']], 3, 9),
        N.spansDeleted([[2, 5, 'bold']], 1, 6), N.spansDeleted([[2, 4, 'bold'], [6, 8, 'bold']], 4, 6),
    ], [[[1, 4, 'bold']], [[2, 3, 'bold']], [], [[2, 6, 'bold']]]);
    check('note: bold given and taken', [
        N.spansWith([[0, 3, 'bold']], 2, 6, 'bold'), N.spansWithout([[0, 9, 'bold']], 3, 5, 'bold'),
        N.hasKind([[0, 9, 'bold']], 2, 5, 'bold'), N.hasKind([[0, 3, 'bold']], 2, 5, 'bold'),
        N.hasKind([[0, 3, 'bold']], 3, 3, 'bold'), N.hasKind([[0, 3, 'bold']], 0, 0, 'bold'),
    ], [[[0, 6, 'bold']], [[0, 3, 'bold'], [5, 9, 'bold']], true, false, true, false]);
    check('note: only sound spans are kept', N.cleanSpans(
        [[0, 2, 'bold'], [1, 3, 'bold'], [3, 2, 'bold'], [0, 99, 'italic'], [0, 1, 'evil'], 'x', [0.5, 1, 'bold']], 10),
    [[0, 3, 'bold']]);
    check('note: links', [N.linkAt('see https://a.org/x. ok', 8), N.linkAt('see https://a.org', 2)],
        ['https://a.org/x', null]);
    const kinds = (text, spans) => N.styles(text, spans).map(({start, end, kind}) => `${kind}:${text.slice(start, end)}`);
    check('note: how it is shown', kinds('Hi b\n☑ done\n• x https://a.b.', [[0, 2, 'heading'], [3, 4, 'bold']]), [
        'done:done', 'mark:• ', 'link:https://a.b', 'heading:Hi', 'bold:b',
    ]);
    check('note: marks typed are only letters', kinds('# 2 * 3 **x**'), []);
    check('note: characters as Clutter counts them', [
        N.toChars('a😀b', 3), N.fromChars('a😀b', 2), N.byteOffsets('aé😀b'),
    ], [2, 3, [0, 1, 3, 7, 7, 8]]);
    const h = new N.History('');
    h.record('h', [], 0);
    h.record('he', [], 100);
    h.record('he ', [], 200);
    h.record('he w', [], 300);
    h.record('he wo', [], 2000);
    h.record('he wo', [[0, 2, 'bold']], 2100);
    check('note: undo goes back a word at a time', [h.undo(), h.undo(), h.undo(), h.undo(), h.undo(), h.undo()], [
        {text: 'he wo', cursor: null, spans: []}, {text: 'he w', cursor: 4, spans: []}, {text: 'he ', cursor: 3, spans: []},
        {text: 'he', cursor: 2, spans: []}, {text: '', cursor: 0, spans: []}, null]);
    check('note: and redo forward again', [h.redo(), h.canRedo], [{text: 'he', cursor: 2, spans: []}, true]);
    h.record('hex', [], 5000);
    check('note: writing after undo forgets what was undone', h.canRedo, false);
    let thrown = null;
    for (let i = 0; i < 3000 && !thrown; i++) {
        const letters = ['a', ' ', '\n', '•', '☐', '#', '*', '-', '1', '.', '😀', '~', '_'];
        let text = '';
        for (let j = Math.random() * 30; j > 0; j--)
            text += letters[Math.floor(Math.random() * letters.length)];
        const a = Math.floor(Math.random() * (text.length + 1));
        const b = a + Math.floor(Math.random() * (text.length - a + 1));
        try {
            for (const r of [N.indent(text, a, b), N.indent(text, a, b, true),
                N.toggleLines(text, a, b, 'bullet'), N.toggleLines(text, a, b, 'number'),
                N.toggleLines(text, a, b, 'box')]) {
                if (!(r.start >= 0 && r.start <= r.end && r.end <= r.text.length))
                    thrown = `${JSON.stringify(text)} ${a} ${b} -> ${JSON.stringify(r)}`;
            }
            for (const r of [N.newLine(text, a), N.toggleBox(text, a)]) {
                if (!(r.cursor >= 0 && r.cursor <= r.text.length))
                    thrown = `${JSON.stringify(text)} ${a} -> ${JSON.stringify(r)}`;
            }
            let spans = N.spansWith([], 0, text.length, 'bold');
            spans = N.spansWithout(spans, a, b, 'bold');
            spans = N.spansDeleted(N.spansInserted(spans, a, 'xy'), b, b + 1);
            if (spans.some(([s, e]) => !(s >= 0 && s < e && e <= text.length + 1)))
                thrown = `${JSON.stringify(text)} ${a} ${b} spans ${JSON.stringify(spans)}`;
            for (const s of N.styles(text, N.cleanSpans(spans, text.length))) {
                if (!(s.start >= 0 && s.start < s.end && s.end <= text.length))
                    thrown = `${JSON.stringify(text)} style ${JSON.stringify(s)}`;
            }
        } catch (e) {
            thrown = `${e} on ${JSON.stringify(text)} ${a} ${b}`;
        }
    }
    check('note: any text and choice gives a sound result', thrown, null);
}

if (failures)
    imports.system.exit(1);
{
    const size = {width: 400, height: 300};
    const home = {x: 0, y: 0};
    check('cluster: on an empty canvas, at home', clusterSpot([], size, home, null, 20),
        {x: -200, y: -150});
    const first = {x: -200, y: -150, width: 400, height: 300};
    check('cluster: the second beside the first', clusterSpot([first], size, home, first, 20),
        {x: 220, y: -150});
    const second = {x: 220, y: -150, width: 400, height: 300};
    check('cluster: the third on the other side, not further on',
        clusterSpot([first, second], size, home, second, 20), {x: -620, y: -150});
    const third = {x: -620, y: -150, width: 400, height: 300};
    const fourth = clusterSpot([first, second, third], size, home, first, 20);
    check('cluster: then above or below the middle, keeping together',
        fourth.x === -200 && (fourth.y === 170 || fourth.y === -470), true);
    check('cluster: home free again (all else closed far away): there',
        clusterSpot([{x: 3000, y: 0, width: 400, height: 300}], size, home, null, 20),
        {x: -200, y: -150});
    check('cluster: home of what is there, when not known', middleOf([first, second]),
        {x: 210, y: 0});
    check('near: where it is asked, if free', spotNear([first], {width: 100, height: 100},
        {x: 500, y: 500, width: 100, height: 100}, 20), {x: 500, y: 500});
    const list = {x: 0, y: 0, width: 300, height: 420};
    check('near: a note beside its list', spotNear([list], {width: 260, height: 220}, list, 20),
        {x: 320, y: 0});
    const note1 = {x: 320, y: 0, width: 260, height: 220};
    const n2 = spotNear([list, note1], {width: 260, height: 220}, list, 20);
    check('near: the next not further along the row, but close to the list',
        n2.x < 320 && Math.hypot(n2.x + 130 - 150, n2.y + 110 - 210) < 600, true);
}
print('geometry: all tests passed');
