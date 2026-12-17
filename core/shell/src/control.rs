//! A socket other programs of the user ask Lemnis over, a line at a time:
//! $XDG_RUNTIME_DIR/<wayland socket>.lemnis
//!
//!   state           where the camera and the windows are, as JSON
//!   fly X Y ZOOM    move the camera
//!   show-all        everything in view
//!   lock            as Super+L
//!   theme [NAME]    the themes there are, or wear one of them
//!   media SAY       as the keyboard's key: play, next, previous, stop

use std::{
    ffi::OsStr,
    io::{BufRead, BufReader, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
    time::Duration,
};

use lemnis_canvas::{camera::{MAX_ZOOM, MIN_ZOOM}, Camera};
use serde_json::{json, Value};
use smithay::{
    reexports::calloop::{generic::Generic, Interest, LoopHandle, Mode, PostAction},
    wayland::{compositor::with_states, shell::xdg::XdgToplevelSurfaceData},
};

use crate::state::Lemnis;

pub fn listen(
    handle: &LoopHandle<'static, Lemnis>,
    socket: &OsStr,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut path = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or("no XDG_RUNTIME_DIR")?);
    let mut name = socket.to_os_string();
    name.push(".lemnis");
    path.push(name);
    // Left by one that crashed: the Wayland socket's lock says it is ours now.
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    listener.set_nonblocking(true)?;
    handle.insert_source(Generic::new(listener, Interest::READ, Mode::Level), |_, listener, state| {
        while let Ok((stream, _)) = listener.accept() {
            if let Err(e) = answer(stream, state) {
                tracing::debug!("a question was not answered: {e}");
            }
        }
        Ok(PostAction::Continue)
    })?;
    Ok(())
}

fn answer(stream: UnixStream, state: &mut Lemnis) -> std::io::Result<()> {
    // One that says nothing must not hold the desktop up.
    stream.set_read_timeout(Some(Duration::from_millis(50)))?;
    stream.set_write_timeout(Some(Duration::from_millis(50)))?;
    let mut line = String::new();
    BufReader::new(std::io::Read::take(&stream, 4096)).read_line(&mut line)?;
    let words: Vec<&str> = line.split_whitespace().collect();
    let reply = match words[..] {
        ["state"] => describe(state),
        #[cfg(feature = "screen")]
        ["lock"] => json!({"ok": state.lock()}),
        ["show-all"] => {
            state.show_all();
            json!({"ok": true})
        }
        ["fly", x, y, zoom] => match (x.parse(), y.parse(), zoom.parse::<f64>()) {
            (Ok(x), Ok(y), Ok(zoom)) if [x, y, zoom].iter().all(|v: &f64| v.is_finite()) => {
                state.fly(Camera { x, y, zoom: zoom.clamp(MIN_ZOOM, MAX_ZOOM) });
                json!({"ok": true})
            }
            _ => json!({"error": "fly X Y ZOOM"}),
        },
        #[cfg(feature = "screen")]
        ["media", say] => {
            use crate::media::Say;
            match [("play", Say::PlayPause), ("next", Say::Next), ("previous", Say::Previous), ("stop", Say::Stop)].iter().find(|(word, _)| *word == say) {
                Some((_, say)) => {
                    crate::media::say(*say);
                    json!({"ok": true})
                }
                None => json!({"error": "media play|next|previous|stop"}),
            }
        }
        ["theme"] => json!(lemnis_settings::themes().iter().map(|t| t.name).collect::<Vec<_>>()),
        ["theme", ..] => match lemnis_settings::themes().into_iter().find(|t| t.name.eq_ignore_ascii_case(&words[1..].join(" "))) {
            Some(theme) => {
                state.wear(theme);
                json!({"ok": true})
            }
            None => json!({"error": "no such theme"}),
        },
        _ => json!({"error": "unknown"}),
    };
    (&stream).write_all(format!("{reply}\n").as_bytes())
}

fn describe(state: &mut Lemnis) -> Value {
    let windows: Vec<Value> = state
        .windows
        .iter()
        .filter_map(|p| {
            let r = p.rect()?;
            let (title, app) = with_states(p.surface(), |states| {
                let data = states.data_map.get::<XdgToplevelSurfaceData>()?.lock().ok()?;
                Some((data.title.clone(), data.app_id.clone()))
            })
            .unwrap_or_default();
            Some(json!({
                "title": title, "app": app, "focused": state.focused.as_ref() == Some(&p.window),
                "x": r.x, "y": r.y, "width": r.width, "height": r.height,
                "menu": Lemnis::has_menu(p.surface()), "bar": p.bar_height(),
            }))
        })
        .collect();
    #[cfg(feature = "screen")]
    let locked = state.lock.as_ref().map(|l| l.describe());
    #[cfg(not(feature = "screen"))]
    let locked = Value::Null;
    #[cfg(feature = "screen")]
    let asked = state.asked.as_ref().map(|a| a.describe());
    #[cfg(not(feature = "screen"))]
    let asked = Value::Null;
    let (c, a, p) = (state.camera, state.area(), state.input.pointer);
    json!({
        "camera": {"x": c.x, "y": c.y, "zoom": c.zoom}, "moving": state.motion.busy(),
        "screen": {"width": a.width, "height": a.height}, "windows": windows,
        "pointer": {"x": p.x, "y": p.y}, "theme": state.theme.name,
        "dock": state.describe_dock(), "shelf": state.describe_shelf(),
        "notices": state.describe_notices(), "level": state.describe_level(), "picking": state.picking(),
        "locked": locked, "asked": asked, "menu": state.describe_menu(),
    })
}
