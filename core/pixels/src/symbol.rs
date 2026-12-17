//! Signs in one colour, for buttons.

use crate::{Colour, Image};

pub type Symbol = &'static [&'static str];

pub const CLOSE: Symbol = &[
    "#.....#",
    "##...##",
    ".##.##.",
    "..###..",
    ".##.##.",
    "##...##",
    "#.....#",
];
pub const FILL: Symbol = &[
    "#######",
    "#######",
    "#.....#",
    "#.....#",
    "#.....#",
    "#.....#",
    "#######",
];
pub const RESTORE: Symbol = &[
    "..#####",
    "..#...#",
    "#####.#",
    "#...#.#",
    "#...###",
    "#...#..",
    "#####..",
];

pub const SEARCH: Symbol = &[
    "..####....",
    ".#....#...",
    "#......#..",
    "#......#..",
    "#......#..",
    "#......#..",
    ".#....#...",
    "..#####...",
    "......###.",
    ".......###",
];
pub const PIN: Symbol = &[
    "..###..",
    "..###..",
    "..###..",
    ".#####.",
    "...#...",
    "...#...",
    "...#...",
];
pub const STAR: Symbol = &[
    "....#....",
    "...###...",
    "#########",
    ".#######.",
    "..#####..",
    ".###.###.",
    ".#.....#.",
];
pub const GRID: Symbol = &[
    "###.###",
    "###.###",
    ".......",
    "###.###",
    "###.###",
];
pub const LIST: Symbol = &[
    "#.#####",
    ".......",
    "#.#####",
    ".......",
    "#.#####",
];
pub const UP: Symbol = &[
    "...#...",
    "..###..",
    ".#####.",
    "#######",
    "..###..",
    "..###..",
];
pub const DOWN: Symbol = &[
    "..###..",
    "..###..",
    "#######",
    ".#####.",
    "..###..",
    "...#...",
];

/// Each of its pixels a few wide.
pub fn draw_large(image: &mut Image, symbol: Symbol, x: i32, y: i32, size: i32, colour: Colour) {
    if image.smooth {
        return smooth(image, symbol, x as f64, y as f64, size as f64, colour);
    }
    for (dy, row) in (0..).zip(symbol) {
        for (dx, _) in (0..).zip(row.bytes()).filter(|(_, c)| *c == b'#') {
            image.fill(x + dx * size, y + dy * size, size, size, colour);
        }
    }
}

pub fn draw(image: &mut Image, symbol: Symbol, x: i32, y: i32, colour: Colour) {
    if image.smooth {
        return smooth(image, symbol, x as f64, y as f64, 1.0, colour);
    }
    for (dy, row) in (0..).zip(symbol) {
        for (dx, _) in (0..).zip(row.bytes()).filter(|(_, c)| *c == b'#') {
            image.fill(x + dx, y + dy, 1, 1, colour);
        }
    }
}

pub const SOUND: Symbol = &[
    "....#......#.",
    "...##...#..#.",
    "..###....#..#",
    "#####..#.#..#",
    "#####..#.#..#",
    "#####..#.#..#",
    "#####..#.#..#",
    "..###....#..#",
    "...##...#..#.",
    "....#......#.",
];
pub const SILENT: Symbol = &[
    "....#........",
    "...##........",
    "..###.#.....#",
    "#####..#...#.",
    "#####...#.#..",
    "#####....#...",
    "#####...#.#..",
    "..###..#...#.",
    "...##.#.....#",
    "....#........",
];
pub const MICROPHONE: Symbol = &[
    "....###....",
    "...#####...",
    "...#####...",
    "...#####...",
    ".#.#####.#.",
    ".#..###..#.",
    "..#.....#..",
    "...#####...",
    ".....#.....",
    "...#####...",
];

