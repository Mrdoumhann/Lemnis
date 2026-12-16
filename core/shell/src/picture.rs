//! A picture of few pixels, kept on the card and drawn at any size: each pixel
//! stays a clean box, with no more than the last screen pixel of its edge mixed.

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{Element, Id, Kind, RenderElement},
            gles::{
                GlesError, GlesFrame, GlesRenderer, GlesTexProgram, GlesTexture, Uniform,
                UniformName, UniformType,
            },
            utils::CommitCounter,
            ImportMem,
        },
    },
    utils::{Buffer, Physical, Point, Rectangle, Scale},
};

/// At a whole number of screen pixels for one of the picture's, nothing is
/// mixed. Drawn smaller, four places are looked at for each screen pixel.
const CRISP: &str = r#"#version 100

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
uniform vec2 texels;
uniform vec2 pixels;

#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

void main() {
    vec2 per = pixels / texels;
    vec4 color;
    if (per.x < 1.0 || per.y < 1.0) {
        vec2 q = 0.25 / pixels;
        color = 0.25 * (texture2D(tex, v_coords + q) + texture2D(tex, v_coords - q)
            + texture2D(tex, v_coords + vec2(q.x, -q.y)) + texture2D(tex, v_coords + vec2(-q.x, q.y)));
    } else {
        vec2 p = v_coords * texels;
        vec2 seam = floor(p + 0.5);
        color = texture2D(tex, (seam + clamp((p - seam) * per, -0.5, 0.5)) / texels);
    }
#if defined(NO_ALPHA)
    color = vec4(color.rgb, 1.0);
#endif
    color *= alpha;
#if defined(DEBUG_FLAGS)
    if (tint == 1.0)
        color = vec4(0.0, 0.2, 0.0, 0.2) + color * 0.8;
#endif
    gl_FragColor = color;
}"#;

pub fn program(renderer: &mut GlesRenderer) -> Result<GlesTexProgram, GlesError> {
    let pair = |name| UniformName::new(name, UniformType::_2f);
    renderer.compile_custom_texture_shader(CRISP, &[pair("texels"), pair("pixels")])
}

#[derive(Debug, Clone)]
pub struct Picture {
    texture: GlesTexture,
    id: Id,
    pub size: (i32, i32),
}

impl Picture {
    /// From blue, green, red and alpha, the colours already times alpha.
    pub fn new(renderer: &mut GlesRenderer, pixels: &[u8], size: (i32, i32)) -> Result<Self, GlesError> {
        let texture = renderer.import_memory(pixels, Fourcc::Argb8888, size.into(), false)?;
        Ok(Self { texture, id: Id::new(), size })
    }

    /// All of it in a place on the screen.
    pub fn at(&self, area: Rectangle<i32, Physical>, program: &GlesTexProgram) -> Crisp {
        Crisp { picture: self.clone(), area, program: program.clone() }
    }
}

pub struct Crisp {
    picture: Picture,
    area: Rectangle<i32, Physical>,
    program: GlesTexProgram,
}

impl Element for Crisp {
    fn id(&self) -> &Id {
        &self.picture.id
    }

    // Another picture has another id.
    fn current_commit(&self) -> CommitCounter {
        CommitCounter::default()
    }

    fn src(&self) -> Rectangle<f64, Buffer> {
        Rectangle::from_size((self.picture.size.0 as f64, self.picture.size.1 as f64).into())
    }

    fn geometry(&self, _: Scale<f64>) -> Rectangle<i32, Physical> {
        self.area
    }

    fn location(&self, _: Scale<f64>) -> Point<i32, Physical> {
        self.area.loc
    }

    fn kind(&self) -> Kind {
        Kind::Unspecified
    }
}

impl RenderElement<GlesRenderer> for Crisp {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque: &[Rectangle<i32, Physical>],
    ) -> Result<(), GlesError> {
        let (w, h) = self.picture.size;
        let uniforms = [
            Uniform::new("texels", (w as f32, h as f32)),
            Uniform::new("pixels", (dst.size.w as f32, dst.size.h as f32)),
        ];
        frame.render_texture_from_to(
            &self.picture.texture, src, dst, damage, opaque, self.transform(), 1.0,
            Some(&self.program), &uniforms,
        )
    }
}
