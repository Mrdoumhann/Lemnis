//! Windows with round corners below, in themes with round ones: the window is
//! cut there as it is drawn, and its line goes round with it.

use smithay::{
    backend::renderer::{
        element::{
            surface::WaylandSurfaceRenderElement, utils::RescaleRenderElement, Element, Id, Kind,
            RenderElement, UnderlyingStorage,
        },
        gles::{
            ffi, GlesError, GlesFrame, GlesPixelProgram, GlesRenderer, GlesTexProgram, Uniform,
            UniformName, UniformType,
        },
        utils::{CommitCounter, DamageSet, OpaqueRegions},
    },
    utils::{Buffer, Physical, Point, Rectangle, Scale, Size, Transform},
};

use lemnis_pixels::Colour;

/// Smithay's own way of drawing a picture, but for the corners below a box,
/// where it fades out past the round. Where on the screen a pixel is comes
/// from where it is drawn to, by `along` and `from`.
const CUT: &str = r#"#version 100

//_DEFINES_

#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif

precision highp float;
#if defined(EXTERNAL)
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif

uniform float alpha;
varying vec2 v_coords;
uniform vec2 along;
uniform vec2 from;
uniform vec4 inside;
uniform float radius;

#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

void main() {
    vec4 color = texture2D(tex, v_coords);
#if defined(NO_ALPHA)
    color = vec4(color.rgb, 1.0);
#endif
    vec2 p = gl_FragCoord.xy * along + from;
    float left = inside.x + radius;
    float right = inside.x + inside.z - radius;
    float low = inside.y + inside.w - radius;
    if (p.y > low && (p.x < left || p.x > right)) {
        vec2 centre = vec2(p.x < left ? left : right, low);
        color *= clamp(radius - length(p - centre) + 0.5, 0.0, 1.0);
    }
    color *= alpha;
#if defined(DEBUG_FLAGS)
    if (tint == 1.0)
        color = vec4(0.0, 0.2, 0.0, 0.2) + color * 0.8;
#endif
    gl_FragColor = color;
}"#;

/// A quarter of a ring, round a point of the box it is drawn in.
const RING: &str = r#"
precision highp float;
varying vec2 v_coords;
uniform vec2 size;
uniform float alpha;
uniform vec2 centre;
uniform float inner;
uniform float outer;
uniform vec3 colour;

void main() {
    float d = length(v_coords * size - centre);
    float a = clamp(outer - d + 0.5, 0.0, 1.0) - clamp(inner - d + 0.5, 0.0, 1.0);
    gl_FragColor = vec4(colour, 1.0) * a * alpha;
}
"#;

pub fn programs(renderer: &mut GlesRenderer) -> Result<(GlesTexProgram, GlesPixelProgram), GlesError> {
    let pair = |name| UniformName::new(name, UniformType::_2f);
    let cut = renderer.compile_custom_texture_shader(CUT, &[
        pair("along"), pair("from"), UniformName::new("inside", UniformType::_4f),
        UniformName::new("radius", UniformType::_1f),
    ])?;
    let ring = renderer.compile_custom_pixel_shader(RING, &[
        pair("centre"), UniformName::new("inner", UniformType::_1f),
        UniformName::new("outer", UniformType::_1f), UniformName::new("colour", UniformType::_3f),
    ])?;
    Ok((cut, ring))
}

type Inner = RescaleRenderElement<WaylandSurfaceRenderElement<GlesRenderer>>;

/// A window's own picture, cut round at its corners below.
pub struct Cut {
    inner: Inner,
    /// The window, on the screen.
    inside: Rectangle<i32, Physical>,
    radius: f64,
    program: GlesTexProgram,
}

impl Cut {
    pub fn new(inner: Inner, inside: Rectangle<i32, Physical>, radius: f64, program: GlesTexProgram) -> Self {
        Self { inner, inside, radius, program }
    }
}

impl Element for Cut {
    fn id(&self) -> &Id {
        self.inner.id()
    }

    fn current_commit(&self) -> CommitCounter {
        self.inner.current_commit()
    }

    fn location(&self, scale: Scale<f64>) -> Point<i32, Physical> {
        self.inner.location(scale)
    }

    fn src(&self) -> Rectangle<f64, Buffer> {
        self.inner.src()
    }

    fn transform(&self) -> Transform {
        self.inner.transform()
    }

    fn geometry(&self, scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.inner.geometry(scale)
    }

    fn damage_since(&self, scale: Scale<f64>, commit: Option<CommitCounter>) -> DamageSet<i32, Physical> {
        self.inner.damage_since(scale, commit)
    }

