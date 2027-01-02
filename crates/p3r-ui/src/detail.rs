//! The second layer of Persona, Social Link, Equip, Item and Quest: the chosen row large, with what there is to tell about it.
//! I opens it, and Space where it does nothing else.
use crate::camp::{CampCommand, CampEvent, CampOutcome, CampScreenKind, CampSnapshot, CampState};
pub use p3r_actions::camp::WindowAct;
use p3r_actions::peek::Look;
use p3r_actions::program::{Meter, ProgramUse};
use p3r_actions::service::ServiceFacts;
use crate::thing::QuestAct;

/// More seconds than any movement lasts.
pub const AT_REST: f32 = 1000.0;

/// The last thing that happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    /// Nothing yet: the list as the page opens with it.
    Enter,
    Open,
    /// `on` to the next one, as opposed to the one before.
    Turn { from: usize, on: bool },
    Close,
}

impl Move {
    pub fn seconds(self) -> f32 {
        match self {
            Move::Enter => 0.0,
            Move::Open => 0.9,
            Move::Turn { .. } => 0.7,
            Move::Close => 0.8,
        }
    }
}

/// What can be done with a window, and what that means. The first is what Enter does in the list.
pub const ACTS: [(&str, &str); 8] = [
    ("Go there", "Shows this window and puts the keyboard in it."),
    ("Bring it here", "Moves it to the workspace you came from."),
    ("Full screen", "Fills the screen with it. The same again makes it small."),
    ("Float or tile", "Takes it out of the row of windows, or puts it back in."),
    ("Centre it", "Puts it in the middle of the screen."),
    ("Take a picture", "Saves a picture of this window alone and copies it."),
    ("Own workspace", "Moves it to the empty workspace at the end."),
    ("Close it", "Closes the window. It is asked about first."),
];
const CLOSE: usize = ACTS.len() - 1;

/// Lines with a real end: memory, processor, swap, open files and age.
pub const METERS: usize = 5;

#[derive(Debug, Clone, PartialEq)]
pub struct Detail {
    open: bool,
    moved: Move,
    turns: u32,
    /// Seconds since the last move and since the last reading. The daemon sets them before it draws.
    pub age: f32,
    pub read_age: f32,
    /// Seconds since it was opened, however often it has been turned; `None` where nothing is to move.
    pub open_for: Option<f32>,
    act: usize,
    /// Close was chosen once.
    ask: bool,
    /// What the program of the window uses; `None` until it has been read.
    program: Option<ProgramUse>,
    /// Nothing can be read about it: it is a window of an old X11 program.
    pub unknown: bool,
    /// What was shown before the last reading.
    before: ProgramUse,
    readings: u32,
    /// The arcana of the Persona that stands for the program, if one does.
    pub arcana: Option<usize>,
    /// What systemd says about the service; `None` until it has been asked.
    service: Option<ServiceFacts>,
    /// The task was ticked, or the service changed, while it was shown.
    stamped: bool,
    /// What is in the clip or file, once it has been looked at.
    pub look: Option<Look>,
    /// The size of its picture as it is shown, in the pixels of the canvas.
    pub picture: Option<[f32; 2]>,
}

impl Default for Detail {
    fn default() -> Self {
        Self { open: false, moved: Move::Enter, turns: 0, age: AT_REST, read_age: AT_REST, open_for: None, act: 0, ask: false, program: None, unknown: false, before: ProgramUse::default(), readings: 0, arcana: None, service: None, stamped: false, look: None, picture: None }
    }
}

impl Detail {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn moved(&self) -> Move {
        self.moved
    }

    /// Goes up with each move, and `readings` with each reading, for whoever keeps the time.
    pub fn turns(&self) -> u32 {
        self.turns
    }

    pub fn readings(&self) -> u32 {
        self.readings
    }

    pub fn act(&self) -> usize {
        self.act
    }

    /// The next Enter closes the window.
    pub fn asks(&self) -> bool {
        self.ask
    }

    pub fn program(&self) -> Option<&ProgramUse> {
        self.program.as_ref()
    }

    /// How far the figure has stepped back for what there is to tell, 0 to 1.
    pub fn nearness(&self) -> f32 {
        let t = (self.frame() / 10.0).clamp(0.0, 1.0);
        let t = 1.0 - (1.0 - t) * (1.0 - t);
        match self.moved {
            Move::Enter => 0.0,
            Move::Open => t,
            Move::Turn { .. } => 1.0,
            Move::Close => 1.0 - t,
        }
    }

