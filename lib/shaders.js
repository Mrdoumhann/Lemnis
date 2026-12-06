// GLSL for the canvas background. No GNOME imports: tests/shaders.js compiles
// every one of these with glslangValidator.
//
// All output is premultiplied alpha. Only constant loop bounds are used.
//
// The animations are drawn by frameCache.js. Besides its code each may ask for
// `textures` (see textures.js; cogl_sampler1 and on) and `table`, a shader that
// works out once what all the pixels of a cell share. The table is then
// cogl_sampler1 and the textures follow it. None of this may change how a
// pattern looks.

import {GLYPH_COUNT} from './matrixGlyphs.js';
import {ATLAS_WIDTH} from './textureData.js';

// Room for every cell there could be; only the ones on screen are worked out.
export const TABLE_SIZE = [1024, 512];
const TABLE = `vec2(${TABLE_SIZE[0]}.0, ${TABLE_SIZE[1]}.0)`;

const COMMON = `
uniform vec2 u_size;
uniform vec2 u_camera;
uniform float u_zoom;
`;

// The plain colour and the grid. With a see-through base only the marks cover
// the wallpaper.
export const GRID = {
    declarations: `${COMMON}
uniform float u_spacing;
uniform float u_pattern;
uniform float u_weight;
uniform vec4 u_base;
uniform vec4 u_mark;
`,
    code: `
vec2 world = cogl_tex_coord_in[0].xy * u_size / u_zoom + u_camera;
vec2 d = mod(world, u_spacing);
d = min(d, u_spacing - d) * u_zoom;
float m = 0.0;
if (u_pattern > 1.5) {
    vec2 major = mod(world, u_spacing * 5.0);
    major = min(major, u_spacing * 5.0 - major) * u_zoom;
    m = max(clamp(0.5 + 0.5 * u_weight - min(d.x, d.y), 0.0, 1.0) * 0.5,
        clamp(0.6 + 0.6 * u_weight - min(major.x, major.y), 0.0, 1.0));
} else if (u_pattern > 0.5) {
    m = clamp(0.5 + 1.3 * u_weight - length(d), 0.0, 1.0);
}
m *= u_mark.a;
float alpha = m + u_base.a * (1.0 - m);
vec3 colour = u_mark.rgb * m + u_base.rgb * u_base.a * (1.0 - m);
cogl_color_out = vec4(colour, alpha) * cogl_color_in.a;
`,
};

// The animations are fixed to the screen: drawn at its resolution, whatever the
// camera does.
const ANIMATED = `
uniform vec2 u_size;
uniform float u_time;
uniform float u_density;
uniform vec4 u_color;
uniform vec4 u_color2;

float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

float noise(vec2 p) {
    vec2 i = floor(p);
    // Not fract(p): at some edges the GPU rounds it differently from floor, and
    // single pixels then jump to the next square's value and blink.
    vec2 f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x),
        mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}

float fbm(vec2 p) {
    return 0.57 * noise(p) + 0.29 * noise(p * 2.03 + 17.0) + 0.14 * noise(p * 4.01 + 43.0);
}

`;

// Contour lines of slowly changing hills; every fifth one is stronger.
const CONTOURS = {
    declarations: `${ANIMATED}
float height(vec2 p) {
    return fbm(p + vec2(noise(p * 0.7 + u_time * 0.06), noise(p * 0.7 + 13.0 - u_time * 0.04)));
}
`,
    code: `
vec2 screen = cogl_tex_coord_in[0].xy * u_size;
float step_ = u_density / 460.0;
vec2 p = screen * u_density / 460.0;
float h = height(p) * 14.0;
vec2 slope = vec2(height(p + vec2(step_, 0.0)) * 14.0 - h,
    height(p + vec2(0.0, step_)) * 14.0 - h);
float pixels = abs(fract(h + 0.5) - 0.5) / max(length(slope), 0.0005);
float major = step(mod(floor(h + 0.5), 5.0), 0.5);
float line = (1.0 - smoothstep(0.4 + 0.5 * major, 1.4 + 0.5 * major, pixels)) *
    mix(0.55, 1.0, major);
float alpha = line * u_color.a;
vec3 colour = mix(u_color2.rgb, u_color.rgb, major);
cogl_color_out = vec4(colour * alpha, alpha) * cogl_color_in.a;
`,
};

// Falling characters: digital rain. The screen is a grid of cells; in each
// column a few "drops" fall, lighting cells that then fade. What a cell shows
// is worked out once, in the table: its light, whether it leads a drop, and its
// character.
const MATRIX_CELL = 'vec2 size = vec2(14.0, 20.0) / sqrt(u_density);';

const MATRIX_TABLE = {
    declarations: ANIMATED,
    code: `
vec2 cell = floor(cogl_tex_coord_in[0].xy * ${TABLE});
${MATRIX_CELL}
float rows = ceil(u_size.y / size.y);

float light = 0.0;
float head = 0.0;
for (int i = 0; i < 2; i++) {
    vec2 seed = vec2(cell.x, float(i) * 37.0 + 5.0);
    float speed = 5.0 + 11.0 * hash(seed);
    float trail = 8.0 + 22.0 * hash(seed + 3.3);
    float cycle = rows + trail + 20.0 * hash(seed + 9.1);
    float front = mod(u_time * speed + cycle * hash(seed + 1.7), cycle);
    float behind = front - cell.y;
    if (behind >= 0.0 && behind < trail) {
        float fade = 1.0 - behind / trail;
        light = max(light, pow(fade, 1.35) * (i == 0 ? 1.0 : 0.7));
        head = max(head, 1.0 - step(1.0, behind));
    }
}

// Each cell changes its character now and then, the leading one often.
float rate = head > 0.5 ? 9.0 : 0.15 + 1.6 * pow(hash(cell + 21.0), 3.0);
float turn = floor(u_time * rate + 10.0 * hash(cell + 4.4));
float n = floor(hash(cell + vec2(turn * 0.37, turn * 0.91)) * ${GLYPH_COUNT}.0);
cogl_color_out = vec4(light, head, n / 255.0, 1.0);
`,
    cells(width, height, density) {
        const scale = Math.sqrt(density);
        return [Math.ceil(width * scale / 14) + 1, Math.ceil(height * scale / 20) + 1];
    },
};

