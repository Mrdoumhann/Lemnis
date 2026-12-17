//! How busy the processor is and how full the memory, for a sign beside the
//! clock: read only while the sign is wanted.

use std::{fs, time::Duration};

use smithay::reexports::calloop::{timer::{TimeoutAction, Timer}, LoopHandle};

use crate::state::Lemnis;

#[derive(Debug, Default)]
pub struct Perf {
    /// Of the processor and of the memory, in hundredths; None until read.
    pub now: Option<(u8, u8)>,
    /// The processor's time at work and in all, when last read.
    before: (u64, u64),
}

/// Time at work and in all, of the first line of /proc/stat.
fn worked(stat: &str) -> Option<(u64, u64)> {
    let times: Vec<u64> = stat.lines().next()?.split_whitespace().skip(1).take(8).filter_map(|t| t.parse().ok()).collect();
    let all = times.iter().sum::<u64>();
    // Idle and waiting for the disk are not work.
    Some((all - times.get(3)? - times.get(4)?, all))
}

/// The share of the memory that is not to be had, of /proc/meminfo.
fn full(info: &str) -> Option<u8> {
    let of = |name: &str| info.lines().find_map(|l| l.strip_prefix(name)?.split_whitespace().next()?.parse::<u64>().ok());
    let (all, free) = (of("MemTotal:")?, of("MemAvailable:")?);
    Some((100 - free.min(all) * 100 / all.max(1)) as u8)
}

impl Perf {
    fn read(&mut self) -> Option<(u8, u8)> {
        let (busy, all) = worked(&fs::read_to_string("/proc/stat").ok()?)?;
        let (was_busy, was_all) = std::mem::replace(&mut self.before, (busy, all));
        let processor = busy.saturating_sub(was_busy) * 100 / all.saturating_sub(was_all).max(1);
        Some((processor.min(100) as u8, full(&fs::read_to_string("/proc/meminfo").ok()?)?))
    }
}

pub fn watch(handle: &LoopHandle<'static, Lemnis>) -> Result<(), Box<dyn std::error::Error>> {
    handle.insert_source(Timer::immediate(), |_, _, state: &mut Lemnis| {
        let now = if state.settings.is_on("dock-perf") { state.perf.read() } else { None };
        if now != state.perf.now {
            state.perf.now = now;
            state.dirty = true;
        }
        TimeoutAction::ToDuration(Duration::from_secs(2))
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_kernel_says() {
        assert_eq!(worked("cpu  10 0 20 60 10 0 0 0 5 0\ncpu0 1"), Some((30, 100)));
        assert_eq!(full("MemTotal: 1000 kB\nMemFree: 10 kB\nMemAvailable:  250 kB\n"), Some(75));
    }
}
