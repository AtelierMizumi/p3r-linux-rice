//! Native P3R Camp sub-screens for the 7 remaining Root entries:
//! `ITEM`, `EQUIP`, `PERSONA`, `STATUS`, `QUEST`, `COMMU` (Social Link), and `CALENDAR`.

use crate::links::Links;
use crate::stats::{StatsPage, POWER};
use p3r_actions::camp::WifiJoin;
use crate::root::{RootEntry, SceneError};
use p3r_actions::camp::{
    days_in_month, shift_days, shift_month, CalendarDate,
    CalendarSnapshot, ClipboardEntry, CommuSnapshot, EquipSnapshot, ItemSnapshot, PersonaSnapshot, Sound,
    QuestSnapshot, RecentFile, StatusSnapshot,
};
use p3r_actions::displays::{percent, scale_levels, Mode, Night, Screen};
use p3r_actions::settings::DisplayState;
use p3r_data::Plg;

/// Where things that can be clicked are. Drawing, paging and hit testing all read these.
pub mod layout {
    use super::CampScreenKind;
    use crate::art::{LEFT_H, LEFT_STEP, LEFT_Y};
    use p3r_actions::camp::{days_in_month, weekday_mon0, CalendarDate};

    /// Rows of a list that fit on the screen.
    pub fn visible_rows(kind: CampScreenKind) -> usize {
        match kind {
            CampScreenKind::Item => 8,
            CampScreenKind::Equip | CampScreenKind::Quest => 7,
            CampScreenKind::Persona => 6,
            CampScreenKind::Commu => 5,
            CampScreenKind::Status => crate::stats::ROWS,
            CampScreenKind::Calendar => 1,
        }
    }

    /// `[x, y, width, height]` of the list row in `slot`, counted from the first visible one.
    pub fn row_rect(kind: CampScreenKind, slot: usize) -> [f32; 4] {
        let s = slot as f32;
        match kind {
            CampScreenKind::Item => [1075.0, 245.0 + 56.0 * s, 790.0, 56.0],
            CampScreenKind::Equip => [0.0, 351.0 + 58.0 * s, 1170.0, 54.0],
            CampScreenKind::Persona => [0.0, 300.0 + 62.0 * s, 890.0, 60.0],
            CampScreenKind::Quest => [74.0, 231.0 + 64.0 * s, 1266.0, 62.0],
            CampScreenKind::Commu => [83.0 + 25.0 * s, 262.0 + 150.0 * s, 583.0, 137.0],
            CampScreenKind::Status | CampScreenKind::Calendar => [0.0, LEFT_Y + LEFT_STEP * s, 870.0, LEFT_H],
        }
    }

    pub fn tab_rect(kind: CampScreenKind, i: usize) -> [f32; 4] {
        if kind == CampScreenKind::Item {
            return [0.0, LEFT_Y + LEFT_STEP * i as f32, 830.0, LEFT_H];
        }
        const W: f32 = 214.0;
        let (centre, y) = match kind {
            CampScreenKind::Equip => (620.0, 92.0),
            CampScreenKind::Persona => (392.0, 214.0),
            CampScreenKind::Quest => (820.0, 36.0),
            _ => (372.0, 66.0),
        };
        [centre - W * kind.tabs().len() as f32 / 2.0 + W * i as f32, y, W, 62.0]
    }

    /// The box of a day; weeks start on Monday. Six-week months stand closer together.
    pub fn day_rect(year: i32, month: u8, day: u8) -> [f32; 4] {
        let first = weekday_mon0(CalendarDate { year, month, day: 1 }) as usize;
        let slot = first + day as usize - 1;
        let weeks = (first + days_in_month(year, month) as usize).div_ceil(7);
        let step = if weeks > 5 { 96.0 } else { 110.0 };
        [178.0 + 110.0 * (slot % 7) as f32, 390.0 - 44.0 + step * (slot / 7) as f32, 110.0, 88.0]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CampScreenKind {
    Item,
    Equip,
    Persona,
    Status,
    Quest,
    Commu,
    Calendar,
}

impl CampScreenKind {
    pub const ALL: [CampScreenKind; 7] = [
        Self::Item,
        Self::Equip,
        Self::Persona,
        Self::Status,
        Self::Quest,
        Self::Commu,
        Self::Calendar,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Item => "ITEM",
            Self::Equip => "EQUIP",
            Self::Persona => "PERSONA",
            Self::Status => "STATUS",
            Self::Quest => "QUEST",
            Self::Commu => "COMMU",
            Self::Calendar => "CALENDAR",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::Item => "Clipboard History & Recent Files",
            Self::Equip => "Audio Sinks, Display & Bluetooth",
            Self::Persona => "Live Niri Windows & Workspaces",
            Self::Status => "System Vitals, Power & Thermals",
            Self::Quest => "Tasks, User Services & Packages",
            Self::Commu => "Network Profiles & Wi-Fi",
            Self::Calendar => "Monthly Calendar, Moon Phase & Agenda",
        }
    }

    pub fn plg_title_name(self) -> &'static str {
        match self {
            Self::Item => "Item",
            Self::Equip => "Equip",
            Self::Persona => "PersonaList_PERSONA",
            Self::Status => "Status_STATUS",
            Self::Quest => "QUEST",
            Self::Commu => "COMMU",
            Self::Calendar => "CALENDAR1",
        }
    }

