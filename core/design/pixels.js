// What the draft is drawn with: a 5x7 font of its own, icons and symbols, all
// as plain numbers and letters, no picture files.

// ---- the font: a column a number, the lowest bit the top row ----
const COLUMNS = {
' ':'00 00 00','!':'5F','"':'03 00 03','#':'14 7F 14 7F 14','$':'24 2A 7F 2A 12','%':'23 13 08 64 62','&':'36 49 56 20 50',
"'":'03','(':'1C 22 41',')':'41 22 1C','*':'2A 1C 2A','+':'08 08 3E 08 08',',':'80 60','-':'08 08 08 08','.':'60 60','/':'60 18 06 01',
'0':'3E 51 49 45 3E','1':'42 7F 40','2':'62 51 49 49 46','3':'22 41 49 49 36','4':'18 14 12 7F 10','5':'27 45 45 45 39','6':'3C 4A 49 49 30',
'7':'01 71 09 05 03','8':'36 49 49 49 36','9':'06 49 49 29 1E',':':'36 36',';':'80 76 36','<':'08 14 22 41','=':'14 14 14 14','>':'41 22 14 08',
'?':'02 01 51 09 06','@':'3E 41 5D 55 1E',A:'7E 11 11 11 7E',B:'7F 49 49 49 36',C:'3E 41 41 41 22',D:'7F 41 41 41 3E',E:'7F 49 49 49 41',F:'7F 09 09 09 01',
G:'3E 41 49 49 7A',H:'7F 08 08 08 7F',I:'41 7F 41',J:'20 40 41 3F 01',K:'7F 08 14 22 41',L:'7F 40 40 40 40',M:'7F 02 0C 02 7F',N:'7F 04 08 10 7F',
O:'3E 41 41 41 3E',P:'7F 09 09 09 06',Q:'3E 41 51 21 5E',R:'7F 09 19 29 46',S:'46 49 49 49 31',T:'01 01 7F 01 01',U:'3F 40 40 40 3F',V:'1F 20 40 20 1F',
W:'3F 40 38 40 3F',X:'63 14 08 14 63',Y:'07 08 70 08 07',Z:'61 51 49 45 43','[':'7F 41','\\':'01 06 18 60',']':'41 7F','^':'02 01 02','_':'40 40 40 40','`':'01 02',
a:'20 54 54 54 78',b:'7F 44 44 44 38',c:'38 44 44 44 28',d:'38 44 44 44 7F',e:'38 54 54 54 18',f:'04 7E 05 01',g:'98 A4 A4 A4 78',h:'7F 04 04 04 78',i:'7D',j:'80 7D',
k:'7F 10 28 44',l:'7F',m:'7C 04 78 04 78',n:'7C 04 04 04 78',o:'38 44 44 44 38',p:'FC 24 24 24 18',q:'18 24 24 24 FC',r:'7C 08 04 04',s:'48 54 54 54 24',t:'04 3F 44 40',
u:'3C 40 40 40 7C',v:'1C 20 40 20 1C',w:'3C 40 38 40 3C',x:'44 28 10 28 44',y:'1C A0 A0 A0 7C',z:'44 64 54 4C 44','{':'08 36 41','|':'7F','}':'41 36 08','~':'08 04 08 04',
'ı':'7C','·':'08','—':'08 08 08 08 08','…':'40 00 40 00 40','→':'08 08 2A 1C 08','↑':'04 02 7F 02 04','↓':'10 20 7F 20 10','×':'22 14 08 14 22','°':'02 05 02','█':'7F 7F 7F 7F','░':'55 2A 55 2A',
};
// Marks over and under a letter: [the letter, rows of [y, columns]].
const DOTS = y => [[y, [1, 3]]], BREVE = y => [[y, [0, 4]], [y + 1, [1, 2, 3]]], TAIL = [[7, [2]], [8, [1, 2]]];
const MARKED = {
'Ç':['C', TAIL],'ç':['c', TAIL],'Ş':['S', TAIL],'ş':['s', TAIL],'Ğ':['G', BREVE(-3)],'ğ':['g', BREVE(-1)],
'Ö':['O', DOTS(-2)],'ö':['o', DOTS(0)],'Ü':['U', DOTS(-2)],'ü':['u', DOTS(0)],'İ':['I', [[-2, [1]]]],
};
const GLYPHS = {};
for (const [c, s] of Object.entries(COLUMNS)) GLYPHS[c] = {w: s.split(' ').length, dots: []};
for (const [c, s] of Object.entries(COLUMNS))
    s.split(' ').forEach((h, x) => { for (let y = 0; y < 9; y++) if (parseInt(h, 16) >> y & 1) GLYPHS[c].dots.push([x, y]); });
