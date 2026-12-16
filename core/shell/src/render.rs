//! Drawing the canvas: its pattern, the windows at the camera's zoom with their
//! frames, the mark of the one in use, and what hangs on the pointer.

use std::{collections::HashMap, sync::Mutex};

use lemnis_canvas::camera::grid_spacing;
use lemnis_pixels::{mix, theme::{Ground, Mark}, Colour, UNIT};
use lemnis_words::Words;
use smithay::{
    backend::allocator::Fourcc,
    backend::renderer::{
        damage::OutputDamageTracker,
        element::{
            memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
            solid::SolidColorRenderElement,
            surface::{render_elements_from_surface_tree, WaylandSurfaceRenderElement},
            utils::RescaleRenderElement,
            AsRenderElements, Id, Kind,
        },
        gles::{
            element::PixelShaderElement, GlesError, GlesRenderer, GlesTexProgram, Uniform,
            UniformName, UniformType,
        },
        Color32F,
    },
    input::pointer::{CursorIcon, CursorImageAttributes, CursorImageStatus},
    output::Output,
    utils::{IsAlive, Logical, Physical, Point, Rectangle, Scale, Transform},
    wayland::{compositor::with_states, shell::xdg::XdgToplevelSurfaceData},
};

use crate::{
    bar::{self, Bar, Look, Part},
    picture::{self, Crisp},
    state::{Lemnis, Placed},

};

smithay::backend::renderer::element::render_elements! {
    pub Element<=GlesRenderer>;
    Window=RescaleRenderElement<WaylandSurfaceRenderElement<GlesRenderer>>,
    Crisp=Crisp,
    Plain=SolidColorRenderElement,
    Pointer=WaylandSurfaceRenderElement<GlesRenderer>,
    Shape=PixelShaderElement,
    Named=MemoryRenderBufferRenderElement<GlesRenderer>,
}

/// Marks on whole screen pixels, counted from the element's top left.
const GRID: &str = r#"
precision highp float;
varying vec2 v_coords;
uniform vec2 size;
uniform float alpha;
uniform vec2 pixels;
uniform vec2 offset;
uniform float spacing;
uniform float mark;
uniform float pattern;
uniform vec3 ground;
uniform vec3 ink;

// How far the pixel is past the mark nearest to it; below 0 before it.
vec2 past(vec2 p) {
    vec2 nearest = floor((p + offset) / spacing + 0.5) * spacing - offset;
    return p - floor(nearest + 0.5);
}

void main() {
    vec2 d = past(floor(v_coords * pixels));
    vec2 on = step(0.0, d) * step(d, vec2(mark - 1.0));
    vec2 around = step(-mark, d) * step(d, vec2(2.0 * mark - 1.0));
    float shown = 0.0;
    if (pattern > 2.5) shown = max(on.x, on.y);
    else if (pattern > 1.5) shown = max(on.x * around.y, on.y * around.x);
    else if (pattern > 0.5) shown = on.x * on.y;
    gl_FragColor = vec4(mix(ground, ink, shown), 1.0) * alpha;
}
"#;

