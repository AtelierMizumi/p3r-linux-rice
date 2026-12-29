//! What the Item page lists, read beside the drawing loop. The files may lie on a disk that has gone to sleep and the
//! clipboard tool may be slow just after a login; the menu has every key and must not stand still for either.
use p3r_actions::camp::ItemSnapshot;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

/// Reading takes a few hundredths of a second on a warm machine: with this patience the page opens complete.
pub const PATIENCE: Duration = Duration::from_millis(150);

type Read = Arc<dyn Fn() -> ItemSnapshot + Send + Sync>;

pub struct ItemPage {
    read: Read,
    coming: Option<Receiver<ItemSnapshot>>,
    /// The reading under way began before the page was asked for, so something newer may be missing in it.
    old: bool,
    known: Option<ItemSnapshot>,
}

impl ItemPage {
    /// Reads once at once, so that the first opening after a login has something to show.
    pub fn start(read: impl Fn() -> ItemSnapshot + Send + Sync + 'static) -> Self {
        let mut page = Self { read: Arc::new(read), coming: None, old: false, known: None };
        page.begin();
        page
    }

    fn begin(&mut self) {
        let (tx, rx) = channel();
        let read = Arc::clone(&self.read);
        std::thread::spawn(move || tx.send(read()));
        self.coming = Some(rx);
        self.old = false;
    }

    /// The lists for a page that opens now: fresh ones if they come within `patience`, else the last known ones. `None`
    /// when nothing is known yet; [`ItemPage::poll`] then brings them.
    pub fn open(&mut self, patience: Duration) -> Option<ItemSnapshot> {
        self.poll();
        if self.coming.is_some() {
            self.old = true;
        } else {
            self.begin();
        }
        let got = self.coming.as_ref().map(|rx| rx.recv_timeout(patience));
        if let Some(Ok(s)) = got {
            self.arrived(s);
        } else if got == Some(Err(RecvTimeoutError::Disconnected)) {
            self.coming = None;
        }
        self.known.clone()
    }

    /// Lists that have come since.
    pub fn poll(&mut self) -> Option<ItemSnapshot> {
        match self.coming.as_ref()?.try_recv() {
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => {
                self.coming = None;
                return None;
            }
            Ok(s) => self.arrived(s),
        }
        self.known.clone()
    }

    fn arrived(&mut self, lists: ItemSnapshot) {
        self.known = Some(lists);
        self.coming = None;
        if self.old {
            self.begin();
        }
    }

    /// Nothing else wakes the loop when they are there.
    pub fn is_waiting(&self) -> bool {
        self.coming.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3r_actions::camp::ClipboardEntry;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Instant;

    fn lists(n: u64) -> ItemSnapshot {
        ItemSnapshot { clipboard: vec![ClipboardEntry { id: n.to_string(), preview: "x".into() }], ..Default::default() }
    }

    fn number(s: &ItemSnapshot) -> u64 {
        s.clipboard[0].id.parse().unwrap()
    }

    /// The nth reading gives n and takes as long as `slow` says at its start.
    fn page(slow: &Arc<AtomicU64>) -> ItemPage {
        let (slow, n) = (Arc::clone(slow), AtomicU64::new(0));
        ItemPage::start(move || {
            let n = n.fetch_add(1, Ordering::SeqCst) + 1;
            std::thread::sleep(Duration::from_millis(slow.load(Ordering::SeqCst)));
            lists(n)
        })
    }

    fn next(p: &mut ItemPage) -> ItemSnapshot {
        for _ in 0..2000 {
            if let Some(s) = p.poll() {
                return s;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("nothing came");
    }

    #[test]
    fn a_slow_disk_does_not_hold_the_page_back() {
        let slow = Arc::new(AtomicU64::new(600));
        let mut p = page(&slow);
        let t = Instant::now();
        assert_eq!(p.open(PATIENCE), None, "nothing is known right after the start");
        assert!(t.elapsed() < Duration::from_millis(300), "{:?}", t.elapsed());
        assert!(p.is_waiting());
        assert_eq!(number(&next(&mut p)), 1);
        // The first reading began before the page was opened: a second one follows by itself.
        assert_eq!(number(&next(&mut p)), 2);
        assert!(!p.is_waiting());
        let t = Instant::now();
        assert_eq!(p.open(PATIENCE).map(|s| number(&s)), Some(2), "the last known lists");
        assert!(t.elapsed() < Duration::from_millis(400), "{:?}", t.elapsed());
        assert_eq!(number(&next(&mut p)), 3);
    }

    #[test]
    fn a_quick_reading_is_on_the_page_when_it_opens() {
        let mut p = page(&Arc::new(AtomicU64::new(0)));
        next(&mut p);
        assert_eq!(p.open(Duration::from_secs(5)).map(|s| number(&s)), Some(2));
        assert!(!p.is_waiting() && p.poll().is_none());
    }

    #[test]
    fn a_reading_that_fails_is_tried_again() {
        let n = AtomicU64::new(0);
        let mut p = ItemPage::start(move || if n.fetch_add(1, Ordering::SeqCst) == 0 { panic!("on purpose") } else { lists(7) });
        while p.is_waiting() {
            assert_eq!(p.poll(), None);
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(p.open(Duration::from_secs(5)).map(|s| number(&s)), Some(7));
    }
}
