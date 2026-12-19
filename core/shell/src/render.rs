//! Drawing the canvas: its pattern, the windows at the camera's zoom with their
//! frames, the mark of the one in use, and what hangs on the pointer.

use std::time::Duration;
use smithay::reexports::calloop::{timer::{TimeoutAction, Timer}, LoopHandle};
use std::{collections::HashMap, sync::Mutex};

use lemnis_canvas::camera::grid_spacing;
use crate::arrange::Seen;
use lemnis_pixels::theme::{Num, Tone};
use lemnis_pixels::{mix, theme::Ground, Colour, UNIT};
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
            element::PixelShaderElement, GlesError, GlesPixelProgram, GlesRenderer, GlesTexProgram, Uniform,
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
    round::{self, Cut, Ring, Shadow},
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
    Cut=Cut,
    Ring=Ring,
    Shadow=Shadow,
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
uniform vec3 ground2;
uniform float blend;
// 1: a picture is behind, only the marks are drawn.
uniform float see;
uniform vec3 ink;
// Seconds, for what moves.
uniform float time;

float hash(vec2 v) {
    return fract(sin(dot(v, vec2(127.1, 311.7))) * 43758.5453);
}

// The signs: 5 by 7 dots, two rows of five bits in each number, the top row
// first (digits, katakana and marks, as the extension has them).
vec4 glyph(float n) {
    if (n < 0.5) return vec4(558.0, 697.0, 563.0, 14.0);
    if (n < 1.5) return vec4(196.0, 132.0, 132.0, 14.0);
    if (n < 2.5) return vec4(558.0, 272.0, 68.0, 31.0);
    if (n < 3.5) return vec4(287.0, 260.0, 560.0, 14.0);
    if (n < 4.5) return vec4(392.0, 298.0, 287.0, 8.0);
    if (n < 5.5) return vec4(63.0, 527.0, 560.0, 14.0);
    if (n < 6.5) return vec4(76.0, 481.0, 561.0, 14.0);
    if (n < 7.5) return vec4(543.0, 136.0, 66.0, 2.0);
    if (n < 8.5) return vec4(558.0, 465.0, 561.0, 14.0);
    if (n < 9.5) return vec4(558.0, 977.0, 272.0, 6.0);
    if (n < 10.5) return vec4(543.0, 404.0, 132.0, 2.0);
    if (n < 11.5) return vec4(272.0, 196.0, 133.0, 4.0);
    if (n < 12.5) return vec4(996.0, 561.0, 272.0, 4.0);
    if (n < 13.5) return vec4(992.0, 132.0, 132.0, 31.0);
    if (n < 14.5) return vec4(1000.0, 392.0, 298.0, 8.0);
    if (n < 15.5) return vec4(994.0, 594.0, 594.0, 25.0);
    if (n < 16.5) return vec4(996.0, 996.0, 132.0, 4.0);
    if (n < 17.5) return vec4(960.0, 562.0, 272.0, 6.0);
    if (n < 18.5) return vec4(962.0, 265.0, 264.0, 4.0);
    if (n < 19.5) return vec4(992.0, 528.0, 528.0, 31.0);
    if (n < 20.5) return vec4(1002.0, 330.0, 272.0, 4.0);
    if (n < 21.5) return vec4(96.0, 624.0, 272.0, 7.0);
    if (n < 22.5) return vec4(543.0, 136.0, 554.0, 0.0);
    if (n < 23.5) return vec4(994.0, 338.0, 66.0, 30.0);
    if (n < 24.5) return vec4(606.0, 789.0, 272.0, 6.0);
    if (n < 25.5) return vec4(14.0, 159.0, 132.0, 2.0);
    if (n < 26.5) return vec4(66.0, 194.0, 74.0, 2.0);
    if (n < 27.5) return vec4(132.0, 159.0, 68.0, 1.0);
    if (n < 28.5) return vec4(448.0, 0.0, 992.0, 0.0);
    if (n < 29.5) return vec4(543.0, 138.0, 42.0, 0.0);
    if (n < 30.5) return vec4(996.0, 136.0, 686.0, 4.0);
    if (n < 31.5) return vec4(68.0, 545.0, 561.0, 0.0);
    if (n < 32.5) return vec4(132.0, 330.0, 561.0, 0.0);
    if (n < 33.5) return vec4(543.0, 272.0, 68.0, 1.0);
    if (n < 34.5) return vec4(64.0, 261.0, 528.0, 0.0);
    if (n < 35.5) return vec4(996.0, 676.0, 149.0, 4.0);
    if (n < 36.5) return vec4(992.0, 272.0, 138.0, 8.0);
    if (n < 37.5) return vec4(0.0, 4.0, 128.0, 0.0);
    if (n < 38.5) return vec4(0.0, 31.0, 31.0, 0.0);
    if (n < 39.5) return vec4(672.0, 1006.0, 686.0, 0.0);
    if (n < 40.5) return vec4(128.0, 996.0, 132.0, 0.0);
    if (n < 41.5) return vec4(136.0, 34.0, 130.0, 8.0);
    if (n < 42.5) return vec4(130.0, 520.0, 136.0, 2.0);
    if (n < 43.5) return vec4(330.0, 351.0, 351.0, 10.0);
    return vec4(0.0);
}

