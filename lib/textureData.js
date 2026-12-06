// Pictures the shaders read instead of working things out again for every
// pixel. As bytes, red, green, blue and alpha. No GNOME imports.
import {GLYPH_COUNT, GLYPHS} from './matrixGlyphs.js';

// The digital rain characters side by side, 5x7 pixels each: white where there is a
// dot.
export const ATLAS_WIDTH = 5 * GLYPH_COUNT;
export const ATLAS_HEIGHT = 7;

export function glyphData() {
    const rows = [...GLYPHS.matchAll(/if \(n < [\d.]+\) return vec4\(([^)]*)\)/g)]
        .map(match => match[1].split(',').map(Number));
    if (rows.length !== GLYPH_COUNT)
        throw new Error(`found ${rows.length} glyphs, not ${GLYPH_COUNT}`);
    const data = new Uint8Array(ATLAS_WIDTH * ATLAS_HEIGHT * 4);
    rows.forEach((pairs, glyph) => {
        for (let y = 0; y < ATLAS_HEIGHT; y++) {
            for (let x = 0; x < 5; x++) {
                // Two rows of five bits in each number, the top row first.
                const set = (pairs[y >> 1] >> (x + 5 * (y % 2))) & 1;
                data.set([set * 255, set * 255, set * 255, 255],
                    (y * ATLAS_WIDTH + glyph * 5 + x) * 4);
            }
        }
    });
    return data;
}