for (const [c, [from, marks]] of Object.entries(MARKED))
    GLYPHS[c] = {w: GLYPHS[from].w, dots: [...GLYPHS[from].dots, ...marks.flatMap(([y, xs]) => xs.map(x => [x, y]))]};

const widthOf = s => [...s].reduce((w, c) => w + (GLYPHS[c] || GLYPHS['?']).w + 1, -1);
function write(g, s, x, y, colour) {
    g.fillStyle = colour;
    for (const c of s) {
        const glyph = GLYPHS[c] || GLYPHS['?'];
        for (const [dx, dy] of glyph.dots) g.fillRect(x + dx, y + dy, 1, 1);
        x += glyph.w + 1;
    }
    return x;
}
function fit(s, room) {
    if (widthOf(s) <= room) return s;
    while (s && widthOf(s + '…') > room) s = s.slice(0, -1);
    return s + '…';
}

// ---- symbols, one colour ----
const SYMBOLS = {
close: ['#.....#','##...##','.##.##.','..###..','.##.##.','##...##','#.....#'],
fill: ['#######','#######','#.....#','#.....#','#.....#','#.....#','#######'],
restore: ['..#####','..#...#','#####.#','#...#.#','#...###','#...#..','#####..'],
search: ['..####....','.#....#...','#......#..','#......#..','#......#..','#......#..','.#....#...','..#####...','......###.','.......###'],
bell: ['....#....','..#####..','.#.....#.','.#.....#.','.#.....#.','.#.....#.','#.......#','#########','...###...'],
sound: ['....#...#.','...##.#..#','####..#..#','####..#..#','####..#..#','...##.#..#','....#...#.'],
wifi: ['..#######..','.#.......#.','#..#####..#','..#.....#..','....###....','...#...#...','.....#.....'],
plus: ['...#...','...#...','...#...','#######','...#...','...#...','...#...'],
grid: ['###.###','###.###','###.###','.......','###.###','###.###','###.###'],
pin: ['..###..','..###..','..###..','.#####.','...#...','...#...','...#...'],
bin: ['..###..','#######','.#####.','.#.#.#.','.#.#.#.','.#.#.#.','.#####.'],
};
function symbol(g, name, x, y, colour) {
    g.fillStyle = colour;
    SYMBOLS[name].forEach((row, dy) => [...row].forEach((c, dx) => c === '#' && g.fillRect(x + dx, y + dy, 1, 1)));
}

// ---- 32x32 icons, from sixteen colours, the light from the top left ----
const INK = {k:'#17141f',d:'#3b3550',g:'#7d7693',l:'#bdb7cf',w:'#f5f2fb',r:'#e0475b',o:'#f5822a',y:'#ffd25e',
    n:'#3fae6a',m:'#9be08a',b:'#2f6fd0',c:'#67c6f2',v:'#7b54c9',p:'#f29ac0',t:'#8a5a3c',s:'#e3b27a'};
const canvas = (w, h) => Object.assign(document.createElement('canvas'), {width: Math.max(1, w), height: Math.max(1, h)});

