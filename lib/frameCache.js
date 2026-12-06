// The moving background, drawn by the shader into a picture of its own and
// shown from there. The shader runs only for parts that are both needed and out
// of date: showing the screen again, while the camera moves for one, costs a
// copy, and what windows hide is not drawn at all.
//
// There are two pictures. One is shown; the next moment is drawn into the
// other a strip at a time, one strip each frame of the screen, and shown once
// it is whole. A big screen then never waits for the whole of a moment to be
// drawn at once, and the shader's pixels come out the same.
//
// A Clutter.ShaderEffect cannot do this: it runs its shader every time it is
// painted, and setting one of its uniforms redraws all of it.
import Clutter from 'gi://Clutter';
import Cogl from 'gi://Cogl';
import GObject from 'gi://GObject';
import Mtk from 'gi://Mtk';

import {area, interleave, subtractAll, takeStrip, uncovered} from './regions.js';
import {TABLE_SIZE} from './shaders.js';

// Take the new colour as it is: what the picture held before is not wanted.
const REPLACE = 'RGBA = ADD(SRC_COLOR, 0)';
// With more pieces than this, keeping track costs more than drawing again.
const PIECES = 64;
// The rows of the bands a moment is drawn in, a few bands each frame.
const BAND_ROWS = 24;

const context = () => global.stage.context.get_backend().get_cogl_context();

// A pipeline running one fragment shader, with its uniforms set by name.
function shaderPipeline({declarations, code}) {
    const pipeline = Cogl.Pipeline.new(context());
    const snippet = Cogl.Snippet.new(Cogl.SnippetHook.FRAGMENT, declarations, null);
    snippet.set_replace(code);
    pipeline.add_snippet(snippet);
    return pipeline;
}

function setLayer(pipeline, index, texture, filter, wrap) {
    pipeline.set_layer_texture(index, texture);
    pipeline.set_layer_filters(index, filter, filter);
    pipeline.set_layer_wrap_mode(index, wrap);
}

class Uniforms {
    constructor(pipeline) {
        this._pipeline = pipeline;
        this._locations = new Map();
    }

    // An array of `count` vectors of `values.length / count` numbers each.
    set(name, values, count = 1) {
        let location = this._locations.get(name);
        if (location === undefined) {
            location = this._pipeline.get_uniform_location(name);
            this._locations.set(name, location);
        }
        this._pipeline.set_uniform_float(location, values.length / count, count, values);
    }
}

// One picture: the shader at one moment, and which parts of it are drawn.
class Picture {
    // float: four floats for each pixel instead of four bytes.
    constructor(width, height, screenWidth, screenHeight, float = false) {
        this.texture = float
            ? Cogl.Texture2D.new_with_format(context(), width, height,
                Cogl.PixelFormat.RGBA_FP_32323232)
            : Cogl.Texture2D.new_with_size(context(), width, height);
        this._target = Cogl.Offscreen.new_with_texture(this.texture);
        this._target.allocate();
        // Drawn to in screen pixels, whatever its own size.
        this._target.orthographic(0, 0, screenWidth, screenHeight, -1, 1);
        this._screen = [screenWidth, screenHeight];
        this.time = 0;
        this.valid = [];
    }

    draw(pipeline, rects) {
        const [width, height] = this._screen;
        for (const [x, y, w, h] of rects) {
            this._target.draw_textured_rectangle(pipeline, x, y, x + w, y + h,
                x / width, y / height, (x + w) / width, (y + h) / height);
        }
        this._target.flush();
    }
}

const Surface = GObject.registerClass({GTypeName: 'GnomeCanvasAnimationSurface'},
    class extends Clutter.Actor {
        vfunc_paint_node(root) {
            this.cache?.paint(root);
        }
    });

export class FrameCache {
    // occluders() gives the rectangles windows hide right now. shader: as in
    // shaders.js, which may ask for textures to read and for a table (`table`):
    // a shader of its own that works out once what many pixels share, one pixel
    // of the table for each cell.
    constructor(parent, occluders) {
        this._occluders = occluders;
        this._shader = null;
        this._frames = null;
        this._values = new Map();
        this._size = [1, 1];
        this._time = 0;
        this._rate = 20;
        this._failed = false;
        this._opacity = 255;
        this._building = false;
        this._box = new Clutter.ActorBox();
        this.actor = new Surface({visible: false});
        this.actor.cache = this;
        // With the screen scaled up, there are more pixels than units.
        this.actor.connect('resource-scale-changed', () => {
            if (this._shader)
                this.setShader(this._shader);
        });
        parent.add_child(this.actor);
        // Once each frame of the screen, while the next moment is being drawn.
        this._clock = new Clutter.Timeline({actor: this.actor, duration: 1000, repeat_count: -1});
        this._clock.connect('new-frame', () => this._buildStrip());
    }

