//! Native P3R Camp sub-screens for the 7 remaining Root entries:
//! `ITEM`, `EQUIP`, `PERSONA`, `STATUS`, `QUEST`, `COMMU` (Social Link), and `CALENDAR`.

use crate::root::{RootEntry, SceneError};
use p3r_actions::camp::{
    days_in_month, shift_days, shift_month, CalendarDate,
    CalendarSnapshot, ClipboardEntry, CommuSnapshot, EquipSnapshot, ItemSnapshot, PersonaSnapshot,
    QuestSnapshot, RecentFile, StatusSnapshot,
};
use p3r_actions::settings::MotionMode;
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
            CampScreenKind::Persona => 9,
            CampScreenKind::Commu => 5,
            CampScreenKind::Status | CampScreenKind::Calendar => 1,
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
            CampScreenKind::Status | CampScreenKind::Calendar => power_rect(),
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

    /// The Stats screen's power profile.
    pub fn power_rect() -> [f32; 4] {
        [0.0, LEFT_Y + LEFT_STEP * 8.0 + 4.0, 850.0, LEFT_H]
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
    Confirm,
    /// Space on the Audio page; elsewhere the same as `Confirm`.
    Mute,
    Refresh,
    Back,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CampCommand {
    CopyClipboard(ClipboardEntry),
    OpenFile(String),
    SetDefaultSink(u32),
    SetVolume(u8),
    ToggleMute,
    SetSinkVolume { id: u32, pct: u8 },
    ToggleSinkMute(u32),
    /// How loud this menu itself is, in percent.
    SetMenuSound(u8),
    SetBrightness(u8),
    SetMotionMode(MotionMode),
    SetBluetooth { mac: String, connect: bool },
    SearchBluetooth,
    PairBluetooth(String),
    FocusWindow(u64),
    FocusWorkspace(u8),
    ToggleOverview,
    SetPowerProfile(String),
    ToggleQuestTask(String),
    /// Ask Google Calendar again. `asked` is false when the menu does it by itself: then a failure is not worth a word.
    SyncCalendar { asked: bool },
    RestartUserService(String),
    SetWifi(bool),
    SetConnectionActive { name: String, up: bool },
    ConnectWifi(String),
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
                | Self::RestartUserService(_)
                | Self::SetWifi(_)
                | Self::SetConnectionActive { .. }
                | Self::ConnectWifi(_)
                | Self::SyncCalendar { .. }
                | Self::Refresh { rescan_wifi: true }
        )
    }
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
    motion_mode: MotionMode,
    cal_view_year: i32,
    cal_view_month: u8,
    cal_selected_day: u8,
    /// The line of the day the cursor is on, once Enter has gone into the day.
    cal_line: Option<usize>,
    snapshot: CampSnapshot,
    /// The slow command that is running; its row says so and no second one starts.
    busy: Option<CampCommand>,
    menu_sound: u8,
    /// A search was made since the screen opened: devices that are only near are listed too.
    searched: bool,
}

impl CampState {
    pub fn new(kind: CampScreenKind, snapshot: CampSnapshot, motion_mode: MotionMode) -> Self {
        let (y, m, d) = match &snapshot {
            CampSnapshot::Calendar(cal) => (cal.today.year, cal.today.month, cal.today.day),
            _ => (2026, 12, 1),
        };
        Self {
            kind,
            tab: 0,
            selected: 0,
            scroll: 0,
            motion_mode,
            cal_view_year: y,
            cal_view_month: m,
            cal_selected_day: d,
            cal_line: None,
            snapshot,
            busy: None,
            menu_sound: p3r_actions::settings::MENU_SOUND_DEFAULT,
            searched: false,
        }
    }

    pub fn kind(&self) -> CampScreenKind {
        self.kind
    }

    pub fn menu_sound(&self) -> u8 {
        self.menu_sound
    }

    pub fn set_menu_sound(&mut self, percent: u8) {
        self.menu_sound = percent;
    }

    pub fn busy(&self) -> Option<&CampCommand> {
        self.busy.as_ref()
    }