    /// What is cut away is not in front of what is behind.
    fn opaque_regions(&self, scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        let at = self.geometry(scale).loc;
        let r = self.radius.ceil() as i32;
        let i = self.inside;
        let low = i.loc.y + i.size.h - r - at.y;
        let corners = [
            Rectangle::new((i.loc.x - at.x, low).into(), (r, r).into()),
            Rectangle::new((i.loc.x + i.size.w - r - at.x, low).into(), (r, r).into()),
        ];
        let mut all: Vec<Rectangle<i32, Physical>> = self.inner.opaque_regions(scale).to_vec();
        for corner in corners {
            all = all.into_iter().flat_map(|a| a.subtract_rect(corner)).collect();
        }
        OpaqueRegions::from_slice(&all)
    }

    fn alpha(&self) -> f32 {
        self.inner.alpha()
    }

    fn kind(&self) -> Kind {
        self.inner.kind()
    }
}

impl RenderElement<GlesRenderer> for Cut {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque: &[Rectangle<i32, Physical>],
    ) -> Result<(), GlesError> {
        // From the place of a pixel in what is drawn to back to the screen's;
        // turned screens are left square.
        let p = *frame.projection();
        let size = frame.with_context(|gl| {
            let mut v = [0i32; 4];
            unsafe { gl.GetIntegerv(ffi::VIEWPORT, v.as_mut_ptr()) };
            (v[2] as f32, v[3] as f32)
        })?;
        if p[1] != 0.0 || p[3] != 0.0 || p[0] == 0.0 || p[4] == 0.0 || size.0 <= 0.0 {
            return self.inner.draw(frame, src, dst, damage, opaque);
        }
        let along = (2.0 / (size.0 * p[0]), 2.0 / (size.1 * p[4]));
        let from = ((-1.0 - p[6]) / p[0], (-1.0 - p[7]) / p[4]);
        let i = self.inside;
        let uniforms = vec![
            Uniform::new("along", along),
            Uniform::new("from", from),
            Uniform::new("inside", (i.loc.x as f32, i.loc.y as f32, i.size.w as f32, i.size.h as f32)),
            Uniform::new("radius", self.radius as f32),
        ];
        frame.override_default_tex_program(self.program.clone(), uniforms);
        let drawn = self.inner.draw(frame, src, dst, damage, opaque);
        frame.clear_tex_program_override();
        drawn
    }

    // Always drawn, never put on the screen as it is.
    fn underlying_storage(&self, _: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        None
    }
}

/// The line round a corner below.
pub struct Ring {
    id: Id,
    area: Rectangle<i32, Physical>,
    /// Of the round, from the box's top left.
    centre: (f32, f32),
    inner: f32,
    outer: f32,
    colour: Colour,
    program: GlesPixelProgram,
}

impl Ring {
    /// Of a window's line, `thick` beside and below, round a corner below of
    /// the box `inside`, whose own round is `radius`.
    pub fn new(id: &Id, inside: Rectangle<i32, Physical>, radius: f64, thick: (i32, i32), right: bool, colour: Colour, program: &GlesPixelProgram) -> Self {
        let r = radius.ceil() as i32;
        let bottom = inside.loc.y + inside.size.h;
        let rest = (r as f64 - radius) as f32;
        let (x, centre) = match right {
            false => (inside.loc.x - thick.0, (thick.0 as f32 + radius as f32, rest)),
            true => (inside.loc.x + inside.size.w - r, (rest, rest)),
        };
        let area = Rectangle::new((x, bottom - r).into(), (thick.0 + r, r + thick.1).into());
        let outer = radius as f32 + thick.0.max(thick.1) as f32;
        Self { id: id.clone(), area, centre, inner: radius as f32, outer, colour, program: program.clone() }
    }
}

impl Element for Ring {
    fn id(&self) -> &Id {
        &self.id
    }

    // All that it depends on, so that a change is seen.
    fn current_commit(&self) -> CommitCounter {
        let mut hash = self.colour as usize;
        for v in [self.inner, self.outer, self.centre.0, self.centre.1, self.area.size.w as f32] {
            hash = hash.wrapping_mul(31).wrapping_add((v * 64.0) as usize);
        }
        CommitCounter::from(hash)
    }

    fn src(&self) -> Rectangle<f64, Buffer> {
        Rectangle::from_size((self.area.size.w as f64, self.area.size.h as f64).into())
    }

    fn geometry(&self, _: Scale<f64>) -> Rectangle<i32, Physical> {
        self.area
    }

    fn kind(&self) -> Kind {
        Kind::Unspecified
    }
}

