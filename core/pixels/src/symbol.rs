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
    for (dy, row) in (0..).zip(symbol) {
        for (dx, _) in (0..).zip(row.bytes()).filter(|(_, c)| *c == b'#') {
            image.fill(x + dx * size, y + dy * size, size, size, colour);
        }
    }
}

pub fn draw(image: &mut Image, symbol: Symbol, x: i32, y: i32, colour: Colour) {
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