const MATRIX = {
    table: MATRIX_TABLE,
    textures: ['glyphs'],
    declarations: `${ANIMATED}
uniform float u_shade;
`,
    code: `
vec2 screen = cogl_tex_coord_in[0].xy * u_size;
${MATRIX_CELL}
vec2 cell = floor(screen / size);
vec2 inside = screen / size - cell;
vec4 state = texture2D(cogl_sampler1, (cell + 0.5) / ${TABLE});
float light = state.r;
float head = state.g;
float n = floor(state.b * 255.0 + 0.5);

// A margin around the 5x7 dots, mirrored as in the film.
vec2 at = (inside - vec2(0.12, 0.08)) / vec2(0.76, 0.84) * vec2(5.0, 7.0);
float ink = 0.0;
float glow = 0.0;
if (light > 0.0 && at.x >= 0.0 && at.x < 5.0 && at.y >= 0.0 && at.y < 7.0) {
    vec2 point = floor(at);
    vec2 within = abs(at - point - 0.5);
    ink = texture2D(cogl_sampler2, vec2((n * 5.0 + 4.5 - point.x) / ${ATLAS_WIDTH}.0,
        (point.y + 0.5) / 7.0)).r *
        (1.0 - smoothstep(0.38, 0.62, max(within.x, within.y)));
}
if (head > 0.5)
    glow = 0.22 * (1.0 - smoothstep(0.0, 0.48, length(inside - 0.5)));

float strength = clamp(max(ink * mix(light, 1.0, head), glow), 0.0, 1.0) * u_color.a;
vec3 tint = mix(u_color.rgb, u_color2.rgb, head);
float shade = u_shade;
float alpha = strength + shade * (1.0 - strength);
cogl_color_out = vec4(tint * strength, alpha) * cogl_color_in.a;
`,
};

// The abstract wallpapers below take four colours and cover the screen. They
// blend with the plain background colour (or the wallpaper) themselves, and are
// drawn under the grid.
const ART = `${ANIMATED}
uniform vec4 u_color3;
uniform vec4 u_color4;
uniform vec4 u_base;

vec4 over(vec3 colour, float opacity, vec2 screen) {
    // A little noise hides banding in the smooth gradients: by the pixel
    // itself, so that it is the same however the screen is cut up to draw.
    colour += (hash(floor(gl_FragCoord.xy)) - 0.5) / 160.0;
    float alpha = opacity + u_base.a * (1.0 - opacity);
    vec3 mixed = colour * opacity + u_base.rgb * u_base.a * (1.0 - opacity);
    return vec4(mixed, alpha);
}
`;

// Broad folds of colour flowing diagonally, each casting a soft shadow.
const SILK = {
    declarations: `${ART}
float fold(float x, float i, float t) {
    return 0.17 * sin(x * (1.3 + 0.23 * i) + t * (0.11 + 0.017 * i) + i * 2.1) +
        0.08 * sin(x * (2.7 - 0.21 * i) - t * (0.083 + 0.011 * i) + i * 4.7);
}
`,
    code: `
vec2 screen = cogl_tex_coord_in[0].xy * u_size;
vec2 p = (screen - 0.5 * u_size) / u_size.y;
// Turned, so the folds run from corner to corner.
p = mat2(0.86, 0.51, -0.51, 0.86) * p * (0.55 + 0.45 * u_density);
vec3 colour = mix(u_color.rgb, u_color2.rgb, smoothstep(-0.9, 0.5, p.y + 0.35 * p.x));
for (int k = 0; k < 6; k++) {
    float i = float(k);
    float edge = -0.52 + 0.21 * i + fold(p.x, i, u_time);
    float d = p.y - edge;
    vec3 near = k == 0 ? u_color2.rgb : k == 1 ? u_color3.rgb : k == 2 ? u_color4.rgb :
        k == 3 ? u_color3.rgb : k == 4 ? u_color2.rgb : u_color.rgb;
    vec3 deep = k == 0 ? u_color.rgb : k == 1 ? u_color2.rgb : k == 2 ? u_color3.rgb :
        k == 3 ? u_color2.rgb : k == 4 ? u_color.rgb : u_color.rgb * 0.55;
    // Shadow above the edge, then the fold itself, brightest along its rim.
    colour *= 1.0 - 0.3 * exp(-max(-d, 0.0) * 16.0) * step(d, 0.0);
    float shift = 0.5 + 0.5 * sin(p.x * 1.7 + i * 1.9 + u_time * 0.07);
    vec3 body = mix(near, deep, smoothstep(0.0, 0.3 + 0.1 * shift, d));
    body += 0.16 * exp(-abs(d) * 38.0) * (0.4 + 0.6 * shift);
    colour = mix(colour, body, smoothstep(-0.0025, 0.0025, d));
}
cogl_color_out = over(clamp(colour, 0.0, 1.0), u_color.a, screen) * cogl_color_in.a;
`,
};