    /// Time in frames of the game, 60 a second.
    pub(crate) fn frame(&self) -> f32 {
        self.age * 60.0
    }

    pub(crate) fn ask(&mut self) {
        self.ask = true;
    }

    pub(crate) fn go(&mut self, m: Move) {
        if m == Move::Close {
            // What it said stays on it until it is out of sight.
            (self.moved, self.turns, self.ask) = (m, self.turns.wrapping_add(1), false);
            (self.age, self.read_age) = (0.0, AT_REST);
            return;
        }
        self.before = match m {
            Move::Turn { .. } => self.shown(),
            _ => ProgramUse::default(),
        };
        (self.moved, self.turns) = (m, self.turns.wrapping_add(1));
        (self.age, self.read_age) = (0.0, 0.0);
        (self.act, self.ask, self.program, self.unknown) = (0, false, None, false);
        (self.look, self.picture) = (None, None);
        (self.service, self.stamped) = (None, false);
    }

    pub fn service(&self) -> Option<&ServiceFacts> {
        self.service.as_ref()
    }

    /// What systemd says now. Only the first answer moves anything.
    pub fn heard(&mut self, facts: Option<ServiceFacts>) {
        if self.service.is_none() {
            (self.readings, self.read_age, self.stamped) = (self.readings.wrapping_add(1), 0.0, false);
        }
        self.service = Some(facts.unwrap_or_default());
    }

    pub(crate) fn changed(&mut self) {
        (self.readings, self.read_age, self.stamped) = (self.readings.wrapping_add(1), 0.0, true);
        (self.act, self.ask) = (0, false);
    }

    pub(crate) fn stamped(&self) -> bool {
        self.stamped
    }

    /// A new reading, for the window that is shown.
    pub fn read(&mut self, now: Option<ProgramUse>) {
        self.before = self.shown();
        self.unknown = now.is_none();
        self.program = now;
        self.readings = self.readings.wrapping_add(1);
        self.read_age = 0.0;
    }

    /// It has been looked at; `picture` is the size its picture is shown in.
    pub fn saw(&mut self, look: Look, picture: Option<[f32; 2]>) {
        (self.look, self.picture, self.read_age) = (Some(look), picture, 0.0);
        self.readings = self.readings.wrapping_add(1);
    }

    /// How far each line goes, on its way from the last reading to this one. The times are those of the game's numbers.
    pub fn meters(&self) -> [Meter; METERS] {
        if self.unknown { ProgramUse::default().meters() } else { self.shown().meters() }
    }

    /// Nothing has been read yet, neither now nor for the one before.
    pub(crate) fn waits(&self) -> bool {
        self.program.is_none() && !self.unknown && self.before == ProgramUse::default()
    }

    fn shown(&self) -> ProgramUse {
        let frames = if self.moved == Move::Open { 28.0 } else { 13.0 };
        let t = 1.0 - (1.0 - (self.read_age * 60.0 / frames).clamp(0.0, 1.0)).powi(2);
        self.program.as_ref().map_or_else(|| self.before.clone(), |p| self.before.towards(p, t))
    }
}

impl CampState {
    pub fn detail(&self) -> &Detail {
        &self.detail
    }

    pub fn detail_mut(&mut self) -> &mut Detail {
        &mut self.detail
    }

    /// There is more to tell about this row than its line says.
    pub fn has_detail(&self, row: usize) -> bool {
        match (self.kind(), self.tab()) {
            (CampScreenKind::Persona, 0) => row < self.row_count(),
            // The last row of the first page leads to the settings of the system.
            (CampScreenKind::Commu, 0) => row + 1 < self.row_count(),
            (CampScreenKind::Commu, _) => row < self.row_count(),
            (CampScreenKind::Equip | CampScreenKind::Item | CampScreenKind::Quest, _) => self.thing_at(row).is_some(),
            _ => false,
        }
    }

    /// The window the page is about.
    pub fn chosen_window(&self) -> Option<&p3r_actions::camp::NiriWindow> {
        match self.snapshot() {
            CampSnapshot::Persona(s) if self.tab() == 0 => s.windows.get(self.selected()),
            _ => None,
        }
    }

    pub(crate) fn shut_detail(&mut self) {
        if self.detail.open {
            self.detail.open = false;
            self.detail.go(Move::Close);
        }
    }

