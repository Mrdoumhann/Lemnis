// The canvas behind everything: the grid and the moving backgrounds, drawn by
// the extension's own shaders (lib/shaders.js) in WebGL, one still moment at a
// time. They are layered as desktop.js layers them, coloured as animation.js
// colours them, with the settings' defaults.
import {parseColor} from '../lib/color.js';
import {gridSpacing} from '../lib/geometry.js';
import {markColour} from '../lib/gridMarks.js';
import {ANIMATIONS, ART_ANIMATIONS, GRID, TABLE_SIZE} from '../lib/shaders.js';
import {ATLAS_HEIGHT, ATLAS_WIDTH, glyphData} from '../lib/textureData.js';

const colours = (key, count) => Array.from({length: count}, (_, i) => `${key}.${i}`);

// [id, name, the theme's colours that are its own]
export const BACKGROUNDS = [
    ['none', 'Grid only', []],
    ...[['silk', 'Silk folds'], ['waves', 'Glass waves'], ['clouds', 'Colour clouds'],
        ['ripple', 'Dot ripple'], ['rings', 'Line rings'], ['ridges', 'Light ridges']]
        .map(kind => [...kind, colours('art', 4)]),
    ['contours', 'Contour lines', colours('anim', 2)],
    ['matrix', 'Digital rain', colours('matrix', 2)],
];

// Drawn on the desktop only: their tables are drawn from other tables, in
// floats, and with values of their own (lib/frameCache.js), which this
// preview does not do. Here, the grid on the background base.
export const NO_PREVIEW = ['ripple', 'rings', 'ridges'];

// Cogl's names, as WebGL has them.
const fragment = ({declarations, code}) => `precision highp float;
varying vec4 v_coord;
uniform sampler2D cogl_sampler1;
uniform sampler2D cogl_sampler2;
#define cogl_color_in vec4(1.0)
#define cogl_color_out gl_FragColor
${declarations}
void main() {
${code}
}`.replaceAll('cogl_tex_coord_in[0]', 'v_coord');

// On the screen the coordinates run from the top, as the Shell's do (u_down 1).
// In a table they must match where the texture is read from (-1).
const VERTEX = `
attribute vec2 a_position;
uniform float u_down;
varying vec4 v_coord;
void main() {
    v_coord = vec4(0.5 + 0.5 * a_position.x, 0.5 - 0.5 * a_position.y * u_down, 0.0, 1.0);
    gl_Position = vec4(a_position, 0.0, 1.0);
}`;

// The settings as they are out of the box.
export function schemaDefaults(xml) {
    const keys = new DOMParser().parseFromString(xml, 'text/xml').querySelectorAll('key');
    return Object.fromEntries([...keys].map(key => {
        const text = key.querySelector('default').textContent.trim();
        return [key.getAttribute('name'),
            key.getAttribute('type') === 'i' ? Number(text) : text.replace(/^'|'$/g, '')];
    }));
}

export class Backdrop {
    // Throws where there is no WebGL.
    constructor(defaults) {
        this._defaults = defaults;
        this.canvas = document.createElement('canvas');
        this.canvas.className = 'backdrop';
        this._gl = this.canvas.getContext('webgl',
            {antialias: false, preserveDrawingBuffer: true});
        if (!this._gl)
            throw new Error('this browser has no WebGL');
        this._setUp();
        this.canvas.addEventListener('webglcontextlost', event => event.preventDefault());
        this.canvas.addEventListener('webglcontextrestored', () => {
            this._setUp();
            if (this._last)
                this.render(...this._last);
        });
    }

    _setUp() {
        const gl = this._gl;
        this._programs = new Map();
        gl.disable(gl.DITHER);
        gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
        gl.bufferData(gl.ARRAY_BUFFER,
            new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
        gl.enableVertexAttribArray(0);
        gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
        this._glyphs = this._texture(ATLAS_WIDTH, ATLAS_HEIGHT, glyphData());
        this._table = this._texture(...TABLE_SIZE, null);
        this._target = gl.createFramebuffer();
        gl.bindFramebuffer(gl.FRAMEBUFFER, this._target);
        gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D,
            this._table, 0);
        gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    }

