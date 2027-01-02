//! What the pages of the menu list, read beside the drawing loop, and the commands after which a page stays open. Asking
//! NetworkManager takes half a second, a user's services a tenth: the menu must not stand still for either.
//!
//! A page opens with what was last read, which is asked for again when the menu comes up, and gets a new reading at once.
use p3r_ui::{CampCommand, CampScreenKind, CampSnapshot};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A reading so young is not repeated when the menu comes up.
const YOUNG: Duration = Duration::from_secs(5);

type Read = Arc<dyn Fn(CampScreenKind) -> CampSnapshot + Send + Sync>;

enum Event {
    /// A reading, and how many changes had been asked for when it began.
    Read(CampScreenKind, CampSnapshot, u64),
    Acted(CampScreenKind, Result<(), String>),
}

/// What there is to show.
#[derive(Debug)]
pub enum News {
    Page(CampScreenKind, CampSnapshot),
    /// How a command ended. A new reading follows.
    Acted(Result<(), String>),
}

pub struct Pages {
    read: Read,
    commands: Sender<(CampScreenKind, CampCommand)>,
    tx: Sender<Event>,
    rx: Receiver<Event>,
    known: HashMap<CampScreenKind, (CampSnapshot, Instant)>,
    reading: Vec<CampScreenKind>,
    changes: u64,
    acting: usize,
}

/// Those that are worth reading before they are opened. Item has a reader of its own, and Calendar starts no program.
const AHEAD: [CampScreenKind; 5] = [CampScreenKind::Equip, CampScreenKind::Persona, CampScreenKind::Status, CampScreenKind::Quest, CampScreenKind::Commu];

fn stays(cmd: &CampCommand) -> bool {
    match cmd {
        CampCommand::SetPowerProfile(_) | CampCommand::ToggleQuestTask(_) | CampCommand::RemoveQuestTask(_) => true,
        CampCommand::Window { act, .. } => !act.leaves_menu(),
        _ => false,
    }
}

impl Pages {
    pub fn new(
        read: impl Fn(CampScreenKind) -> CampSnapshot + Send + Sync + 'static,
        act: impl Fn(&CampCommand) -> Result<(), String> + Send + 'static,
    ) -> Self {
        let (tx, rx) = channel();
        let (commands, asked) = channel::<(CampScreenKind, CampCommand)>();
        let done = tx.clone();
        // One after the other: two presses of a switch must not overtake each other.
        std::thread::spawn(move || asked.iter().all(|(kind, cmd)| done.send(Event::Acted(kind, act(&cmd))).is_ok()));
        Self { read: Arc::new(read), commands, tx, rx, known: HashMap::new(), reading: Vec::new(), changes: 0, acting: 0 }
    }

    /// Reads a page again, unless that is being done.
    pub fn ask(&mut self, kind: CampScreenKind) {
        if self.reading.contains(&kind) {
            return;
        }
        self.reading.push(kind);
        let (read, tx, changes) = (Arc::clone(&self.read), self.tx.clone(), self.changes);
        std::thread::spawn(move || tx.send(Event::Read(kind, read(kind), changes)));
    }

    /// The menu has come up: reads what may be opened next.
    pub fn look_ahead(&mut self, now: Instant) {
        for kind in AHEAD {
            if self.known.get(&kind).is_none_or(|k| now.saturating_duration_since(k.1) > YOUNG) {
                self.ask(kind);
            }
        }
    }

    /// What a page that opens now shows. Waits only when nothing is known of it yet.
    pub fn open(&mut self, kind: CampScreenKind) -> CampSnapshot {
        if !AHEAD.contains(&kind) {
            return (self.read)(kind);
        }
        while self.poll().is_some() {}
        // Social Link is read by its own watch as soon as it is open.
        if kind != CampScreenKind::Commu || !self.known.contains_key(&kind) {
            self.ask(kind);
        }
        while !self.known.contains_key(&kind) {
            match self.rx.recv() {
                Ok(e) => drop(self.hear(e)),
                Err(_) => return (self.read)(kind),
            }
        }
        self.known[&kind].0.clone()
    }

    /// Something else has read or changed this page.
    pub fn keep(&mut self, kind: CampScreenKind, snapshot: &CampSnapshot, now: Instant) {
        self.changes += 1;
        if AHEAD.contains(&kind) {
            self.known.insert(kind, (snapshot.clone(), now));
        }
    }

    /// Takes a command after which the page stays; false when it is another one.
    pub fn take(&mut self, kind: CampScreenKind, cmd: &CampCommand) -> bool {
        if !stays(cmd) {
            return false;
        }
        self.changes += 1;
        self.acting += usize::from(self.commands.send((kind, cmd.clone())).is_ok());
        true
    }

