//! The keys for the sound. PipeWire is asked through its own wpctl (or
//! LEMNIS_SOUND, which is called the same way), beside the desktop's work.

use std::{process::Command, sync::mpsc};

use smithay::reexports::calloop::channel;

use crate::state::Lemnis;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ask {
    /// Only how it is, for the sign in the dock.
    Look,
    Up,
    Down,
    Mute,
    Microphone,
}

/// What it is now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Level {
    pub microphone: bool,
    /// 1: as loud as it was recorded.
    pub value: f32,
    pub off: bool,
}

pub type Sound = mpsc::Sender<Ask>;

pub fn listen(state: &mut Lemnis) -> Result<(), Box<dyn std::error::Error>> {
    let (tell, told) = channel::channel();
    let (asks, asked) = mpsc::channel();
    std::thread::Builder::new().name("sound".into()).spawn(move || {
        for ask in asked {
            match turn(ask) {
                Ok(level) => {
                    if tell.send((level, ask != Ask::Look)).is_err() {
                        break;
                    }
                }
                Err(e) if ask == Ask::Look => tracing::debug!("the sound is not known: {e}"),
                Err(e) => tracing::warn!("the sound is as it was: {e}"),
            }
        }
    })?;
    state.handle.insert_source(told, |event, _, state| {
        if let channel::Event::Msg((level, show)) = event {
            if !level.microphone && state.ui.sound != Some(level) {
                state.ui.sound = Some(level);
                state.dirty = true;
            }
            if show {
                state.show_level(level);
            }
        }
    })?;
    let _ = asks.send(Ask::Look);
    state.sound = Some(asks);
    Ok(())
}

fn turn(ask: Ask) -> Result<Level, String> {
    const OUT: &str = "@DEFAULT_AUDIO_SINK@";
    const IN: &str = "@DEFAULT_AUDIO_SOURCE@";
    let microphone = ask == Ask::Microphone;
    match ask {
        Ask::Look => String::new(),
        Ask::Up => {
            wpctl(&["set-mute", OUT, "0"])?;
            wpctl(&["set-volume", "-l", "1.0", OUT, "5%+"])?
        }
        Ask::Down => wpctl(&["set-volume", OUT, "5%-"])?,
        Ask::Mute => wpctl(&["set-mute", OUT, "toggle"])?,
        Ask::Microphone => wpctl(&["set-mute", IN, "toggle"])?,
    };
    let answer = wpctl(&["get-volume", if microphone { IN } else { OUT }])?;
    read(&answer, microphone).ok_or_else(|| format!("not understood: {answer:?}"))
}

fn wpctl(arguments: &[&str]) -> Result<String, String> {
    let program = std::env::var("LEMNIS_SOUND").unwrap_or_else(|_| "wpctl".into());
    let out = Command::new(&program).args(arguments).output().map_err(|e| format!("{program}: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into())
}

/// "Volume: 0.45 [MUTED]"
fn read(answer: &str, microphone: bool) -> Option<Level> {
    let value = answer.split_whitespace().nth(1)?.parse().ok().filter(|v: &f32| v.is_finite())?;
    Some(Level { microphone, value, off: answer.contains("[MUTED]") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understood() {
        let level = |value, off| Some(Level { microphone: false, value, off });
        assert_eq!(read("Volume: 0.45\n", false), level(0.45, false));
        assert_eq!(read("Volume: 1.00 [MUTED]\n", false), level(1.0, true));
        assert_eq!(read("", false), None);
        assert_eq!(read("Volume: nan", false), None);
    }
}
