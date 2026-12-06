// Compiles every background shader. Needs glslangValidator.
// Run: gjs -m tests/shaders.js
import GLib from 'gi://GLib';
import {ANIMATIONS, GRID} from '../lib/shaders.js';

let failures = 0;
const directory = GLib.dir_make_tmp('gnome-canvas-shaders-XXXXXX');
// GLSL ES 1.0 is the strictest dialect Cogl may be running on; desktop GLSL
// 1.30 is the other likely one.
const DIALECTS = {
    es: ['#version 100\nprecision mediump float;', 'gl_FragColor', 'varying'],
    desktop: ['#version 130', 'gl_FragColor', 'varying'],
};
// Tables, and the tables they are worked out from.
const tables = [];
for (const [name, shader] of Object.entries(ANIMATIONS)) {
    // Drawn instead where float pictures are not to be had.
    if (shader.fallback) {
        tables.push([`${name}-fallback`, shader.fallback]);
        if (shader.fallback.table)
            tables.push([`${name}-fallback-table`, shader.fallback.table]);
    }
    let suffix = '-table';
    for (let table = shader.table; table; table = table.table, suffix += '-table')
        tables.push([`${name}${suffix}`, table]);
}
for (const [name, shader] of [...Object.entries({grid: GRID, ...ANIMATIONS}), ...tables]) {
    for (const [dialect, [header, output, input]] of Object.entries(DIALECTS)) {
        const source = `${header}
${input} vec4 _tex_coord0;
${input} vec4 _color;
#define cogl_tex_coord_in (vec4[1](_tex_coord0))
#define cogl_color_in _color
#define cogl_color_out ${output}
uniform sampler2D cogl_sampler0;
uniform sampler2D cogl_sampler1;
uniform sampler2D cogl_sampler2;
${shader.declarations}
void main() {
${shader.code}
}
`.replace('#define cogl_tex_coord_in (vec4[1](_tex_coord0))', '')
            .replaceAll('cogl_tex_coord_in[0]', '_tex_coord0');
        const path = `${directory}/${name}-${dialect}.frag`;
        GLib.file_set_contents(path, source);
        const [, out, , status] = GLib.spawn_command_line_sync(`glslangValidator ${path}`);
        if (status !== 0) {
            failures++;
            printerr(`FAIL ${name} (${dialect}):\n${new TextDecoder().decode(out)}`);
        }
        GLib.unlink(path);
    }
}
GLib.rmdir(directory);
if (failures)
    imports.system.exit(1);
print('shaders: all compile');
