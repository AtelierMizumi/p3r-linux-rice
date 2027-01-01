//! What a second layer is about: one sound device, screen, Bluetooth device, clip, file, task or service. It stays the
//! one shown when the list is read again, wherever it stands in it then.
use crate::camp::{files_of, CampCommand, CampEvent, CampOutcome, CampScreenKind, CampSnapshot, CampState, DisplayRow};
use crate::detail::Move;
use crate::item_icon;
use p3r_actions::camp::{link_in, ClipboardEntry};
use p3r_actions::service::{carries_session, ServiceAct};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Thing {
    Window(u64),
    Sound(u32),
    /// By its connector.
    Screen(String),
    /// By its address, which is never shown.
    Device(String),
    Clip(ClipboardEntry),
    File(String),
    Task(String),
    /// By its unit.
    Service(String),
}

/// What can be done with a task or a service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuestAct {
    Done,
    Reopen,
    Remove,
    Service(ServiceAct),
}

impl QuestAct {
    /// Its name, and what it does in a few words.
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Done => ("Mark as done", "It stays in the list"),
            Self::Reopen => ("Open again", "It is not done after all"),
            Self::Remove => ("Remove", "Takes it off the list for good"),
            Self::Service(ServiceAct::Start) => ("Start", "Now, not at every login"),
            Self::Service(ServiceAct::Stop) => ("Stop", "Until something starts it again"),
            Self::Service(ServiceAct::Restart) => ("Restart", "Ends it and starts it anew"),
        }
    }

    /// It is asked about first.
    fn asks(self) -> bool {
        matches!(self, Self::Remove | Self::Service(ServiceAct::Stop))
    }
}

/// What can be done with a clip or a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemAct {
    CopyAgain,
    OpenLink,
    SavePicture,
    Open,
    ShowInFolder,
    CopyFile,
    CopyPath,
}

impl ItemAct {
    /// Its name, and what it does in a few words.
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::CopyAgain => ("Copy again", "Ready to paste"),
            Self::OpenLink => ("Open link", "In your browser"),
            Self::SavePicture => ("Save picture", "Into Pictures"),
            Self::Open => ("Open", "In its own program"),
            Self::ShowInFolder => ("Show in folder", "In the file manager"),
            Self::CopyFile => ("Copy file", "To paste it elsewhere"),
            Self::CopyPath => ("Copy path", "As text"),
        }
    }
}

impl CampState {
    pub(crate) fn thing_at(&self, row: usize) -> Option<Thing> {
        match (self.snapshot(), self.tab()) {
            (CampSnapshot::Persona(s), 0) => s.windows.get(row).map(|w| Thing::Window(w.id)),
            (CampSnapshot::Equip(s), 0) => s.sinks.iter().chain(&s.mics).nth(row.checked_sub(1)?).map(|k| Thing::Sound(k.id)),
            (CampSnapshot::Equip(_), 1) => self.chosen_screen().map(|s| Thing::Screen(s.name.clone())),
            (CampSnapshot::Equip(_), _) => self.bluetooth_rows().get(row).map(|d| Thing::Device(d.mac.clone())),
            (CampSnapshot::Quest(s), 0) => s.tasks.get(row).map(|t| Thing::Task(t.id.clone())),
            (CampSnapshot::Quest(s), 1) => s.services.get(row).map(|u| Thing::Service(u.unit.clone())),
            (CampSnapshot::Item(_), _) if self.loading() => None,
            (CampSnapshot::Item(s), 0) => s.clipboard.get(row).map(|c| Thing::Clip(c.clone())),
            (CampSnapshot::Item(s), t) => files_of(s, t).get(row).map(|f| Thing::File(f.path.clone())),
            _ => None,
        }
    }

    /// What the open second layer is about.
    pub fn shown_thing(&self) -> Option<Thing> {
        self.detail().is_open().then(|| self.thing_at(self.selected())).flatten()
    }

    /// Puts the cursor on what was shown before the list was read again, or closes the page when it is gone.
    pub(crate) fn find_again(&mut self, shown: Option<Thing>) {
        let Some(thing) = shown else { return };
        if let Thing::Screen(name) = &thing {
            if !self.display().is_some_and(|d| d.screens.iter().any(|s| s.name == *name)) {
                self.shut_detail();
            }
            return;
        }
        match (0..self.row_count()).find(|r| self.thing_at(*r).as_ref() == Some(&thing)) {
            Some(r) => self.put_cursor(r),
            None => self.shut_detail(),
        }
    }

    /// The state of the task or service that is shown, to see when it changes.
    pub(crate) fn state_shown(&self) -> Option<(Thing, String)> {
        let thing = self.shown_thing()?;
        match (self.snapshot(), self.tab()) {
            (CampSnapshot::Quest(s), 0) => Some((thing, s.tasks.get(self.selected())?.done.to_string())),
            (CampSnapshot::Quest(s), 1) => s.services.get(self.selected()).map(|u| (thing, format!("{} {}", u.state, u.sub_state))),
            _ => None,
        }
    }