function pen(g) {
    const on = (x, y, c) => { g.fillStyle = INK[c] || c; g.fillRect(x, y, 1, 1); };
    const shape = (inside, c) => { for (let y = 0; y < 32; y++) for (let x = 0; x < 32; x++) if (inside(x + .5, y + .5)) on(x, y, c); };
    return {
        on, shape,
        box(x, y, w, h, c) { g.fillStyle = INK[c] || c; g.fillRect(x, y, w, h); },
        // A box with its corner pixels away.
        tile(x, y, w, h, c) { this.box(x + 1, y, w - 2, h, c); this.box(x, y + 1, w, h - 2, c); },
        disc(cx, cy, r, c, ry = r) { shape((x, y) => ((x - cx) / r) ** 2 + ((y - cy) / ry) ** 2 <= 1, c); },
        poly(points, c) {
            shape((x, y) => {
                let inside = false;
                for (let i = 0, j = points.length - 1; i < points.length; j = i++) {
                    const [ax, ay] = points[i], [bx, by] = points[j];
                    if (ay > y !== by > y && x < (bx - ax) * (y - ay) / (by - ay) + ax) inside = !inside;
                }
                return inside;
            }, c);
        },
        rows(x, y, rows) { rows.forEach((row, dy) => [...row].forEach((c, dx) => c !== '.' && on(x + dx, y + dy, c))); },
    };
}
const ICONS = {
    terminal(p) {
        p.tile(2, 4, 28, 24, 'k'); p.tile(3, 5, 26, 22, 'd'); p.box(4, 6, 24, 1, 'g'); p.box(4, 10, 24, 16, 'k');
        p.box(5, 8, 2, 1, 'r'); p.box(8, 8, 2, 1, 'y'); p.box(11, 8, 2, 1, 'n');
        p.rows(6, 13, ['mm.....', '.mm....', '..mm...', '...mm..', '..mm...', '.mm....', 'mm.....']);
        p.box(14, 20, 8, 2, 'w');
    },
    files(p) {
        p.tile(2, 6, 13, 6, 'k'); p.tile(2, 8, 28, 20, 'k'); p.tile(3, 7, 11, 6, 'o'); p.box(3, 9, 26, 18, 'o');
        p.box(6, 11, 20, 8, 'w'); p.box(6, 11, 20, 1, 'l'); p.box(8, 13, 12, 1, 'l');
        p.tile(2, 14, 28, 14, 'k'); p.tile(3, 15, 26, 12, 'y'); p.box(4, 15, 24, 1, 'w'); p.box(3, 25, 26, 2, 's'); p.box(12, 20, 8, 2, 'o');
    },
    browser(p) {
        p.disc(16, 16, 14, 'k'); p.disc(16, 16, 13, 'b'); p.disc(15, 15, 11, 'c');
        p.poly([[6, 9], [12, 5], [16, 7], [14, 11], [10, 13], [11, 17], [7, 17], [4, 14]], 'n');
        p.poly([[18, 12], [24, 9], [28, 14], [27, 21], [22, 26], [19, 21], [16, 17]], 'n');
        p.poly([[8, 20], [13, 21], [14, 26], [10, 25]], 'n');
        p.box(9, 7, 3, 1, 'm'); p.box(20, 12, 4, 1, 'm'); p.box(7, 9, 2, 1, 'm'); p.box(9, 5, 2, 1, 'w');
    },
    blender(p) {
        const arm = (points, c) => p.poly(points, c);
        arm([[1, 22], [15, 10], [8, 10], [8, 5], [19, 5], [31, 15], [31, 20], [22, 20], [8, 25], [3, 25]], 'k');
        p.disc(20, 19, 11.6, 'k', 9.8);
        arm([[2.5, 22.5], [17, 9], [9, 9], [9, 6], [19, 6], [29, 14], [20, 18], [8, 24], [4, 24]], 'o');
        p.disc(20, 19, 10.5, 'o', 8.7);
        p.box(10, 6, 9, 1, 'y'); p.poly([[5, 22], [17, 11], [19, 11], [7, 22]], 'y');
        p.disc(20, 19, 6.6, 'w', 5.6); p.disc(20.5, 19, 4, 'b', 3.5); p.box(18, 17, 2, 1, 'c');
    },
    editor(p) {
        p.tile(5, 2, 21, 28, 'k'); p.tile(6, 3, 19, 26, 'w'); p.box(6, 3, 19, 3, 'v');
        [[9, 9, 'v'], [11, 12, 'b'], [11, 7, 'n'], [9, 11, 'g'], [9, 6, 'r']].forEach(([x, w, c], i) => p.box(x, 9 + i * 4, w, 2, c));
        p.poly([[17, 25], [27, 12], [31, 15], [21, 28], [16, 30]], 'k'); p.poly([[19, 24], [27, 14], [29.5, 16], [21, 27]], 'y');
        p.box(17, 27, 2, 1, 's');
    },
    images(p) {
        p.tile(2, 4, 28, 24, 'k'); p.box(3, 5, 26, 22, 'w'); p.box(5, 7, 22, 18, 'c'); p.box(5, 7, 22, 5, 'b');
        p.disc(21, 12, 3, 'y'); p.poly([[5, 25], [5, 20], [12, 12], [20, 25]], 'v'); p.poly([[13, 25], [20, 17], [27, 23], [27, 25]], 'n');
        p.rows(10, 12, ['..ww..', '.wwww.', '.w.w..']); p.box(5, 24, 22, 1, 'n');
    },
    video(p) {
        p.tile(2, 5, 28, 22, 'k'); p.box(3, 6, 26, 20, 'd');
        for (let x = 5; x < 28; x += 4) { p.box(x, 7, 2, 2, 'w'); p.box(x, 23, 2, 2, 'w'); }
        p.box(3, 10, 26, 12, 'r'); p.poly([[13, 11], [21, 16], [13, 21]], 'w');
    },
    settings(p) {
        const gear = (grow, c) => p.shape((x, y) => {
            const dx = x - 16, dy = y - 16, q = Math.SQRT1_2, tooth = (u, v) => Math.abs(u) < 2.6 + grow && Math.abs(v) < 13 + grow;
            return Math.hypot(dx, dy) < 10 + grow || tooth(dx, dy) || tooth(dy, dx) || tooth((dx + dy) * q, (dx - dy) * q) || tooth((dx - dy) * q, (dx + dy) * q);
        }, c);
        gear(1, 'k'); gear(0, 'g'); p.disc(15, 15, 8.5, 'l'); p.disc(16, 16, 5.2, 'k'); p.disc(16, 16, 4, 'd');
    },
    notes(p) {
        p.tile(4, 3, 24, 26, 'k'); p.box(5, 4, 22, 24, 'y'); p.box(5, 4, 22, 4, 'o');
        [16, 18, 12, 15].forEach((w, i) => p.box(7, 11 + i * 4, w, 1, 't')); p.poly([[20, 29], [28, 21], [28, 29]], 'k'); p.poly([[21, 27], [26.5, 21.5], [21, 21.5]], 's');
    },
    folder(p) {
        p.tile(3, 7, 12, 6, 'k'); p.tile(3, 9, 26, 18, 'k'); p.tile(4, 8, 10, 5, '$2'); p.tile(4, 10, 24, 16, '$1'); p.box(5, 10, 22, 1, '$3'); p.box(4, 23, 24, 2, '$2');
    },
    file(p) {
        p.tile(7, 4, 18, 24, 'k'); p.box(8, 5, 16, 22, 'w'); p.box(19, 5, 5, 5, 'l'); p.box(19, 9, 5, 1, 'g');
        [10, 12, 8, 11].forEach((w, i) => p.box(10, 13 + i * 3, w, 1, 'g'));
    },
};
const BAYER = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
const rgb = hex => [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16));
const mix = (a, b, t) => '#' + rgb(a).map((v, i) => Math.round(v + (rgb(b)[i] - v) * t).toString(16).padStart(2, '0')).join('');

