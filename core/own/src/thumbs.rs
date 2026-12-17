//! Small pictures of files, as the freedesktop way has them: kept in
//! ~/.cache/thumbnails for every app, made here for pictures and by the
//! computer's thumbnailers (/usr/share/thumbnailers) for the rest.
//! https://specifications.freedesktop.org/thumbnail-spec

use std::{
    collections::{HashMap, VecDeque},
    fs,
    io::BufWriter,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{mpsc, Arc, Mutex},
    time::{Duration, Instant},
};

use crate::{pictures::Picture, window::Wake, work};

/// Of the largest side, in the screen's pixels.
const LARGE: u32 = 256;
/// Larger pictures than this are not looked into.
const MOST: u64 = 80_000_000;
/// So many kept in memory.
const KEPT: usize = 160;
const WORKERS: usize = 2;

enum Thumb {
    Asked,
    Made(Arc<Picture>),
    None,
}

type Job = (PathBuf, i64);

pub struct Thumbs {
    kept: HashMap<PathBuf, (i64, Thumb)>,
    order: VecDeque<PathBuf>,
    jobs: mpsc::Sender<Job>,
    made: mpsc::Receiver<(PathBuf, Option<Picture>)>,
}

impl Thumbs {
    pub fn new(wake: Wake) -> Self {
        let (jobs, taken) = mpsc::channel::<Job>();
        let (tell, made) = mpsc::channel();
        let taken = Arc::new(Mutex::new(taken));
        for _ in 0..WORKERS {
            let (taken, tell, wake) = (taken.clone(), tell.clone(), wake.clone());
            std::thread::spawn(move || loop {
                let job = taken.lock().ok().and_then(|t| t.recv().ok());
                let Some((path, stamp)) = job else { return };
                let picture = thumb(&path, stamp);
                if tell.send((path, picture)).is_err() {
                    return;
                }
                wake.wake();
            });
        }
        Self { kept: HashMap::new(), order: VecDeque::new(), jobs, made }
    }

    /// Made already, or asked for now. None for those that have none.
    pub fn get(&mut self, path: &Path, stamp: i64) -> Option<Arc<Picture>> {
        match self.kept.get(path) {
            Some((was, Thumb::Made(p))) if *was == stamp => return Some(p.clone()),
            Some((was, _)) if *was == stamp => return None,
            _ => {}
        }
        self.kept.insert(path.to_path_buf(), (stamp, Thumb::Asked));
        self.order.push_back(path.to_path_buf());
        let _ = self.jobs.send((path.to_path_buf(), stamp));
        while self.order.len() > KEPT {
            if let Some(old) = self.order.pop_front() {
                if self.order.contains(&old) {
                    continue;
                }
                self.kept.remove(&old);
            }
        }
        None
    }

    /// Those made since; whether there were any.
    pub fn heard(&mut self) -> bool {
        let mut any = false;
        while let Ok((path, picture)) = self.made.try_recv() {
            if let Some((_, thumb)) = self.kept.get_mut(&path) {
                *thumb = picture.map_or(Thumb::None, |p| Thumb::Made(Arc::new(p)));
                any = true;
            }
        }
        any
    }
}

fn cache() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .unwrap_or_else(|| crate::places::home().join(".cache"))
        .join("thumbnails")
}

/// Kept already, or made now and kept for the next time.
fn thumb(path: &Path, stamp: i64) -> Option<Picture> {
    let meta = fs::metadata(path).ok()?;
    let in_cache = path.starts_with(cache());
    if !meta.is_file() || meta.len() == 0 || in_cache {
        return None;
    }
    let uri = work::link(path);
    let name = format!("{:032x}.png", md5(uri.as_bytes()));
    for size in ["large", "x-large", "normal"] {
        let kept = cache().join(size).join(&name);
        if mtime_of(&kept) == Some(stamp) {
            if let Ok(picture) = Picture::read(&kept) {
                return Some(picture);
            }
        }
    }
    let failed = cache().join("fail/lemnis").join(&name);
    if mtime_of(&failed) == Some(stamp) {
        return None;
    }
    let made = if crate::pictures::is_one(path) && meta.len() <= MOST {
        image::ImageReader::open(path).ok().and_then(|r| r.with_guessed_format().ok()).and_then(|r| r.decode().ok())
    } else {
        by_thumbnailer(path, &uri)
    };
    let Some(made) = made else {
        let _ = keep(&failed, &image::RgbaImage::new(1, 1), &uri, stamp, meta.len());
        return None;
    };
    let made = made.thumbnail(LARGE, LARGE).into_rgba8();
    let _ = keep(&cache().join("large").join(&name), &made, &uri, stamp, meta.len());
    let _ = fs::remove_file(&failed);
    Some(Picture::new(image::DynamicImage::ImageRgba8(made)))
}

