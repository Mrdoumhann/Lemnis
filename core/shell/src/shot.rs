//! Pictures of the screen: all of it, the window in use, or what is drawn
//! around. Kept in the user's folder for pictures, and copied.

use std::{
    fs,
    io::{self, Write},
    os::fd::{AsRawFd, OwnedFd},
    path::{Path, PathBuf},
    sync::Arc,
};

use lemnis_canvas::{Point, Rect};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            damage::OutputDamageTracker,
            element::{solid::SolidColorRenderElement, Id, Kind},
            gles::{GlesRenderer, GlesTexture},
            Bind, Color32F, ExportMem, Offscreen,
        },
    },
    desktop::Window,
    reexports::calloop::channel::{self, Sender},
    utils::{Physical, Rectangle, Size, Transform},
    wayland::selection::data_device::set_data_device_selection,
};

use crate::{
    backend::BEHIND,
    clock,
    notices::{Notice, Stay},
    render::Element,
    state::{Hit, Lemnis},
};

/// Less than this is a click, not a drag.
const CLICK: f64 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Of {
    Screen,
    Window,
    /// What the user draws around, or the window that is clicked.
    Part,
}

type Copied = Arc<Vec<u8>>;

enum Wanted {
    /// Of the screen, in its pixels.
    Part(Rectangle<i32, Physical>),
    /// By itself, at its own size.
    Window(Window),
}

#[derive(Default)]
pub struct Shot {
    /// To be taken with the next picture that is drawn.
    wanted: Option<Wanted>,
    /// The user is choosing a part; from where, once the button is down.
    picking: Option<Option<Point>>,
    /// Of the shade around that part, and its line.
    ids: Option<[Id; 8]>,
    done: Option<Sender<Result<(PathBuf, Copied), String>>>,
}

pub fn listen(state: &mut Lemnis) -> Result<(), Box<dyn std::error::Error>> {
    let (sender, receiver) = channel::channel();
    state.handle.insert_source(receiver, |event, _, state| {
        if let channel::Event::Msg(done) = event {
            state.kept(done);
        }
    })?;
    state.shot.done = Some(sender);
    Ok(())
}

impl Lemnis {
    pub fn picking(&self) -> bool {
        self.shot.picking.is_some()
    }

    /// Whether the button is down for it.
    pub fn picks_from(&self) -> bool {
        matches!(self.shot.picking, Some(Some(_)))
    }

    pub fn take(&mut self, of: Of) {
        self.shot.picking = None;
        match of {
            Of::Part => self.shot.picking = Some(None),
            Of::Screen => self.want(self.area()),
            Of::Window => self.want_window(self.focused.clone()),
        }
        self.dirty = true;
        self.refresh_pointer();
    }

    /// Neither chosen nor taken.
    #[cfg(feature = "screen")]
    pub fn forget_shot(&mut self) {
        self.shot.wanted = None;
        self.stop_picking();
    }

    pub fn stop_picking(&mut self) {
        self.shot.picking = None;
        self.dirty = true;
        self.refresh_pointer();
    }

    pub fn pick(&mut self, pressed: bool) {
        let here = self.input.pointer;
        if pressed {
            self.shot.picking = Some(Some(here));
            return;
        }
        let Some(Some(from)) = self.shot.picking else { return };
        let part = around(from, here);
        self.stop_picking();
        if part.width.max(part.height) >= CLICK {
            return self.want(part);
        }
        let window = match self.hit(self.camera.to_world(here)) {
            Some(Hit::App(window, ..) | Hit::Bar(window, _)) => Some(window),
            None => None,
        };
        self.want_window(window);
    }

    /// None: there is none, so all of the screen.
    fn want_window(&mut self, window: Option<Window>) {
        match window {
            Some(window) => {
                self.clear_own();
                self.shot.wanted = Some(Wanted::Window(window));
                self.dirty = true;
            }
            None => self.want(self.area()),
        }
    }

    /// A part of the screen, in its units.
    fn want(&mut self, part: Rect) {
        let (scale, area) = (self.scale(), self.area());
        let px = |v: f64, most: f64| (v.clamp(0.0, most) * scale).round() as i32;
        let (left, top) = (px(part.x, area.width), px(part.y, area.height));
        let (right, bottom) = (px(part.x + part.width, area.width), px(part.y + part.height, area.height));
        if right > left && bottom > top {
            // That the last one was taken is not for this one.
            self.clear_own();
            let part = Rectangle::new((left, top).into(), (right - left, bottom - top).into());
            self.shot.wanted = Some(Wanted::Part(part));
            self.dirty = true;
        }
    }

    pub fn wanted_shot(&mut self) -> Option<Job> {
        let size = self.output.current_mode()?.size;
        let (part, of) = match self.shot.wanted.take()? {
            Wanted::Part(part) => (part, None),
            Wanted::Window(window) => (Rectangle::from_size(size), Some(window)),
        };
        Some(Job { part, size, of, scale: self.scale(), done: self.shot.done.clone()? })
    }

