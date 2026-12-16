//! Drawing the canvas: its grid, the windows at the camera's zoom, the ring
//! around the one in use, and what hangs on the pointer.

use std::{collections::HashMap, sync::Mutex};

use lemnis_canvas::{camera::grid_spacing, Rect};
use smithay::{
    backend::allocator::Fourcc,
    backend::renderer::{
        damage::OutputDamageTracker,
        element::{
            memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
            surface::{render_elements_from_surface_tree, WaylandSurfaceRenderElement},
            utils::RescaleRenderElement,
            AsRenderElements, Kind,
        },
        gles::{
            element::PixelShaderElement, GlesError, GlesPixelProgram, GlesRenderer, Uniform,
            UniformName, UniformType,
        },
    },
    input::pointer::{CursorIcon, CursorImageAttributes, CursorImageStatus},
    output::Output,
    utils::{IsAlive, Logical, Physical, Point, Rectangle, Scale, Transform},
    wayland::{compositor::with_states, shell::xdg::XdgToplevelSurfaceData},
};

use crate::{
    bar::{Bar, Look, Part},
    state::Lemnis,
};

smithay::backend::renderer::element::render_elements! {
    pub Element<=GlesRenderer>;
    Window=RescaleRenderElement<WaylandSurfaceRenderElement<GlesRenderer>>,
    Bar=RescaleRenderElement<MemoryRenderBufferRenderElement<GlesRenderer>>,
    Pointer=WaylandSurfaceRenderElement<GlesRenderer>,
    Shape=PixelShaderElement,
    Named=MemoryRenderBufferRenderElement<GlesRenderer>,
}

/// Both shaders count in screen pixels from the element's top left.
const GRID: &str = r#"
precision highp float;
varying vec2 v_coords;
uniform vec2 size;
uniform float alpha;
uniform vec2 pixels;
uniform vec2 offset;
uniform float spacing;
uniform float dot_size;

void main() {
    vec2 p = v_coords * pixels + offset;
    vec2 d = (fract(p / spacing + 0.5) - 0.5) * spacing;
    float mark = 1.0 - smoothstep(dot_size - 0.5, dot_size + 0.5, length(d));
    vec3 back = mix(vec3(0.098, 0.094, 0.125), vec3(0.071, 0.067, 0.094), v_coords.y);
    gl_FragColor = vec4(mix(back, vec3(0.42, 0.40, 0.52), mark * 0.55), 1.0) * alpha;
}
"#;

const RING: &str = r#"
precision highp float;
varying vec2 v_coords;
uniform vec2 size;
uniform float alpha;
uniform vec2 pixels;
uniform float radius;
uniform float thickness;

void main() {
    vec2 half_size = pixels * 0.5;
    vec2 q = abs(v_coords * pixels - half_size) - half_size + radius;
    float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
    float ring = clamp(0.5 - d, 0.0, 1.0) * clamp(d + thickness + 0.5, 0.0, 1.0);
    gl_FragColor = vec4(0.73, 0.66, 0.90, 1.0) * ring * alpha;
}
"#;

pub struct Scene {
    damage: OutputDamageTracker,
    grid: PixelShaderElement,
    ring: PixelShaderElement,
    grid_is: Option<[f32; 6]>,
    ring_is: Option<(Rectangle<i32, Logical>, f32)>,
    cursor: Option<CursorIcon>,
    /// The theme's pictures of the pointer, as they were asked for.
    pointers: HashMap<CursorIcon, Option<Picture>>,
}

impl Scene {
    pub fn new(renderer: &mut GlesRenderer, output: &Output) -> Result<Self, GlesError> {
        let float = |name| UniformName::new(name, UniformType::_1f);
        let pair = |name| UniformName::new(name, UniformType::_2f);
        let grid = renderer.compile_custom_pixel_shader(
            GRID,
            &[pair("pixels"), pair("offset"), float("spacing"), float("dot_size")],
        )?;
        let ring = renderer.compile_custom_pixel_shader(
            RING,
            &[pair("pixels"), float("radius"), float("thickness")],
        )?;
        let shape = |program: GlesPixelProgram| {
            PixelShaderElement::new(program, Rectangle::default(), None, 1.0, vec![], Kind::Unspecified)
        };
        Ok(Self {
            damage: OutputDamageTracker::from_output(output),
            grid: shape(grid),
            ring: shape(ring),
            grid_is: None,
            ring_is: None,
            cursor: None,
            pointers: HashMap::new(),
        })
    }
}

#[derive(Clone)]
struct Picture {
    buffer: MemoryRenderBuffer,
    size: (i32, i32),
    hotspot: Point<f64, Physical>,
}