/** An icon; `shades`, dark to light, for one in those colours only. */
function icon(name, folder, shades) {
    const c = canvas(32, 32), g = c.getContext('2d', {willReadFrequently: true});
    Object.assign(INK, {'$1': folder, '$2': mix(folder, '#000000', .25), '$3': mix(folder, '#ffffff', .45)});
    ICONS[name](pen(g));
    if (shades) {
        const image = g.getImageData(0, 0, 32, 32), d = image.data, to = shades.map(rgb);
        for (let i = 0; i < d.length; i += 4) {
            if (!d[i + 3]) continue;
            const x = i / 4 % 32, y = Math.floor(i / 128);
            const light = (d[i] * .3 + d[i + 1] * .59 + d[i + 2] * .11) / 255 * (to.length - 1);
            const step = Math.min(to.length - 1, Math.floor(light + (BAYER[y % 4][x % 4] + .5) / 16 * .7 + .15));
            [d[i], d[i + 1], d[i + 2]] = to[step];
        }
        g.putImageData(image, 0, 0);
    }
    return c;
}

/** A landscape of few colours and dots, for the image viewer. */
function landscape(w, h, colours) {
    const c = canvas(w, h), g = c.getContext('2d');
    const hill = (x, at, high, f) => at - (Math.sin(x * f) * .5 + Math.sin(x * f * 2.3 + 1) * .3) * high;
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
        const t = y / h * (colours.length - 3) + (BAYER[y % 4][x % 4] / 16 - .5) * .9;
        let k = Math.max(0, Math.min(colours.length - 4, Math.floor(t)));
        if (Math.hypot(x - w * .7, y - h * .42) < h * .16) k = colours.length - 4 + (y % 4 === 3 && y > h * .42 ? 0 : 1);
        if (y > hill(x, h * .68, h * .16, .035)) k = colours.length - 2;
        if (y > hill(x + 40, h * .86, h * .12, .05)) k = colours.length - 1;
        g.fillStyle = colours[k]; g.fillRect(x, y, 1, 1);
    }
    return c;
}