impl RenderElement<GlesRenderer> for Ring {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        _: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        _: &[Rectangle<i32, Physical>],
    ) -> Result<(), GlesError> {
        let c = self.colour;
        let rgb = [c >> 16 & 255, c >> 8 & 255, c & 255].map(|v| v as f32 / 255.0);
        let uniforms = [
            Uniform::new("centre", self.centre),
            Uniform::new("inner", self.inner),
            Uniform::new("outer", self.outer),
            Uniform::new("colour", (rgb[0], rgb[1], rgb[2])),
        ];
        let size: Size<i32, Buffer> = (dst.size.w, dst.size.h).into();
        let src = Rectangle::from_size(size.to_f64());
        frame.render_pixel_shader_to(&self.program, src, dst, size, Some(damage), 1.0, &uniforms)
    }
}

/// The shadow of a sheet a little above the canvas: its own shape, moved down
/// and right, fading out over `soft`.
const SHADOW: &str = r#"
precision highp float;
varying vec2 v_coords;
uniform vec2 size;
uniform float alpha;
uniform vec4 shape;
uniform vec4 hole;
uniform float radius;
uniform float soft;
uniform vec3 colour;

float out_of(vec4 box) {
    vec2 half_size = box.zw * 0.5;
    vec2 p = v_coords * size - box.xy - half_size;
    vec2 q = abs(p) - half_size + radius;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
}

void main() {
    float wide = max(soft, 1.0);
    float a = 1.0 - smoothstep(-wide * 0.5, wide * 0.5, out_of(shape));
    // None of it under the window itself, which may be seen through.
    a *= clamp(out_of(hole) + 0.5, 0.0, 1.0);
    gl_FragColor = vec4(colour, 1.0) * a * alpha;
}
"#;

pub fn shadow_program(renderer: &mut GlesRenderer) -> Result<GlesPixelProgram, GlesError> {
    renderer.compile_custom_pixel_shader(SHADOW, &[
        UniformName::new("shape", UniformType::_4f), UniformName::new("hole", UniformType::_4f),
        UniformName::new("radius", UniformType::_1f),
        UniformName::new("soft", UniformType::_1f), UniformName::new("colour", UniformType::_3f),
    ])
}

pub struct Shadow {
    id: Id,
    area: Rectangle<i32, Physical>,
    /// The shape within the area.
    shape: (f32, f32, f32, f32),
    /// The window, within the area: there is none of it there.
    hole: (f32, f32, f32, f32),
    radius: f32,
    soft: f32,
    colour: Colour,
    program: GlesPixelProgram,
}

impl Shadow {
    /// Of a window that takes up `of`, `far` down and right of it.
    pub fn new(id: &Id, of: Rectangle<i32, Physical>, radius: f64, far: f64, soft: f64, colour: Colour, program: &GlesPixelProgram) -> Self {
        let (far, out) = (far.round() as i32, (soft / 2.0).ceil() as i32);
        let area = Rectangle::new(
            (of.loc.x + far - out, of.loc.y + far - out).into(),
            (of.size.w + 2 * out, of.size.h + 2 * out).into(),
        );
        let shape = (out as f32, out as f32, of.size.w as f32, of.size.h as f32);
        let hole = ((out - far) as f32, (out - far) as f32, shape.2, shape.3);
        Self { id: id.clone(), area, shape, hole, radius: radius as f32, soft: soft as f32, colour, program: program.clone() }
    }
}

impl Element for Shadow {
    fn id(&self) -> &Id {
        &self.id
    }

    fn current_commit(&self) -> CommitCounter {
        let mut hash = self.colour as usize;
        for v in [self.radius, self.soft, self.shape.2, self.shape.3, self.area.size.w as f32] {
            hash = hash.wrapping_mul(31).wrapping_add((v * 64.0) as usize);
        }
        CommitCounter::from(hash)
    }

    fn src(&self) -> Rectangle<f64, Buffer> {
        Rectangle::from_size((self.area.size.w as f64, self.area.size.h as f64).into())
    }

    fn geometry(&self, _: Scale<f64>) -> Rectangle<i32, Physical> {
        self.area
    }

    fn kind(&self) -> Kind {
        Kind::Unspecified
    }
}

impl RenderElement<GlesRenderer> for Shadow {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        _: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        _: &[Rectangle<i32, Physical>],
    ) -> Result<(), GlesError> {
        let c = self.colour;
        let rgb = [c >> 16 & 255, c >> 8 & 255, c & 255].map(|v| v as f32 / 255.0);
        let uniforms = [
            Uniform::new("shape", self.shape),
            Uniform::new("hole", self.hole),
            Uniform::new("radius", self.radius),
            Uniform::new("soft", self.soft),
            Uniform::new("colour", (rgb[0], rgb[1], rgb[2])),
        ];
        let size: Size<i32, Buffer> = (dst.size.w, dst.size.h).into();
        let src = Rectangle::from_size(size.to_f64());
        frame.render_pixel_shader_to(&self.program, src, dst, size, Some(damage), 1.0, &uniforms)
    }
}