/// The pointer's picture from the theme (XCURSOR_THEME), for a size in pixels.
/// One that moves is still for now.
fn picture(icon: CursorIcon, size: f64) -> Option<Picture> {
    let names = std::env::var("XCURSOR_THEME").into_iter();
    let path = names.chain(["default".into(), "Adwaita".into()]).find_map(|theme| {
        let theme = xcursor::CursorTheme::load(&theme);
        let names = std::iter::once(icon.name()).chain(icon.alt_names().iter().copied());
        names.chain(["default", "left_ptr"]).find_map(|name| theme.load_icon(name))
    });
    let images = path.and_then(|p| std::fs::read(p).ok()).and_then(|f| xcursor::parser::parse_xcursor(&f));
    let image = images?.into_iter().min_by_key(|i| (i.size as f64 - size).abs() as u32)?;
    let (width, height) = (image.width as i32, image.height as i32);
    Some(Picture {
        buffer: MemoryRenderBuffer::from_slice(
            &image.pixels_rgba, Fourcc::Argb8888, (width, height), 1, Transform::Normal, None,
        ),
        size: (width, height),
        hotspot: (image.xhot as f64, image.yhot as f64).into(),
    })
}

impl Lemnis {
    fn update_grid(&mut self) {
        let (area, scale, camera) = (self.area(), self.scale(), self.camera);
        let spacing = grid_spacing(camera.zoom);
        let on_screen = spacing * camera.zoom * scale;
        // Counted from the nearest mark: far out, a float has no room left for
        // both the place and the fraction.
        let offset = |v: f64| (v.rem_euclid(spacing) * camera.zoom * scale) as f32;
        let is = [
            (area.width * scale) as f32,
            (area.height * scale) as f32,
            offset(camera.x),
            offset(camera.y),
            on_screen as f32,
            (1.3 * scale) as f32,
        ];
        if self.scene.grid_is == Some(is) {
            return;
        }
        self.scene.grid_is = Some(is);
        let full = Rectangle::from_size((area.width.ceil() as i32, area.height.ceil() as i32).into());
        self.scene.grid.resize(full, Some(vec![full]));
        self.scene.grid.update_uniforms(vec![
            Uniform::new("pixels", (is[0], is[1])),
            Uniform::new("offset", (is[2], is[3])),
            Uniform::new("spacing", is[4]),
            Uniform::new("dot_size", is[5]),
        ]);
    }

    /// Around the frame of the window in use, as thick at any zoom.
    fn update_ring(&mut self) -> bool {
        let Some(rect) = self.focused.as_ref().and_then(|w| self.placed(w)).and_then(|p| p.rect())
        else {
            return false;
        };
        let r = self.camera.rect_to_screen(rect);
        let edge = 2.0;
        let r = Rect::new(r.x - edge, r.y - edge, r.width + 2.0 * edge, r.height + 2.0 * edge);
        let area = Rectangle::<f64, Logical>::new((r.x, r.y).into(), (r.width, r.height).into())
            .to_i32_round();
        let zoom = self.camera.zoom as f32;
        if self.scene.ring_is != Some((area, zoom)) {
            self.scene.ring_is = Some((area, zoom));
            let scale = self.scale() as f32;
            self.scene.ring.resize(area, None);
            self.scene.ring.update_uniforms(vec![
                Uniform::new("pixels", (area.size.w as f32 * scale, area.size.h as f32 * scale)),
                Uniform::new("radius", (12.0 * zoom + edge as f32) * scale),
                Uniform::new("thickness", edge as f32 * scale),
            ]);
        }
        true
    }

    fn update_bars(&mut self) {
        let scale = self.scale();
        for p in self.windows.iter_mut().filter(|p| p.at.is_some() && p.bar_height() > 0) {
            let title = with_states(p.surface(), |states| {
                let data = states.data_map.get::<XdgToplevelSurfaceData>()?.lock().ok()?;
                data.title.clone().or(data.app_id.clone())
            });
            let hover = self.input.hover.as_ref().filter(|(w, _)| *w == p.window).map(|(_, part)| *part);
            let look = Look {
                title: title.unwrap_or_default(),
                width: p.window.geometry().size.w,
                scale,
                in_use: self.focused.as_ref() == Some(&p.window),
                filled: p.restore.is_some(),
                hover: hover.filter(|part| matches!(part, Part::Close | Part::Fill)),
            };
            Bar::keep(&mut p.bar, look);
        }
    }