    /// What is left out, darker, and a line around the rest.
    pub fn shade(&mut self) -> Vec<Element> {
        let Some(from) = self.shot.picking else { return Vec::new() };
        let (scale, area) = (self.scale(), self.area());
        let part = from.map_or(Rect::new(0.0, 0.0, 0.0, 0.0), |from| around(from, self.input.pointer));
        let px = |v: f64| (v * scale).round() as i32;
        let (w, h) = (px(area.width), px(area.height));
        let (l, t, r, b) = (px(part.x), px(part.y), px(part.x + part.width), px(part.y + part.height));
        let ids = self.shot.ids.get_or_insert_with(|| std::array::from_fn(|_| Id::new()));
        let thick = px(lemnis_pixels::UNIT as f64).max(1);
        let boxes = [
            (l - thick, t - thick, r + thick, t), (l - thick, b, r + thick, b + thick),
            (l - thick, t, l, b), (r, t, r + thick, b),
            (0, 0, w, t), (0, b, w, h), (0, t, l, b), (r, t, w, b),
        ];
        // The same in all themes: it is over a still of the screen.
        let line: u32 = 0x189fe0;
        let [red, green, blue] = [line >> 16 & 255, line >> 8 & 255, line & 255].map(|v| v as f32 / 255.0);
        ids.iter().zip(boxes).enumerate()
            .filter(|(i, _)| *i >= 4 || from.is_some())
            .map(|(i, (id, (l, t, r, b)))| {
                let colour = if i < 4 { Color32F::new(red, green, blue, 1.0) } else { Color32F::new(0.0, 0.0, 0.0, 0.35) };
                let area = Rectangle::new((l, t).into(), ((r - l).max(0), (b - t).max(0)).into());
                SolidColorRenderElement::new(id.clone(), area, 0usize, colour, Kind::Unspecified).into()
            })
            .collect()
    }

    fn kept(&mut self, done: Result<(PathBuf, Copied), String>) {
        let (title, body, file) = match done {
            Ok((file, png)) => {
                self.clips.keep(true, png.clone());
                set_data_device_selection::<Self>(&self.display, &self.seat, vec!["image/png".into()], png);
                ("Screenshot saved", "Copied to the clipboard too.\nClick to open it.".into(), Some(file))
            }
            Err(e) => {
                tracing::error!("no picture of the screen: {e}");
                ("The screenshot was not saved", e, None)
            }
        };
        self.notify(Notice {
            id: 0,
            app: "Lemnis".into(),
            names: Vec::new(),
            title: title.into(),
            body,
            buttons: Vec::new(),
            main: false,
            urgent: file.is_none(),
            stay: Stay::Usual,
            file,
            keep: false,
        });
    }
}

fn around(a: Point, b: Point) -> Rect {
    Rect::new(a.x.min(b.x), a.y.min(b.y), (a.x - b.x).abs(), (a.y - b.y).abs())
}

/// A picture that is asked for, until it is drawn.
pub struct Job {
    /// A window, which is then all that is drawn.
    pub of: Option<Window>,
    part: Rectangle<i32, Physical>,
    size: Size<i32, Physical>,
    scale: f64,
    done: Sender<Result<(PathBuf, Copied), String>>,
}

impl Job {
    pub fn sized(self, size: (i32, i32)) -> Self {
        Self { part: Rectangle::from_size(size.into()), size: size.into(), ..self }
    }

    /// Draw the same once more beside the screen, and read it.
    pub fn run(self, renderer: &mut GlesRenderer, elements: &[Element]) {
        let Self { part, done, .. } = &self;
        let (width, height) = (part.size.w as u32, part.size.h as u32);
        // A window may have round corners.
        let clear = self.of.is_some();
        match self.read(renderer, elements) {
            Ok(pixels) => {
                // It takes a while to make a file of it.
                let done = done.clone();
                std::thread::spawn(move || {
                    let kept = png_of(&pixels, width, height, clear)
                        .and_then(|png| keep(&png).map(|file| (file, Arc::new(png))));
                    drop(pixels);
                    let _ = done.send(kept.map_err(|e| e.to_string()));
                    // Tens of megabytes that the next hour has no use for.
                    // Safety: it takes no more than a number.
                    unsafe { libc::malloc_trim(0) };
                });
            }
            Err(e) => {
                let _ = done.send(Err(e.to_string()));
            }
        }
    }

