//! What the computer's own programs say and do: the sound through wpctl, the
//! network through nmcli. Always asked on a thread.

use std::{io::Write, process::{Command, Stdio}};

fn ask(program: &str, with: &[&str]) -> Result<String, String> {
    let out = Command::new(program).args(with).env("LC_ALL", "C.UTF-8").stdin(Stdio::null()).output();
    said(program, out)
}

fn said(program: &str, out: std::io::Result<std::process::Output>) -> Result<String, String> {
    let out = out.map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => format!("{program} is not installed"),
        _ => format!("{program}: {e}"),
    })?;
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    match out.status.success() {
        true => Ok(String::from_utf8_lossy(&out.stdout).into()),
        false => Err([text(&out.stderr), text(&out.stdout)].into_iter().find(|t| !t.is_empty()).unwrap_or_default()),
    }
}

// ---- the sound --------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    /// The one that is used.
    pub used: bool,
    pub level: f64,
    pub off: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sound {
    pub out: Vec<Device>,
    pub into: Vec<Device>,
}

fn wpctl(with: &[&str]) -> Result<String, String> {
    ask(&std::env::var("LEMNIS_SOUND").unwrap_or_else(|_| "wpctl".into()), with)
}

pub fn sound() -> Result<Sound, String> {
    wpctl(&["status"]).map(|text| read_sound(&text))
}

pub fn use_device(id: &str) -> Result<(), String> {
    wpctl(&["set-default", id]).map(drop)
}

pub fn set_level(id: &str, level: f64) -> Result<(), String> {
    wpctl(&["set-volume", id, &format!("{:.2}", level.clamp(0.0, 1.0))]).map(drop)
}

pub fn set_off(id: &str, off: bool) -> Result<(), String> {
    wpctl(&["set-mute", id, if off { "1" } else { "0" }]).map(drop)
}

/// " │  *   52. Speakers   [vol: 0.40 MUTED]", under "Sinks:" of "Audio".
fn read_sound(text: &str) -> Sound {
    let mut sound = Sound::default();
    let mut into: Option<bool> = None;
    for line in text.lines().skip_while(|l| l.trim() != "Audio").skip(1).take_while(|l| l.trim() != "Video") {
        let line = line.trim_start_matches([' ', '│', '├', '└', '─']);
        if line.ends_with(':') {
            into = match line {
                "Sinks:" => Some(false),
                "Sources:" => Some(true),
                _ => None,
            };
            continue;
        }
        let Some(into) = into else { continue };
        let used = line.starts_with('*');
        let line = line.trim_start_matches('*').trim_start();
        let Some((id, rest)) = line.split_once(". ") else { continue };
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let (name, level) = rest.rsplit_once("[vol:").unwrap_or((rest, ""));
        let number = level.split_whitespace().next().map(|v| v.trim_end_matches(']'));
        let device = Device {
            id: id.into(),
            name: name.trim().into(),
            used,
            level: number.and_then(|v| v.parse().ok()).unwrap_or(0.0),
            off: level.contains("MUTED"),
        };
        if into { sound.into.push(device) } else { sound.out.push(device) }
    }
    sound
}

// ---- the network ------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Wireless {
    pub name: String,
    pub strength: u32,
    pub secret: bool,
    pub used: bool,
    /// Its password is kept already.
    pub known: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Network {
    /// Not through the air: what it is called, if it is in use.
    pub wired: Option<String>,
    /// None: the computer has none.
    pub wireless_on: Option<bool>,
    pub all: Vec<Wireless>,
}

/// The parts of a line of `nmcli -t`: between colons, but for those after `\`.
fn parts(line: &str) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut letters = line.chars();
    while let Some(c) = letters.next() {
        match c {
            '\\' => all.last_mut().expect("there is one").extend(letters.next()),
            ':' => all.push(String::new()),
            _ => all.last_mut().expect("there is one").push(c),
        }
    }
    all
}