    fn hear(&mut self, event: Event) -> Option<News> {
        match event {
            Event::Read(kind, snapshot, changes) => {
                self.reading.retain(|k| *k != kind);
                if changes == self.changes && self.acting == 0 {
                    self.known.insert(kind, (snapshot.clone(), Instant::now()));
                    return Some(News::Page(kind, snapshot));
                }
                // It may show the state before the change. The end of a command asks again by itself.
                if self.acting == 0 {
                    self.ask(kind);
                }
                None
            }
            Event::Acted(kind, result) => {
                self.acting -= 1;
                if self.acting == 0 {
                    self.ask(kind);
                }
                Some(News::Acted(result))
            }
        }
    }

    pub fn poll(&mut self) -> Option<News> {
        while let Ok(e) = self.rx.try_recv() {
            if let Some(n) = self.hear(e) {
                return Some(n);
            }
        }
        None
    }

    /// Nothing else wakes the loop when something is there.
    pub fn is_waiting(&self) -> bool {
        self.acting > 0 || !self.reading.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3r_actions::camp::{QuestSnapshot, QuestTask};
    use std::sync::Mutex;

    const QUEST: CampScreenKind = CampScreenKind::Quest;

    /// One task that is ticked and read slowly. The title counts the readings.
    fn slow() -> Pages {
        let done = Arc::new(Mutex::new((false, 0)));
        let toggled = Arc::clone(&done);
        Pages::new(
            move |_| {
                let (done, n) = {
                    let mut d = done.lock().unwrap();
                    d.1 += 1;
                    *d
                };
                std::thread::sleep(Duration::from_millis(40));
                CampSnapshot::Quest(QuestSnapshot { tasks: vec![QuestTask { id: "a".into(), title: n.to_string(), detail: String::new(), done }], ..Default::default() })
            },
            move |cmd| {
                std::thread::sleep(Duration::from_millis(40));
                let CampCommand::ToggleQuestTask(id) = cmd else { return Ok(()) };
                if id != "a" {
                    return Err("no such task".into());
                }
                let mut d = toggled.lock().unwrap();
                d.0 = !d.0;
                Ok(())
            },
        )
    }

    fn task(s: &CampSnapshot) -> (bool, u32) {
        let CampSnapshot::Quest(q) = s else { panic!("{s:?}") };
        (q.tasks[0].done, q.tasks[0].title.parse().unwrap())
    }

    /// Everything that comes until nothing more is on its way.
    fn rest(p: &mut Pages) -> Vec<News> {
        let (mut all, end) = (Vec::new(), Instant::now() + Duration::from_secs(5));
        while p.is_waiting() {
            assert!(Instant::now() < end, "no end");
            all.extend(p.poll());
            std::thread::sleep(Duration::from_millis(2));
        }
        all
    }

    fn pages(news: &[News]) -> Vec<bool> {
        news.iter().filter_map(|n| if let News::Page(QUEST, s) = n { Some(task(s).0) } else { None }).collect()
    }

    #[test]
    fn a_page_that_was_read_ahead_opens_at_once_and_is_read_again() {
        let mut p = slow();
        p.look_ahead(Instant::now());
        rest(&mut p);
        let began = Instant::now();
        let first = task(&p.open(QUEST)).1;
        assert!(began.elapsed() < Duration::from_millis(20), "opening waited");
        let news = rest(&mut p);
        assert!(matches!(&news[..], [News::Page(QUEST, s)] if task(s).1 > first), "{news:?}");
    }

    #[test]
    fn the_first_opening_waits_for_something_to_show() {
        assert!(!task(&slow().open(QUEST)).0);
    }

    #[test]
    fn a_young_reading_is_not_repeated() {
        let mut p = slow();
        p.look_ahead(Instant::now());
        rest(&mut p);
        p.look_ahead(Instant::now());
        assert!(!p.is_waiting());
        p.look_ahead(Instant::now() + Duration::from_secs(6));
        assert!(p.is_waiting());
    }

    #[test]
    fn a_reading_from_before_a_command_is_never_shown() {
        let mut p = slow();
        p.ask(QUEST);
        let began = Instant::now();
        assert!(p.take(QUEST, &CampCommand::ToggleQuestTask("a".into())));
        assert!(began.elapsed() < Duration::from_millis(20), "the command was waited for");
        assert_eq!(pages(&rest(&mut p)), [true]);
    }

    #[test]
    fn of_three_presses_all_count_and_only_the_end_is_shown() {
        let mut p = slow();
        (0..3).for_each(|_| assert!(p.take(QUEST, &CampCommand::ToggleQuestTask("a".into()))));
        assert_eq!(pages(&rest(&mut p)), [true]);
    }

    #[test]
    fn a_failure_is_told_and_what_is_true_follows() {
        let mut p = slow();
        p.take(QUEST, &CampCommand::ToggleQuestTask("b".into()));
        let news = rest(&mut p);
        assert!(matches!(&news[..], [News::Acted(Err(_)), News::Page(..)]), "{news:?}");
    }

    #[test]
    fn a_command_that_closes_the_menu_is_left_alone() {
        assert!(!slow().take(QUEST, &CampCommand::FocusWindow(1)));
    }
}