// Layered waves of coloured glass with bright edges.
const WAVES = {
    declarations: ART,
    code: `
vec2 screen = cogl_tex_coord_in[0].xy * u_size;
vec2 p = vec2((screen.x - 0.5 * u_size.x) / u_size.y, screen.y / u_size.y);
float x = p.x * (0.55 + 0.45 * u_density);
vec3 colour = mix(u_color.rgb, u_color2.rgb, smoothstep(0.0, 1.0, p.y + 0.15 * p.x));
for (int k = 0; k < 5; k++) {
    float i = float(k);
    float crest = 0.32 + 0.13 * i +
        (0.15 - 0.012 * i) * sin(x * (1.5 + 0.19 * i) + u_time * (0.13 + 0.021 * i) + i * 1.7) +
        0.055 * sin(x * (3.3 - 0.27 * i) - u_time * (0.17 - 0.013 * i) + i * 3.9);
    float d = p.y - crest;
    float inside = smoothstep(-0.002, 0.002, d);
    vec3 glass = mod(i, 2.0) < 0.5 ? u_color3.rgb : u_color2.rgb;
    // Dense under the edge, clearing further down.
    float body = inside * (0.16 + 0.5 * exp(-max(d, 0.0) * 6.5));
    colour = mix(colour, glass, body);
    float rim = exp(-abs(d) * 230.0) * 0.55 + inside * exp(-max(d, 0.0) * 34.0) * 0.22;
    colour += (u_color4.rgb - colour) * rim *
        (0.55 + 0.45 * sin(x * 2.1 + i * 2.6 + u_time * 0.09));
}
cogl_color_out = over(clamp(colour, 0.0, 1.0), u_color.a, screen) * cogl_color_in.a;
`,
};

// Soft clouds of colour drifting into each other.
const CLOUDS = {
    declarations: `${ART}
vec2 wander(float i, float t, float aspect) {
    return vec2(aspect * (0.5 + 0.42 * sin(t * (0.071 + 0.013 * i) + i * 2.4)),
        0.5 + 0.42 * cos(t * (0.059 + 0.017 * i) + i * 1.3));
}
`,
    code: `
vec2 screen = cogl_tex_coord_in[0].xy * u_size;
float aspect = u_size.x / u_size.y;
vec2 p = screen / u_size.y;
p += 0.16 * vec2(sin(p.y * 3.1 + u_time * 0.11), sin(p.x * 2.7 - u_time * 0.09));
p += 0.09 * (vec2(noise(p * 2.2 + u_time * 0.05), noise(p * 2.2 + 19.0 - u_time * 0.04)) - 0.5);
vec3 colour = vec3(0.0);
float total = 0.0;
for (int k = 0; k < 6; k++) {
    float i = float(k);
    vec3 c = mod(i, 4.0) < 0.5 ? u_color.rgb : mod(i, 4.0) < 1.5 ? u_color2.rgb :
        mod(i, 4.0) < 2.5 ? u_color3.rgb : u_color4.rgb;
    vec2 to = p - wander(i, u_time, aspect);
    float weight = exp(-dot(to, to) * 9.0 * u_density) + 0.00001;
    colour += c * weight;
    total += weight;
}
cogl_color_out = over(colour / total, u_color.a, screen) * cogl_color_in.a;
`,
};

// A still water of glowing dots, seen from low over it. Drops fall now and
// then, and the dots rise and sink with the rings they send out.
const RIPPLE_COMMON = `const float TAU = 6.2831853;
const float TALL = 0.2;  // no dot rises or sinks further than this
const float PERIOD = 6.0; // seconds between two drops at one spot
const int DROPS = 4;
const int ROWS = 22;
// The table's middle column is the dot straight ahead.
const float MIDDLE = ${TABLE_SIZE[0] / 2}.0;

float spacing() {
    return 0.09 / sqrt(u_density);
}

// Where drop k fell last, and how long ago.
vec3 drop(int k, float t) {
    float shift = float(k) * PERIOD / float(DROPS);
    float round_ = floor((t + shift) / PERIOD);
    float age = t + shift - round_ * PERIOD;
    vec2 seed = vec2(round_, float(k) * 7.3);
    // Somewhere in sight: the farther, the wider the view there.
    float z = -1.4 - hash(seed + 3.1) * 2.2;
    float x = (hash(seed) - 0.5) * 0.8 * u_size.x / u_size.y * -z / 1.3;
    return vec3(x, z, age);
}

// How high the water stands: a slow swell, and the rings each drop sends out.
// Worked out only where there are dots, never per pixel of empty plain.
float heightAt(vec2 p, float t) {
    float h = 0.025 * sin(p.x * 1.7 + t * 0.5) * sin(p.y * 1.3 - t * 0.37);
    for (int k = 0; k < DROPS; k++) {
        vec3 d = drop(k, t);
        float r = length(p - d.xy);
        float front = r - 0.55 * d.z;
        // A short train of waves, falling off with time and distance. It
        // grows in over half a second and is gone before the drop falls again.
        float train = exp(-front * front * 2.5) * exp(-d.z * 0.35) / (1.0 + r * 0.8) *
            smoothstep(0.0, 0.5, d.z) * (1.0 - smoothstep(PERIOD - 1.5, PERIOD, d.z));
        // The splash: rising softly where the drop lands, highest after
        // RISE seconds, then settling.
        const float RISE = 0.4;
        float swell = d.z / RISE * exp(1.0 - d.z / RISE);
        float splash = exp(-r * r * 60.0) * swell * cos(max(d.z - RISE, 0.0) * 6.0);
        h += 0.12 * train * sin(front * 9.0) + 0.06 * splash;
    }
    // Never past TALL, which the rows to look at are worked out from.
    return clamp(h, -0.95 * TALL, 0.95 * TALL);
}
`;