    pub fn quest_acts(&self) -> Vec<QuestAct> {
        match (self.snapshot(), self.tab()) {
            (CampSnapshot::Quest(s), 0) => s.tasks.get(self.selected()).map_or_else(Vec::new, |t| vec![if t.done { QuestAct::Reopen } else { QuestAct::Done }, QuestAct::Remove]),
            (CampSnapshot::Quest(s), 1) => match s.services.get(self.selected()) {
                Some(u) if carries_session(&u.unit) => Vec::new(),
                Some(u) if u.state == "active" => vec![QuestAct::Service(ServiceAct::Restart), QuestAct::Service(ServiceAct::Stop)],
                Some(_) => vec![QuestAct::Service(ServiceAct::Start)],
                None => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    pub(crate) fn run_quest_act(&mut self, asked: bool) -> CampOutcome {
        let (Some(act), Some(thing)) = (self.quest_acts().get(self.detail().act()).copied(), self.thing_at(self.selected())) else { return CampOutcome::None };
        if act.asks() && !asked {
            self.detail.ask();
            return CampOutcome::None;
        }
        CampOutcome::Run(match (act, thing) {
            (QuestAct::Done | QuestAct::Reopen, Thing::Task(id)) => CampCommand::ToggleQuestTask(id),
            (QuestAct::Remove, Thing::Task(id)) => {
                // Another task may bear the same name: the page is not to jump to that one.
                self.shut_detail();
                CampCommand::RemoveQuestTask(id)
            }
            (QuestAct::Service(act), Thing::Service(unit)) => CampCommand::Service { unit, act },
            _ => return CampOutcome::None,
        })
    }

    /// What sound goes through and which devices are connected.
    pub(crate) fn worn(&self) -> Vec<Thing> {
        let CampSnapshot::Equip(s) = self.snapshot() else { return Vec::new() };
        let sound = s.sinks.iter().chain(&s.mics).filter(|k| k.is_default).map(|k| Thing::Sound(k.id));
        sound.chain(s.bluetooth.iter().filter(|d| d.connected).map(|d| Thing::Device(d.mac.clone()))).collect()
    }

    pub fn item_acts(&self) -> Vec<ItemAct> {
        match self.thing_at(self.selected()) {
            Some(Thing::Clip(c)) => {
                let mut v = vec![ItemAct::CopyAgain];
                if link_in(&c.preview).is_some() {
                    v.push(ItemAct::OpenLink);
                }
                if item_icon::of_clip(&c).word == "Picture" {
                    v.push(ItemAct::SavePicture);
                }
                v
            }
            Some(Thing::File(_)) => vec![ItemAct::Open, ItemAct::ShowInFolder, ItemAct::CopyFile, ItemAct::CopyPath],
            _ => Vec::new(),
        }
    }

    pub(crate) fn run_item_act(&self) -> CampOutcome {
        let Some(act) = self.item_acts().get(self.detail().act()).copied() else { return CampOutcome::None };
        CampOutcome::Run(match (act, self.thing_at(self.selected())) {
            (ItemAct::CopyAgain, Some(Thing::Clip(c))) => CampCommand::CopyClipboard(c),
            (ItemAct::OpenLink, Some(Thing::Clip(c))) => CampCommand::OpenClipLink(c),
            (ItemAct::SavePicture, Some(Thing::Clip(c))) => CampCommand::SaveClipPicture(c),
            (ItemAct::Open, Some(Thing::File(p))) => CampCommand::OpenFile(p),
            (ItemAct::ShowInFolder, Some(Thing::File(p))) => CampCommand::ShowInFolder(p),
            (ItemAct::CopyFile, Some(Thing::File(p))) => CampCommand::CopyFile(p),
            (ItemAct::CopyPath, Some(Thing::File(p))) => CampCommand::CopyPath(p),
            _ => return CampOutcome::None,
        })
    }

    /// The names on the left of the page of Equip, and which of them is shown.
    pub fn beside(&self) -> (Vec<Thing>, usize) {
        let all: Vec<Thing> = match self.tab() {
            1 => self.display().map(|d| d.screens.iter().map(|s| Thing::Screen(s.name.clone())).collect()).unwrap_or_default(),
            _ => (0..self.row_count()).filter_map(|r| self.thing_at(r)).collect(),
        };
        let now = self.thing_at(self.selected());
        let at = all.iter().position(|t| Some(t) == now.as_ref()).unwrap_or(0);
        (all, at)
    }

    /// The keys on the open page of Equip. `None` leaves one to the list: there it changes the same device.
    pub(crate) fn key_worn(&mut self, ev: CampEvent) -> Option<CampOutcome> {
        let (all, at) = self.beside();
        let n = all.len();
        let to = match ev {
            CampEvent::Back | CampEvent::Info => {
                self.shut_detail();
                return Some(CampOutcome::None);
            }
            CampEvent::Down | CampEvent::NextTab => at + 1,
            CampEvent::Up | CampEvent::PrevTab => at + n.max(1) - 1,
            CampEvent::First | CampEvent::PageUp => 0,
            CampEvent::Last | CampEvent::PageDown => n.saturating_sub(1),
            CampEvent::Choose(i) if i < n => i,
            CampEvent::Left | CampEvent::Right if self.tab() == 1 => {
                let one = self.display_rows().contains(&DisplayRow::Brightness);
                return Some(self.key_display_row(if one { DisplayRow::Brightness } else { DisplayRow::Overall }, ev));
            }
            CampEvent::Left | CampEvent::Right | CampEvent::Mute | CampEvent::Confirm | CampEvent::Refresh if self.tab() != 1 => return None,
            CampEvent::Refresh => return None,
            _ => return Some(CampOutcome::None),
        } % n.max(1);
        if to != at && to < n {
            match &all[to] {
                Thing::Screen(name) => self.show_screen(name.clone()),
                thing => {
                    if let Some(r) = (0..self.row_count()).find(|r| self.thing_at(*r).as_ref() == Some(thing)) {
                        self.put_cursor(r);
                    }
                }
            }
            self.detail.go(Move::Turn { from: at, on: to > at });
        }
        Some(CampOutcome::None)
    }

    /// The page opens: only for Equip, where the list may name no screen yet.
    pub(crate) fn open_worn(&mut self) {
        if let (CampScreenKind::Equip, Some(Thing::Screen(name))) = (self.kind(), self.thing_at(self.selected())) {
            self.show_screen(name);
        }
    }
}
