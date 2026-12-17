//! The keyboard's keys for what is playing, told to the player over the bus,
//! as every player listens there (MPRIS).

use std::time::Duration;

use crate::bus::{Bus, Wrong};

const PLAYER: &str = "org.mpris.MediaPlayer2.";

#[derive(Debug, Clone, Copy)]
pub enum Say {
    PlayPause,
    Next,
    Previous,
    Stop,
}

/// The one to tell: one that plays, else one that is paused, else any.
fn chosen(players: &[(String, String)]) -> Option<&str> {
    ["Playing", "Paused"]
        .iter()
        .find_map(|state| players.iter().find(|(_, s)| s == state))
        .or(players.first())
        .map(|(name, _)| name.as_str())
}

fn tell(say: Say) -> Result<(), Wrong> {
    let bus = Bus::session(None, Duration::from_secs(2))?;
    let names = bus.call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "ListNames", &[])?;
    let mut players = Vec::new();
    if names.enter(b'a', c"s")? {
        while let Some(name) = names.next_text()? {
            if name.starts_with(PLAYER) {
                players.push((name, String::new()));
            }
        }
    }
    players.sort();
    for (name, state) in &mut players {
        let asked = bus.call(name, "/org/mpris/MediaPlayer2", "org.freedesktop.DBus.Properties", "Get",
            &["org.mpris.MediaPlayer2.Player", "PlaybackStatus"]);
        *state = asked.and_then(|a| a.text_inside()).unwrap_or_default();
    }
    if let Some(name) = chosen(&players) {
        let member = match say {
            Say::PlayPause => "PlayPause",
            Say::Next => "Next",
            Say::Previous => "Previous",
            Say::Stop => "Stop",
        };
        bus.call(name, "/org/mpris/MediaPlayer2", "org.mpris.MediaPlayer2.Player", member, &[])?;
    }
    Ok(())
}

/// Beside everything else: a player that does not answer holds nothing up.
pub fn say(say: Say) {
    std::thread::spawn(move || {
        if let Err(e) = tell(say) {
            eprintln!("lemnis: the player was not told: {e}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_one_that_plays_is_told() {
        let p = |all: &[(&str, &str)]| all.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
        assert_eq!(chosen(&p(&[("a", "Paused"), ("b", "Playing")])), Some("b"));
        assert_eq!(chosen(&p(&[("a", "Stopped"), ("b", "Paused")])), Some("b"));
        assert_eq!(chosen(&p(&[("a", "Stopped")])), Some("a"));
        assert_eq!(chosen(&[]), None);
    }
}