    pub fn set_busy(&mut self, cmd: Option<CampCommand>) {
        self.searched |= cmd == Some(CampCommand::SearchBluetooth);
        self.busy = cmd;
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

    pub fn motion_mode(&self) -> MotionMode {
        self.motion_mode
    }

    pub fn set_motion_mode(&mut self, mode: MotionMode) {
        self.motion_mode = mode;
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
        self.snapshot = snapshot;
        let n = self.cal_entries().len();
        self.cal_line = self.cal_line.filter(|_| n > 0).map(|l| l.min(n - 1));
        self.clamp_cursor();
    }

    pub fn row_count(&self) -> usize {
        match (&self.kind, &self.snapshot, self.tab) {
            (CampScreenKind::Item, CampSnapshot::Item(s), 0) => s.clipboard.len(),
            (CampScreenKind::Item, CampSnapshot::Item(s), t) => files_of(s, t).len(),
            (CampScreenKind::Equip, CampSnapshot::Equip(s), 0) => 2 + s.sinks.len(),
            (CampScreenKind::Equip, CampSnapshot::Equip(s), 1) => {
                let outs = s.display.as_ref().map(|d| d.outputs.len()).unwrap_or(0);
                2 + outs
            }
            (CampScreenKind::Equip, CampSnapshot::Equip(_), _) => self.bluetooth_rows().len() + 1,
            (CampScreenKind::Persona, CampSnapshot::Persona(s), 0) => s.windows.len(),
            (CampScreenKind::Persona, CampSnapshot::Persona(s), _) => 1 + s.workspaces.len(),
            (CampScreenKind::Status, CampSnapshot::Status(_), _) => 1,
            (CampScreenKind::Quest, CampSnapshot::Quest(s), 0) => s.tasks.len(),
            (CampScreenKind::Quest, CampSnapshot::Quest(s), 1) => s.services.len(),
            (CampScreenKind::Quest, CampSnapshot::Quest(_), _) => 2,
            (CampScreenKind::Commu, CampSnapshot::Commu(s), 0) => 1 + s.connections.len() + s.bluetooth.len(),
            (CampScreenKind::Commu, CampSnapshot::Commu(s), _) => s.wifi_aps.len(),
            (CampScreenKind::Calendar, CampSnapshot::Calendar(_), _) => 0,
            _ => 0,
        }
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
        match self.outcome(ev) {
            CampOutcome::Run(cmd) if cmd.is_slow() && self.busy.is_some() => CampOutcome::None,
            out => out,
        }
    }

    fn outcome(&mut self, ev: CampEvent) -> CampOutcome {
        if ev == CampEvent::Back {
            return if self.cal_line.take().is_some() { CampOutcome::None } else { CampOutcome::Back };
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
            CampEvent::Left | CampEvent::Right | CampEvent::Confirm | CampEvent::Mute => self.apply_action(ev),
            CampEvent::SelectCalendarDay(_) | CampEvent::Refresh | CampEvent::Back => CampOutcome::None,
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
                    } else if self.selected == s.sinks.len() + 1 {
                        let now = self.menu_sound;
                        let to = match ev {
                            CampEvent::Left => now.saturating_sub(5),
                            CampEvent::Right => (now + 5).min(100),
                            CampEvent::Mute if now == 0 => p3r_actions::settings::MENU_SOUND_DEFAULT,
                            CampEvent::Mute => 0,
                            _ => return CampOutcome::None,
                        };
                        // Taken over at once: the next key press may come before the command has run.
                        self.menu_sound = to;
                        CampOutcome::Run(CampCommand::SetMenuSound(to))
                    } else {
                        let Some(sink) = s.sinks.get(self.selected - 1) else { return CampOutcome::None };
                        let id = sink.id;
                        let to = |pct: Option<u8>| pct.map_or(CampOutcome::None, |p| CampOutcome::Run(CampCommand::SetSinkVolume { id, pct: p.min(150) }));
                        match ev {
                            CampEvent::Confirm => CampOutcome::Run(CampCommand::SetDefaultSink(id)),
                            CampEvent::Mute => CampOutcome::Run(CampCommand::ToggleSinkMute(id)),
                            CampEvent::Left => to(sink.volume_pct.map(|v| v.saturating_sub(5))),
                            CampEvent::Right => to(sink.volume_pct.map(|v| v.saturating_add(5))),
                            _ => CampOutcome::None,
                        }
                    }
                }
                1 => {
                    if self.selected == 0 {
                        match (&s.display, ev) {
                            (Ok(d), CampEvent::Left) => d
                                .brightness_pct
                                .map(|b| CampOutcome::Run(CampCommand::SetBrightness(b.saturating_sub(5).clamp(1, 100))))
                                .unwrap_or(CampOutcome::None),
                            (Ok(d), CampEvent::Right) => d
                                .brightness_pct
                                .map(|b| CampOutcome::Run(CampCommand::SetBrightness(b.saturating_add(5).clamp(1, 100))))
                                .unwrap_or(CampOutcome::None),
                            _ => CampOutcome::None,
                        }
                    } else if self.selected == 1 {
                        match ev {
                            CampEvent::Left => {
                                CampOutcome::Run(CampCommand::SetMotionMode(self.motion_mode.next().next()))
                            }
                            CampEvent::Right | CampEvent::Confirm => {
                                CampOutcome::Run(CampCommand::SetMotionMode(self.motion_mode.next()))
                            }
                            _ => CampOutcome::None,
                        }
                    } else {
                        CampOutcome::None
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
                    .map(|svc| CampOutcome::Run(CampCommand::RestartUserService(svc.unit.clone())))
                    .unwrap_or(CampOutcome::None),
                _ => CampOutcome::None,
            },
            (CampScreenKind::Commu, CampSnapshot::Commu(s)) => {
                if self.tab == 0 && self.selected == 0 && ev == CampEvent::Confirm {
                    return CampOutcome::Run(match s.wifi_enabled {
                        Some(on) => CampCommand::SetWifi(!on),
                        None => CampCommand::Refresh { rescan_wifi: true },
                    });
                }
                if ev == CampEvent::Confirm {
                    if self.tab == 0 {
                        if let Some(b) = self.selected.checked_sub(1 + s.connections.len()).and_then(|i| s.bluetooth.get(i)) {
                            return CampOutcome::Run(CampCommand::SetBluetooth { mac: b.mac.clone(), connect: !b.connected });
                        }
                        return s
                            .connections
                            .get(self.selected.saturating_sub(1))
                            .map(|c| {
                                CampOutcome::Run(CampCommand::SetConnectionActive {
                                    name: c.name.clone(),
                                    up: !c.active,
                                })
                            })
                            .unwrap_or(CampOutcome::None);
                    }
                    return s
                        .wifi_aps
                        .get(self.selected)
                        .map(|ap| CampOutcome::Run(CampCommand::ConnectWifi(ap.ssid.clone())))
                        .unwrap_or(CampOutcome::None);
                }
                step_tab(self, ev)
            }
            _ => CampOutcome::None,
        }
    }
}

pub type CampScene = crate::art::Art;

/// Everything drawn on one of the seven sub-screens.
pub fn camp_scene(state: &CampState, plg: &Plg) -> Result<CampScene, SceneError> {
    crate::camp_art::scene(state, plg)
}