/// What a thumbnail says the file's time was.
fn mtime_of(thumb: &Path) -> Option<i64> {
    let file = fs::File::open(thumb).ok()?;
    let reader = png::Decoder::new(std::io::BufReader::new(file)).read_info().ok()?;
    let info = reader.info();
    let text = info.uncompressed_latin1_text.iter().find(|t| t.keyword == "Thumb::MTime")?;
    text.text.trim().parse().ok()
}

fn keep(to: &Path, picture: &image::RgbaImage, uri: &str, stamp: i64, size: u64) -> Result<(), Box<dyn std::error::Error>> {
    let folder = to.parent().ok_or("no folder")?;
    fs::DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
    let new = to.with_extension(format!("{}.new", std::process::id()));
    let mut encoder = png::Encoder::new(BufWriter::new(fs::File::create(&new)?), picture.width(), picture.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.add_text_chunk("Thumb::URI".into(), uri.into())?;
    encoder.add_text_chunk("Thumb::MTime".into(), stamp.to_string())?;
    encoder.add_text_chunk("Thumb::Size".into(), size.to_string())?;
    encoder.add_text_chunk("Software".into(), "Lemnis".into())?;
    let mut writer = encoder.write_header()?;
    writer.write_image_data(picture.as_raw())?;
    writer.finish()?;
    fs::rename(new, to)?;
    Ok(())
}

/// By the first of the computer's thumbnailers that takes its kind.
fn by_thumbnailer(path: &Path, uri: &str) -> Option<image::DynamicImage> {
    let places = lemnis_apps::Places::from_env();
    let kinds = lemnis_apps::kinds(path, &places);
    let found = places.data.iter().rev().filter_map(|d| fs::read_dir(d.join("thumbnailers")).ok()).flatten().flatten()
        .filter_map(|e| fs::read_to_string(e.path()).ok())
        .find_map(|text| {
            let line = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)).map(|v| v.trim().to_string());
            let types = line("MimeType=")?;
            let takes = types.split(';').any(|t| kinds.iter().any(|k| k == t));
            takes.then(|| line("Exec=")).flatten()
        })?;
    let out = std::env::temp_dir().join(format!("lemnis-thumbnailer-{}-{:x}.png", std::process::id(), md5(uri.as_bytes())));
    let words: Vec<String> = found.split_whitespace().map(|w| {
        w.replace("%i", &path.to_string_lossy()).replace("%u", uri).replace("%o", &out.to_string_lossy())
            .replace("%s", &LARGE.to_string()).replace("%%", "%")
    }).collect();
    let (program, rest) = words.split_first()?;
    let mut child = Command::new(program).args(rest).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()?;
    let start = Instant::now();
    let ended = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if start.elapsed() < Duration::from_secs(15) => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
        }
    };
    let picture = ended.then(|| image::open(&out).ok()).flatten();
    let _ = fs::remove_file(&out);
    picture
}

/// The digest thumbnails are named by. RFC 1321.
fn md5(data: &[u8]) -> u128 {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    let k: Vec<u32> = (0..64).map(|i| ((i as f64 + 1.0).sin().abs() * 4294967296.0) as u32).collect();
    let mut state: [u32; 4] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476];
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&((data.len() as u64).wrapping_mul(8)).to_le_bytes());
    for block in message.chunks_exact(64) {
        let m: Vec<u32> = block.chunks_exact(4).map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]])).collect();
        let [mut a, mut b, mut c, mut d] = state;
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f = f.wrapping_add(a).wrapping_add(k[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(S[i]));
        }
        for (s, v) in state.iter_mut().zip([a, b, c, d]) {
            *s = s.wrapping_add(v);
        }
    }
    let bytes: Vec<u8> = state.iter().flat_map(|w| w.to_le_bytes()).collect();
    u128::from_be_bytes(bytes.try_into().unwrap_or([0; 16]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digests_are_right() {
        assert_eq!(format!("{:032x}", md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(format!("{:032x}", md5(b"file:///home/jens/photos/me.png")), "c6ee772d9e49320e97ec29a7eb5b1697");
        assert_eq!(format!("{:032x}", md5(&[b'a'; 200])), "887f30b43b2867f4a9accceee7d16e6c");
    }
}