// Each dot's height, worked out once for each moment instead of for each pixel
// that looks at it: column (with the middle one straight ahead), row from the
// front.
const RIPPLE_TABLE = {
    declarations: `${ANIMATED}${RIPPLE_COMMON}`,
    code: `
vec2 cell = floor(cogl_tex_coord_in[0].xy * ${TABLE});
vec2 ground = vec2(cell.x - MIDDLE, -cell.y) * spacing();
// In two bytes, from -TALL to TALL.
float v = clamp(heightAt(ground, u_time) / TALL * 0.5 + 0.5, 0.0, 1.0) * 255.0;
cogl_color_out = vec4(floor(v) / 255.0, fract(v), 0.0, 1.0);
`,
    cells() {
        return TABLE_SIZE;
    },
};

// Low over the water, looking a little down at it.
const RIPPLE_CAMERA = `
const float FOCAL = 1.3;
const vec3 EYE = vec3(0.0, 1.0, 0.0);

// Where the dot at a spot is on the screen and how big it looks (xyz), and
// how far it is in front of the eye (w).
vec4 project(vec3 spot) {
    vec3 forward = normalize(vec3(0.0, -0.55, -1.0));
    vec3 up = cross(vec3(1.0, 0.0, 0.0), forward);
    vec3 v = spot - EYE;
    float depth = dot(v, forward);
    return vec4(vec2(v.x, dot(v, up)) * FOCAL / depth, 0.0085 * FOCAL / depth, depth);
}
`;

// The light of a dot this far in front of the eye (depth) and this raised
// (lift, 0 to 1): raised dots catch more light and lean to the last colour;
// far ones fade.
const RIPPLE_LIGHT_OF = `
vec3 dotLight(float depth, float lift) {
    float fade = exp(-max(depth - 3.0, 0.0) * 0.35);
    vec3 glow = mix(u_color3.rgb, u_color4.rgb, lift);
    float bright = 0.45 + 3.2 * lift * lift * lift;
    return glow * fade * bright;
}
`;

// Each dot, where it shows and how high it stands, in floats: worked out once
// for each moment instead of for each pixel near it.
const RIPPLE_DOTS = {
    float: true,
    declarations: `${ANIMATED}${RIPPLE_COMMON}${RIPPLE_CAMERA}`,
    code: `
vec2 cell = floor(cogl_tex_coord_in[0].xy * ${TABLE});
vec2 ground = vec2(cell.x - MIDDLE, -cell.y) * spacing();
float lifted = heightAt(ground, u_time);
vec4 seen = project(vec3(ground.x, lifted, ground.y));
cogl_color_out = vec4(seen.xyz, clamp(lifted / (2.0 * TALL) + 0.5, 0.0, 1.0));
`,
    cells() {
        return TABLE_SIZE;
    },
};

// How much light each dot gives, in floats: its colour, as far off and as
// raised as it is. Worked out once for each moment from RIPPLE_DOTS, instead of
// for each pixel near the dot.
const RIPPLE_LIGHT = {
    float: true,
    table: RIPPLE_DOTS,
    declarations: `${ART}${RIPPLE_COMMON}${RIPPLE_CAMERA}${RIPPLE_LIGHT_OF}`,
    code: `
vec4 dot = texture2D(cogl_sampler1, cogl_tex_coord_in[0].xy);
cogl_color_out = vec4(dotLight(0.0085 * FOCAL / dot.z, dot.w), 1.0);
`,
    cells() {
        return TABLE_SIZE;
    },
};

// With dots, the tables are RIPPLE_LIGHT and RIPPLE_DOTS; without,
// RIPPLE_TABLE.
function rippleCode(dots) {
    const fromTable = dots ? `
            vec2 cellAt = (at + 0.5) / ${TABLE};
            seen = texture2D(cogl_sampler2, cellAt).xyz;
            light = texture2D(cogl_sampler1, cellAt).rgb;` : `
            vec4 h = texture2D(cogl_sampler1, (at + 0.5) / ${TABLE});
            lifted = ((h.r + h.g / 255.0) * 2.0 - 1.0) * TALL;`;
    const projected = `
            vec4 p = project(vec3(column * spacing, lifted, z));
            seen = p.xyz;
            light = dotLight(p.w, clamp(lifted / (2.0 * TALL) + 0.5, 0.0, 1.0));`;
    return `
vec2 screen = cogl_tex_coord_in[0].xy * u_size;
vec2 uv = (screen - 0.5 * u_size) / u_size.y;
uv.y = -uv.y;
vec3 colour = u_color.rgb * 0.35;
vec3 forward = normalize(vec3(0.0, -0.55, -1.0));
vec3 up = cross(vec3(1.0, 0.0, 0.0), forward);
vec3 ray = normalize(forward * FOCAL + vec3(uv.x, 0.0, 0.0) + up * uv.y);
float spacing = spacing();
float pixel = 1.0 / u_size.y;
if (ray.y < -0.005) {
    // Only rows whose dots can stand in front of this pixel: those the ray
    // passes over between the highest and the lowest the water goes.
    float nearZ = EYE.z + ray.z * (EYE.y - TALL - 0.02) / -ray.y;
    float farZ = EYE.z + ray.z * (EYE.y + TALL + 0.02) / -ray.y;
    float first = ceil(-nearZ / spacing);
    float last = floor(-farZ / spacing);
    // The same for every row: worked out once.
    float across = ray.x / ray.z;
    float perSpacing = 1.0 / spacing;
    for (int i = 0; i < ROWS; i++) {
        float row = first + float(i);
        if (row > last)
            break;
        float z = -row * spacing;
        // The column under the ray at this row.
        float x = EYE.x + across * (z - EYE.z);
        float column = floor(x * perSpacing + 0.5);
        vec2 at = vec2(column + MIDDLE, row);
        vec3 seen, light;
        // Past the table's edges the water is still.
        if (at.x >= 0.0 && at.x < ${TABLE_SIZE[0]}.0 && at.y < ${TABLE_SIZE[1]}.0) {
            float lifted = 0.0;${fromTable}${dots ? '' : projected}
        } else {
            float lifted = 0.0;${projected}
        }
        // Where the dot is on the screen, and how big.
        float size = seen.z;
        float d = length(uv - seen.xy);
        // Too far for its core and its glow to add even half a step of colour
        // over all the rows (glow 0.22, brightness at most 3.65, 22 rows).
        if (d > max(20.5 * size, size + pixel))
            continue;
        float core = smoothstep(size + pixel, max(size - pixel, 0.0), d);
        // Far dots smaller than a pixel: dimmer, not flickering.
        core *= min(1.0, size / pixel);
        colour += light * (core + 0.22 * exp(-d / (size * 1.8)) * (1.0 - core));
    }
}
cogl_color_out = over(clamp(colour, 0.0, 1.0), u_color.a, screen) * cogl_color_in.a;
`;
}

