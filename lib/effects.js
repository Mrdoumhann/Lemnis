// Shader effects for the background. Each shader gets a class of its own, as
// Clutter caches the program per class.
import Clutter from 'gi://Clutter';
import Cogl from 'gi://Cogl';
import GObject from 'gi://GObject';
import Shell from 'gi://Shell';

import {GRID} from './shaders.js';

// GNOME 51 has Clutter's shader effects take a snippet. Before it (GNOME 49
// and 50) GNOME Shell's own GLSL effect does the same, with the same inputs
// and output; Clutter's then took only whole programs.
// (Asking Clutter's class about its virtual function throws where it has it.)
const SNIPPETS = !Shell.GLSLEffect;

function effectClass(name, shader) {
    const Base = SNIPPETS
        ? class extends Clutter.ShaderEffect {
            vfunc_get_static_snippet() {
                const snippet = Cogl.Snippet.new(
                    Cogl.SnippetHook.FRAGMENT, shader.declarations, null);
                snippet.set_replace(shader.code);
                return snippet;
            }
        }
        : class extends Shell.GLSLEffect {
            vfunc_build_pipeline() {
                this.add_glsl_snippet(Cogl.SnippetHook.FRAGMENT,
                    shader.declarations, shader.code, true);
            }
        };
    return GObject.registerClass({GTypeName: `GnomeCanvasEffect_${name}`}, Base);
}

export const GridEffect = effectClass('grid', GRID);

export function setUniform(effect, name, ...values) {
    if (!effect)
        return;
    if (SNIPPETS) {
        effect.set_uniform_float(name, values.length, values);
    } else {
        effect._locations ??= new Map();
        if (!effect._locations.has(name))
            effect._locations.set(name, effect.get_uniform_location(name));
        effect.set_uniform_float(effect._locations.get(name), values.length, values);
    }
}