    /// Red, green, blue and alpha, row by row from the top.
    fn read(&self, renderer: &mut GlesRenderer, elements: &[Element]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let size = (self.size.w, self.size.h).into();
        let mut sheet: GlesTexture = renderer.create_buffer(Fourcc::Abgr8888, size)?;
        let mut tracker = OutputDamageTracker::new(self.size, self.scale, Transform::Normal);
        let mut target = renderer.bind(&mut sheet)?;
        tracker.render_output(renderer, &mut target, 0, elements, if self.of.is_some() { [0.0; 4] } else { BEHIND })?;
        let part = Rectangle::new(
            (self.part.loc.x, self.part.loc.y).into(),
            (self.part.size.w, self.part.size.h).into(),
        );
        let copy = renderer.copy_framebuffer(&target, part, Fourcc::Abgr8888)?;
        Ok(renderer.map_texture(&copy)?.to_vec())
    }
}

/// `clear`: with its alpha, which the colours are already times.
fn png_of(pixels: &[u8], width: u32, height: u32, clear: bool) -> io::Result<Vec<u8>> {
    let (pixels, _) = pixels.as_chunks::<4>();
    let mut colours = Vec::with_capacity(pixels.len() * if clear { 4 } else { 3 });
    for [r, g, b, a] in pixels {
        if clear {
            let whole = |v: &u8| (*v as u32 * 255 / (*a as u32).max(1)).min(255) as u8;
            colours.extend([whole(r), whole(g), whole(b), *a]);
        } else {
            colours.extend([r, g, b]);
        }
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(if clear { png::ColorType::Rgba } else { png::ColorType::Rgb });
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&colours)?;
    writer.finish()?;
    Ok(out)
}

/// In the folder for pictures, by the time it was taken.
fn keep(png: &[u8]) -> io::Result<PathBuf> {
    let folder = pictures().ok_or_else(|| io::Error::other("no home folder"))?.join("Screenshots");
    fs::create_dir_all(&folder)?;
    let name = format!("Screenshot {}", clock::stamp());
    for again in 1..100 {
        let more = if again > 1 { format!(" {again}") } else { String::new() };
        let file = folder.join(format!("{name}{more}.png"));
        match fs::File::create_new(&file) {
            Ok(mut new) => {
                // Half a picture is none.
                new.write_all(png).inspect_err(|_| drop(fs::remove_file(&file)))?;
                return Ok(file);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("too many at once"))
}

fn pictures() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    let dirs = fs::read_to_string(config.unwrap_or_else(|| home.join(".config")).join("user-dirs.dirs"));
    Some(dirs.ok().and_then(|text| named(&text, &home)).unwrap_or_else(|| home.join("Pictures")))
}

/// XDG_PICTURES_DIR="$HOME/Pictures"
fn named(dirs: &str, home: &Path) -> Option<PathBuf> {
    let line = dirs.lines().rev().find_map(|l| l.trim().strip_prefix("XDG_PICTURES_DIR="))?;
    let folder = line.trim().trim_matches('"');
    let path = match folder.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(folder),
    };
    path.is_absolute().then_some(path)
}

/// Give what was copied to an app that wants it: at the app's own pace.
pub fn hand(png: &Copied, to: OwnedFd) {
    let png = png.clone();
    std::thread::spawn(move || {
        // Safety: only a flag of a file that is ours.
        unsafe {
            let flags = libc::fcntl(to.as_raw_fd(), libc::F_GETFL);
            libc::fcntl(to.as_raw_fd(), libc::F_SETFL, flags & !libc::O_NONBLOCK);
        }
        if let Err(e) = fs::File::from(to).write_all(&png) {
            tracing::debug!("a picture was not taken over: {e}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_for_pictures() {
        let home = Path::new("/home/someone");
        let named = |text| named(text, home);
        assert_eq!(named("XDG_PICTURES_DIR=\"$HOME/Resimler\"\n"), Some("/home/someone/Resimler".into()));
        assert_eq!(named("# XDG_PICTURES_DIR=\"/no\"\nXDG_PICTURES_DIR=\"/data/p\""), Some("/data/p".into()));
        assert_eq!(named("XDG_PICTURES_DIR=\"$HOME\""), Some(home.join("")));
        assert_eq!(named("XDG_MUSIC_DIR=\"$HOME/Music\""), None);
    }

    #[test]
    fn written_as_png() {
        let back = |pixels: &[u8], clear| {
            let png = png_of(pixels, 2, 1, clear).unwrap();
            let mut reader = png::Decoder::new(io::Cursor::new(png)).read_info().unwrap();
            let mut back = vec![0; reader.output_buffer_size().unwrap()];
            reader.next_frame(&mut back).unwrap();
            back
        };
        assert_eq!(back(&[255, 0, 0, 255, 0, 255, 0, 0], false), [255, 0, 0, 0, 255, 0]);
        assert_eq!(back(&[255, 0, 0, 255, 0, 64, 0, 128], true), [255, 0, 0, 255, 0, 127, 0, 128]);
    }
}
