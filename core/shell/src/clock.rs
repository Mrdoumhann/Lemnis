//! The time, as people here read it.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn local() -> libc::tm {
    let seconds = since_epoch().as_secs() as libc::time_t;
    // Safety: both are of their types, and only the second is written to.
    unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_r(&seconds, &mut t);
        t
    }
}

/// For the name of a file: "2026-12-16 14-32-05".
pub fn stamp() -> String {
    let t = local();
    format!(
        "{}-{:02}-{:02} {:02}-{:02}-{:02}",
        t.tm_year + 1900, t.tm_mon + 1, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec,
    )
}

/// The time and the date: "14:32", "16 Dec".
pub fn now() -> (String, String) {
    const MONTHS: [&str; 12] =
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let t = local();
    let month = MONTHS.get(t.tm_mon as usize).unwrap_or(&"");
    (format!("{:02}:{:02}", t.tm_hour, t.tm_min), format!("{} {month}", t.tm_mday))
}

/// Until it is another minute.
pub fn until_next() -> Duration {
    let now = since_epoch();
    Duration::from_millis(60_020 - (now.as_millis() % 60_000) as u64)
}

fn since_epoch() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}
