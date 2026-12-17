//! An app's own picture, found where they are kept and made an icon of ours.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use lemnis_pixels::{icon, Image};
use resvg::{tiny_skia::{Pixmap, Transform}, usvg};

/// How large a drawing is made first. Four to one of the icon's pixels, so
/// that thin lines count for what they are.
const DRAWN: f32 = 128.0;
/// Larger than any icon; what is beyond is not read.
const LARGEST: u64 = 8 << 20;

/// The files there are, by name, so that the folders are read only once.
pub struct Finder(HashMap<String, Vec<(u32, PathBuf)>>);

impl Finder {
    pub fn new(data: &[PathBuf]) -> Self {
        let mut found: HashMap<String, Vec<(u32, PathBuf)>> = HashMap::new();
        let mut add = |folder: &Path, size: u32| {
            for file in fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()) {
                let (Some(name), Some(kind)) = (file.file_stem(), file.extension()) else { continue };
                if ["png", "svg", "svgz"].iter().any(|k| kind == *k) {
                    let size = if kind == "png" { size } else { 0 };
                    found.entry(name.to_string_lossy().into_owned()).or_default().push((size, file));
                }
            }
        };
        for folder in data {
            for theme in ["hicolor", "Adwaita"] {
                for sizes in fs::read_dir(folder.join("icons").join(theme)).into_iter().flatten().flatten() {
                    let name = sizes.file_name().to_string_lossy().into_owned();
                    // "48x48", "48x48@2"; "scalable" has drawings.
                    let size = name.split('x').next().and_then(|s| s.parse().ok()).unwrap_or(1);
                    add(&sizes.path().join("apps"), size);
                }
            }
            add(&folder.join("pixmaps"), 1);
            add(&folder.join("icons"), 1);
        }
        Self(found)
    }

    /// In Lemnis's pixels, and smooth.
    pub fn find(&self, name: &str) -> Option<(Image, Image)> {
        if name.starts_with('/') {
            return read(Path::new(name));
        }
        // Some give the file's name.
        let plain = [".png", ".svg", ".xpm"].iter().find_map(|end| name.strip_suffix(end));
        let files = self.0.get(name).or_else(|| self.0.get(plain?))?;
        let mut files: Vec<&(u32, PathBuf)> = files.iter().collect();
        // Drawings, then pictures large enough to be made smaller, the nearest
        // first, then the others, the largest first.
        files.sort_by_key(|(size, _)| match size {
            0 => (0, 0),
            64.. => (1, *size as i64),
            _ => (2, -(*size as i64)),
        });
        files.into_iter().find_map(|(_, file)| read(file))
    }
}

fn read(file: &Path) -> Option<(Image, Image)> {
    if fs::metadata(file).ok()?.len() > LARGEST {
        return None;
    }
    let data = fs::read(file).ok()?;
    let picture = match file.extension()?.to_str()? {
        "png" => Pixmap::decode_png(&data).ok()?,
        "svg" | "svgz" => {
            let tree = usvg::Tree::from_data(&data, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
            let size = tree.size();
            let scale = DRAWN / size.width().max(size.height());
            let mut picture = Pixmap::new(
                (size.width() * scale).ceil() as u32,
                (size.height() * scale).ceil() as u32,
            )?;
            resvg::render(&tree, Transform::from_scale(scale, scale), &mut picture.as_mut());
            picture
        }
        _ => return None,
    };
    let (data, w, h) = (picture.data(), picture.width() as usize, picture.height() as usize);
    Some((icon::from_picture(data, w, h)?, icon::smooth_from_picture(data, w, h)?))
}