pub const WIRELESS: Symbol = &[
    "...#######...",
    ".##.......##.",
    "#...#####...#",
    "..##.....##..",
    "....#####....",
    "...#.....#...",
    ".....###.....",
    ".....###.....",
];
pub const WIRED: Symbol = &[
    "...#####...",
    "...#...#...",
    "...#####...",
    ".....#.....",
    ".#########.",
    ".#...#...#.",
    "###.###.###",
    "#.#.#.#.#.#",
    "###.###.###",
];
pub const NO_NETWORK: Symbol = &[
    "#..#######...",
    ".##.......##.",
    "#.#.#####...#",
    "..##.....##..",
    "....#####....",
    "...#.#...#...",
    ".....###.....",
    ".....####....",
    "........#....",
];
pub const BELL: Symbol = &[
    ".....#.....",
    "...#####...",
    "..#######..",
    "..#######..",
    "..#######..",
    "..#######..",
    ".#########.",
    "###########",
    "...........",
    "....###....",
];
pub const PADLOCK: Symbol = &[
    "..#####..",
    ".##...##.",
    ".##...##.",
    "#########",
    "#########",
    "####.####",
    "####.####",
    "#########",
    "#########",
];
pub const POWER: Symbol = &[
    ".....#.....",
    "..#..#..#..",
    ".##..#..##.",
    "##...#...##",
    "#....#....#",
    "#.........#",
    "#.........#",
    "##.......##",
    ".##.....##.",
    "..#######..",
];
pub const LEFT: Symbol = &[
    "...#...",
    "..##...",
    ".######",
    "#######",
    ".######",
    "..##...",
    "...#...",
];
pub const RIGHT: Symbol = &[
    "...#...",
    "...##..",
    "######.",
    "#######",
    "######.",
    "...##..",
    "...#...",
];
pub const MOON: Symbol = &[
    "...####..",
    ".###.....",
    ".##......",
    "##.......",
    "##.......",
    "##.......",
    ".##.....#",
    ".###..###",
    "...####..",
];
pub const LEAVE: Symbol = &[
    "######.....",
    "#..........",
    "#......#...",
    "#......##..",
    "#...######.",
    "#......##..",
    "#......#...",
    "#..........",
    "######.....",
];
pub const AGAIN: Symbol = &[
    "...####..#",
    ".##....###",
    ".#.....###",
    "#.....####",
    "#.........",
    "#.........",
    "#........#",
    ".#......#.",
    ".##....##.",
    "...####...",
];

/// Where it is between its pixels, they are as much as they are near, by a
/// soft curve: its edges then follow its shape, not its steps, at any size.
pub fn smooth(image: &mut Image, symbol: Symbol, x: f64, y: f64, size: f64, colour: Colour) {
    const EDGE: f64 = 0.4;
    let rows: Vec<&[u8]> = symbol.iter().map(|r| r.as_bytes()).collect();
    let (w, h) = (rows.first().map_or(0, |r| r.len()) as i32, rows.len() as i32);
    let on = |i: i32, j: i32| {
        let inside = i >= 0 && j >= 0 && i < w && j < h;
        (inside && rows[j as usize][i as usize] == b'#') as u8 as f64
    };
    // Of the three nearest, by how far from each: a quadratic B-spline.
    let weights = |t: f64| [0.5 * (0.5 - t).powi(2), 0.75 - t * t, 0.5 * (0.5 + t).powi(2)];
    let value = |u: f64, v: f64| {
        let (i, j) = (u.round() as i32, v.round() as i32);
        let (wu, wv) = (weights(u - i as f64), weights(v - j as f64));
        let mut sum = 0.0;
        for (b, wb) in wv.iter().enumerate() {
            for (a, wa) in wu.iter().enumerate() {
                sum += wa * wb * on(i + a as i32 - 1, j + b as i32 - 1);
            }
        }
        sum
    };
    let d = image.density();
    let (left, top) = (((x - size) * d).floor() as i32, ((y - size) * d).floor() as i32);
    let (right, bottom) = (((x + (w as f64 + 1.0) * size) * d).ceil() as i32, ((y + (h as f64 + 1.0) * size) * d).ceil() as i32);
    for py in top..bottom {
        for px in left..right {
            // Sixteen points in each of the screen's pixels.
            let mut n = 0;
            for k in 0..16 {
                let (sx, sy) = ((k % 4) as f64 * 0.25 + 0.125, (k / 4) as f64 * 0.25 + 0.125);
                let u = ((px as f64 + sx) / d - x) / size - 0.5;
                let v = ((py as f64 + sy) / d - y) / size - 0.5;
                n += (value(u, v) > EDGE) as u32;
            }
            if n > 0 {
                image.blend(px, py, colour, n as f32 / 16.0);
            }
        }
    }
}