// Where float pictures cannot be drawn to: the heights only, in two bytes.
const RIPPLE_BYTES = {
    table: RIPPLE_TABLE,
    declarations: `${ART}${RIPPLE_COMMON}${RIPPLE_CAMERA}${RIPPLE_LIGHT_OF}`,
    code: rippleCode(false),
};

const RIPPLE = {
    table: RIPPLE_LIGHT,
    fallback: RIPPLE_BYTES,
    declarations: `${ART}${RIPPLE_COMMON}${RIPPLE_CAMERA}${RIPPLE_LIGHT_OF}`,
    code: rippleCode(true),
};

// Many thin closed lines around one shape, each a little turned and swollen
// from the next, so together they read as a twisting body of wire.
const RING_COUNT = 28;
// The screen in squares of this many pixels: the table says for each which
// lines can show in it.
const RING_TILE = 16;
// For each line: the sines of its lobes' turns and how far it drifts
// sideways, then their cosines and the other half of the drift.
const RINGS_COMMON = `${ART}
uniform vec4 u_rings[${2 * RING_COUNT}];

// Where a point of the screen is, around the middle of the shape.
float ringScale() {
    return 0.6 + 0.4 * u_density;
}

vec2 ringPoint(vec2 screen) {
    return (screen - vec2(0.52, 0.5) * u_size) / u_size.y / ringScale();
}

// sin and cos of 2, 3 and 5 times the angle whose cos and sin are c and s, by
// the sums of angles instead of atan and six more.
void lobes(float c, float s, out vec3 s1, out vec3 c1) {
    float c2 = c * c - s * s, s2 = 2.0 * s * c;
    float c3 = c2 * c - s2 * s, s3 = s2 * c + c2 * s;
    float c5 = c3 * c2 - s3 * s2, s5 = s3 * c2 + c3 * s2;
    s1 = vec3(s2, s3, s5);
    c1 = vec3(c2, c3, c5);
}

// How far from its middle line k is, at the angle of those lobes.
float ringEdge(int k, vec3 s1, vec3 c1) {
    float f = float(k) / ${RING_COUNT - 1}.0;
    vec4 sines = u_rings[2 * k];
    vec4 cosines = u_rings[2 * k + 1];
    // sin(n a + phase), from the sums above.
    vec3 wave = s1 * cosines.xyz + c1 * sines.xyz;
    return (0.07 + 0.36 * f) * (1.0 + 0.32 * wave.x + 0.16 * wave.y + 0.07 * wave.z);
}
`;

// The same for every pixel: only the time changes them.
function ringUniforms(t) {
        const values = [];
        const last = RING_COUNT - 1;
        for (let k = 0; k < RING_COUNT; k++) {
            const f = k / last;
            // The turns of the lines go up by the same step from one to the next.
            const phase = [0.11 * t + 0.8 * 2.2 * k / last, -0.07 * t - 1.1 * 2.2 * k / last,
                0.05 * t + 0.5 * 2.2 * k / last];
            // Each line drifts sideways, as rings of a stretched spring.
            const shift = [0.09 * Math.sin(t * 0.05 + 3.0 * k / last) * f,
                0.07 * Math.cos(-t * 0.04 + 2.3 * k / last) * f];
            values.push(...phase.map(Math.sin), shift[0], ...phase.map(Math.cos), shift[1]);
        }
        return [['u_rings', values, 2 * RING_COUNT]];
}

// For each square of the screen, the first and the last line that can show
// in it; the others are more than a line's width away from all of it. A line
// is no further from its middle than its edge at the square's own angle, give
// or take how fast the lobes can turn it over the angles the square spans.
const RINGS_TABLE = {
    declarations: RINGS_COMMON,
    uniforms: ringUniforms,
    code: `
vec2 cell = floor(cogl_tex_coord_in[0].xy * ${TABLE});
// A pixel more each side, in case a pixel at the edge takes this square.
vec2 low = ringPoint(cell * ${RING_TILE}.0 - 1.0);
vec2 high = ringPoint(cell * ${RING_TILE}.0 + ${RING_TILE + 1}.0);
float pixel = 1.0 / (u_size.y * ringScale());
// Where a line shows at all, and a little over.
float width = 1.6 * pixel + 0.0008 + pixel;
vec2 middle = 0.5 * (low + high);
float r = length(middle);
// Over the square, the angle is within span of the one at its middle; with
// the middle of the shape in it or near, it may be any.
bool anyAngle = r < 1e-6;
vec2 u = anyAngle ? vec2(1.0, 0.0) : middle / r;
float span = 0.0;
for (int i = 0; i < 4; i++) {
    vec2 q = vec2(i == 0 || i == 3 ? low.x : high.x, i < 2 ? low.y : high.y);
    float along = dot(u, q);
    if (along <= 0.0)
        anyAngle = true;
    span = max(span, abs(atan(u.x * q.y - u.y * q.x, along)));
}
vec3 s1, c1;
lobes(u.x, u.y, s1, c1);
float first = 255.0;
float last = -1.0;
for (int k = 0; k < ${RING_COUNT}; k++) {
    float base = 0.07 + 0.36 * float(k) / ${RING_COUNT - 1}.0;
    // The lobes move the edge by at most 0.55 of it, and at most 1.47 of it
    // for each unit of angle.
    float turn = anyAngle ? 0.55 * base : min(1.47 * base * span, 0.55 * base);
    float edge = anyAngle ? base : ringEdge(k, s1, c1);
    vec2 centre = vec2(u_rings[2 * k].w, u_rings[2 * k + 1].w);
    // The nearest and the furthest the square is from the line's middle.
    float near = length(max(max(low - centre, centre - high), 0.0));
    float far = length(max(abs(low - centre), abs(high - centre)));
    if (far < edge - turn - width || near > edge + turn + width)
        continue;
    first = min(first, float(k));
    last = float(k);
}
if (last < 0.0) {
    first = 1.0;
    last = 0.0;
}
cogl_color_out = vec4(first / 255.0, last / 255.0, 0.0, 1.0);
`,
    cells(width, height) {
        return [Math.ceil(width / RING_TILE), Math.ceil(height / RING_TILE)];
    },
};