    pub fn draw(&mut self) {
        self.step();
        self.dirty = false;
        self.update_grid();
        let ring = self.update_ring();
        let scale = Scale::from(self.scale());
        let (camera, zoom) = (self.camera, self.camera.zoom);

        let mut hanging = Vec::new();
        if let CursorImageStatus::Surface(surface) = &self.cursor {
            if surface.alive() {
                let hotspot = with_states(surface, |states| {
                    let data = states.data_map.get::<Mutex<CursorImageAttributes>>();
                    data.and_then(|d| d.lock().ok().map(|d| d.hotspot)).unwrap_or_default()
                });
                hanging.push((surface.clone(), hotspot));
            }
        }
        if let Some(icon) = self.dnd_icon.as_ref().filter(|s| s.alive()) {
            hanging.push((icon.clone(), Point::default()));
        }
        let pointer = Point::<f64, Logical>::from((self.input.pointer.x, self.input.pointer.y));

        let named = match self.cursor {
            CursorImageStatus::Named(icon) if !self.backend.windowed() => {
                let size = 24.0 * self.scale();
                let found = self.scene.pointers.entry(icon).or_insert_with(|| picture(icon, size));
                found.clone()
            }
            _ => None,
        };

        self.update_bars();
        let (windows, focused) = (&self.windows, &self.focused);
        let (grid, around) = (self.scene.grid.clone(), self.scene.ring.clone());
        self.backend.show(&mut self.scene.damage, |renderer| {
            // The topmost first.
            let mut elements: Vec<Element> = Vec::new();
            if let Some(Picture { buffer, size, hotspot }) = &named {
                let at = pointer.to_physical(scale) - *hotspot;
                // One pixel of the theme's is one of the screen's.
                let size = Point::<i32, Physical>::from(*size).to_f64().to_logical(scale);
                let size = (size.x.round() as i32, size.y.round() as i32).into();
                let drawn = MemoryRenderBufferRenderElement::from_buffer(
                    renderer, at.to_i32_round::<i32>().to_f64(), buffer, None, None,
                    Some(size), Kind::Cursor,
                );
                match drawn {
                    Ok(drawn) => elements.push(drawn.into()),
                    Err(e) => tracing::warn!("the pointer is not drawn: {e}"),
                }
            }
            for (surface, hotspot) in &hanging {
                let at = (pointer - hotspot.to_f64()).to_physical(scale).to_i32_round();
                elements.extend(render_elements_from_surface_tree(
                    renderer, surface, at, scale, 1.0, Kind::Cursor,
                ));
            }
            for p in windows.iter().rev() {
                let Some(at) = p.at else { continue };
                let origin = at - p.window.geometry().loc;
                let corner = Point::<f64, Logical>::from((
                    origin.x as f64 - camera.x,
                    origin.y as f64 - camera.y,
                ));
                let corner: Point<i32, Physical> = corner.to_physical(scale).to_i32_round();
                if ring && focused.as_ref() == Some(&p.window) {
                    elements.push(around.clone().into());
                }
                let parts: Vec<WaylandSurfaceRenderElement<GlesRenderer>> =
                    p.window.render_elements(renderer, corner, scale, 1.0);
                // Away from the camera's corner, by the zoom.
                elements.extend(parts.into_iter().map(|e| {
                    Element::Window(RescaleRenderElement::from_element(e, Point::default(), zoom))
                }));
                if let Some(bar) = p.bar.as_ref().filter(|_| p.bar_height() > 0) {
                    let corner = Point::<f64, Logical>::from((
                        at.x as f64 - camera.x,
                        (at.y - p.bar_height()) as f64 - camera.y,
                    ));
                    let drawn = MemoryRenderBufferRenderElement::from_buffer(
                        renderer, corner.to_physical(scale).to_i32_round::<i32>().to_f64(),
                        &bar.picture, None, None, Some(bar.size.into()), Kind::Unspecified,
                    );
                    match drawn {
                        Ok(e) => elements.push(Element::Bar(
                            RescaleRenderElement::from_element(e, Point::default(), zoom),
                        )),
                        Err(e) => tracing::warn!("a title bar is not drawn: {e}"),
                    }
                }
            }
            elements.push(grid.into());
            elements
        });
        self.send_frames();
    }

    /// Whether a picture is needed for the pointer to be seen where it is.
    pub fn draws_pointer(&self) -> bool {
        self.dnd_icon.is_some()
            || match self.cursor {
                CursorImageStatus::Hidden => false,
                CursorImageStatus::Named(_) => !self.backend.windowed(),
                CursorImageStatus::Surface(_) => true,
            }
    }

    /// The desktop Lemnis runs in draws the pointer, by name; one an app drew
    /// itself, Lemnis draws.
    pub fn show_cursor(&mut self, image: CursorImageStatus) {
        let named = match &image {
            CursorImageStatus::Named(icon) => Some(*icon),
            _ => None,
        };
        if self.scene.cursor != named || self.cursor != image {
            self.backend.set_cursor(named);
            self.scene.cursor = named;
            self.cursor = image;
            self.dirty = true;
        }
    }
}
