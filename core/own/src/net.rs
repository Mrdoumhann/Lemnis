//! Servers as folders: sftp://, smb://, ftp:// and dav:// are mounted in the
//! user's own run folder by rclone, with nothing that needs the system's help,
//! and are folders like all others once they are there. Passwords go to rclone
//! by its environment and its input, never by its arguments.

use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// What the user wrote, taken apart.
#[derive(Debug, Clone, PartialEq)]
pub struct Address {
    pub scheme: String,
    pub host: String,
    pub port: Option<u16>,
    pub user: String,
    /// Without the first and the last slash.
    pub path: String,
}

pub const SCHEMES: [&str; 6] = ["sftp", "smb", "ftp", "dav", "davs", "nfs"];

/// `scheme://[user@]host[:port][/path]`; `ssh://` is `sftp://`, `webdav://` is `dav://`.
pub fn parse(text: &str) -> Result<Address, String> {
    let text = text.trim();
    let (scheme, rest) = text.split_once("://").ok_or("Server addresses begin with sftp://, smb://, ftp:// or dav://")?;
    let scheme = match scheme.to_lowercase().as_str() {
        "ssh" | "sftp" => "sftp",
        "webdav" | "dav" | "http" => "dav",
        "webdavs" | "davs" | "https" => "davs",
        other if SCHEMES.contains(&other) => SCHEMES.iter().find(|s| **s == other).copied().unwrap_or("smb"),
        other => return Err(format!("“{other}://” is not a kind of server that can be opened")),
    };
    let (who, path) = rest.split_once('/').map_or((rest, ""), |(a, b)| (a, b));
    let (user, host) = who.rsplit_once('@').map_or(("", who), |(u, h)| (u, h));
    let (host, port) = match host.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => (h, Some(p.parse().map_err(|_| "That port is not one")?)),
        _ => (host, None),
    };
    if host.is_empty() || host.contains(|c: char| c.is_whitespace() || c == '\'' || c == '"') {
        return Err("There is no server in that address".into());
    }
    Ok(Address {
        scheme: scheme.into(), host: host.into(), port, user: user.into(), path: path.trim_matches('/').into(),
    })
}

impl Address {
    /// As it is told to people.
    pub fn shown(&self) -> String {
        let user = if self.user.is_empty() { String::new() } else { format!("{}@", self.user) };
        let port = self.port.map_or(String::new(), |p| format!(":{p}"));
        let path = if self.path.is_empty() { String::new() } else { format!("/{}", self.path) };
        format!("{}://{user}{}{port}{path}", self.scheme, self.host)
    }

    /// The name of the folder it is mounted in.
    pub fn folder_name(&self) -> String {
        let mut name = format!("{}-{}", self.scheme, self.host);
        if let Some(port) = self.port {
            name += &format!("-{port}");
        }
        if !self.path.is_empty() {
            name += &format!("-{}", self.path.replace('/', "-"));
        }
        name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '.' { c } else { '_' }).collect()
    }

    /// The name of the place at the side: the server, then where on it.
    pub fn short(&self) -> String {
        match self.path.rsplit('/').next().filter(|p| !p.is_empty()) {
            Some(last) => format!("{last} on {}", self.host),
            None => self.host.clone(),
        }
    }

    /// What rclone is told, as its settings of a remote and where on it.
    fn remote(&self, user: &str, password: &str) -> Result<(Vec<(String, String)>, String), String> {
        let mut with: Vec<(String, String)> = Vec::new();
        let mut set = |key: &str, value: &str| with.push((format!("RCLONE_CONFIG_LEMNISNET_{key}"), value.to_string()));
        let port = self.port.map(|p| p.to_string());
        let place = match self.scheme.as_str() {
            "sftp" => {
                set("TYPE", "sftp");
                set("HOST", &self.host);
                if let Some(port) = &port {
                    set("PORT", port);
                }
                set("USER", user);
                if !password.is_empty() {
                    set("PASS", &obscure(password)?);
                }
                if env::var_os("SSH_AUTH_SOCK").is_some() {
                    set("KEY_USE_AGENT", "true");
                }
                format!("/{}", self.path)
            }
            "ftp" => {
                set("TYPE", "ftp");
                set("HOST", &self.host);
                if let Some(port) = &port {
                    set("PORT", port);
                }
                let (user, password) = if user.is_empty() { ("anonymous", "anonymous") } else { (user, password) };
                set("USER", user);
                set("PASS", &obscure(password)?);
                format!("/{}", self.path)
            }
            "smb" => {
                if self.path.is_empty() {
                    return Err("Say which share, as smb://server/share".into());
                }
                set("TYPE", "smb");
                set("HOST", &self.host);
                if let Some(port) = &port {
                    set("PORT", port);
                }
                if !user.is_empty() {
                    set("USER", user);
                    set("PASS", &obscure(password)?);
                }
                self.path.clone()
            }
            "dav" | "davs" => {
                set("TYPE", "webdav");
                let http = if self.scheme == "davs" { "https" } else { "http" };
                set("URL", &format!("{http}://{}{}", self.host, port.map_or(String::new(), |p| format!(":{p}"))));
                set("VENDOR", "other");
                if !user.is_empty() {
                    set("USER", user);
                    set("PASS", &obscure(password)?);
                }
                format!("/{}", self.path)
            }
            _ => return Err("That kind of server is mounted by the system, with root: put it in fstab".into()),
        };
        Ok((with, place))
    }
}

fn program(name: &str, var: &str) -> String {
    env::var(var).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| name.into())
}

