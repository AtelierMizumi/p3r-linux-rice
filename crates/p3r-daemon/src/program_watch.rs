//! New readings of the program whose window is shown large, while it is.
use p3r_actions::program::{ProgramMeter, ProgramUse};
use std::path::Path;
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(1);
/// The processor takes two samples: the second follows soon.
const SECOND: Duration = Duration::from_millis(300);

#[derive(Default)]
pub struct ProgramWatch {
    coming: Option<(u64, Receiver<Option<ProgramUse>>, Instant)>,
}

impl ProgramWatch {
    /// A reading, if there is a new one; `Some(None)` when nothing can be known about the program. `shown` is the window
    /// and its program.
    pub fn tick(&mut self, shown: Option<(u64, Option<u32>)>, now: Instant) -> Option<Option<ProgramUse>> {
        let Some((id, pid)) = shown else {
            // The thread ends when nobody listens.
            self.coming = None;
            return None;
        };
        if self.coming.as_ref().is_none_or(|c| c.0 != id) {
            let (tx, rx) = sync_channel(1);
            std::thread::spawn(move || {
                let mut meter = pid.map(|p| ProgramMeter::new(Path::new("/proc"), p));
                let mut wait = SECOND;
                loop {
                    let got = meter.as_mut().and_then(ProgramMeter::read);
                    let end = got.is_none();
                    if tx.send(got).is_err() || end {
                        return;
                    }
                    std::thread::sleep(std::mem::replace(&mut wait, EVERY));
                }
            });
            self.coming = Some((id, rx, now));
        }
        let (_, rx, due) = self.coming.as_mut()?;
        match rx.try_recv() {
            Ok(r) => {
                *due = now + SECOND;
                Some(r)
            }
            // The window stays known as the one that was asked about.
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                *due = now + Duration::from_secs(3600);
                None
            }
        }
    }

    pub fn wake(&self, now: Instant) -> Option<Duration> {
        self.coming.as_ref().map(|(.., due)| due.saturating_duration_since(now).max(Duration::from_millis(40)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(w: &mut ProgramWatch, shown: (u64, Option<u32>)) -> Option<ProgramUse> {
        for _ in 0..400 {
            if let Some(r) = w.tick(Some(shown), Instant::now()) {
                return r;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("no reading came");
    }

    #[test]
    fn it_reads_the_program_that_is_shown_and_stops_with_it() {
        let mut w = ProgramWatch::default();
        let me = std::process::id();
        let first = wait(&mut w, (1, Some(me))).expect("this very program");
        assert!(first.memory_mib > 0 && first.cpu_pct.is_none());
        assert!(wait(&mut w, (1, Some(me))).unwrap().cpu_pct.is_some());
        assert_eq!(wait(&mut w, (2, None)), None, "another window, of nobody known");
        assert!(w.tick(None, Instant::now()).is_none() && w.wake(Instant::now()).is_none());
    }
}