const RINGS = {
    table: RINGS_TABLE,
    declarations: RINGS_COMMON,
    uniforms: ringUniforms,
    code: `
vec2 screen = cogl_tex_coord_in[0].xy * u_size;
vec2 p = ringPoint(screen);
// A faint ground with a soft light in the middle.
vec3 colour = mix(u_color.rgb, u_color2.rgb * 0.55, exp(-dot(p, p) * 2.5));
float r = length(p);
float pixel = 1.0 / (u_size.y * ringScale());
float light = 0.0;
// No line reaches past 0.78 from the middle: 0.43 swollen by at most 55%,
// moved by at most 0.115.
if (r < 0.8) {
    // The lobes of the shape, from the angle.
    vec2 u = r > 1e-6 ? p / r : vec2(1.0, 0.0);
    vec3 s1, c1;
    lobes(u.x, u.y, s1, c1);
    // Only the lines that can show in this square of the screen.
    vec4 range = texture2D(cogl_sampler1,
        (floor(screen / ${RING_TILE}.0) + 0.5) / ${TABLE});
    float first = floor(range.r * 255.0 + 0.5);
    float last = floor(range.g * 255.0 + 0.5);
    for (int k = 0; k < ${RING_COUNT}; k++) {
        if (float(k) < first)
            continue;
        if (float(k) > last)
            break;
        float f = float(k) / ${RING_COUNT - 1}.0;
        float edge = ringEdge(k, s1, c1);
        float d = abs(length(p - vec2(u_rings[2 * k].w, u_rings[2 * k + 1].w)) - edge);
        float line = smoothstep(1.6 * pixel, 0.3 * pixel, d - 0.0008);
        light = max(light, line * (0.45 + 0.55 * f));
    }
}
float across = clamp(0.5 + 0.9 * p.x - 0.3 * p.y, 0.0, 1.0);
vec3 wire = mix(u_color3.rgb, u_color4.rgb, across);
colour = mix(colour, wire, light);
cogl_color_out = over(clamp(colour, 0.0, 1.0), u_color.a, screen) * cogl_color_in.a;
`,
};

// Ridges of a range of hills drawn as thin lines of light, row behind row,
// seen from low down; the land rolls slowly towards the viewer. Where a ridge
// is depends only on its row and the screen column, so the table works that
// out once a frame: one cell for each column of each row, the height in two
// bytes, and how much the row shows.
const RIDGE_ROWS = 32;
const RIDGE_COMMON = `
const float GAP = 0.18;
// The eye: up above the land, turned a little to one side, so that the land
// comes past at a slant. Its picture is shifted up rather than tilted, so the
// horizon stays level and upright things stay upright.
const float EYE_HEIGHT = 1.9;
const float YAW = 0.2;
const float LENS = 0.9;
const float HORIZON = 0.28;
// The nearest row, before it comes in.
const float NEAR = 1.0;

// For the screen at x (from its middle, in screen heights): how much deeper a
// row is there than straight ahead. A row is a straight line across the land;
// turned, its far end goes back into the distance.
float slant(float x) {
    // On a screen wide enough to see the row's far end, past it the row is
    // only far away.
    return 1.0 / max(cos(YAW) - x / LENS * sin(YAW), 0.02);
}

// Table lines for each row: as many as it takes to hold every column.
float linesPerRow() {
    return ceil(u_size.x / ${TABLE_SIZE[0]}.0);
}

// How far the row is, and how much of it shows: far rows fade into the dark,
// and rows come in and leave softly.
vec2 ridgeRow(float row) {
    float offset = fract(u_time * 0.05 / GAP) * GAP;
    float z = NEAR + row * GAP - offset;
    float seen = exp(-(z - NEAR) * 0.3) * smoothstep(NEAR, NEAR + 0.3, z) *
        smoothstep(0.0, 1.0, ${RIDGE_ROWS - 1}.0 * GAP + NEAR - z);
    return vec2(z, seen);
}
`;

// Each cell of a row and column: where that row's ridge is on the screen.
function ridgeCells(width) {
    return [TABLE_SIZE[0], RIDGE_ROWS * Math.ceil(width / TABLE_SIZE[0])];
}

