//! What systemd says about the service that is shown large, again and again while it is.
use p3r_actions::runner::OsRunner;
use p3r_actions::service::{read_service, ServiceFacts};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(2);
type Facts = Option<ServiceFacts>;

pub struct ServiceWatch {
    read: fn(&str) -> Facts,
    coming: Option<(String, Receiver<Facts>, Instant)>,
}

impl Default for ServiceWatch {
    fn default() -> Self {
        Self { read: |unit| read_service(unit, &OsRunner), coming: None }
    }
}

impl ServiceWatch {
    pub fn tick(&mut self, unit: Option<&str>, now: Instant) -> Option<Facts> {
        let Some(unit) = unit else {
            // The thread ends when nobody listens.
            self.coming = None;
            return None;
        };
        if self.coming.as_ref().is_none_or(|c| c.0 != unit) {
            let (tx, rx) = sync_channel(1);
            let (read, name) = (self.read, unit.to_string());
            std::thread::spawn(move || {
                while tx.send(read(&name)).is_ok() {
                    std::thread::sleep(EVERY);
                }
            });
            self.coming = Some((unit.into(), rx, now));
        }
        let (_, rx, due) = self.coming.as_mut()?;
        match rx.try_recv() {
            Ok(r) => {
                *due = now + EVERY;
                Some(r)
            }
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

    #[test]
    fn it_tells_of_the_service_that_is_shown_and_stops_with_it() {
        let mut w = ServiceWatch { read: |u| Some(ServiceFacts { state: u.into(), ..Default::default() }), coming: None };
        for unit in ["a.service", "b.service"] {
            let got = (0..400).find_map(|_| {
                std::thread::sleep(Duration::from_millis(5));
                w.tick(Some(unit), Instant::now())
            });
            assert_eq!(got.flatten().unwrap().state, unit);
        }
        assert!(w.tick(None, Instant::now()).is_none() && w.wake(Instant::now()).is_none());
    }
}
