//! Reads the networks again and again while Social Link is open, beside the drawing loop: a search takes seconds.
use p3r_actions::camp::{CommuSnapshot, Scan};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(5);
/// After a command: NetworkManager may go back to the network it had before.
const SOON: Duration = Duration::from_secs(1);

pub struct LinkWatch {
    read: Arc<dyn Fn(Scan) -> CommuSnapshot + Send + Sync>,
    coming: Option<Receiver<CommuSnapshot>>,
    /// When to read next; at once when it is not set.
    next: Option<Instant>,
    /// The owner wants a search now.
    asked: bool,
}

impl LinkWatch {
    pub fn new(read: impl Fn(Scan) -> CommuSnapshot + Send + Sync + 'static) -> Self {
        Self { read: Arc::new(read), coming: None, next: None, asked: false }
    }

    pub fn ask(&mut self) {
        self.asked = true;
        self.coming = None;
        self.next = None;
    }

    /// A new reading, if there is one. `open`: the page is on the screen. `busy`: a command is changing the networks, so
    /// that a reading begun before its end would show the old state.
    pub fn tick(&mut self, open: bool, busy: bool, now: Instant) -> Option<CommuSnapshot> {
        if !open {
            (self.coming, self.next, self.asked) = (None, None, false);
            return None;
        }
        if busy {
            (self.coming, self.next) = (None, Some(now + SOON));
            return None;
        }
        let Some(rx) = &self.coming else {
            if self.next.is_none_or(|t| now >= t) {
                let (tx, rx) = channel();
                let (read, scan) = (Arc::clone(&self.read), if self.asked { Scan::Yes } else { Scan::Auto });
                std::thread::spawn(move || tx.send(read(scan)));
                self.coming = Some(rx);
            }
            return None;
        };
        let got = match rx.try_recv() {
            Err(TryRecvError::Empty) => return None,
            got => got.ok(),
        };
        (self.coming, self.next, self.asked) = (None, Some(now + EVERY), false);
        got
    }

    pub fn is_searching(&self) -> bool {
        self.asked
    }

    /// Nothing else wakes the loop for the next step.
    pub fn wake(&self, now: Instant) -> Option<Duration> {
        if self.coming.is_some() {
            return Some(Duration::from_millis(100));
        }
        self.next.map(|t| t.saturating_duration_since(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn until(w: &mut LinkWatch, now: Instant) -> CommuSnapshot {
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end {
            if let Some(s) = w.tick(true, false, now) {
                return s;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("no reading came")
    }

    #[test]
    fn it_reads_while_the_page_is_open_and_drops_what_a_command_has_made_old() {
        let scans = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&scans);
        let mut w = LinkWatch::new(move |s| {
            log.lock().unwrap().push(s);
            CommuSnapshot::default()
        });
        let t = Instant::now();
        assert_eq!((w.tick(false, false, t), w.wake(t)), (None, None), "closed: no work and no waking");
        until(&mut w, t);
        assert_eq!(*scans.lock().unwrap(), [Scan::Auto]);
        assert_eq!((w.tick(true, false, t), w.wake(t)), (None, Some(EVERY)));

        let t = t + EVERY;
        w.tick(true, false, t);
        assert!(w.coming.is_some());
        w.tick(true, true, t);
        assert!(w.coming.is_none(), "begun before the command ended");
        assert_eq!((w.tick(true, false, t), w.wake(t)), (None, Some(SOON)));
        // The reading that was dropped still runs to its end; on a busy machine later than the next one.
        let end = Instant::now() + Duration::from_secs(5);
        while scans.lock().unwrap().len() < 2 && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(*scans.lock().unwrap(), [Scan::Auto, Scan::Auto]);

        w.ask();
        assert!(w.is_searching());
        until(&mut w, t);
        assert!(!w.is_searching());
        assert_eq!(scans.lock().unwrap().last(), Some(&Scan::Yes));
        w.tick(false, false, t);
        assert_eq!(w.wake(t), None);
    }
}
