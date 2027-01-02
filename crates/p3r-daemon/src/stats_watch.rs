//! New readings for the Stats page, one a second while it is open.
use p3r_actions::camp::StatusSnapshot;
use p3r_actions::vitals::Meter;
use std::path::Path;
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct StatsWatch {
    coming: Option<(Receiver<StatusSnapshot>, Instant)>,
}

impl StatsWatch {
    /// A new reading, if there is one. `now_shown` is what the open page shows; `None` when it is not open.
    pub fn tick(&mut self, now_shown: Option<&StatusSnapshot>, now: Instant) -> Option<StatusSnapshot> {
        let Some(shown) = now_shown else {
            // The thread ends when nobody listens.
            self.coming = None;
            return None;
        };
        let Some((rx, due)) = &mut self.coming else {
            let (tx, rx) = sync_channel(1);
            let mut s = shown.clone();
            std::thread::spawn(move || {
                let mut meter = Meter::new(Path::new("/proc"), Path::new("/sys"));
                loop {
                    std::thread::sleep(EVERY);
                    s.read_again(&mut meter);
                    if tx.send(s.clone()).is_err() {
                        return;
                    }
                }
            });
            self.coming = Some((rx, now + EVERY));
            return None;
        };
        match rx.try_recv() {
            Ok(mut s) => {
                *due = now + EVERY;
                // Those two may have been changed or read since the thread began.
                (s.power, s.disks) = (shown.power.clone(), shown.disks.clone());
                Some(s)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.coming = None;
                None
            }
        }
    }

    pub fn wake(&self, now: Instant) -> Option<Duration> {
        self.coming.as_ref().map(|(_, due)| due.saturating_duration_since(now).max(Duration::from_millis(40)))
    }
}