    resize(width, height) {
        this._size = [width, height];
        this.actor.set_size(width, height);
        this._box.set_origin(0, 0);
        this._box.set_size(width, height);
        this._values.set('u_size', [width, height]);
        if (this._shader)
            this.setShader(this._shader);
    }

    // How many moments a second the animation asks for.
    setRate(rate) {
        this._rate = Math.max(rate, 1);
    }

    // null: no animation. textures: [{texture, filter, wrap}], the shader's
    // cogl_sampler1 and on.
    setShader(shader, textures = shader === this._shader ? this._textures : []) {
        this._stopBuilding();
        this._shader = shader;
        this._textures = textures;
        this._frames = null;
        this._failed = false;
        this.actor.visible = !!shader;
        if (!shader)
            return;
        try {
            this._frames = [this._frame(), this._frame()];
            this._opacity = 255;
            this._fade(this.actor.get_paint_opacity());
        } catch (e) {
            this._frames = null;
            // Without float pictures, say, a shader may have another way.
            if (shader.fallback) {
                console.warn(`gnome-canvas: the animated background is drawn the slower way: ${e.message}`);
                this.setShader(shader.fallback, textures);
                return;
            }
            this._fail(e);
        }
    }

    // One moment: its picture, the tables it reads, and the pipelines that draw
    // and show it.
    _frame() {
        const shader = this._shader;
        const [width, height] = this._size;
        // The table, if any, is the shader's first texture.
        // A table may have a table of its own, worked out before it: the first
        // is drawn first. Each table reads the one before it; the shader reads
        // them all, the last first.
        const chain = [];
        for (let table = shader.table; table; table = table.table)
            chain.unshift(table);
        const tables = [];
        for (const table of chain) {
            const target = new Picture(...TABLE_SIZE, ...TABLE_SIZE, table.float);
            const before = tables.at(-1)?.target;
            const pipeline = this._pipeline(table, this._withTables(before ? [before] : []));
            tables.push({shader: table, target, pipeline,
                uniforms: new Uniforms(pipeline), time: null});
        }
        const render = this._pipeline(shader,
            this._withTables(tables.map(t => t.target).reverse()));
        const frame = {tables, render, renderUniforms: new Uniforms(render)};
        for (const uniforms of this._uniformsOf(frame)) {
            for (const [name, values] of this._values)
                uniforms.set(name, values);
        }

        // One pixel of the picture for each pixel of the screen: with the screen
        // scaled up there are more of those than units.
        const ratio = this.actor.get_resource_scale();
        frame.picture = new Picture(Math.ceil(width * ratio), Math.ceil(height * ratio),
            width, height);
        frame.picture.time = this._time;
        frame.show = Cogl.Pipeline.new(context());
        setLayer(frame.show, 0, frame.picture.texture, Cogl.PipelineFilter.NEAREST,
            Cogl.PipelineWrapMode.CLAMP_TO_EDGE);
        return frame;
    }

    _uniformsOf(frame) {
        return [frame.renderUniforms, ...frame.tables.map(t => t.uniforms)];
    }

    // The textures, after the tables' pictures.
    _withTables(tables) {
        return [...tables.map(table => ({
            texture: table.texture, filter: Cogl.PipelineFilter.NEAREST,
            wrap: Cogl.PipelineWrapMode.CLAMP_TO_EDGE,
        })), ...this._textures];
    }

    _pipeline(shader, textures) {
        const pipeline = shaderPipeline(shader);
        pipeline.set_blend(REPLACE);
        // Layer 0 is only there for the texture coordinates.
        pipeline.set_layer_null_texture(0);
        textures.forEach(({texture, filter, wrap}, i) =>
            setLayer(pipeline, i + 1, texture, filter, wrap));
        return pipeline;
    }

    setUniform(name, ...values) {
        this._values.set(name, values);
        if (!this._frames)
            return;
        for (const frame of this._frames) {
            for (const uniforms of this._uniformsOf(frame))
                uniforms.set(name, values);
            for (const table of frame.tables)
                table.time = null;
        }
        this.invalidate();
    }

    // Everything drawn is out of date.
    invalidate() {
        this._stopBuilding();
        for (const frame of this._frames ?? [])
            frame.picture.valid = [];
        this.actor.queue_redraw();
    }

    // The shader's clock. Draws nothing: queue() asks for that.
    setTime(time) {
        this._time = time;
    }

    // The parts of the screen that show the background beside these windows.
    visibleRects(windows) {
        return uncovered(...this._size, windows);
    }

