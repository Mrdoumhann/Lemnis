//! The apps Lemnis brings, in one program: what is asked for first says which.
//!
//!   lemnis-own files [folder or file]
//!   lemnis-own pictures [picture]
//!   lemnis-own settings [look|screen|mouse|keyboard|sound|network|apps|keys]

mod editor;
mod field;
mod files;
mod portal;
mod thumbs;
mod page;
mod pictures;
mod places;
mod settings;
mod system;
mod window;
mod work;

fn main() {
    let words: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let rest = words.get(1..).unwrap_or_default().to_vec();
    let ended = match words.first().and_then(|w| w.to_str()) {
        Some("settings") | None => window::run(|wake| Box::new(settings::Settings::new(wake, rest))),
        Some("files") => window::run(|wake| Box::new(files::Files::new(wake, rest))),
        Some("portal") => portal::run(),
        Some("choose") => window::run(|wake| Box::new(files::Files::choosing(wake, rest))),
        Some("pictures") => window::run(|wake| Box::new(pictures::Pictures::new(wake, rest))),
        Some(other) => Err(format!("there is no {other:?} here: files, pictures, settings").into()),
    };
    if let Err(e) = ended {
        eprintln!("lemnis-own: {e}");
        std::process::exit(1);
    }
}