// Digital rain: a grid of cells; in each column two drops fall, lighting
// cells that then fade. Each cell shows a sign that changes.
// How much of the ink, and how far towards white for the one that leads.
vec2 rain(vec2 p, vec2 cellsize) {
    vec2 cell = floor(p / cellsize);
    float rows = ceil(pixels.y / cellsize.y);
    float light = 0.0;
    float head = 0.0;
    for (int i = 0; i < 2; i++) {
        vec2 seed = vec2(cell.x, float(i) * 37.0 + 5.0);
        float speed = 5.0 + 11.0 * hash(seed);
        float trail = 8.0 + 22.0 * hash(seed + 3.3);
        float cycle = rows + trail + 20.0 * hash(seed + 9.1);
        float front = mod(time * speed + cycle * hash(seed + 1.7), cycle);
        float behind = front - cell.y;
        if (behind >= 0.0 && behind < trail) {
            light = max(light, pow(1.0 - behind / trail, 1.35) * (i == 0 ? 1.0 : 0.7));
            head = max(head, 1.0 - step(1.0, behind));
        }
    }
    if (light <= 0.0) return vec2(0.0);
    vec2 inside = p / cellsize - cell;
    vec2 at = floor((inside - vec2(0.12, 0.08)) / vec2(0.76, 0.84) * vec2(5.0, 7.0));
    if (at.x < 0.0 || at.x > 4.0 || at.y < 0.0 || at.y > 6.0) return vec2(0.0);
    float rate = head > 0.5 ? 9.0 : 0.15 + 1.6 * pow(hash(cell + 21.0), 3.0);
    float turn = floor(time * rate + 10.0 * hash(cell + 4.4));
    vec4 sign = glyph(floor(hash(cell + vec2(turn * 0.37, turn * 0.91)) * 44.0));
    float two = floor(at.y / 2.0);
    float rows_of = two < 0.5 ? sign.x : two < 1.5 ? sign.y : two < 2.5 ? sign.z : sign.w;
    // Mirrored, as in the film.
    float bit = 4.0 - at.x + 5.0 * mod(at.y, 2.0);
    float dot = mod(floor(rows_of / exp2(bit) + 0.001), 2.0);
    return vec2(light * dot, head);
}

// How far the pixel is past the mark nearest to it; below 0 before it.
vec2 past(vec2 p) {
    vec2 nearest = floor((p + offset) / spacing + 0.5) * spacing - offset;
    return p - floor(nearest + 0.5);
}

void main() {
    vec2 p = floor(v_coords * pixels);
    vec2 d = past(p);
    vec2 on = step(0.0, d) * step(d, vec2(mark - 1.0));
    vec2 around = step(-mark, d) * step(d, vec2(2.0 * mark - 1.0));
    float shown = 0.0;
    float head = 0.0;
    if (pattern > 5.5) {
        // Cells of 14 by 20 of the screen's pixels, larger on a finer one.
        vec2 lit = rain(p, vec2(7.0, 10.0) * mark);
        shown = lit.x;
        head = lit.y;
    } else if (pattern > 4.5) {
        float along = mod(p.x + p.y + offset.x + offset.y, spacing);
        shown = step(along, mark - 1.0);
    } else if (pattern > 3.5) {
        vec2 cell = floor((p + offset) / spacing + 0.5);
        shown = mod(cell.x + cell.y, 2.0) * 0.5;
    }
    else if (pattern > 2.5) shown = max(on.x, on.y);
    else if (pattern > 1.5) shown = max(on.x * around.y, on.y * around.x);
    else if (pattern > 0.5) shown = on.x * on.y;
    float t = 0.0;
    if (blend > 2.5) t = (v_coords.x + v_coords.y) / 2.0;
    else if (blend > 1.5) t = v_coords.x;
    else if (blend > 0.5) t = v_coords.y;
    vec3 back = mix(ground, ground2, t);
    vec3 mark_colour = mix(ink, vec3(1.0), head * 0.65);
    vec4 colour = see > 0.5 ? vec4(mark_colour, 1.0) * min(shown * 2.0, 1.0) : vec4(mix(back, mark_colour, shown), 1.0);
    gl_FragColor = colour * alpha;
}
"#;