    pub fn camera_key(self) -> &'static str {
        match self {
            Self::Item => "Item",
            Self::Equip => "Equip",
            Self::Persona => "Persona",
            Self::Status => "Status",
            Self::Quest => "Quest",
            Self::Commu => "Commu",
            Self::Calendar => "Calender",
        }
    }

    pub fn deep_link_name(self) -> &'static str {
        match self {
            Self::Item => "item",
            Self::Equip => "equip",
            Self::Persona => "persona",
            Self::Status => "status",
            Self::Quest => "quest",
            Self::Commu => "commu",
            Self::Calendar => "calendar",
        }
    }

    pub fn from_root_entry(entry: RootEntry) -> Option<Self> {
        match entry {
            RootEntry::Item => Some(Self::Item),
            RootEntry::Equip => Some(Self::Equip),
            RootEntry::Persona => Some(Self::Persona),
            RootEntry::Status => Some(Self::Status),
            RootEntry::Quest => Some(Self::Quest),
            RootEntry::Commu => Some(Self::Commu),
            RootEntry::Calendar => Some(Self::Calendar),
            RootEntry::Skill | RootEntry::System => None,
        }
    }

    pub fn tabs(self) -> &'static [&'static str] {
        match self {
            Self::Item => &["Clipboard", "Recent files", "Downloads", "Pictures", "Screenshots", "Documents"],
            Self::Equip => &["Audio", "Displays", "Bluetooth"],
            Self::Persona => &["Windows", "Workspaces"],
            Self::Status => &["System Vitals"],
            Self::Quest => &["Tasks", "Services", "Packages"],
            Self::Commu => &["Connections", "Wi-Fi Scan"],
            Self::Calendar => &["Calendar"],
        }
    }
}