pub struct Scene {
    damage: OutputDamageTracker,
    grid: PixelShaderElement,
    grid_is: Option<([f32; 6], &'static str)>,
    pub crisp: GlesTexProgram,
    pub words: Words,
    /// Of the mark around the window in use.
    marks: [Id; 8],
    cursor: Option<CursorIcon>,
    /// The theme's pictures of the pointer, as they were asked for.
    pointers: HashMap<CursorIcon, Option<Pointer>>,
}

impl Scene {
    pub fn new(renderer: &mut GlesRenderer, output: &Output) -> Result<Self, GlesError> {
        let float = |name| UniformName::new(name, UniformType::_1f);
        let pair = |name| UniformName::new(name, UniformType::_2f);
        let colour = |name| UniformName::new(name, UniformType::_3f);
        let grid = renderer.compile_custom_pixel_shader(GRID, &[
            pair("pixels"), pair("offset"), float("spacing"), float("mark"), float("pattern"),
            colour("ground"), colour("ink"),
        ])?;
        Ok(Self {
            damage: OutputDamageTracker::from_output(output),
            grid: PixelShaderElement::new(
                grid, Rectangle::default(), None, 1.0, vec![], Kind::Unspecified,
            ),
            grid_is: None,
            crisp: picture::program(renderer)?,
            words: Words::default(),
            marks: std::array::from_fn(|_| Id::new()),
            cursor: None,
            pointers: HashMap::new(),
        })
    }
}

#[derive(Clone)]
struct Pointer {
    buffer: MemoryRenderBuffer,
    size: (i32, i32),
    hotspot: Point<f64, Physical>,
}

/// The pointer's picture from the theme (XCURSOR_THEME), for a size in pixels.
/// One that moves is still for now.
fn from_theme(icon: CursorIcon, chosen: Option<String>, size: f64) -> Option<Pointer> {
    let names = chosen.into_iter().chain(std::env::var("XCURSOR_THEME"));
    let path = names.chain(["default".into(), "Adwaita".into()]).find_map(|theme| {
        let theme = xcursor::CursorTheme::load(&theme);
        let names = std::iter::once(icon.name()).chain(icon.alt_names().iter().copied());
        names.chain(["default", "left_ptr"]).find_map(|name| theme.load_icon(name))
    });
    let images = path.and_then(|p| std::fs::read(p).ok()).and_then(|f| xcursor::parser::parse_xcursor(&f));
    let image = images?.into_iter().min_by_key(|i| (i.size as f64 - size).abs() as u32)?;
    let (width, height) = (image.width as i32, image.height as i32);
    Some(Pointer {
        buffer: MemoryRenderBuffer::from_slice(
            &image.pixels_rgba, Fourcc::Argb8888, (width, height), 1, Transform::Normal, None,
        ),
        size: (width, height),
        hotspot: (image.xhot as f64, image.yhot as f64).into(),
    })
}

/// Where a window and what is around it are on the screen, in its pixels.
struct Frame {
    /// What the app draws, but for its shadow.
    window: Rectangle<i32, Physical>,
    /// With the line on both sides, and above.
    bar: Rectangle<i32, Physical>,
    /// How thick the line is.
    edge: i32,
}

impl Frame {
    fn of(p: &Placed, at: Point<i32, Logical>, camera: (f64, f64), scale: f64, zoom: f64) -> Self {
        // Rounded as the window's own drawing is, or a gap would show.
        let far = |v: i32, camera: f64| (((v as f64 - camera) * scale).round() * zoom).round() as i32;
        let long = |v: i32| ((v as f64 * scale).round() * zoom).round() as i32;
        let size = p.window.geometry().size;
        let window = Rectangle::new(
            (far(at.x, camera.0), far(at.y, camera.1)).into(),
            (long(size.w), long(size.h)).into(),
        );
        let edge = long(bar::EDGE).max(1);
        let top = far(at.y - p.bar_height(), camera.1);
        // An odd width leaves half a pixel over; the line on the right has it.
        let over = long(p.bar.as_ref().map_or(0, |b| b.width - size.w - 2 * bar::EDGE).max(0));
        let bar = Rectangle::new(
            (window.loc.x - edge, top).into(),
            (window.size.w + 2 * edge + over, window.loc.y - top).into(),
        );
        Self { window, bar, edge }
    }

    fn bottom(&self) -> i32 {
        self.window.loc.y + self.window.size.h
    }

    /// Left, right and below; the bar has its own above.
    fn lines(&self) -> [Rectangle<i32, Physical>; 3] {
        let (w, b) = (self.window, self.bar);
        let right = w.loc.x + w.size.w;
        [
            area(b.loc.x, w.loc.y, w.loc.x, self.bottom()),
            area(right, w.loc.y, b.loc.x + b.size.w, self.bottom()),
            area(b.loc.x, self.bottom(), b.loc.x + b.size.w, self.bottom() + self.edge),
        ]
    }