const RIDGE_HEIGHTS = {
    declarations: `${ANIMATED}${RIDGE_COMMON}
// Built from noise, not from waves: a wave's crest through the eye would
// line every row up at one column of the screen.
float hills(float x, float z, float t) {
    // Slow from row to row, so that neighbouring ridges look alike.
    vec2 p = vec2((x + t * 0.01) * 0.8, z * 0.4);
    float broad = noise(p * 0.55);
    float h = 0.15 + 0.7 * broad * broad;
    h += 0.28 * noise(p * 1.3 + vec2(7.1, 2.3));
    h += 0.07 * noise(p * 3.1 + vec2(1.7, 9.4));
    // Now and then a sharp peak, along the crest of another noise.
    float crest = 1.0 - abs(2.0 * noise(p * 0.8 + vec2(11.3, 4.1)) - 1.0);
    float c2 = crest * crest;
    h += 0.45 * c2 * c2 * c2;
    return h;
}
`,
    code: `
vec2 cell = floor(cogl_tex_coord_in[0].xy * ${TABLE});
float lines = linesPerRow();
// Half a line more, so that 30 / 3 does not come out as 9.9999.
float row = floor((cell.y + 0.5) / lines);
float column = cell.x + ${TABLE_SIZE[0]}.0 * (cell.y - row * lines);
float z = ridgeRow(row).x;
float scroll = u_time * 0.05;
float world = z + floor(scroll / GAP) * GAP + fract(scroll / GAP) * GAP;
float x = (column + 0.5 - 0.5 * u_size.x) / u_size.y;
float height = 1.0 / (0.7 + 0.3 * u_density);
// Where on the land this column of the screen meets the row, and how far
// away that is.
float depth = z * slant(x);
float along = depth * (sin(YAW) + x / LENS * cos(YAW));
float y = HORIZON + (hills(along * 0.81, world, u_time) * height - EYE_HEIGHT) * LENS / depth;
// In two bytes: from -2 to 2.
float v = clamp((y + 2.0) / 4.0, 0.0, 1.0) * 255.0;
cogl_color_out = vec4(floor(v) / 255.0, fract(v), 0.0, 1.0);
`,
    cells: ridgeCells,
};

// Where a ridge is, from the table: two bytes, from -2 to 2.
const RIDGE_READ = `
float ridgeAt(vec4 cell) {
    return (cell.r + cell.g / 255.0) * 4.0 - 2.0;
}
`;

// Each ridge again, and beside it, rounded up, the highest ridge from the
// front row to it: rows whose ridges are all well below a pixel need not be
// looked at. And, rounded down, how low a pixel must be to be more than 0.05
// under the ridge from this column to the next, however steep it is there.
const RIDGES_BEFORE = {
    table: RIDGE_HEIGHTS,
    declarations: `${ANIMATED}${RIDGE_COMMON}${RIDGE_READ}`,
    code: `
vec2 cell = floor(cogl_tex_coord_in[0].xy * ${TABLE});
float lines = linesPerRow();
float row = floor((cell.y + 0.5) / lines);
// The same column in the first row; the others are a row of lines further down.
vec2 first = vec2(cell.x, cell.y - row * lines) + 0.5;
vec4 own = texture2D(cogl_sampler1, (first + vec2(0.0, row * lines)) / ${TABLE});
float before = -2.0;
for (int k = 0; k < ${RIDGE_ROWS}; k++) {
    if (float(k) > row)
        break;
    before = max(before, ridgeAt(texture2D(cogl_sampler1,
        (first + vec2(0.0, float(k) * lines)) / ${TABLE})));
}
// The next column, as the screen takes it: the last has none after it.
float column = cell.x + ${TABLE_SIZE[0]}.0 * (cell.y - row * lines);
float right = min(column + 1.0, u_size.x - 1.0);
vec2 next = vec2(mod(right, ${TABLE_SIZE[0]}.0), floor(right / ${TABLE_SIZE[0]}.0) + row * lines) + 0.5;
float y0 = ridgeAt(own);
float y1 = ridgeAt(texture2D(cogl_sampler1, next / ${TABLE}));
float slope = (y1 - y0) * u_size.y;
float under = min(y0, y1) - 0.05 * sqrt(1.0 + slope * slope);
cogl_color_out = vec4(own.r, own.g,
    ceil(clamp((before + 2.0) / 4.0, 0.0, 1.0) * 255.0) / 255.0,
    floor(clamp((under + 2.0) / 4.0, 0.0, 1.0) * 255.0) / 255.0);
`,
    cells: ridgeCells,
};

// Each ridge again, with the highest ridge from it back, rounded up: above
// that nothing further back shows. And the lowest of those depths from it
// back: below that every row left hides half of what is behind it and adds
// nothing else, which comes to the dark itself.
const RIDGES_TABLE = {
    table: RIDGES_BEFORE,
    declarations: `${ANIMATED}${RIDGE_COMMON}${RIDGE_READ}`,
    code: `
vec2 cell = floor(cogl_tex_coord_in[0].xy * ${TABLE});
float lines = linesPerRow();
float row = floor((cell.y + 0.5) / lines);
vec2 first = vec2(cell.x, cell.y - row * lines) + 0.5;
vec4 own = texture2D(cogl_sampler1, (first + vec2(0.0, row * lines)) / ${TABLE});
float highest = -2.0;
float lowest = 1.0;
for (int k = ${RIDGE_ROWS - 1}; k >= 0; k--) {
    if (float(k) < row)
        break;
    vec4 h = texture2D(cogl_sampler1, (first + vec2(0.0, float(k) * lines)) / ${TABLE});
    highest = max(highest, ridgeAt(h));
    lowest = min(lowest, h.a);
}
cogl_color_out = vec4(own.r, own.g,
    ceil(clamp((highest + 2.0) / 4.0, 0.0, 1.0) * 255.0) / 255.0, lowest);
`,
    cells: ridgeCells,
};

