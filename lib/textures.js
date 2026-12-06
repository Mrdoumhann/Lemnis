// The textures the background shaders read. Made once and kept while they are
// used.
import Cogl from 'gi://Cogl';

import {ATLAS_HEIGHT, ATLAS_WIDTH, glyphData} from './textureData.js';

const KINDS = {
    glyphs: {
        size: [ATLAS_WIDTH, ATLAS_HEIGHT], data: glyphData,
        filter: Cogl.PipelineFilter.NEAREST, wrap: Cogl.PipelineWrapMode.CLAMP_TO_EDGE,
    },
};

export class Textures {
    constructor() {
        this._made = new Map();
    }

    // For FrameCache.setShader: [{texture, filter, wrap}].
    for(names = []) {
        return names.map(name => {
            if (!this._made.has(name)) {
                const {size: [width, height], data, filter, wrap} = KINDS[name];
                const context = global.stage.context.get_backend().get_cogl_context();
                const texture = Cogl.Texture2D.new_from_data(context, width, height,
                    Cogl.PixelFormat.RGBA_8888_PRE, width * 4, data());
                this._made.set(name, {texture, filter, wrap});
            }
            return this._made.get(name);
        });
    }
}