    /// To the right and below, as if it were a sheet a little above the canvas.
    fn shadow(&self, unit: f64) -> [Rectangle<i32, Physical>; 2] {
        let by = (4.0 * UNIT as f64 * unit).round() as i32;
        let (left, top) = (self.bar.loc.x, self.bar.loc.y);
        let (right, bottom) = (left + self.bar.size.w, self.bottom() + self.edge);
        [
            area(right, top + by, right + by, bottom + by),
            area(left + by, bottom, right, bottom + by),
        ]
    }

    /// The mark of the window in use: as thick on the screen at any zoom. The
    /// last four are its corners, of no size where there are none.
    fn marks(&self, scale: f64, handles: bool) -> [Rectangle<i32, Physical>; 8] {
        let thick = (UNIT as f64 * scale).round().max(1.0) as i32;
        // A window with a bar of its own has no line for it to be around.
        let out = if self.window.loc.y > self.bar.loc.y { self.edge } else { 0 };
        let top = if out > 0 { self.bar.loc.y } else { self.window.loc.y };
        let right = if out > 0 { self.bar.loc.x + self.bar.size.w } else { self.window.loc.x + self.window.size.w };
        let (l, t) = (self.window.loc.x - out, top);
        let (r, b) = (right, self.bottom() + out);
        let corner = |x: i32, y: i32| match handles {
            true => area(x - 2 * thick, y - 2 * thick, x + 3 * thick, y + 3 * thick),
            false => Rectangle::default(),
        };
        [
            area(l - thick, t - thick, r + thick, t),
            area(l - thick, b, r + thick, b + thick),
            area(l - thick, t, l, b),
            area(r, t, r + thick, b),
            corner(l - thick, t - thick),
            corner(r, t - thick),
            corner(l - thick, b),
            corner(r, b),
        ]
    }
}

fn area(left: i32, top: i32, right: i32, bottom: i32) -> Rectangle<i32, Physical> {
    Rectangle::new((left, top).into(), ((right - left).max(0), (bottom - top).max(0)).into())
}

fn rgb(c: Colour) -> [f32; 3] {
    [c >> 16 & 255, c >> 8 & 255, c & 255].map(|v| v as f32 / 255.0)
}

/// A place in one colour. The colour is its version, so that a change is seen.
fn plain(id: &Id, area: Rectangle<i32, Physical>, colour: Colour) -> Element {
    let [r, g, b] = rgb(colour);
    SolidColorRenderElement::new(
        id.clone(), area, colour as usize, Color32F::new(r, g, b, 1.0), Kind::Unspecified,
    )
    .into()
}

/// From where, and how, windows are drawn.
struct View<'a> {
    camera: (f64, f64),
    zoom: f64,
    scale: Scale<f64>,
    theme: &'a lemnis_pixels::Theme,
    crisp: &'a GlesTexProgram,
}

impl View<'_> {
    /// A window and its frame, after what `above` puts there.
    fn window(
        &self,
        renderer: &mut GlesRenderer,
        p: &Placed,
        used: bool,
        elements: &mut Vec<Element>,
        above: impl FnOnce(&Frame, &mut Vec<Element>),
    ) -> Option<Frame> {
        let (at, zoom, scale) = (p.at?, self.zoom, self.scale);
        let origin = at - p.window.geometry().loc;
        let corner = Point::<f64, Logical>::from((
            origin.x as f64 - self.camera.0,
            origin.y as f64 - self.camera.1,
        ));
        let corner: Point<i32, Physical> = corner.to_physical(scale).to_i32_round();
        let frame = Frame::of(p, at, self.camera, scale.x, zoom);
        above(&frame, elements);
        let parts: Vec<WaylandSurfaceRenderElement<GlesRenderer>> =
            p.window.render_elements(renderer, corner, scale, 1.0);
        // Away from the camera's corner, by the zoom.
        elements.extend(parts.into_iter().map(|e| {
            Element::Window(RescaleRenderElement::from_element(e, Point::default(), zoom))
        }));
        if let Some(bar) = p.bar.as_ref().filter(|_| p.bar_height() > 0) {
            if let Some((title, x)) = &bar.title {
                let x = frame.bar.loc.x + (*x as f64 * scale.x * zoom).round() as i32;
                let (w, h) = title.size;
                let size = ((w as f64 * zoom).round() as i32, (h as f64 * zoom).round() as i32);
                let area = Rectangle::new((x, frame.bar.loc.y).into(), size.into());
                elements.push(title.at(area, self.crisp).into());
            }
            elements.push(bar.picture.at(frame.bar, self.crisp).into());
            for (id, area) in p.lines.iter().zip(frame.lines()) {
                elements.push(plain(id, area, self.theme.edge(used)));
            }
        }
        Some(frame)
    }
}