    /// What a key does here. `None` leaves it to the keys every list has.
    pub(crate) fn key_detail(&mut self, ev: CampEvent) -> Option<CampOutcome> {
        let from = self.selected();
        if !self.detail.open {
            // On Equip Space mutes, as it does in the list of sounds.
            let opens = ev == CampEvent::Info || ev == CampEvent::Mute && self.kind() != CampScreenKind::Equip;
            if !opens || !self.has_detail(from) {
                return (ev == CampEvent::Info).then_some(CampOutcome::None);
            }
            self.open_worn();
            self.detail.open = true;
            self.detail.go(Move::Open);
            return Some(CampOutcome::None);
        }
        // The password has the keyboard; the keys that end it are those of the list.
        if self.typing() {
            return if matches!(ev, CampEvent::Confirm | CampEvent::Back) { None } else { Some(CampOutcome::None) };
        }
        if self.kind() == CampScreenKind::Equip {
            return self.key_worn(ev);
        }
        let windows = self.kind() == CampScreenKind::Persona;
        let quests = self.quest_acts();
        let quest = self.kind() == CampScreenKind::Quest;
        let acts = if windows { ACTS.len() } else if quest { quests.len() } else { self.item_acts().len() };
        let asked = std::mem::take(&mut self.detail.ask);
        let step = |on: bool| {
            let n = self.row_count();
            (1..n).map(|k| (from + if on { k } else { n - k }) % n).find(|r| self.has_detail(*r)).map(|r| (r, on))
        };
        let to = match ev {
            CampEvent::Right | CampEvent::NextTab => step(true),
            CampEvent::Left | CampEvent::PrevTab => step(false),
            CampEvent::Up | CampEvent::Down if acts > 0 => {
                self.detail.act = (self.detail.act + if ev == CampEvent::Down { 1 } else { acts - 1 }) % acts;
                None
            }
            CampEvent::Down => step(true),
            CampEvent::Up => step(false),
            CampEvent::Choose(n) => {
                if n < acts {
                    self.detail.act = n;
                }
                None
            }
            CampEvent::First | CampEvent::PageUp => Some((0, false)),
            CampEvent::Last | CampEvent::PageDown => (0..self.row_count()).rev().find(|r| self.has_detail(*r)).map(|r| (r, true)),
            CampEvent::SelectRow(r) | CampEvent::JumpSlot(r) => Some((r, r > from)),
            CampEvent::Back if quest && asked => None,
            CampEvent::Back | CampEvent::Mute | CampEvent::Info => {
                self.shut_detail();
                return Some(CampOutcome::None);
            }
            CampEvent::Delete if quest => {
                let Some(n) = quests.iter().position(|a| *a == QuestAct::Remove) else { return Some(CampOutcome::None) };
                let asked = asked && self.detail.act == n;
                self.detail.act = n;
                return Some(self.run_quest_act(asked));
            }
            CampEvent::Confirm if quest => return Some(self.run_quest_act(asked)),
            CampEvent::Confirm if windows => return Some(self.run_act(asked)),
            CampEvent::Confirm if acts > 0 => return Some(self.run_item_act()),
            CampEvent::Confirm | CampEvent::Delete | CampEvent::Refresh => return None,
            CampEvent::SelectTab(_) | CampEvent::SelectCalendarDay(_) => None,
        };
        if let Some((to, on)) = to.filter(|t| t.0 != from && self.has_detail(t.0)) {
            self.put_cursor(to);
            self.detail.go(Move::Turn { from, on });
        }
        Some(CampOutcome::None)
    }

    fn run_act(&mut self, asked: bool) -> CampOutcome {
        let (CampSnapshot::Persona(s), Some(w)) = (self.snapshot(), self.chosen_window()) else { return CampOutcome::None };
        let id = w.id;
        let here = s.workspaces.iter().find(|w| w.is_focused);
        // niri keeps an empty one at the end of every screen.
        let end = s.workspaces.iter().filter(|w| here.is_some_and(|h| h.output == w.output)).map(|w| w.idx).max();
        let act = match self.detail.act {
            0 => return CampOutcome::Run(CampCommand::FocusWindow(id)),
            1 => here.map(|h| WindowAct::Bring(h.idx)),
            2 => Some(WindowAct::FullScreen),
            3 => Some(WindowAct::Float),
            4 => Some(WindowAct::Centre),
            5 => Some(WindowAct::Picture),
            6 => end.map(WindowAct::SendTo),
            CLOSE if !asked => {
                self.detail.ask = true;
                None
            }
            _ => Some(WindowAct::Close),
        };
        act.map_or(CampOutcome::None, |act| CampOutcome::Run(CampCommand::Window { id, act }))
    }
}