/// How rclone keeps a password in its settings.
fn obscure(password: &str) -> Result<String, String> {
    let mut child = Command::new(program("rclone", "LEMNIS_RCLONE"))
        .args(["obscure", "-"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
        .map_err(|_| "Servers need rclone, and it is not here".to_string())?;
    if let Some(mut input) = child.stdin.take() {
        let _ = input.write_all(password.as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if text.is_empty() { Err("The password could not be kept for the server".into()) } else { Ok(text) }
}

fn root() -> PathBuf {
    env::var_os("XDG_RUNTIME_DIR").map_or_else(|| env::temp_dir(), PathBuf::from).join("lemnis-net")
}

fn recent_file() -> PathBuf {
    let share = env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| crate::places::home().join(".local/share"));
    share.join("lemnis/servers")
}

/// The servers that were connected to, the last first. Without who or the
/// password.
pub fn recent() -> Vec<String> {
    fs::read_to_string(recent_file()).unwrap_or_default().lines().filter(|l| !l.is_empty()).map(String::from).collect()
}

pub fn remember(address: &Address) {
    let shown = Address { user: String::new(), ..address.clone() }.shown();
    let mut all = recent();
    all.retain(|a| *a != shown);
    all.insert(0, shown);
    all.truncate(8);
    let file = recent_file();
    if let Some(dir) = file.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(file, all.join("\n") + "\n");
}

pub fn forget(shown: &str) {
    let mut all = recent();
    all.retain(|a| a != shown);
    let _ = fs::write(recent_file(), all.join("\n") + "\n");
}

/// Mounts the server in a folder of its own; where that is.
pub fn connect(address: &Address, user: &str, password: &str) -> Result<PathBuf, String> {
    let (settings, place) = address.remote(user, password)?;
    let dir = root();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    }
    let name = address.folder_name();
    let mount = dir.join(&name);
    if let Some((_, there)) = mounted().into_iter().find(|(shown, _)| *shown == address.shown()) {
        return Ok(there);
    }
    fs::create_dir_all(&mount).map_err(|e| e.to_string())?;
    let config = dir.join("rclone.conf");
    let _ = fs::write(&config, "");
    let mut command = Command::new(program("rclone", "LEMNIS_RCLONE"));
    command.args(["mount", &format!("LEMNISNET:{place}")]).arg(&mount)
        .args(["--daemon", "--vfs-cache-mode", "writes", "--dir-cache-time", "20s"])
        .env("RCLONE_CONFIG", &config).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    command.envs(settings);
    let out = command.output().map_err(|_| "Servers need rclone and fuse, and rclone is not here".to_string())?;
    if !out.status.success() {
        let _ = fs::remove_dir(&mount);
        let said = String::from_utf8_lossy(&out.stderr);
        let line = said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("it did not answer");
        let line = line.rsplit("Failed to").next().unwrap_or(line).trim();
        return Err(format!("{} could not be opened: {line}", address.shown()));
    }
    fs::write(dir.join(format!("{name}.address")), address.shown()).map_err(|e| e.to_string())?;
    remember(address);
    Ok(mount)
}

/// The servers that are open: how they are told, and where.
pub fn mounted() -> Vec<(String, PathBuf)> {
    let dir = root();
    let mut all: Vec<(String, PathBuf)> = fs::read_dir(&dir).into_iter().flatten().flatten().filter_map(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        let name = name.strip_suffix(".address")?;
        let mount = dir.join(name);
        // One that has died is not there any more.
        fs::read_dir(&mount).ok()?;
        Some((fs::read_to_string(e.path()).ok()?.trim().to_string(), mount))
    }).collect();
    all.sort();
    all
}

/// Lets go of the server mounted there.
pub fn disconnect(mount: &Path) -> Result<(), String> {
    let out = Command::new(program("fusermount3", "LEMNIS_FUSERMOUNT")).arg("-u").arg(mount).output();
    let ok = out.as_ref().is_ok_and(|o| o.status.success());
    if !ok {
        // A mount that is dead is let go of lazily.
        let lazy = Command::new(program("fusermount3", "LEMNIS_FUSERMOUNT")).args(["-u", "-z"]).arg(mount).output();
        if !lazy.is_ok_and(|o| o.status.success()) {
            return Err("It is in use, and is not let go of".into());
        }
    }
    if let (Some(dir), Some(name)) = (mount.parent(), mount.file_name()) {
        let _ = fs::remove_file(dir.join(format!("{}.address", name.to_string_lossy())));
    }
    let _ = fs::remove_dir(mount);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_taken_apart() {
        let a = parse("sftp://me@host.example:2222/home/me/").unwrap();
        assert_eq!((a.scheme.as_str(), a.host.as_str(), a.port, a.user.as_str(), a.path.as_str()), ("sftp", "host.example", Some(2222), "me", "home/me"));
        assert_eq!(parse("smb://nas/photos/2020").unwrap().path, "photos/2020");
        assert_eq!(parse("ssh://box").unwrap().scheme, "sftp");
        assert_eq!(parse("webdav://cloud/dav").unwrap().scheme, "dav");
        assert!(parse("host.example").is_err());
        assert!(parse("gopher://x").is_err());
        assert!(parse("sftp://").is_err());
    }

    #[test]
    fn it_is_told_and_named() {
        let a = parse("sftp://me@host:22/a b/c").unwrap();
        assert_eq!(a.shown(), "sftp://me@host:22/a b/c");
        assert_eq!(a.folder_name(), "sftp-host-22-a_b-c");
        assert_eq!(a.short(), "c on host");
        assert_eq!(parse("smb://nas").unwrap().short(), "nas");
    }

    #[test]
    fn a_share_is_needed_for_smb() {
        assert!(parse("smb://nas").unwrap().remote("me", "").is_err());
    }
}
