//! A picture behind the canvas, from the theme: made once as large as the
//! screen in its own pixels, beside the rest, so that nothing waits for it
//! and nothing of it is blurred by drawing.

use std::path::Path;

use image::{imageops::FilterType, RgbaImage};
use lemnis_pixels::theme::Fit;
use smithay::{
    backend::renderer::gles::GlesTexProgram,
    reexports::calloop::channel::{self, Sender},
    utils::{Physical, Rectangle},
};

use crate::{
    picture::{Crisp, Picture},
    state::Lemnis,
};

/// What it is made from: the file, how it fits, and the screen's size.
type Key = (&'static str, Fit, (i32, i32));
/// Blue, green, red, alpha; its size and where it begins on the screen.
type Made = (Key, Option<(Vec<u8>, (i32, i32), (i32, i32))>);

#[derive(Default)]
pub struct Backdrop {
    asked: Option<Key>,
    made: Option<(Vec<u8>, (i32, i32), (i32, i32))>,
    shown: Option<(Picture, Rectangle<i32, Physical>)>,
    tell: Option<Sender<Made>>,
}

pub fn listen(state: &mut Lemnis) -> Result<(), Box<dyn std::error::Error>> {
    let (tell, heard) = channel::channel::<Made>();
    state.backdrop.tell = Some(tell);
    state.handle.insert_source(heard, |event, _, state| {
        if let channel::Event::Msg((key, made)) = event {
            if state.backdrop.asked == Some(key) {
                state.backdrop.made = made;
                state.backdrop.shown = None;
                if state.backdrop.made.is_none() && !key.0.is_empty() {
                    tracing::warn!("the picture {:?} cannot be shown", key.0);
                }
                state.dirty = true;
            }
        }
    })?;
    Ok(())
}

impl Backdrop {
    pub fn is_shown(&self) -> bool {
        self.shown.is_some()
    }
}

impl Lemnis {
    /// Ask for it anew if the theme or the screen changed; make it a picture
    /// once it is there. None if there is no picture to show.
    pub fn backdrop(&mut self) -> Option<Crisp> {
        let size = ((self.area().width * self.scale()).round() as i32, (self.area().height * self.scale()).round() as i32);
        let key = (self.theme.picture, self.theme.fit, size);
        if self.backdrop.asked != Some(key) {
            self.backdrop.asked = Some(key);
            self.backdrop.made = None;
            self.backdrop.shown = None;
            if let Some(tell) = self.backdrop.tell.clone().filter(|_| !key.0.is_empty()) {
                std::thread::spawn(move || {
                    let _ = tell.send((key, make(key)));
                });
            }
        }
        if self.backdrop.shown.is_none() {
            let (pixels, size, at) = self.backdrop.made.as_ref()?;
            match Picture::new(self.backend.renderer(), pixels, *size) {
                Ok(picture) => self.backdrop.shown = Some((picture, Rectangle::new((*at).into(), (*size).into()))),
                Err(e) => {
                    tracing::warn!("the picture is not drawn: {e}");
                    self.backdrop.made = None;
                }
            }
        }
        let crisp: &GlesTexProgram = &self.scene.crisp;
        self.backdrop.shown.as_ref().map(|(picture, area)| picture.at(*area, crisp))
    }
}

fn make((path, fit, screen): Key) -> Option<(Vec<u8>, (i32, i32), (i32, i32))> {
    let picture = image::ImageReader::open(Path::new(path)).ok()?.with_guessed_format().ok()?.decode().ok()?.to_rgba8();
    let (w, h) = (picture.width() as f64, picture.height() as f64);
    let (sw, sh) = (screen.0.max(1) as f64, screen.1.max(1) as f64);
    let scale = match fit {
        Fit::Fill => (sw / w).max(sh / h),
        Fit::Whole => (sw / w).min(sh / h),
        Fit::Middle => 1.0,
    };
    let (nw, nh) = (((w * scale).round() as u32).max(1), ((h * scale).round() as u32).max(1));
    let picture: RgbaImage = if (nw, nh) == (picture.width(), picture.height()) {
        picture
    } else {
        image::imageops::resize(&picture, nw, nh, FilterType::Lanczos3)
    };
    // What falls off the screen is cut away.
    let (cut_x, cut_y) = ((nw as i32 - screen.0).max(0) / 2, (nh as i32 - screen.1).max(0) / 2);
    let (cw, ch) = ((nw as i32).min(screen.0), (nh as i32).min(screen.1));
    let mut pixels = Vec::with_capacity((cw * ch * 4) as usize);
    for y in cut_y..cut_y + ch {
        for x in cut_x..cut_x + cw {
            let [r, g, b, a] = picture.get_pixel(x as u32, y as u32).0;
            let times = |v: u8| ((v as u32 * a as u32 + 127) / 255) as u8;
            pixels.extend_from_slice(&[times(b), times(g), times(r), a]);
        }
    }
    Some((pixels, (cw, ch), ((screen.0 - cw) / 2, (screen.1 - ch) / 2)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_meets_the_screen() {
        let file = std::env::temp_dir().join(format!("lemnis-backdrop-{}.png", std::process::id()));
        RgbaImage::from_pixel(400, 100, image::Rgba([10, 20, 30, 255])).save(&file).unwrap();
        let path: &'static str = Box::leak(file.to_string_lossy().into_owned().into_boxed_str());
        let made = |fit| make((path, fit, (200, 200))).map(|(p, size, at)| (p.len(), size, at));
        assert_eq!(made(Fit::Fill), Some((200 * 200 * 4, (200, 200), (0, 0))));
        assert_eq!(made(Fit::Whole), Some((200 * 50 * 4, (200, 50), (0, 75))));
        assert_eq!(made(Fit::Middle), Some((200 * 100 * 4, (200, 100), (0, 50))));
        let pixels = make((path, Fit::Fill, (2, 2))).unwrap().0;
        assert_eq!(&pixels[..4], &[30, 20, 10, 255]);
        std::fs::remove_file(file).unwrap();
        assert!(make(("/no/such/picture.png", Fit::Fill, (2, 2))).is_none());
    }
}