    // Have the moment set by setTime() drawn and shown, unless it is already.
    queue() {
        if (!this._frames || this._failed || this._frames[0].picture.time === this._time)
            return;
        this._startBuilding();
    }

    paint(root) {
        if (!this._frames || this._failed)
            return;
        try {
            const front = this._frames[0];
            // What has come into sight is drawn at once, at the moment shown.
            this._draw(front, this.visibleRects(this._occluders()));
            this._fade(this.actor.get_paint_opacity());
            const node = Clutter.PipelineNode.new(front.show);
            node.add_texture_rectangle(this._box, 0, 0, 1, 1);
            root.add_child(node);
        } catch (e) {
            this._fail(e);
        }
    }

    // Faded along with whatever holds it, as GNOME does at startup.
    _fade(opacity) {
        if (opacity === this._opacity)
            return;
        this._opacity = opacity;
        // The colour is premultiplied.
        const colour = new Cogl.Color();
        colour.red = colour.green = colour.blue = colour.alpha = opacity;
        for (const frame of this._frames ?? [])
            frame.show.set_color(colour);
    }

    // ---- the next moment, a strip at a time --------------------------------

    _startBuilding() {
        if (this._building)
            return;
        const back = this._frames[1];
        back.picture.time = this._time;
        back.picture.valid = [];
        this._work = null;
        this._building = true;
        this._clock.start();
    }

    _stopBuilding() {
        this._building = false;
        this._clock?.stop();
    }

    // As many strips as there are frames of the screen between two moments,
    // less one: a moment that takes a strip more is still on time.
    _strips() {
        const rates = this.actor.peek_stage_views().map(view => view.get_refresh_rate());
        const refresh = Math.max(...rates, 60);
        return Math.max(1, Math.floor(refresh / this._rate) - 1);
    }

    _buildStrip() {
        if (!this._building || !this._frames || this._failed) {
            this._stopBuilding();
            return;
        }
        try {
            const back = this._frames[1];
            // What shows when it starts, in bands from all over for each frame.
            if (!this._work) {
                const needed = this.visibleRects(this._occluders());
                const strips = this._strips();
                this._needed = needed;
                this._work = interleave(needed, BAND_ROWS, strips);
                this._budget = Math.ceil(area(needed) / strips);
                if (this._work.length)
                    this._prepare(back);
            }
            const [rects, left] = takeStrip(this._work, this._budget);
            if (rects.length)
                back.picture.draw(back.render, rects);
            this._work = left;
            if (left.length)
                return;
            // Whole: shown from the next frame on. What has come into sight
            // since is drawn then.
            back.picture.valid = this._needed;
            this._frames.reverse();
            this._stopBuilding();
            for (const [x, y, width, height] of this.visibleRects(this._occluders()))
                this.actor.queue_redraw_with_clip(new Mtk.Rectangle({x, y, width, height}));
            // A later moment may be due already.
            this.queue();
        } catch (e) {
            this._fail(e);
        }
    }

    // Draw into a frame what is needed and not there yet.
    _draw(frame, needed) {
        const picture = frame.picture;
        let missing = subtractAll(needed, picture.valid);
        if (!missing.length)
            return;
        if (picture.valid.length + missing.length > PIECES) {
            picture.valid = [];
            missing = needed;
        }
        this._prepare(frame);
        picture.draw(frame.render, missing);
        picture.valid.push(...missing);
    }

    // The tables and uniforms for the frame's moment.
    _prepare(frame) {
        const time = frame.picture.time;
        this._updateTables(frame);
        frame.renderUniforms.set('u_time', [time]);
        // What all its pixels share at this moment, worked out here once.
        for (const [name, values, count] of this._shader.uniforms?.(time) ?? [])
            frame.renderUniforms.set(name, values, count);
    }

    _updateTables(frame) {
        const time = frame.picture.time;
        for (const table of frame.tables) {
            if (table.time === time)
                continue;
            table.uniforms.set('u_time', [time]);
            for (const [name, values, count] of table.shader.uniforms?.(time) ?? [])
                table.uniforms.set(name, values, count);
            const [columns, rows] = table.shader.cells(...this._size,
                this._values.get('u_density')?.[0] ?? 1);
            table.target.draw(table.pipeline, [[0, 0,
                Math.min(columns, TABLE_SIZE[0]), Math.min(rows, TABLE_SIZE[1])]]);
            table.time = time;
        }
    }

    // Without the animation the plain background shows.
    _fail(error) {
        console.error(error, 'gnome-canvas: the animated background cannot be drawn');
        this._failed = true;
        this._stopBuilding();
        this._frames = null;
    }

    destroy() {
        this._stopBuilding();
        this._clock = null;
        this.actor.cache = null;
        this.actor.destroy();
        this.actor = null;
        this._frames = null;
    }
}