/// The files of a page of the Item screen; page 0 is the clipboard.
pub(crate) fn files_of(s: &ItemSnapshot, tab: usize) -> &[RecentFile] {
    match tab {
        0 => &[],
        1 => &s.recent_files,
        t => s.folders.get(t - 2).map_or(&[], Vec::as_slice),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CampSnapshot {
    Item(ItemSnapshot),
    Equip(EquipSnapshot),
    Persona(PersonaSnapshot),
    Status(StatusSnapshot),
    Quest(QuestSnapshot),
    Commu(CommuSnapshot),
    Calendar(CalendarSnapshot),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CampEvent {
    Up,
    Down,
    Left,
    Right,
    NextTab,
    PrevTab,
    PageUp,
    PageDown,
    First,
    Last,
    SelectTab(usize),
    SelectRow(usize),
    SelectCalendarDay(u8),
    JumpSlot(usize),
    /// One of the things that can be done with the window shown large.
    Choose(usize),
    Confirm,
    /// Space: mutes on the Audio page, opens what there is to tell about a window or a connection, elsewhere `Confirm`.
    Mute,
    /// I: opens and closes what there is to tell about the chosen row.
    Info,
    /// Forgets a saved network, on Social Link.
    Delete,
    Refresh,
    Back,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CampCommand {
    CopyClipboard(ClipboardEntry),
    OpenFile(String),
    ShowInFolder(String),
    CopyFile(String),
    CopyPath(String),
    OpenClipLink(ClipboardEntry),
    SaveClipPicture(ClipboardEntry),
    SetDefaultSink(u32),
    SetDefaultMic(u32),
    SetVolume(u8),
    ToggleMute,
    SetSinkVolume { id: u32, pct: u8 },
    ToggleSinkMute(u32),
    /// How loud this menu itself is, in percent.
    /// Of all screens together, each by the same share.
    SetBrightness(u8),
    SetScreenBrightness { id: String, pct: u8 },
    /// Shows a screen this way until it is kept or taken back.
    TryScreen { name: String, id: String, mode: Option<Mode>, scale: u32 },
    KeepScreen,
    TakeBackScreen,
    SetNight(Night),
    /// The network settings of the system.
    OpenNetworkSettings,
    SetBluetooth { mac: String, connect: bool },
    SearchBluetooth,
    PairBluetooth(String),
    FocusWindow(u64),
    Window { id: u64, act: crate::detail::WindowAct },
    FocusWorkspace(u8),
    ToggleOverview,
    SetPowerProfile(String),
    ToggleQuestTask(String),
    /// Takes a task off its list for good.
    RemoveQuestTask(String),
    /// Ask Google Calendar again. `asked` is false when the menu does it by itself: then a failure is not worth a word.
    SyncCalendar { asked: bool },
    Service { unit: String, act: p3r_actions::service::ServiceAct },
    SetWifi(bool),
    SetWarp(bool),
    SetConnectionActive { name: String, uuid: String, up: bool },
    ConnectWifi(WifiJoin),
    /// Deletes a saved profile.
    Forget { name: String, uuid: String },
    Refresh { rescan_wifi: bool },
}

impl CampCommand {
    /// Waits for another device or service, up to half a minute: never run where the menu is drawn.
    pub fn is_slow(&self) -> bool {
        matches!(
            self,
            Self::SetBluetooth { .. }
                | Self::SearchBluetooth
                | Self::PairBluetooth(_)
                | Self::Service { .. }
                | Self::SetWifi(_)
                | Self::SetWarp(_)
                | Self::SetConnectionActive { .. }
                | Self::ConnectWifi(_)
                | Self::Forget { .. }
                | Self::SyncCalendar { .. }
                | Self::Refresh { rescan_wifi: true }
                // The program may ask something first.
                | Self::Window { act: p3r_actions::camp::WindowAct::Close, .. }
        )
    }
}

/// The lines of Equip, Displays. Those of one screen follow the line that names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayRow {
    /// Brightness of all screens.
    Overall,
    Screen,
    Brightness,
    Rate,
    Size,
    Scale,
    Night,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CampOutcome {
    None,
    Back,
    Run(CampCommand),
}

#[derive(Debug, Clone)]
pub struct CampState {
    kind: CampScreenKind,
    tab: usize,
    selected: usize,
    scroll: usize,
    cal_view_year: i32,
    cal_view_month: u8,
    cal_selected_day: u8,
    /// The line of the day the cursor is on, once Enter has gone into the day.
    cal_line: Option<usize>,
    snapshot: CampSnapshot,
    /// Nothing has been read yet: an empty list does not mean that there is nothing.
    loading: bool,
    /// The slow command that is running; its row says so and no second one starts.
    busy: Option<CampCommand>,
    /// A search was made since the screen opened: devices that are only near are listed too.
    searched: bool,
    /// The connector of the screen that Displays is about; the first one when it is gone.
    screen: Option<String>,
    /// What the arrows have chosen for that screen and Enter has not applied yet.
    wish: Option<(Option<Mode>, u32)>,
    /// A new mode is being shown: the seconds left to keep it.
    trial: Option<u8>,
    /// Del was pressed on this task; a second time removes it.
    removing: Option<String>,
    pub(crate) links: Links,
    stats: StatsPage,
    pub(crate) detail: crate::detail::Detail,
    /// Goes up when a reading shows that something else is in use now.
    equipped: u32,
    /// Seconds since then. The daemon sets it before it draws.
    pub equipped_age: f32,
}

impl CampState {
    pub fn new(kind: CampScreenKind, snapshot: CampSnapshot) -> Self {
        let (y, m, d) = match &snapshot {
            CampSnapshot::Calendar(cal) => (cal.today.year, cal.today.month, cal.today.day),
            _ => (2026, 12, 1),
        };
        Self {
            kind,
            tab: 0,
            selected: 0,
            scroll: 0,
            cal_view_year: y,
            cal_view_month: m,
            cal_selected_day: d,
            cal_line: None,
            snapshot,
            loading: false,
            busy: None,
            searched: false,
            screen: None,
            wish: None,
            trial: None,
            removing: None,
            links: Links::default(),
            stats: StatsPage::default(),
            detail: Default::default(),
            equipped: 0,
            equipped_age: crate::detail::AT_REST,
        }
    }

    pub fn kind(&self) -> CampScreenKind {
        self.kind
    }

    pub fn equipped(&self) -> u32 {
        self.equipped
    }

    /// Del was pressed once: the next one removes the task under the cursor.
    pub fn asks_to_remove(&self) -> bool {
        self.removing.is_some()
    }

    pub fn loading(&self) -> bool {
        self.loading
    }

    pub fn set_loading(&mut self, loading: bool) {
        self.loading = loading;
    }

    /// The page opens with its cursor on this row, which is no movement.
    pub fn start_on(&mut self, row: usize) {
        self.put_cursor(row);
    }

    /// Where the keys have led on the Stats page.
    pub fn stats(&self) -> &StatsPage {
        &self.stats
    }

    pub fn stats_mut(&mut self) -> &mut StatsPage {
        &mut self.stats
    }

    pub fn busy(&self) -> Option<&CampCommand> {
        self.busy.as_ref()
    }

    pub fn set_busy(&mut self, cmd: Option<CampCommand>) {
        self.searched |= cmd == Some(CampCommand::SearchBluetooth);
        self.links.waiting = false;
        if cmd.as_ref().is_some_and(|c| self.link_name(c).is_some()) {
            self.links.forget_end();
        }
        self.busy = cmd;
    }

    pub fn display(&self) -> Option<&DisplayState> {
        match &self.snapshot {
            CampSnapshot::Equip(s) => s.display.as_ref().ok(),
            _ => None,
        }
    }

    /// A new reading of the screens alone; asking for sound and Bluetooth again takes too long for an arrow key.
    pub fn set_display(&mut self, display: Result<DisplayState, String>) {
        let shown = self.shown_thing();
        if let CampSnapshot::Equip(s) = &mut self.snapshot {
            s.display = display;
            self.clamp_cursor();
            self.find_again(shown);
        }
    }

    /// What the programs say about the sound.
    pub fn set_sound(&mut self, sound: Sound) {
        if let CampSnapshot::Equip(s) = &self.snapshot {
            let Sound { audio, sinks, mics } = sound;
            let (display, bluetooth) = (s.display.clone(), s.bluetooth.clone());
            self.update_snapshot(CampSnapshot::Equip(EquipSnapshot { audio, sinks, mics, display, bluetooth }));
        }
    }

    /// Shows a command about sound as done before it is: the next key press counts from here.
    pub fn expect_sound(&mut self, cmd: &CampCommand) {
        let CampSnapshot::Equip(s) = &self.snapshot else { return };
        let mut s = s.clone();
        let wear = |list: &mut [p3r_actions::camp::AudioSink], id: u32| {
            if list.iter().any(|k| k.id == id) {
                list.iter_mut().for_each(|k| k.is_default = k.id == id);
            }
        };
        // The master volume is that of the output in use.
        match cmd {
            CampCommand::SetVolume(pct) => {
                s.audio.iter_mut().for_each(|a| a.volume_pct = *pct);
                s.sinks.iter_mut().filter(|k| k.is_default).for_each(|k| k.volume_pct = Some(*pct));
            }
            CampCommand::ToggleMute => {
                let Ok(a) = s.audio.as_mut() else { return };
                a.muted = !a.muted;
                let muted = a.muted;
                s.sinks.iter_mut().filter(|k| k.is_default).for_each(|k| k.muted = muted);
            }
            CampCommand::SetSinkVolume { id, pct } => s.sinks.iter_mut().chain(&mut s.mics).filter(|k| k.id == *id).for_each(|k| k.volume_pct = Some(*pct)),
            CampCommand::ToggleSinkMute(id) => s.sinks.iter_mut().chain(&mut s.mics).filter(|k| k.id == *id).for_each(|k| k.muted = !k.muted),
            CampCommand::SetDefaultSink(id) => {
                wear(&mut s.sinks, *id);
                s.sinks.iter_mut().filter(|k| k.id == *id).for_each(|k| k.muted = false);
            }
            CampCommand::SetDefaultMic(id) => wear(&mut s.mics, *id),
            _ => return,
        }
        if let (Ok(a), Some(k)) = (s.audio.as_mut(), s.sinks.iter().find(|k| k.is_default)) {
            (a.muted, a.sink_name) = (k.muted, k.name.clone());
            a.volume_pct = k.volume_pct.unwrap_or(a.volume_pct);
        }
        self.update_snapshot(CampSnapshot::Equip(s));
    }

    /// Shows a switch as thrown before it is, so that the next press counts from here.
    pub fn expect_change(&mut self, cmd: &CampCommand) {
        let mut new = self.snapshot.clone();
        match (&mut new, cmd) {
            (CampSnapshot::Status(s), CampCommand::SetPowerProfile(p)) => s.power.iter_mut().for_each(|w| w.profile = Some(p.clone())),
            (CampSnapshot::Quest(s), CampCommand::ToggleQuestTask(id)) => s.tasks.iter_mut().filter(|t| t.id == *id).for_each(|t| t.done = !t.done),
            (CampSnapshot::Quest(s), CampCommand::RemoveQuestTask(id)) => s.tasks.retain(|t| t.id != *id),
            (CampSnapshot::Calendar(s), CampCommand::ToggleQuestTask(id)) => s.notes.iter_mut().filter(|n| n.task.as_ref() == Some(id)).for_each(|n| n.done = !n.done),
            _ => return,
        }
        self.update_snapshot(new);
    }

    /// The seconds left to keep the mode being shown; `None` ends the question.
    pub fn set_trial(&mut self, left: Option<u8>) {
        if self.trial.is_some() != left.is_some() {
            self.wish = None;
        }
        self.trial = left;
    }

    pub fn trial(&self) -> Option<u8> {
        self.trial
    }

    pub fn display_rows(&self) -> Vec<DisplayRow> {
        use DisplayRow::*;
        let mut v = vec![Overall];
        if let Some(d) = self.display().filter(|d| !d.screens.is_empty()) {
            if d.screens.len() > 1 {
                v.extend([Screen, Brightness]);
            }
            if self.chosen_screen().is_some_and(|s| !s.modes.is_empty()) {
                v.extend([Rate, Size]);
            }
            v.extend([Scale, Night]);
        }
        v
    }

    pub fn chosen_screen(&self) -> Option<&Screen> {
        let d = self.display()?;
        d.screens.iter().find(|s| Some(&s.name) == self.screen.as_ref()).or(d.screens.first())
    }

    /// The mode and scale the lines show: those chosen with the arrows, else those in use.
    pub fn wished(&self) -> Option<(Option<Mode>, u32)> {
        self.wish.or_else(|| self.chosen_screen().map(|s| (s.mode, s.scale)))
    }

    /// The arrows have chosen something that Enter has still to apply.
    pub fn has_wish(&self) -> bool {
        self.trial.is_none() && self.wish.is_some_and(|w| self.chosen_screen().is_some_and(|s| w != (s.mode, s.scale)))
    }

    pub(crate) fn show_screen(&mut self, name: String) {
        if self.chosen_screen().is_some_and(|s| s.name != name) {
            self.wish = None;
        }
        self.screen = Some(name);
    }

    fn key_displays(&mut self, ev: CampEvent) -> CampOutcome {
        let Some(row) = self.display_rows().get(self.selected).copied() else { return CampOutcome::None };
        self.key_display_row(row, ev)
    }

    pub(crate) fn key_display_row(&mut self, row: DisplayRow, ev: CampEvent) -> CampOutcome {
        let step: isize = match ev {
            CampEvent::Left => -1,
            CampEvent::Right => 1,
            _ => 0,
        };
        // One place along the list, stopping at its ends.
        fn along<T: Copy + PartialEq>(list: &[T], now: T, step: isize) -> T {
            let i = list.iter().position(|x| *x == now).unwrap_or(0) as isize;
            list.get((i + step).max(0) as usize).copied().unwrap_or(now)
        }
        let by = |p: u8| (p as isize + 5 * step).clamp(1, 100) as u8;
        match row {
            // Numbers change here at once: the next key press may come before the command has run.
            DisplayRow::Overall if step != 0 => {
                let CampSnapshot::Equip(p3r_actions::camp::EquipSnapshot { display: Ok(d), .. }) = &mut self.snapshot else { return CampOutcome::None };
                let Some(to) = d.brightness_pct.map(by) else { return CampOutcome::None };
                d.brightness_pct = Some(to);
                let mut levels: Vec<u32> = d.screens.iter().filter_map(|s| s.level).collect();
                scale_levels(&mut levels, to);
                for (s, l) in d.screens.iter_mut().filter(|s| s.level.is_some()).zip(levels) {
                    s.level = Some(l);
                }
                CampOutcome::Run(CampCommand::SetBrightness(to))
            }
            DisplayRow::Brightness if step != 0 => {
                let Some(name) = self.chosen_screen().map(|s| s.name.clone()) else { return CampOutcome::None };
                let CampSnapshot::Equip(p3r_actions::camp::EquipSnapshot { display: Ok(d), .. }) = &mut self.snapshot else { return CampOutcome::None };
                let Some(s) = d.screens.iter_mut().find(|s| s.name == name) else { return CampOutcome::None };
                let Some(pct) = s.level.map(|l| by(percent(l))) else { return CampOutcome::None };
                s.level = Some(u32::from(pct) * 1000);
                let id = s.id.clone();
                d.brightness_pct = p3r_actions::displays::overall(&d.screens);
                CampOutcome::Run(CampCommand::SetScreenBrightness { id, pct })
            }
            DisplayRow::Screen if step != 0 => {
                let names: Vec<&str> = self.display().map(|d| d.screens.iter().map(|s| s.name.as_str()).collect()).unwrap_or_default();
                let now = self.chosen_screen().map_or("", |s| s.name.as_str());
                let next = along(&names, now, step).to_string();
                if next != now {
                    self.wish = None;
                    self.screen = Some(next);
                }
                CampOutcome::None
            }
            DisplayRow::Rate | DisplayRow::Size | DisplayRow::Scale if step != 0 => {
                let (Some(s), Some((mode, scale))) = (self.chosen_screen(), self.wished()) else { return CampOutcome::None };
                let wish = match (row, mode) {
                    (DisplayRow::Rate, Some(m)) => (Some(along(&s.rates(m.size()), m, step)), scale),
                    (DisplayRow::Size, Some(m)) => {
                        let size = along(&s.sizes(), m.size(), step);
                        let scale = if s.scales(size).contains(&scale) { scale } else { 100 };
                        (s.nearest(size, m.mhz).or(mode), scale)
                    }
                    (DisplayRow::Scale, _) => (mode, along(&s.scales(mode.map_or((s.width, 1080), |m| m.size())), scale, step)),
                    _ => return CampOutcome::None,
                };
                self.wish = Some(wish);
                CampOutcome::None
            }
            DisplayRow::Rate | DisplayRow::Size | DisplayRow::Scale if ev == CampEvent::Confirm && self.has_wish() => {
                let (Some(s), Some((mode, scale))) = (self.chosen_screen(), self.wished()) else { return CampOutcome::None };
                CampOutcome::Run(CampCommand::TryScreen { name: s.name.clone(), id: s.id.clone(), mode, scale })
            }
            // How warm and when is Config's to say.
            DisplayRow::Night if step != 0 || ev == CampEvent::Confirm => {
                let CampSnapshot::Equip(p3r_actions::camp::EquipSnapshot { display: Ok(d), .. }) = &mut self.snapshot else { return CampOutcome::None };
                d.night.on = !d.night.on;
                CampOutcome::Run(CampCommand::SetNight(d.night))
            }
            _ => CampOutcome::None,
        }
    }

    /// The Bluetooth devices listed on Equip, the owner's own first.
    pub fn bluetooth_rows(&self) -> Vec<&p3r_actions::camp::BluetoothDevice> {
        match &self.snapshot {
            CampSnapshot::Equip(s) => s.bluetooth.iter().filter(|d| d.paired || d.connected || self.searched).collect(),
            _ => Vec::new(),
        }
    }

    pub fn tab(&self) -> usize {
        self.tab
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn scroll(&self) -> usize {
        self.scroll
    }

    pub fn cal_line(&self) -> Option<usize> {
        self.cal_line
    }

    /// What stands on the day chosen in the calendar.
    pub fn cal_entries(&self) -> Vec<&p3r_actions::camp::CalendarNote> {
        match &self.snapshot {
            CampSnapshot::Calendar(c) => c.on(CalendarDate { year: self.cal_view_year, month: self.cal_view_month, day: self.cal_selected_day }),
            _ => Vec::new(),
        }
    }

    pub fn cal_view_year(&self) -> i32 {
        self.cal_view_year
    }

    pub fn cal_view_month(&self) -> u8 {
        self.cal_view_month
    }

    pub fn cal_selected_day(&self) -> u8 {
        self.cal_selected_day
    }

    pub fn snapshot(&self) -> &CampSnapshot {
        &self.snapshot
    }

    pub fn tabs(&self) -> &'static [&'static str] {
        self.kind.tabs()
    }

    pub fn update_snapshot(&mut self, snapshot: CampSnapshot) {
        if let (CampSnapshot::Status(old), CampSnapshot::Status(_)) = (&self.snapshot, &snapshot) {
            self.stats.read_again(old);
        }
        // Shown large, it stays the one shown, wherever it stands in the list now.
        let shown = self.shown_thing();
        let was = self.state_shown();
        let worn = self.worn();
        let known = matches!(&self.snapshot, CampSnapshot::Equip(s) if !s.sinks.is_empty() || !s.bluetooth.is_empty());
        self.snapshot = snapshot;
        self.loading = false;
        self.find_again(shown);
        if was.is_some() && self.detail.is_open() && was != self.state_shown() {
            self.detail.changed();
        }
        if known && self.worn().iter().any(|t| !worn.contains(t)) {
            self.equipped = self.equipped.wrapping_add(1);
        }
        let n = self.cal_entries().len();
        self.cal_line = self.cal_line.filter(|_| n > 0).map(|l| l.min(n - 1));
        self.clamp_cursor();
    }

    pub fn row_count(&self) -> usize {
        match (&self.kind, &self.snapshot, self.tab) {
            (CampScreenKind::Item, CampSnapshot::Item(s), 0) => s.clipboard.len(),
            (CampScreenKind::Item, CampSnapshot::Item(s), t) => files_of(s, t).len(),
            (CampScreenKind::Equip, CampSnapshot::Equip(s), 0) => 1 + s.sinks.len() + s.mics.len(),
            (CampScreenKind::Equip, CampSnapshot::Equip(_), 1) => self.display_rows().len(),
            (CampScreenKind::Equip, CampSnapshot::Equip(_), _) => self.bluetooth_rows().len() + 1,
            (CampScreenKind::Persona, CampSnapshot::Persona(s), 0) => s.windows.len(),
            (CampScreenKind::Persona, CampSnapshot::Persona(s), _) => 1 + s.workspaces.len(),
            (CampScreenKind::Status, CampSnapshot::Status(_), _) => crate::stats::ROWS,
            (CampScreenKind::Quest, CampSnapshot::Quest(s), 0) => s.tasks.len(),
            (CampScreenKind::Quest, CampSnapshot::Quest(s), 1) => s.services.len(),
            (CampScreenKind::Quest, CampSnapshot::Quest(s), _) => 2 + s.upgraded.len(),
            (CampScreenKind::Commu, CampSnapshot::Commu(s), 0) => crate::links::row_total(s, 0),
            (CampScreenKind::Commu, CampSnapshot::Commu(s), _) => s.wifi_aps.len(),
            (CampScreenKind::Calendar, CampSnapshot::Calendar(_), _) => 0,
            _ => 0,
        }
    }

    pub(crate) fn put_cursor(&mut self, row: usize) {
        self.selected = row;
        self.clamp_cursor();
    }

    fn clamp_cursor(&mut self) {
        let len = self.row_count();
        if len == 0 {
            self.selected = 0;
            self.scroll = 0;
            return;
        }
        if self.selected >= len {
            self.selected = len - 1;
        }
        if self.selected < self.scroll {
            self.scroll = self.selected;
        } else if self.selected >= self.scroll + layout::visible_rows(self.kind) {
            self.scroll = self.selected + 1 - layout::visible_rows(self.kind);
        }
    }

    fn move_cursor(&mut self, delta: isize) {
        let len = self.row_count();
        if len == 0 {
            self.selected = 0;
            self.scroll = 0;
            return;
        }
        let next = (self.selected as isize + delta).rem_euclid(len as isize) as usize;
        self.selected = next;
        self.clamp_cursor();
    }

    fn switch_tab(&mut self, next_tab: usize) {
        let count = self.tabs().len();
        if count <= 1 {
            return;
        }
        let idx = next_tab % count;
        if idx != self.tab {
            self.tab = idx;
            self.selected = 0;
            self.scroll = 0;
        }
    }

    pub fn apply(&mut self, ev: CampEvent) -> CampOutcome {
        let before = (self.tab, self.selected);
        let out = match self.outcome(ev) {
            CampOutcome::Run(cmd) if cmd.is_slow() && self.busy.is_some() => {
                self.links.waiting = true;
                CampOutcome::None
            }
            out => out,
        };
        if before != (self.tab, self.selected) {
            if self.kind == CampScreenKind::Status && !self.stats.on_card() {
                self.stats.cursor_went(before.1);
            }
            self.links.left_row();
        }
        out
    }

    fn outcome(&mut self, ev: CampEvent) -> CampOutcome {
        // Until the new mode is kept or taken back there is nothing else to do: whoever sees no picture presses anything.
        if self.trial.is_some() {
            return match ev {
                CampEvent::Confirm => CampOutcome::Run(CampCommand::KeepScreen),
                CampEvent::Back => CampOutcome::Run(CampCommand::TakeBackScreen),
                _ => CampOutcome::None,
            };
        }
        if self.kind == CampScreenKind::Status {
            let ev = match ev {
                CampEvent::PageUp => CampEvent::First,
                CampEvent::PageDown => CampEvent::Last,
                ev => ev,
            };
            if ev != CampEvent::Refresh {
                if let Some(out) = self.stats.key(ev, &mut self.selected) {
                    return out;
                }
            }
            if ev == CampEvent::First || ev == CampEvent::Last {
                self.put_cursor(if ev == CampEvent::First { 0 } else { POWER });
                return CampOutcome::None;
            }
        }
        if let Some(out) = self.key_detail(ev) {
            return out;
        }
        // Any other key takes the question back.
        let asked = self.removing.take();
        if ev == CampEvent::Back {
            let inner = asked.is_some() || self.cal_line.take().is_some() || self.links.entry.take().is_some();
            return if inner { CampOutcome::None } else { CampOutcome::Back };
        }
        if ev == CampEvent::Refresh && self.kind == CampScreenKind::Calendar {
            return CampOutcome::Run(CampCommand::SyncCalendar { asked: true });
        }
        if ev == CampEvent::Refresh {
            return CampOutcome::Run(CampCommand::Refresh {
                rescan_wifi: self.kind == CampScreenKind::Commu,
            });
        }

        let on_audio = self.kind == CampScreenKind::Equip && self.tab == 0;
        let ev = if ev == CampEvent::Mute && !on_audio { CampEvent::Confirm } else { ev };

        if self.kind == CampScreenKind::Calendar {
            return self.apply_calendar(ev);
        }

        let tab_count = self.tabs().len();
        match ev {
            CampEvent::Up => {
                self.move_cursor(-1);
                CampOutcome::None
            }
            CampEvent::Down => {
                self.move_cursor(1);
                CampOutcome::None
            }
            CampEvent::PageUp => {
                self.move_cursor(-(layout::visible_rows(self.kind) as isize));
                CampOutcome::None
            }
            CampEvent::PageDown => {
                self.move_cursor(layout::visible_rows(self.kind) as isize);
                CampOutcome::None
            }
            CampEvent::First => {
                self.selected = 0;
                self.clamp_cursor();
                CampOutcome::None
            }
            CampEvent::Last => {
                let len = self.row_count();
                self.selected = len.saturating_sub(1);
                self.clamp_cursor();
                CampOutcome::None
            }
            CampEvent::NextTab => {
                if tab_count > 1 {
                    self.switch_tab((self.tab + 1) % tab_count);
                }
                CampOutcome::None
            }
            CampEvent::PrevTab => {
                if tab_count > 1 {
                    self.switch_tab((self.tab + tab_count - 1) % tab_count);
                }
                CampOutcome::None
            }
            CampEvent::SelectTab(idx) => {
                if idx < tab_count {
                    self.switch_tab(idx);
                }
                CampOutcome::None
            }
            CampEvent::SelectRow(idx) => {
                if idx < self.row_count() {
                    self.selected = idx;
                    self.clamp_cursor();
                }
                CampOutcome::None
            }
            CampEvent::JumpSlot(slot) => {
                let target = self.scroll + slot;
                if target < self.row_count() {
                    self.selected = target;
                    self.clamp_cursor();
                }
                CampOutcome::None
            }
            CampEvent::Confirm | CampEvent::Delete if self.kind == CampScreenKind::Commu => self.apply_link(ev),
            CampEvent::Delete => {
                let id = match &self.snapshot {
                    CampSnapshot::Quest(s) if self.tab == 0 => s.tasks.get(self.selected).map(|t| t.id.clone()),
                    _ => None,
                };
                match id {
                    Some(id) if asked.as_ref() == Some(&id) => CampOutcome::Run(CampCommand::RemoveQuestTask(id)),
                    id => {
                        self.removing = id;
                        CampOutcome::None
                    }
                }
            }
            CampEvent::Left | CampEvent::Right | CampEvent::Confirm | CampEvent::Mute => self.apply_action(ev),
            CampEvent::SelectCalendarDay(_) | CampEvent::Choose(_) | CampEvent::Refresh | CampEvent::Back | CampEvent::Info => CampOutcome::None,
        }
    }

    fn apply_calendar(&mut self, ev: CampEvent) -> CampOutcome {
        let entries = self.cal_entries();
        match (self.cal_line, ev) {
            (None, CampEvent::Confirm) if !entries.is_empty() => {
                // Straight to the first thing that can be ticked off.
                self.cal_line = Some(entries.iter().position(|n| n.task.is_some() && !n.done).unwrap_or(0));
                return CampOutcome::None;
            }
            (Some(l), CampEvent::Confirm) => {
                return entries.get(l).and_then(|n| n.task.clone()).map_or(CampOutcome::None, |id| CampOutcome::Run(CampCommand::ToggleQuestTask(id)));
            }
            (Some(l), CampEvent::Up) => {
                self.cal_line = Some(l.saturating_sub(1));
                return CampOutcome::None;
            }
            (Some(l), CampEvent::Down) => {
                self.cal_line = Some((l + 1).min(entries.len() - 1));
                return CampOutcome::None;
            }
            _ => {}
        }
        let cur = CalendarDate {
            year: self.cal_view_year,
            month: self.cal_view_month,
            day: self
                .cal_selected_day
                .clamp(1, days_in_month(self.cal_view_year, self.cal_view_month)),
        };
        let next = match ev {
            CampEvent::Left => Some(shift_days(cur, -1)),
            CampEvent::Right => Some(shift_days(cur, 1)),
            CampEvent::Up => Some(shift_days(cur, -7)),
            CampEvent::Down => Some(shift_days(cur, 7)),
            CampEvent::PrevTab | CampEvent::PageUp => {
                let (y, m) = shift_month(self.cal_view_year, self.cal_view_month, -1);
                let d = self.cal_selected_day.min(days_in_month(y, m));
                Some(CalendarDate { year: y, month: m, day: d })
            }
            CampEvent::NextTab | CampEvent::PageDown => {
                let (y, m) = shift_month(self.cal_view_year, self.cal_view_month, 1);
                let d = self.cal_selected_day.min(days_in_month(y, m));
                Some(CalendarDate { year: y, month: m, day: d })
            }
            CampEvent::First => match &self.snapshot {
                CampSnapshot::Calendar(cal) => Some(cal.today),
                _ => None,
            },
            CampEvent::SelectCalendarDay(day) => {
                let max_d = days_in_month(self.cal_view_year, self.cal_view_month);
                (1..=max_d).contains(&day).then_some(CalendarDate {
                    year: self.cal_view_year,
                    month: self.cal_view_month,
                    day,
                })
            }
            _ => None,
        };
        if let Some(d) = next {
            self.cal_line = None;
            self.cal_view_year = d.year;
            self.cal_view_month = d.month;
            self.cal_selected_day = d.day;
        }
        CampOutcome::None
    }

    fn apply_action(&mut self, ev: CampEvent) -> CampOutcome {
        if self.kind == CampScreenKind::Equip && self.tab == 1 {
            return self.key_displays(ev);
        }
        let step_tab = |st: &mut CampState, ev: CampEvent| {
            let n = st.tabs().len();
            if n > 1 {
                let next = match ev {
                    CampEvent::Left => (st.tab + n - 1) % n,
                    CampEvent::Right => (st.tab + 1) % n,
                    _ => st.tab,
                };
                st.switch_tab(next);
            }
            CampOutcome::None
        };

        match (self.kind, &self.snapshot) {
            (CampScreenKind::Item, CampSnapshot::Item(s)) => match ev {
                CampEvent::Left | CampEvent::Right => step_tab(self, ev),
                CampEvent::Confirm if self.tab == 0 => s
                    .clipboard
                    .get(self.selected)
                    .map(|e| CampOutcome::Run(CampCommand::CopyClipboard(e.clone())))
                    .unwrap_or(CampOutcome::None),
                CampEvent::Confirm => files_of(s, self.tab)
                    .get(self.selected)
                    .map(|f| CampOutcome::Run(CampCommand::OpenFile(f.path.clone())))
                    .unwrap_or(CampOutcome::None),
                _ => CampOutcome::None,
            },
            (CampScreenKind::Equip, CampSnapshot::Equip(s)) => match self.tab {
                0 => {
                    if self.selected == 0 {
                        match (&s.audio, ev) {
                            (Ok(a), CampEvent::Left) => {
                                CampOutcome::Run(CampCommand::SetVolume(a.volume_pct.saturating_sub(5).min(150)))
                            }
                            (Ok(a), CampEvent::Right) => {
                                CampOutcome::Run(CampCommand::SetVolume(a.volume_pct.saturating_add(5).min(150)))
                            }
                            (_, CampEvent::Mute) => CampOutcome::Run(CampCommand::ToggleMute),
                            _ => CampOutcome::None,
                        }
                    } else {
                        let Some(sink) = s.sinks.iter().chain(&s.mics).nth(self.selected - 1) else { return CampOutcome::None };
                        let id = sink.id;
                        let to = |pct: Option<u8>| pct.map_or(CampOutcome::None, |p| CampOutcome::Run(CampCommand::SetSinkVolume { id, pct: p.min(150) }));
                        match ev {
                            CampEvent::Confirm if self.selected > s.sinks.len() => CampOutcome::Run(CampCommand::SetDefaultMic(id)),
                            CampEvent::Confirm => CampOutcome::Run(CampCommand::SetDefaultSink(id)),
                            CampEvent::Mute => CampOutcome::Run(CampCommand::ToggleSinkMute(id)),
                            CampEvent::Left => to(sink.volume_pct.map(|v| v.saturating_sub(5))),
                            CampEvent::Right => to(sink.volume_pct.map(|v| v.saturating_add(5))),
                            _ => CampOutcome::None,
                        }
                    }
                }
                _ => {
                    if ev == CampEvent::Confirm {
                        CampOutcome::Run(match self.bluetooth_rows().get(self.selected) {
                            Some(d) if d.paired || d.connected => CampCommand::SetBluetooth { mac: d.mac.clone(), connect: !d.connected },
                            Some(d) => CampCommand::PairBluetooth(d.mac.clone()),
                            None => CampCommand::SearchBluetooth,
                        })
                    } else {
                        CampOutcome::None
                    }
                }
            },
            (CampScreenKind::Persona, CampSnapshot::Persona(s)) => match ev {
                CampEvent::Left | CampEvent::Right => step_tab(self, ev),
                CampEvent::Confirm if self.tab == 0 => s
                    .windows
                    .get(self.selected)
                    .map(|w| CampOutcome::Run(CampCommand::FocusWindow(w.id)))
                    .unwrap_or(CampOutcome::None),
                CampEvent::Confirm => {
                    if self.selected == 0 {
                        CampOutcome::Run(CampCommand::ToggleOverview)
                    } else {
                        s.workspaces
                            .get(self.selected - 1)
                            .map(|ws| CampOutcome::Run(CampCommand::FocusWorkspace(ws.idx)))
                            .unwrap_or(CampOutcome::None)
                    }
                }
                _ => CampOutcome::None,
            },
            (CampScreenKind::Status, CampSnapshot::Status(s)) => match (&s.power, ev) {
                (Ok(p), CampEvent::Left | CampEvent::Right | CampEvent::Confirm) if !p.choices.is_empty() => {
                    let len = p.choices.len();
                    let cur = p
                        .profile
                        .as_deref()
                        .and_then(|c| p.choices.iter().position(|x| x == c));
                    let next = match (cur, ev) {
                        (Some(i), CampEvent::Left) => (i + len - 1) % len,
                        (Some(i), _) => (i + 1) % len,
                        (None, _) => 0,
                    };
                    CampOutcome::Run(CampCommand::SetPowerProfile(p.choices[next].clone()))
                }
                (_, CampEvent::Confirm) => CampOutcome::Run(CampCommand::Refresh { rescan_wifi: false }),
                _ => CampOutcome::None,
            },
            (CampScreenKind::Quest, CampSnapshot::Quest(s)) => match ev {
                CampEvent::Left | CampEvent::Right => step_tab(self, ev),
                CampEvent::Confirm if self.tab == 0 => s
                    .tasks
                    .get(self.selected)
                    .map(|t| CampOutcome::Run(CampCommand::ToggleQuestTask(t.id.clone())))
                    .unwrap_or(CampOutcome::None),
                CampEvent::Confirm if self.tab == 1 => s
                    .services
                    .get(self.selected)
                    .filter(|svc| !p3r_actions::service::carries_session(&svc.unit))
                    .map(|svc| CampOutcome::Run(CampCommand::Service { unit: svc.unit.clone(), act: p3r_actions::service::ServiceAct::Restart }))
                    .unwrap_or(CampOutcome::None),
                _ => CampOutcome::None,
            },
            (CampScreenKind::Commu, _) => step_tab(self, ev),
            _ => CampOutcome::None,
        }
    }
}

pub type CampScene = crate::art::Art;

/// Everything drawn on one of the seven sub-screens.
pub fn camp_scene(state: &CampState, plg: &Plg) -> Result<CampScene, SceneError> {
    crate::camp_art::scene(state, plg)
}