pub struct Scene {
    damage: OutputDamageTracker,
    grid: PixelShaderElement,
    grid_is: Option<([f32; 6], &'static lemnis_pixels::Theme, bool)>,
    /// The canvas without its marks: around a picture that does not fill it.
    back: PixelShaderElement,
    pub crisp: GlesTexProgram,
    /// For windows with round corners, and their lines.
    cut: GlesTexProgram,
    ring: GlesPixelProgram,
    shadow: GlesPixelProgram,
    pub words: Words,
    /// Of the mark around the window in use.
    marks: [Id; 8],
    /// Of what is over the windows while one is moved.
    moving: Vec<Id>,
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
            colour("ground"), colour("ground2"), float("blend"), float("time"), float("see"), colour("ink"),
        ])?;
        let (cut, ring) = round::programs(renderer)?;
        Ok(Self {
            cut,
            ring,
            shadow: round::shadow_program(renderer)?,
            damage: OutputDamageTracker::from_output(output),
            grid: PixelShaderElement::new(
                grid.clone(), Rectangle::default(), None, 1.0, vec![], Kind::Unspecified,
            ),
            back: PixelShaderElement::new(grid, Rectangle::default(), None, 1.0, vec![], Kind::Unspecified),
            grid_is: None,
            crisp: picture::program(renderer)?,
            words: Words::default(),
            marks: std::array::from_fn(|_| Id::new()),
            moving: Vec::new(),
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
    /// Of the window's corners below, on the screen; none for square ones.
    round: f64,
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
        let line = bar::edge(p.theme);
        let edge = long(line).max(1);
        let top = far(at.y - p.bar_height(), camera.1);
        // An odd width leaves half a pixel over; the line on the right has it.
        let over = long(p.bar.as_ref().map_or(0, |b| b.width - size.w - 2 * line).max(0));
        let bar = Rectangle::new(
            (window.loc.x - edge, top).into(),
            (window.size.w + 2 * edge + over, window.loc.y - top).into(),
        );
        Self { window, bar, edge, round: 0.0 }
    }

    fn bottom(&self) -> i32 {
        self.window.loc.y + self.window.size.h
    }

    /// Left, right and below; the bar has its own above.
    fn lines(&self) -> [Rectangle<i32, Physical>; 3] {
        let (w, b) = (self.window, self.bar);
        let right = w.loc.x + w.size.w;
        // Round corners have lines of their own.
        let r = self.round.ceil() as i32;
        let (start, end) = if r > 0 { (w.loc.x + r, right - r) } else { (b.loc.x, b.loc.x + b.size.w) };
        [
            area(b.loc.x, w.loc.y, w.loc.x, self.bottom() - r),
            area(right, w.loc.y, b.loc.x + b.size.w, self.bottom() - r),
            area(start, self.bottom(), end, self.bottom() + self.edge),
        ]
    }

    /// All of the window with its bar and line.
    fn outline(&self) -> Rectangle<i32, Physical> {
        let (left, top) = (self.bar.loc.x, self.bar.loc.y);
        area(left, top, left + self.bar.size.w, self.bottom() + self.edge)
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
    cut: &'a GlesTexProgram,
    ring: &'a GlesPixelProgram,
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
        let mut frame = Frame::of(p, at, self.camera, scale.x, zoom);
        // Round below as the bar is above, in themes with round corners.
        let round = p.bar_height() > 0 && !p.fullscreen;
        if round {
            let outer = self.theme.radius(bar::height(self.theme) / UNIT) * UNIT as f64 * scale.x * zoom;
            frame.round = (outer - frame.edge as f64).max(0.0);
        }
        above(&frame, elements);
        let parts: Vec<WaylandSurfaceRenderElement<GlesRenderer>> =
            p.window.render_elements(renderer, corner, scale, 1.0);
        let own = p.window.toplevel().map(|t| Id::from_wayland_resource(t.wl_surface()));
        // Away from the camera's corner, by the zoom.
        elements.extend(parts.into_iter().map(|e| {
            let whole = Some(smithay::backend::renderer::element::Element::id(&e)) == own.as_ref();
            let e = RescaleRenderElement::from_element(e, Point::default(), zoom);
            match whole && frame.round > 0.0 {
                true => Element::Cut(Cut::new(e, frame.window, frame.round, self.cut.clone())),
                false => Element::Window(e),
            }
        }));
        if let Some(bar) = p.bar.as_ref().filter(|_| p.bar_height() > 0) {
            if let Some((title, x)) = &bar.title {
                let x = frame.bar.loc.x + (*x as f64 * scale.x * zoom).round() as i32;
                let (w, h) = title.size;
                let by = zoom / bar.zoom();
                let size = ((w as f64 * by).round() as i32, (h as f64 * by).round() as i32);
                let area = Rectangle::new((x, frame.bar.loc.y).into(), size.into());
                elements.push(title.at(area, self.crisp).into());
            }
            elements.push(bar.picture.at(frame.bar, self.crisp).into());
            let colour = self.theme.edge(used);
            for (id, area) in p.lines.iter().zip(frame.lines()) {
                elements.push(plain(id, area, colour));
            }
            if frame.round > 0.0 {
                let thick = (frame.edge, frame.edge);
                for (id, right) in p.lines[5..].iter().zip([false, true]) {
                    elements.push(Element::Ring(Ring::new(id, frame.window, frame.round, thick, right, colour, self.ring)));
                }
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
        for p in &mut self.windows {
            p.theme = theme;
        }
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

    /// While the canvas rains it is drawn thirty times a second; not under a
    /// window that fills the screen, nor behind the lock.
    pub fn keep_raining(handle: &LoopHandle<'static, Lemnis>) -> Result<(), Box<dyn std::error::Error>> {
        handle.insert_source(Timer::immediate(), |_, _, state: &mut Lemnis| {
            let covered = state.focused.as_ref().and_then(|w| state.placed(w)).is_some_and(|p| p.fullscreen);
            #[cfg(feature = "screen")]
            let covered = covered || state.locked();
            let rains = state.theme.pattern == Ground::Rain && !covered;
            state.dirty |= rains;
            TimeoutAction::ToDuration(Duration::from_millis(if rains { 33 } else { 500 }))
        })?;
        Ok(())
    }

    fn update_grid(&mut self) {
        let (area, scale, camera) = (self.area(), self.scale(), self.camera);
        let theme = self.theme;
        let spacing = grid_spacing(camera.zoom) * theme.spacing.clamp(1, 4) as f64;
        let picture = !theme.picture.is_empty() && self.backdrop.is_shown();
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
            scale.round().max(1.0) as f32 * match theme.weight {
                1..=3 => theme.weight as f32,
                _ if matches!(theme.pattern, Ground::Lines | Ground::Slants) => 1.0,
                _ => 2.0,
            },
        ];
        // The rain falls: drawn anew each time it is asked for. It does not
        // move with the view.
        let is = match theme.pattern {
            Ground::Rain => [is[0], is[1], 0.0, 0.0, self.start.elapsed().as_secs_f32() % 3600.0, is[5]],
            _ => is,
        };
        if self.scene.grid_is == Some((is, theme, picture)) {
            return;
        }
        self.scene.grid_is = Some((is, theme, picture));
        let (pattern, ink) = match theme.pattern {
            Ground::Plain => (0.0, theme.ground),
            Ground::Dots => (1.0, theme.dot),
            Ground::Crosses => (2.0, theme.dot),
            Ground::Lines | Ground::Slants => (if theme.pattern == Ground::Lines { 3.0 } else { 5.0 }, mix(theme.ground, theme.dot, 0.5)),
            Ground::Board => (4.0, theme.dot),
            Ground::Rain => (6.0, theme.dot),
        };
        let blend = theme.blend as usize as f32;
        let full = Rectangle::from_size((area.width.ceil() as i32, area.height.ceil() as i32).into());
        let uniforms = |pattern: f32, see: bool| vec![
            Uniform::new("pixels", (is[0], is[1])),
            Uniform::new("offset", (is[2], is[3])),
            Uniform::new("spacing", is[4]),
            Uniform::new("mark", is[5]),
            Uniform::new("pattern", pattern),
            Uniform::new("ground", rgb(theme.ground)),
            Uniform::new("ground2", rgb(theme.ground2)),
            Uniform::new("blend", blend),
            Uniform::new("see", if see { 1.0 } else { 0.0 }),
            Uniform::new("ink", rgb(ink)),
            Uniform::new("time", if theme.pattern == Ground::Rain { is[4] } else { 0.0 }),
        ];
        // On a picture it is not opaque: what is under it is drawn.
        self.scene.grid.resize(full, (!picture).then(|| vec![full]));
        // On a picture without the pattern on it, nothing at all.
        let pattern = if picture && !theme.over { 0.0 } else { pattern };
        self.scene.grid.update_uniforms(uniforms(pattern, picture));
        self.scene.back.resize(full, Some(vec![full]));
        self.scene.back.update_uniforms(uniforms(0.0, false));
    }

    fn update_bars(&mut self) {
        let (scale, theme) = (self.scale(), self.theme);
        let zoom = bar::zoom_for(theme, self.camera.zoom);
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
                zoom,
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
        let backdrop = self.backdrop();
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
        // Topmost first: the marks, the picture, the canvas around it.
        let canvas: Vec<Element> = match backdrop {
            Some(picture) => vec![grid.into(), Element::Crisp(picture), self.scene.back.clone().into()],
            None => vec![grid.into()],
        };
        let (crisp, marks) = (self.scene.crisp.clone(), self.scene.marks.clone());
        if self.scene.moving.len() < self.marks.len() {
            self.scene.moving.resize_with(self.marks.len(), Id::new);
        }
        let moving: Vec<(Id, Seen)> = self.scene.moving.iter().cloned().zip(self.marks.iter().copied()).collect();
        let (cut, ring) = (self.scene.cut.clone(), self.scene.ring.clone());
        let shade_of = self.scene.shadow.clone();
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
                elements.extend(canvas);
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
            for (id, mark) in &moving {
                let px = |v: f64| (v * scale.x).round() as i32;
                let a = mark.area;
                let area = Rectangle::new((px(a.x), px(a.y)).into(), (px(a.width).max(1), px(a.height).max(1)).into());
                let [r, g, b] = rgb(theme.accent);
                // Premultiplied, as all of them are.
                let colour = Color32F::new(r * mark.alpha, g * mark.alpha, b * mark.alpha, mark.alpha);
                let commit = (px(a.x) as usize).wrapping_mul(31).wrapping_add(px(a.y) as usize).wrapping_mul(31)
                    .wrapping_add(px(a.width + a.height) as usize).wrapping_add(theme.accent as usize);
                elements.push(SolidColorRenderElement::new(id.clone(), area, commit, colour, Kind::Unspecified).into());
            }
            for p in windows.iter().rev() {
                let view = View { camera: (camera.x, camera.y), zoom, scale, theme, crisp: &crisp, cut: &cut, ring: &ring };
                let used = focused.as_ref() == Some(&p.window);
                let Some(frame) = view.window(renderer, p, used, &mut elements, |frame, elements| {
                    let handles = false;
                    // Round windows have their own line, and a line of squares
                    // would not follow it.
                    let marked = used && theme.radius(bar::height(theme) / UNIT) == 0.0;
                    for (id, area) in marks.iter().zip(frame.marks(scale.x, handles)).filter(|_| marked) {
                        elements.push(plain(id, area, theme.focus()));
                    }
                }) else { continue };
                if theme.shadow && p.bar_height() > 0 {
                    let unit = UNIT as f64 * scale.x * zoom;
                    let far = theme.n(Num::ShadowOffset) as f64 * unit;
                    let soft = theme.n(Num::ShadowSoft) as f64 * unit;
                    if far > 0.0 || soft > 0.0 {
                        let round = theme.radius(bar::height(theme) / UNIT) * unit;
                        let shadow = Shadow::new(&p.lines[3], frame.outline(), round, far, soft, theme.tone(Tone::Shadow), &shade_of);
                        elements.push(Element::Shadow(shadow));
                    }
                }
            }
            elements.extend(canvas);
            let alone = shot.as_ref().and_then(|job| job.of.clone());
            match shot {
                // By itself and as big as it is, wherever the view is.
                Some(job) if alone.is_some() => {
                    let window = windows.iter().find(|p| Some(&p.window) == alone.as_ref());
                    if let Some((p, r)) = window.and_then(|p| Some((p, p.rect()?))) {
                        let mut alone = Vec::new();
                        let view = View { camera: (r.x, r.y), zoom: 1.0, scale, theme, crisp: &crisp, cut: &cut, ring: &ring };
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
