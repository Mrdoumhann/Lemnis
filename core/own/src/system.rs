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

// ---- Bluetooth ----------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Gadget {
    pub mac: String,
    pub name: String,
    pub paired: bool,
    pub connected: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bluetooth {
    /// None: there is no adapter.
    pub on: Option<bool>,
    pub all: Vec<Gadget>,
}

fn bluetoothctl(with: &[&str]) -> Result<String, String> {
    ask(&std::env::var("LEMNIS_BLUETOOTH").unwrap_or_else(|_| "bluetoothctl".into()), with)
}

/// What is known, and with `look` what is near too, for a few seconds.
pub fn bluetooth(look: bool) -> Result<Bluetooth, String> {
    let shown = match bluetoothctl(&["show"]) {
        Ok(text) => text,
        Err(e) if e.contains("No default controller") => return Ok(Bluetooth::default()),
        Err(e) => return Err(e),
    };
    if shown.contains("No default controller") {
        return Ok(Bluetooth::default());
    }
    let on = shown.lines().any(|l| l.trim() == "Powered: yes");
    let mut bluetooth = Bluetooth { on: Some(on), all: Vec::new() };
    if !on {
        return Ok(bluetooth);
    }
    if look {
        let _ = bluetoothctl(&["--timeout", "5", "scan", "on"]);
    }
    let list = bluetoothctl(&["devices"])?;
    for (mac, name) in read_gadgets(&list).into_iter().take(24) {
        let info = bluetoothctl(&["info", &mac]).unwrap_or_default();
        let is = |key: &str| info.lines().any(|l| l.trim() == format!("{key}: yes"));
        bluetooth.all.push(Gadget { paired: is("Paired"), connected: is("Connected"), mac, name });
    }
    // Those in use first, then those known, then the rest.
    bluetooth.all.sort_by_key(|g| (!g.connected, !g.paired));
    Ok(bluetooth)
}

/// "Device 00:11:22:33:44:55 Headphones", one to a line.
fn read_gadgets(text: &str) -> Vec<(String, String)> {
    text.lines().filter_map(|line| {
        let rest = line.trim().strip_prefix("Device ")?;
        let (mac, name) = rest.split_once(' ').unwrap_or((rest, ""));
        let name = if name.trim().is_empty() { mac.replace(':', "-") } else { name.trim().into() };
        (mac.len() == 17).then(|| (mac.to_string(), name))
    }).collect()
}

pub fn set_bluetooth(on: bool) -> Result<(), String> {
    bluetoothctl(&["power", if on { "on" } else { "off" }]).map(drop)
}

/// Used with: paired and trusted if it is not yet, then joined.
pub fn join_gadget(mac: &str, paired: bool) -> Result<(), String> {
    if !paired {
        bluetoothctl(&["pair", mac])?;
        bluetoothctl(&["trust", mac])?;
    }
    bluetoothctl(&["connect", mac]).map(drop)
}

pub fn leave_gadget(mac: &str) -> Result<(), String> {
    bluetoothctl(&["disconnect", mac]).map(drop)
}

pub fn forget_gadget(mac: &str) -> Result<(), String> {
    bluetoothctl(&["remove", mac]).map(drop)
}

// ---- the battery and the power --------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Battery {
    pub percent: u32,
    pub state: String,
    /// Until it is empty, or full, when that can be said.
    pub minutes: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Power {
    pub battery: Option<Battery>,
    pub mains: Option<bool>,
    pub profiles: Vec<String>,
    pub profile: String,
}

fn number_in(path: &std::path::Path) -> Option<f64> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn read_battery(dir: &std::path::Path) -> Option<Battery> {
    let text = |name: &str| std::fs::read_to_string(dir.join(name)).ok().map(|t| t.trim().to_string());
    let percent = number_in(&dir.join("capacity"))? as u32;
    let state = text("status").unwrap_or_default();
    // Energy over power, or charge over current: the hours it is good for.
    let pair = |a: &str, b: &str, full: &str| Some((number_in(&dir.join(a))?, number_in(&dir.join(b))?, number_in(&dir.join(full))?));
    let (now, rate, full) = pair("energy_now", "power_now", "energy_full").or_else(|| pair("charge_now", "current_now", "charge_full"))?;
    let hours = match state.as_str() {
        "Discharging" if rate > 0.0 => Some(now / rate),
        "Charging" if rate > 0.0 => Some((full - now).max(0.0) / rate),
        _ => None,
    };
    Some(Battery { percent, state, minutes: hours.map(|h| (h * 60.0).round() as u32) })
}