const RIDGES = {
    table: RIDGES_TABLE,
    declarations: `${ART}${RIDGE_COMMON}${RIDGE_READ}`,
    code: `
vec2 screen = cogl_tex_coord_in[0].xy * u_size;
vec2 uv = (screen - 0.5 * u_size) / u_size.y;
uv.y = -uv.y;
vec3 dark = u_color.rgb * 0.4;
float pixel = 1.0 / u_size.y;
float across = clamp(uv.x / (u_size.x / u_size.y) + 0.5, 0.0, 1.0);
vec3 hue = across < 0.5 ? mix(u_color2.rgb, u_color3.rgb, across * 2.0) :
    mix(u_color3.rgb, u_color4.rgb, across * 2.0 - 1.0);
float height = 1.0 / (0.7 + 0.3 * u_density);
float lines = linesPerRow();
// With the screen scaled up, between the two columns worked out.
// A little over, so that a centre landing just short does not fall to the
// column before (or off the screen).
float column = screen.x - 0.5;
float left = clamp(floor(column + 0.001), 0.0, u_size.x - 1.0);
float between = clamp(column - left, 0.0, 1.0);
float right = min(left + 1.0, u_size.x - 1.0);
// Where the two columns are in the table, before the row is added.
vec2 a = (vec2(mod(left, ${TABLE_SIZE[0]}.0), floor(left / ${TABLE_SIZE[0]}.0)) + 0.5) / ${TABLE};
vec2 b = (vec2(mod(right, ${TABLE_SIZE[0]}.0), floor(right / ${TABLE_SIZE[0]}.0)) + 0.5) / ${TABLE};
vec2 down = vec2(0.0, lines / ${TABLE_SIZE[1]}.0);
// The rows are GAP apart, all moved forward by the same amount.
float z0 = ridgeRow(0.0).x;
vec3 colour = vec3(0.0);
float through = 1.0;
// Well above every ridge: only the dark, as the rows below would find.
float top = texture2D(cogl_sampler1, a).b * 4.0 - 2.0;
if (between > 0.001)
    top = max(top, texture2D(cogl_sampler1, b).b * 4.0 - 2.0);
if (uv.y <= top + 0.05) {
    // The first row whose ridges, from the front to it, come near the pixel: the
    // highest of them only grows going back, so it is found by halving.
    float start = 0.0;
    float span = ${RIDGE_ROWS / 2}.0;
    for (int i = 0; i < 6; i++) {
        float probe = start + span - 1.0;
        if (probe < ${RIDGE_ROWS}.0) {
            float high = texture2D(cogl_sampler2, a + down * probe).b * 4.0 - 2.0;
            if (between > 0.001)
                high = max(high, texture2D(cogl_sampler2, b + down * probe).b * 4.0 - 2.0);
            if (uv.y > high + 0.05)
                start += span;
        }
        span = floor(span / 2.0 + 0.5);
        if (span < 1.0)
            break;
    }
    // From that row back. Nearer land hides what is behind it: once hardly
    // anything gets through, the rows further back cannot change the pixel.
    // How much a row shows: less the further back, and soft at both ends.
    float deeper = slant(uv.x);
    float fadeStep = exp(-0.3 * GAP * deeper);
    float fade = exp(-((z0 + start * GAP) * deeper - NEAR) * 0.3);
    for (int j = 0; j < ${RIDGE_ROWS}; j++) {
        float k = start + float(j);
        if (k > ${RIDGE_ROWS - 1}.0)
            break;
        float z = z0 + k * GAP;
        float seen = fade * smoothstep(NEAR, NEAR + 0.3, z) *
            smoothstep(0.0, 1.0, ${RIDGE_ROWS - 1}.0 * GAP + NEAR - z);
        fade *= fadeStep;
        vec2 shift = down * k;
        // This column and the next: both at once, for the slope, and for pixels
        // between the two when the screen is scaled up.
        vec4 here = texture2D(cogl_sampler1, a + shift);
        vec4 next = texture2D(cogl_sampler1, b + shift);
        // Well above every ridge from here back: nothing more to see.
        float highest = here.b * 4.0 - 2.0;
        if (between > 0.001)
            highest = max(highest, next.b * 4.0 - 2.0);
        if (uv.y > highest + 0.05)
            break;
        // Well under every ridge from here back: each hides half of what is behind
        // it, and the halves add up to the dark below.
        if (uv.y < here.a * 4.0 - 2.0)
            break;
        float y0 = ridgeAt(here);
        float y1 = ridgeAt(next);
        float y = mix(y0, y1, between);
        // A steep line is as thick as a flat one.
        float slope = (y1 - y0) * u_size.y;
        float d = (uv.y - y) / sqrt(1.0 + slope * slope);
        float line = smoothstep(1.2 * pixel, 0.2 * pixel, abs(d));
        // Beyond 0.05 the glow is less than a step of colour.
        float glow = abs(d) < 0.05 ? exp(-abs(d) * 120.0) * 0.07 : 0.0;
        colour += through * hue * (line * 0.85 + glow) * seen;
        float hide = smoothstep(0.0, 0.004, -d) * 0.5;
        colour += through * dark * hide;
        through *= 1.0 - hide;
        if (through < 0.002)
            break;
    }
}
colour += through * dark;
cogl_color_out = over(clamp(colour, 0.0, 1.0), u_color.a, screen) * cogl_color_in.a;
`,
};

export const ART_ANIMATIONS = ['silk', 'waves', 'clouds', 'ripple', 'rings', 'ridges'];
export const ANIMATIONS = {contours: CONTOURS, matrix: MATRIX, silk: SILK, waves: WAVES,
    clouds: CLOUDS, ripple: RIPPLE,
    rings: RINGS, ridges: RIDGES};
