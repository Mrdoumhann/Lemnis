//! Pictures by their names: those of apps and of the signs on buttons, found
//! in the icon theme chosen and in those it inherits from.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use crate::{icon, Image};
use resvg::{tiny_skia::{Pixmap, Transform}, usvg};

/// How large a drawing is made first. Four to one of the icon's pixels, so
/// that thin lines count for what they are.
const DRAWN: f32 = 128.0;
/// Larger than any icon; what is beyond is not read.
const LARGEST: u64 = 8 << 20;

/// One drawing or picture of a name.
struct Item {
    size: u32,
    /// Of apps, which are looked for first.
    app: bool,
    file: PathBuf,
}

/// What one icon theme has, by name.
type Layer = HashMap<String, Vec<Item>>;

/// The files there are, by name, theme after theme, so that the folders are
/// read only once. The chosen theme comes first, then those it inherits from.
pub struct Finder {
    layers: Vec<Layer>,
}

/// Where icons are kept, the user's first.
pub fn data_dirs() -> Vec<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let home = var("HOME").map(PathBuf::from).unwrap_or_default();
    let mut data = vec![var("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"))];
    data.extend(std::env::split_paths(&var("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into())));
    data.retain(|d| d.is_absolute());
    data
}

/// The icon theme chosen: the line `icons` of the settings file, or Papirus.
pub fn chosen_theme() -> String {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let home = var("HOME").map(PathBuf::from).unwrap_or_default();
    let config = var("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
    let text = fs::read_to_string(config.join("lemnis/settings")).unwrap_or_default();
    text.lines()
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| k.trim() == "icons")
        .map(|(_, v)| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "Papirus".into())
}

/// A sign of a button, drawn as large as asked, as one shape: how much of
/// each pixel is covered. Read once, and kept.
pub fn sign(name: &str, side: u32) -> Option<std::sync::Arc<Pixmap>> {
    use std::sync::{Arc, LazyLock, Mutex};
    type Kept = (Option<Arc<Finder>>, HashMap<(String, u32), Option<Arc<Pixmap>>>);
    static KEPT: LazyLock<Mutex<Kept>> = LazyLock::new(|| Mutex::new((None, HashMap::new())));
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let finder = kept.0.get_or_insert_with(|| {
        Arc::new(Finder::build(&data_dirs(), &chosen_theme(), true))
    }).clone();
    kept.1.entry((name.to_string(), side)).or_insert_with(|| {
        let item = finder.layers.iter().find_map(|l| l.get(name))?.iter()
            .filter(|i| i.file.extension().is_some_and(|e| e == "svg" || e == "svgz"))
            .min_by_key(|i| (i.size as i64 - 16).abs())?;
        let data = fs::read(&item.file).ok()?;
        let tree = usvg::Tree::from_data(&data, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
        let size = tree.size();
        let scale = side as f32 / size.width().max(size.height());
        let mut picture = Pixmap::new(side, side)?;
        resvg::render(&tree, Transform::from_scale(scale, scale), &mut picture.as_mut());
        Some(Arc::new(picture))
    }).clone()
}

impl Finder {
    pub fn new(data: &[PathBuf], theme: &str) -> Self {
        Self::build(data, theme, false)
    }

    /// Of the theme, only the signs for buttons, which end in "-symbolic".
    fn build(data: &[PathBuf], theme: &str, only_signs: bool) -> Self {
        let mut chain: Vec<String> = Vec::new();
        let mut wanted = vec![theme.to_string()];
        while let Some(name) = wanted.pop() {
            // A name that is a path, or empty, is no theme.
            if name.is_empty() || name.contains('/') || chain.contains(&name) {
                continue;
            }
            // What it inherits from comes after it, in its order.
            let from = inherits(data, &name);
            chain.push(name);
            wanted.extend(from.into_iter().rev());
        }
        for last in ["hicolor", "Adwaita"] {
            if !chain.iter().any(|t| t == last) {
                chain.push(last.into());
            }
        }
        let mut layers: Vec<Layer> = chain.iter().map(|t| theme_layer(data, t, only_signs)).collect();
        if !only_signs {
            let mut loose = Layer::new();
            for folder in data {
                add(&mut loose, &folder.join("pixmaps"), 1, true, false);
                add(&mut loose, &folder.join("icons"), 1, true, false);
            }
            layers.push(loose);
        }
        Self { layers }
    }

    /// In Lemnis's pixels, and smooth.
    pub fn find(&self, name: &str) -> Option<(Image, Image)> {
        if name.starts_with('/') {
            return read(Path::new(name));
        }
        // Some give the file's name.
        let plain = [".png", ".svg", ".xpm"].iter().find_map(|end| name.strip_suffix(end));
        for layer in &self.layers {
            let Some(files) = layer.get(name).or_else(|| layer.get(plain?)) else { continue };
            let mut files: Vec<&Item> = files.iter().collect();
            // Apps' first. Drawings, the size nearest to sixty-four, then
            // pictures large enough to be made smaller, the nearest first,
            // then the others, the largest first.
            files.sort_by_key(|i| {
                let (kind, near) = match (i.file.extension().is_some_and(|e| e != "png"), i.size) {
                    (true, 0) => (0, 0),
                    (true, s) => (0, (s as i64 - 64).abs()),
                    (false, 64..) => (1, i.size as i64),
                    (false, _) => (2, -(i.size as i64)),
                };
                (!i.app, kind, near)
            });
            if let Some(found) = files.into_iter().find_map(|i| read(&i.file)) {
                return Some(found);
            }
        }
        None
    }
}

fn add(layer: &mut Layer, folder: &Path, size: u32, app: bool, only_signs: bool) {
    for file in fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()) {
        let (Some(name), Some(kind)) = (file.file_stem(), file.extension()) else { continue };
        if only_signs && !name.to_string_lossy().ends_with("-symbolic") {
            continue;
        }
        if ["png", "svg", "svgz"].iter().any(|k| kind == *k) {
            let size = if kind == "png" { size } else if size == 1 { 0 } else { size };
            layer.entry(name.to_string_lossy().into_owned()).or_default().push(Item { size, app, file });
        }
    }
}

/// The `index.theme` of a theme, the user's first.
fn index(data: &[PathBuf], theme: &str) -> Option<(PathBuf, String)> {
    data.iter().find_map(|d| {
        let root = d.join("icons").join(theme);
        Some((root.clone(), fs::read_to_string(root.join("index.theme")).ok()?))
    })
}

fn inherits(data: &[PathBuf], theme: &str) -> Vec<String> {
    let Some((_, text)) = index(data, theme) else { return Vec::new() };
    text.lines()
        .find_map(|l| l.strip_prefix("Inherits="))
        .map(|l| l.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect())
        .unwrap_or_default()
}

/// What a theme has, in all the places that have it.
fn theme_layer(data: &[PathBuf], theme: &str, only_signs: bool) -> Layer {
    let mut layer = Layer::new();
    for folder in data {
        let root = folder.join("icons").join(theme);
        match fs::read_to_string(root.join("index.theme")) {
            Ok(text) if text.contains("Directories=") => {
                for (dir, size, app) in directories(&text) {
                    add(&mut layer, &root.join(dir), size, app, only_signs);
                }
            }
            // No list: the usual folders.
            _ => {
                for sizes in fs::read_dir(&root).into_iter().flatten().flatten() {
                    let name = sizes.file_name().to_string_lossy().into_owned();
                    // "48x48", "48x48@2"; "scalable" has drawings.
                    let size = name.split('x').next().and_then(|s| s.parse().ok()).unwrap_or(1);
                    add(&mut layer, &sizes.path().join("apps"), size, true, only_signs);
                }
            }
        }
    }
    layer
}

/// The folders of an `index.theme`, with their sizes, and whether for apps.
/// Those at twice the size are the same drawings, and are left out.
fn directories(text: &str) -> Vec<(String, u32, bool)> {
    let mut listed: Vec<String> = Vec::new();
    let (mut section, mut sizes, mut apps) = (String::new(), HashMap::new(), HashMap::new());
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name.to_string();
        } else if let Some((key, value)) = line.split_once('=') {
            match (section.as_str(), key) {
                ("Icon Theme", "Directories") => listed = value.split(',').map(|d| d.trim().to_string()).collect(),
                (_, "Size") => { sizes.insert(section.clone(), value.trim().parse::<u32>().unwrap_or(0)); }
                (_, "Context") => { apps.insert(section.clone(), value.trim() == "Applications"); }
                _ => {}
            }
        }
    }
    listed
        .into_iter()
        .filter(|d| !d.is_empty() && !d.contains(".."))
        .map(|d| {
            let (size, app) = (sizes.get(&d).copied().unwrap_or(0), apps.get(&d).copied().unwrap_or(false));
            (d, size, app)
        })
        .collect()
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

/// A picture of the icon theme by its name, for what has none of its own: in
/// Lemnis's pixels, and smooth. Read once, and kept.
pub fn themed(name: &str) -> Option<(Image, Image)> {
    use std::sync::{LazyLock, Mutex};
    type Kept = (Finder, HashMap<String, Option<(Image, Image)>>);
    static KEPT: LazyLock<Mutex<Kept>> =
        LazyLock::new(|| Mutex::new((Finder::new(&data_dirs(), &chosen_theme()), HashMap::new())));
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let (finder, done) = &mut *kept;
    done.entry(name.to_string()).or_insert_with(|| finder.find(name)).clone()
}