pub fn network(look: bool) -> Result<Network, String> {
    let devices = ask("nmcli", &["-t", "-f", "TYPE,STATE,CONNECTION", "device"])?;
    let devices: Vec<Vec<String>> = devices.lines().map(parts).filter(|p| p.len() > 2).collect();
    let wired = devices.iter().find(|p| p[0] == "ethernet" && p[1] == "connected").map(|p| p[2].clone());
    let mut network = Network { wired, ..Default::default() };
    if !devices.iter().any(|p| p[0] == "wifi") {
        return Ok(network);
    }
    let on = ask("nmcli", &["radio", "wifi"])?.trim() == "enabled";
    network.wireless_on = Some(on);
    if on {
        let known = ask("nmcli", &["-t", "-f", "TYPE,NAME", "connection"]).unwrap_or_default();
        let known: Vec<String> =
            known.lines().map(parts).filter(|p| p.len() > 1 && p[0].contains("wireless")).map(|p| p[1].clone()).collect();
        let again = if look { "yes" } else { "auto" };
        let list = ask("nmcli", &["-t", "-f", "IN-USE,SIGNAL,SECURITY,SSID", "device", "wifi", "list", "--rescan", again])?;
        network.all = read_wireless(&list, &known);
    }
    Ok(network)
}

/// Each once, however many senders it has: the strongest.
fn read_wireless(list: &str, known: &[String]) -> Vec<Wireless> {
    let mut all: Vec<Wireless> = Vec::new();
    for p in list.lines().map(parts).filter(|p| p.len() > 3 && !p[3].is_empty()) {
        let one = Wireless {
            used: p[0] == "*",
            strength: p[1].parse().unwrap_or(0),
            secret: !matches!(p[2].as_str(), "" | "--"),
            known: known.contains(&p[3]),
            name: p[3].clone(),
        };
        match all.iter_mut().find(|w| w.name == one.name) {
            Some(w) => {
                w.used |= one.used;
                w.strength = w.strength.max(one.strength);
            }
            None => all.push(one),
        }
    }
    all.sort_by_key(|w| (!w.used, !w.known, std::cmp::Reverse(w.strength)));
    all
}

pub fn set_wireless(on: bool) -> Result<(), String> {
    ask("nmcli", &["radio", "wifi", if on { "on" } else { "off" }]).map(drop)
}

/// The password is handed over where no other program can read it: not among
/// the words the program is started with.
pub fn join(name: &str, password: Option<&str>) -> Result<(), String> {
    let mut start = Command::new("nmcli");
    if password.is_some() {
        start.arg("--ask");
    }
    start.args(["--wait", "30", "device", "wifi", "connect", name]).env("LC_ALL", "C.UTF-8");
    start.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = start.spawn().map_err(|e| format!("nmcli: {e}"))?;
    if let (Some(mut to), Some(password)) = (child.stdin.take(), password) {
        let _ = to.write_all(format!("{password}\n").as_bytes());
    }
    let answer = said("nmcli", child.wait_with_output())?;
    // It also says so of what went wrong.
    if answer.contains("Error") { Err(answer.trim().into()) } else { Ok(()) }
}

pub fn leave(name: &str) -> Result<(), String> {
    ask("nmcli", &["connection", "down", "id", name]).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sound_is_understood() {
        let sound = read_sound("PipeWire 'pipewire-0'\n\nAudio\n ├─ Devices:\n │      42. Card [alsa]\n │\n ├─ Sinks:\n │  *   52. Speakers (USB) [2]   [vol: 0.40 MUTED]\n │      53. Monitor   [vol: 1.00]\n │\n ├─ Sources:\n │  *   54. Microphone   [vol: 0.75]\n │\n └─ Streams:\n        60. Music\nVideo\n ├─ Sinks:\n │      70. Camera\n");
        assert_eq!(sound.out.len(), 2);
        assert_eq!(sound.out[0], Device { id: "52".into(), name: "Speakers (USB) [2]".into(), used: true, level: 0.4, off: true });
        assert_eq!((sound.into.len(), sound.into[0].level), (1, 0.75));
    }

    #[test]
    fn networks_are_there_once() {
        let all = read_wireless(" :40:WPA2:Home\n*:80:WPA2:Home\n :90::Open \\: air\n :99:WPA2:\n", &["Home".into()]);
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].name.as_str(), all[0].strength, all[0].used, all[0].known), ("Home", 80, true, true));
        assert_eq!((all[1].name.as_str(), all[1].secret), ("Open : air", false));
    }
}