impl Lemnis {
    /// Draw all in another theme, and keep it for the next time.
    pub fn wear(&mut self, theme: &'static lemnis_pixels::Theme) {
        self.put_on(theme);
        if let Err(e) = crate::settings::keep("theme", theme.name) {
            tracing::warn!("the theme is not kept: {e}");
        }
    }

    pub fn put_on(&mut self, theme: &'static lemnis_pixels::Theme) {
        self.theme = theme;
        self.refit();
        self.dirty = true;
    }

    /// The theme of the pointer and its size, if they were chosen.
    pub fn pointer_look(&self) -> Option<(String, i32)> {
        let theme = self.settings.chosen("pointer-theme").filter(|t| !t.is_empty())?;
        Some((theme, self.settings.number("pointer-size", 8.0, 128.0) as i32))
    }

    /// They look otherwise now.
    pub fn forget_pointers(&mut self) {
        self.scene.pointers.clear();
        self.dirty = true;
    }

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
            scale.round().max(1.0) as f32 * if self.theme.pattern == Ground::Lines { 1.0 } else { 2.0 },
        ];
        if self.scene.grid_is == Some((is, self.theme.name)) {
            return;
        }
        self.scene.grid_is = Some((is, self.theme.name));
        let theme = self.theme;
        let (pattern, ink) = match theme.pattern {
            Ground::Plain => (0.0, theme.ground),
            Ground::Dots => (1.0, theme.dot),
            Ground::Crosses => (2.0, theme.dot),
            Ground::Lines => (3.0, mix(theme.ground, theme.dot, 0.5)),
        };
        let full = Rectangle::from_size((area.width.ceil() as i32, area.height.ceil() as i32).into());
        self.scene.grid.resize(full, Some(vec![full]));
        self.scene.grid.update_uniforms(vec![
            Uniform::new("pixels", (is[0], is[1])),
            Uniform::new("offset", (is[2], is[3])),
            Uniform::new("spacing", is[4]),
            Uniform::new("mark", is[5]),
            Uniform::new("pattern", pattern),
            Uniform::new("ground", rgb(theme.ground)),
            Uniform::new("ink", rgb(ink)),
        ]);
    }

    fn update_bars(&mut self) {
        let (scale, theme) = (self.scale(), self.theme);
        for p in self.windows.iter_mut().filter(|p| p.at.is_some() && p.bar_height() > 0) {
            let title = with_states(p.surface(), |states| {
                let data = states.data_map.get::<XdgToplevelSurfaceData>()?.lock().ok()?;
                data.title.clone().or(data.app_id.clone())
            });
            let hover = self.input.hover.as_ref().filter(|(w, _)| *w == p.window).map(|(_, part)| *part);
            let look = Look {
                theme,
                title: title.unwrap_or_default(),
                width: p.window.geometry().size.w,
                scale,
                in_use: self.focused.as_ref() == Some(&p.window),
                filled: p.restore.is_some(),
                hover: hover.filter(|part| matches!(part, Part::Close | Part::Fill)),
            };
            Bar::keep(&mut p.bar, look, &mut self.scene.words, self.backend.renderer());
        }
    }

    pub fn draw(&mut self) {
        self.step();
        self.dirty = false;
        self.update_grid();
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
                let size = self.settings.number("pointer-size", 8.0, 128.0) * self.scale();
                let chosen = self.settings.chosen("pointer-theme").filter(|t| !t.is_empty());
                let found = self.scene.pointers.entry(icon).or_insert_with(|| from_theme(icon, chosen, size));
                found.clone()
            }
            _ => None,
        };

        self.update_bars();
        self.update_ui();
        let mut ui: Vec<Crisp> = Vec::new();
        #[cfg(feature = "screen")]
        if !self.locked() {
            if let Err(e) = self.update_asked() {
                tracing::warn!("what is asked is not drawn: {e}");
            }
            let asked = self.asked.as_ref().and_then(|a| a.drawn());
            ui.extend(asked.into_iter().flat_map(|d| d.elements(&self.scene.crisp)));
        }
        ui.extend(self.notices.drawn().flat_map(|d| d.elements(&self.scene.crisp)));
        // Of these only the level when it is locked: see `shown_cards`.
        if !self.locked() {
            ui.extend(self.ui.elements(&self.scene.crisp));
        }
        let (shade, shot) = (self.shade(), self.wanted_shot());
        #[cfg(feature = "screen")]
        if self.locked() {
            if let Err(e) = self.update_lock() {
                tracing::warn!("the lock is not drawn: {e}");
            }
        }
        #[cfg(feature = "screen")]
        let lock: Option<Vec<Crisp>> = self.lock.as_ref()
            .map(|lock| lock.drawn().into_iter().flat_map(|d| d.elements(&self.scene.crisp)).collect());
        #[cfg(not(feature = "screen"))]
        let lock: Option<Vec<Crisp>> = None;
        let (windows, focused, theme) = (&self.windows, &self.focused, self.theme);
        let grid = self.scene.grid.clone();
        let (crisp, marks) = (self.scene.crisp.clone(), self.scene.marks.clone());
        self.backend.show(&mut self.scene.damage, |renderer| {
            // The topmost first.
            let mut elements: Vec<Element> = Vec::new();
            if let Some(Pointer { buffer, size, hotspot }) = &named {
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
            // Locked, the canvas is bare: no window, and nothing of the dock.
            if let Some(lock) = lock {
                elements.extend(ui.into_iter().chain(lock).map(Element::Crisp));
                elements.push(grid.into());
                return elements;
            }
            for (surface, hotspot) in &hanging {
                let at = (pointer - hotspot.to_f64()).to_physical(scale).to_i32_round();
                elements.extend(render_elements_from_surface_tree(
                    renderer, surface, at, scale, 1.0, Kind::Cursor,
                ));
            }
            // Of a picture of the screen, the pointer is no part.
            let pointers = elements.len();
            elements.extend(shade);
            elements.extend(ui.into_iter().map(Element::Crisp));
            for p in windows.iter().rev() {
                let view = View { camera: (camera.x, camera.y), zoom, scale, theme, crisp: &crisp };
                let used = focused.as_ref() == Some(&p.window);
                let Some(frame) = view.window(renderer, p, used, &mut elements, |frame, elements| {
                    let handles = theme.mark == Mark::Handles;
                    for (id, area) in marks.iter().zip(frame.marks(scale.x, handles)).filter(|_| used) {
                        elements.push(plain(id, area, theme.focus()));
                    }
                }) else { continue };
                if theme.shadow && p.bar_height() > 0 {
                    let colour = mix(theme.ground, 0x000000, if theme.light { 0.45 } else { 0.75 });
                    for (id, area) in p.lines[3..].iter().zip(frame.shadow(scale.x * zoom)) {
                        elements.push(plain(id, area, colour));
                    }
                }
            }
            elements.push(grid.into());
            let alone = shot.as_ref().and_then(|job| job.of.clone());
            match shot {
                // By itself and as big as it is, wherever the view is.
                Some(job) if alone.is_some() => {
                    let window = windows.iter().find(|p| Some(&p.window) == alone.as_ref());
                    if let Some((p, r)) = window.and_then(|p| Some((p, p.rect()?))) {
                        let mut alone = Vec::new();
                        let view = View { camera: (r.x, r.y), zoom: 1.0, scale, theme, crisp: &crisp };
                        view.window(renderer, p, true, &mut alone, |_, _| {});
                        let px = |v: f64| (v * scale.x).round() as i32;
                        job.sized((px(r.width), px(r.height))).run(renderer, &alone);
                    }
                }
                Some(job) => job.run(renderer, &elements[pointers..]),
                None => {}
            }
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