    _texture(width, height, data) {
        const gl = this._gl;
        const texture = gl.createTexture();
        gl.bindTexture(gl.TEXTURE_2D, texture);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, width, height, 0, gl.RGBA,
            gl.UNSIGNED_BYTE, data);
        for (const [name, value] of [[gl.TEXTURE_MIN_FILTER, gl.NEAREST],
            [gl.TEXTURE_MAG_FILTER, gl.NEAREST], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE],
            [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]])
            gl.texParameteri(gl.TEXTURE_2D, name, value);
        return texture;
    }

    _program(shader) {
        let program = this._programs.get(shader);
        if (program)
            return program;
        const gl = this._gl;
        program = gl.createProgram();
        for (const [type, source] of [[gl.VERTEX_SHADER, VERTEX],
            [gl.FRAGMENT_SHADER, fragment(shader)]]) {
            const part = gl.createShader(type);
            gl.shaderSource(part, source);
            gl.compileShader(part);
            if (!gl.getShaderParameter(part, gl.COMPILE_STATUS))
                throw new Error(gl.getShaderInfoLog(part));
            gl.attachShader(program, part);
        }
        gl.bindAttribLocation(program, 0, 'a_position');
        gl.linkProgram(program);
        if (!gl.getProgramParameter(program, gl.LINK_STATUS))
            throw new Error(gl.getProgramInfoLog(program));
        this._programs.set(shader, program);
        return program;
    }

    // textures: for cogl_sampler1 and on. uniforms: name to numbers.
    _draw(shader, uniforms, textures, down) {
        const gl = this._gl;
        const program = this._program(shader);
        gl.useProgram(program);
        const at = name => gl.getUniformLocation(program, name);
        for (const unit of [0, 1]) {
            gl.activeTexture(gl.TEXTURE0 + unit);
            gl.bindTexture(gl.TEXTURE_2D, textures[unit] ?? null);
            gl.uniform1i(at(`cogl_sampler${unit + 1}`), unit);
        }
        gl.activeTexture(gl.TEXTURE0);
        gl.uniform1f(at('u_down'), down);
        for (const [name, values] of Object.entries(uniforms))
            gl[`uniform${values.length}fv`](at(name), values);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
    }

    // As animation.js sets them.
    _animationUniforms(theme, kind, size, time) {
        const percent = key => (theme.look?.[key] ?? this._defaults[key]) / 100;
        const uniforms = {
            u_size: size, u_time: [time],
            u_density: [percent('anim-density')],
        };
        const set = (name, hex, alpha) =>
            (uniforms[name] = [...parseColor(hex), alpha]);
        if (ART_ANIMATIONS.includes(kind)) {
            theme.art.forEach((hex, i) => set(`u_color${i ? i + 1 : ''}`, hex,
                i ? 1 : percent('art-opacity')));
            set('u_base', theme.backdrop, 1);
        } else {
            const family = kind === 'matrix' ? 'matrix' : 'anim';
            set('u_color', theme[family][0], percent(`${family}-opacity`));
            set('u_color2', theme[family][1], 1);
            uniforms.u_shade = [percent('matrix-shade')];
        }
        return uniforms;
    }

    // A screen of width x height units, ratio pixels to each, with the theme on
    // it, time seconds into the animation.
    render(theme, kind, width, height, ratio, time) {
        this._last = [theme, kind, width, height, ratio, time];
        const gl = this._gl;
        const pixels = [Math.round(width * ratio), Math.round(height * ratio)];
        if (this.canvas.width !== pixels[0] || this.canvas.height !== pixels[1])
            [this.canvas.width, this.canvas.height] = pixels;
        const shader = NO_PREVIEW.includes(kind) ? null : ANIMATIONS[kind];
        const art = ART_ANIMATIONS.includes(kind);
        const uniforms = shader && this._animationUniforms(theme, kind, [width, height], time);
        const textures = shader?.textures ? [this._glyphs] : [];

        if (shader?.table) {
            // Nothing may read the table while it is written.
            for (const unit of [0, 1]) {
                gl.activeTexture(gl.TEXTURE0 + unit);
                gl.bindTexture(gl.TEXTURE_2D, null);
            }
            gl.bindFramebuffer(gl.FRAMEBUFFER, this._target);
            gl.viewport(0, 0, ...TABLE_SIZE);
            gl.disable(gl.BLEND);
            this._draw(shader.table, uniforms, textures, -1);
            gl.bindFramebuffer(gl.FRAMEBUFFER, null);
            textures.unshift(this._table);
        }

        gl.viewport(0, 0, ...pixels);
        gl.clearColor(0, 0, 0, 0);
        gl.clear(gl.COLOR_BUFFER_BIT);
        // Premultiplied over.
        gl.enable(gl.BLEND);
        gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
        // The abstract ones lie under the grid, the others over it.
        if (art)
            this._draw(shader, uniforms, textures, 1);
        const base = parseColor(theme.backdrop);
        const look = key => theme.look?.[key] ?? this._defaults[key];
        this._draw(GRID, {
            u_size: [width, height], u_camera: [0, 0], u_zoom: [1],
            u_spacing: [gridSpacing(1, this._defaults['grid-spacing'])],
            u_pattern: [['none', 'dots', 'lines'].indexOf(look('background-pattern'))],
            u_weight: [look('grid-weight') / 100],
            u_base: [...base, art ? 0 : 1],
            u_mark: [...markColour({base, art, text: parseColor(theme.text)}),
                look('grid-opacity') / 100],
        }, [], 1);
        if (shader && !art)
            this._draw(shader, uniforms, textures, 1);
    }
}