pub fn power() -> Result<Power, String> {
    let root = std::env::var_os("LEMNIS_POWER_SUPPLY").map_or_else(|| "/sys/class/power_supply".into(), std::path::PathBuf::from);
    let mut power = Power::default();
    let mut names: Vec<_> = std::fs::read_dir(&root).into_iter().flatten().flatten().map(|e| e.path()).collect();
    names.sort();
    for dir in &names {
        let kind = std::fs::read_to_string(dir.join("type")).unwrap_or_default();
        match kind.trim() {
            "Battery" if power.battery.is_none() && std::fs::read_to_string(dir.join("scope")).map_or(true, |s| s.trim() != "Device") => {
                power.battery = read_battery(dir);
            }
            "Mains" => power.mains = Some(number_in(&dir.join("online")) == Some(1.0)),
            _ => {}
        }
    }
    if let Ok(text) = ask(&std::env::var("LEMNIS_PROFILES").unwrap_or_else(|_| "powerprofilesctl".into()), &["list"]) {
        (power.profiles, power.profile) = read_profiles(&text);
    }
    Ok(power)
}

/// "* balanced:" and "  performance:", with more under each.
fn read_profiles(text: &str) -> (Vec<String>, String) {
    let mut all = Vec::new();
    let mut used = String::new();
    for line in text.lines() {
        let top = !line.starts_with("    ") && line.trim_end().ends_with(':');
        if top {
            let name = line.trim_start_matches(['*', ' ']).trim_end_matches(':').to_string();
            if line.starts_with('*') {
                used = name.clone();
            }
            all.push(name);
        }
    }
    (all, used)
}

pub fn set_profile(name: &str) -> Result<(), String> {
    ask(&std::env::var("LEMNIS_PROFILES").unwrap_or_else(|_| "powerprofilesctl".into()), &["set", name]).map(drop)
}

// ---- the date, the time zone, and the language ------------------------------------

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Clock {
    pub zone: String,
    /// The time is set from the network.
    pub auto: bool,
    pub zones: Vec<String>,
}

fn timedatectl(with: &[&str]) -> Result<String, String> {
    ask(&std::env::var("LEMNIS_TIMEDATE").unwrap_or_else(|_| "timedatectl".into()), with)
}

fn localectl(with: &[&str]) -> Result<String, String> {
    ask(&std::env::var("LEMNIS_LOCALE").unwrap_or_else(|_| "localectl".into()), with)
}

fn value_of(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=')).map(|v| v.trim().to_string())
}

pub fn clock() -> Result<Clock, String> {
    let shown = timedatectl(&["show", "-p", "Timezone", "-p", "NTP"])?;
    let zones = timedatectl(&["list-timezones"]).unwrap_or_default();
    Ok(Clock {
        zone: value_of(&shown, "Timezone").unwrap_or_default(),
        auto: value_of(&shown, "NTP").is_some_and(|v| v == "yes"),
        zones: zones.lines().map(str::to_string).collect(),
    })
}

pub fn set_zone(zone: &str) -> Result<(), String> {
    timedatectl(&["set-timezone", zone]).map(drop)
}

pub fn set_auto(on: bool) -> Result<(), String> {
    timedatectl(&["set-ntp", if on { "true" } else { "false" }]).map(drop)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Region {
    /// "en_US.UTF-8".
    pub language: String,
    pub all: Vec<String>,
}

pub fn region() -> Result<Region, String> {
    let status = localectl(&["status"])?;
    let language = status.lines().find_map(|l| {
        let rest = l.trim().strip_prefix("System Locale:")?;
        rest.split_whitespace().find_map(|w| w.strip_prefix("LANG=")).map(str::to_string)
    });
    let all = localectl(&["list-locales"]).unwrap_or_default();
    Ok(Region { language: language.unwrap_or_default(), all: all.lines().map(str::to_string).collect() })
}

pub fn set_language(locale: &str) -> Result<(), String> {
    localectl(&["set-locale", &format!("LANG={locale}")]).map(drop)
}

// ---- the screen -----------------------------------------------------------------------

/// What the monitor can show, as Lemnis wrote it: the monitor, "1920x1080@60",
/// and whether it is the one in use.
pub fn modes() -> Vec<(String, String, bool)> {
    let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR") else { return Vec::new() };
    let text = std::fs::read_to_string(std::path::Path::new(&runtime).join("lemnis-monitors")).unwrap_or_default();
    read_modes(&text)
}

fn read_modes(text: &str) -> Vec<(String, String, bool)> {
    text.lines().filter_map(|line| {
        let (now, rest) = match line.strip_prefix("* ") {
            Some(rest) => (true, rest),
            None => (false, line),
        };
        let (monitor, mode) = rest.split_once(' ')?;
        Some((monitor.to_string(), mode.to_string(), now))
    }).collect()
}

/// "1920x1080@60" as people say it.
pub fn said_mode(mode: &str) -> String {
    match mode.split_once('@') {
        Some((size, rate)) => format!("{} · {rate} Hz", size.replace('x', " × ")),
        None => mode.replace('x', " × "),
    }
}

// ---- about this computer ------------------------------------------------------------

/// What there is to know of the computer, as rows.
pub fn about() -> Vec<(String, String)> {
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let field = |text: &str, key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.trim_start().strip_prefix('=').or_else(|| l.strip_prefix(key)?.trim_start().strip_prefix(':')))
        .map(|v| v.trim().trim_matches('"').to_string());
    let release = read("/etc/os-release");
    let mut rows = Vec::new();
    rows.push(("System".into(), field(&release, "PRETTY_NAME").unwrap_or_else(|| "Linux".into())));
    rows.push(("Lemnis".into(), env!("CARGO_PKG_VERSION").into()));
    rows.push(("Name".into(), read("/proc/sys/kernel/hostname").trim().into()));
    rows.push(("Kernel".into(), read("/proc/sys/kernel/osrelease").trim().into()));
    let cpu = read("/proc/cpuinfo");
    let cores = cpu.lines().filter(|l| l.starts_with("processor")).count();
    if let Some(model) = field(&cpu, "model name") {
        rows.push(("Processor".into(), format!("{} ({cores} threads)", model.split_whitespace().collect::<Vec<_>>().join(" "))));
    }
    let memory = read("/proc/meminfo");
    if let Some(kb) = field(&memory, "MemTotal").and_then(|v| v.trim_end_matches("kB").trim().parse::<f64>().ok()) {
        rows.push(("Memory".into(), format!("{:.1} GB", kb / 1024.0 / 1024.0)));
    }
    if let Some((free, all)) = disk("/") {
        rows.push(("Disk".into(), format!("{:.0} GB, {:.0} GB free", all as f64 / 1e9, free as f64 / 1e9)));
    }
    rows
}

