//! The end of Lemnis: the apps are asked to close first, as by their own close
//! buttons, so that they can save, or ask about what is not saved.

use std::{io::Read, os::unix::net::UnixStream, time::Duration};

use signal_hook::{
    consts::{SIGHUP, SIGINT, SIGTERM},
    low_level::pipe,
};
use smithay::reexports::calloop::{
    generic::Generic,
    timer::{TimeoutAction, Timer},
    Interest, LoopHandle, Mode, PostAction,
};

use crate::state::Lemnis;

/// How long the apps have to close.
const PATIENCE: Duration = Duration::from_secs(5);
/// With its last window closed, an app may still be writing.
const LAST_WORDS: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, PartialEq)]
pub enum Why {
    /// By the keys: an app that does not close, with a question perhaps, stops it.
    Asked,
    /// By the system, which does not wait for an answer.
    Told,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Ending {
    Closing(Why),
    Leaving,
}

/// The system, or a terminal, tells Lemnis to end.
pub fn listen(handle: &LoopHandle<'static, Lemnis>) -> Result<(), Box<dyn std::error::Error>> {
    let (read, write) = UnixStream::pair()?;
    read.set_nonblocking(true)?;
    for signal in [SIGTERM, SIGINT, SIGHUP] {
        pipe::register(signal, write.try_clone()?)?;
    }
    handle.insert_source(Generic::new(read, Interest::READ, Mode::Level), |_, read, state| {
        while matches!((&**read).read(&mut [0; 16]), Ok(1..)) {}
        // Said twice, it is still the one end: the first is under way.
        if !matches!(state.ending, Some(Ending::Closing(Why::Told) | Ending::Leaving)) {
            state.end(Why::Told);
        }
        Ok(PostAction::Continue)
    })?;
    Ok(())
}

impl Lemnis {
    /// Asked again while the apps are closing, it ends at once.
    pub fn end(&mut self, why: Why) {
        if self.ending.is_some() && why == Why::Asked {
            self.signal.stop();
            return;
        }
        tracing::info!("ending; {} windows to close", self.windows.len());
        let ending = Ending::Closing(why);
        self.ending = Some(ending);
        for p in &self.windows {
            self.close(&p.window);
        }
        self.after(PATIENCE, move |state| {
            // Meanwhile it may have become another end, or none.
            if state.ending != Some(ending) {
                return;
            }
            match why {
                Why::Told => state.signal.stop(),
                Why::Asked => {
                    tracing::info!("{} windows stayed open: not ending", state.windows.len());
                    state.ending = None;
                    #[cfg(feature = "screen")]
                    {
                        state.then = None;
                    }
                    state.show_all();
                }
            }
        });
    }

    /// After each round of events.
    pub fn end_if_empty(&mut self) {
        if self.windows.is_empty() && matches!(self.ending, Some(Ending::Closing(_))) {
            self.ending = Some(Ending::Leaving);
            self.after(LAST_WORDS, |state| state.signal.stop());
        }
    }

    pub fn after(&mut self, time: Duration, then: impl FnOnce(&mut Lemnis) + 'static) {
        let mut then = Some(then);
        let set = self.handle.insert_source(Timer::from_duration(time), move |_, _, state| {
            if let Some(then) = then.take() {
                then(state);
            }
            TimeoutAction::Drop
        });
        if set.is_err() {
            self.signal.stop();
        }
    }
}