/// Who is using the computer: the login, the name, the home.
pub fn user() -> Vec<(String, String)> {
    let login = std::env::var("USER").unwrap_or_default();
    let entry = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    let line = entry.lines().find(|l| l.split(':').next() == Some(login.as_str())).unwrap_or_default();
    let field = |n: usize| line.split(':').nth(n).unwrap_or_default().to_string();
    let name = field(4);
    let name = name.split(',').next().unwrap_or_default().to_string();
    let mut rows = vec![("Login".to_string(), login)];
    if !name.is_empty() {
        rows.insert(0, ("Name".into(), name));
    }
    rows.push(("Home".into(), field(5)));
    rows.push(("Shell".into(), field(6)));
    rows
}

fn disk(path: &str) -> Option<(u64, u64)> {
    let name = std::ffi::CString::new(path).ok()?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    (unsafe { libc::statvfs(name.as_ptr(), &mut stat) } == 0).then(|| (stat.f_bavail as u64 * stat.f_frsize as u64, stat.f_blocks as u64 * stat.f_frsize as u64))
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

    #[test]
    fn gadgets_and_profiles_are_understood() {
        let all = read_gadgets("Device 00:11:22:33:44:55 Headphones\nDevice AA:BB:CC:DD:EE:FF \nnoise\n");
        assert_eq!(all, [("00:11:22:33:44:55".into(), "Headphones".into()), ("AA:BB:CC:DD:EE:FF".into(), "AA-BB-CC-DD-EE-FF".into())]);
        let (all, used) = read_profiles("  performance:\n    CpuDriver:\tintel_pstate\n\n* balanced:\n    CpuDriver:\tintel_pstate\n\n  power-saver:\n    CpuDriver:\tintel_pstate\n");
        assert_eq!((all.as_slice(), used.as_str()), (["performance".to_string(), "balanced".into(), "power-saver".into()].as_slice(), "balanced"));
    }

    #[test]
    fn a_battery_tells_its_hours() {
        let dir = std::env::temp_dir().join(format!("lemnis-battery-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, value) in [("capacity", "50"), ("status", "Discharging"), ("energy_now", "30000000"), ("power_now", "15000000"), ("energy_full", "60000000")] {
            std::fs::write(dir.join(name), format!("{value}\n")).unwrap();
        }
        let battery = read_battery(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!((battery.percent, battery.minutes), (50, Some(120)));
    }

    #[test]
    fn the_computer_is_described() {
        let rows = about();
        assert!(rows.iter().any(|r| r.0 == "Kernel" && !r.1.is_empty()));
        assert!(rows.iter().any(|r| r.0 == "Memory"));
    }

    #[test]
    fn modes_are_read() {
        let all = read_modes("* DP-1 1920x1080@60\nDP-1 1920x1080@50\n");
        assert_eq!(all, [("DP-1".into(), "1920x1080@60".into(), true), ("DP-1".into(), "1920x1080@50".into(), false)]);
        assert_eq!(said_mode("1920x1080@60"), "1920 × 1080 · 60 Hz");
    }
}
