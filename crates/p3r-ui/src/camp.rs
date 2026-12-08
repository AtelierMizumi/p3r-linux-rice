//! Native P3R Camp sub-screens for the 7 remaining Root entries:
//! `ITEM`, `EQUIP`, `PERSONA`, `STATUS`, `QUEST`, `COMMU` (Social Link), and `CALENDAR`.

use crate::root::{mul, unpack, ColourOrder, RootEntry, SceneError, SceneItem, SceneVertex};
use crate::skill::{rect, TextRun};
use p3r_actions::camp::{
    days_in_month, moon_phase_for, shift_days, shift_month, weekday_mon0, CalendarDate,
    CalendarSnapshot, ClipboardEntry, CommuSnapshot, EquipSnapshot, ItemSnapshot, PersonaSnapshot,
    QuestSnapshot, StatusSnapshot,
};
use p3r_actions::settings::MotionMode;
use p3r_data::Plg;

const NAVY_PANEL: [u8; 4] = [12, 22, 56, 224];
const NAVY_CARD: [u8; 4] = [18, 32, 74, 228];
const NAVY_ROW: [u8; 4] = [20, 38, 86, 206];
const TAB_INACTIVE: [u8; 4] = [22, 36, 82, 215];
const WHITE_BAR: [u8; 4] = [255, 255, 255, 255];
const WHITE_FOOTER: [u8; 4] = [255, 255, 255, 245];
const RED_ACCENT: [u8; 4] = [250, 29, 73, 255];
const CYAN: [u8; 4] = [101, 253, 252, 255];
const SUBTLE_CYAN: [u8; 4] = [168, 224, 255, 255];
const DARK_TEXT: [u8; 4] = [15, 22, 42, 255];
const MUTED_TEXT: [u8; 4] = [132, 162, 204, 255];
const WARN_AMBER: [u8; 4] = [255, 208, 102, 255];

pub mod layout {
    pub const TAB_X: f32 = 700.0;
    pub const TAB_Y: f32 = 76.0;
    pub const TAB_W: f32 = 240.0;
    pub const TAB_H: f32 = 52.0;
    pub const TAB_GAP: f32 = 16.0;

    pub const PANEL_X: f32 = 700.0;
    pub const PANEL_Y: f32 = 148.0;
    pub const PANEL_W: f32 = 1140.0;
    pub const PANEL_H: f32 = 696.0;

    pub const ROW_X: f32 = 724.0;
    pub const ROW_W: f32 = 1092.0;
    pub const ROW_Y0: f32 = 176.0;
    pub const ROW_STEP: f32 = 68.0;
    pub const ROW_H: f32 = 58.0;
    pub const VISIBLE_ROWS: usize = 9;

    pub const CAL_X: f32 = 736.0;
    pub const CAL_Y: f32 = 230.0;
    pub const CAL_CELL_W: f32 = 96.0;
    pub const CAL_CELL_H: f32 = 74.0;
    pub const CAL_GAP: f32 = 4.0;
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
            Self::Item => &["Clipboard", "Recent Files"],
            Self::Equip => &["Audio", "Displays", "Bluetooth"],
            Self::Persona => &["Windows", "Workspaces"],
            Self::Status => &["System Vitals"],
            Self::Quest => &["Tasks", "Services", "Packages"],
            Self::Commu => &["Connections", "Wi-Fi Scan"],
            Self::Calendar => &["Calendar"],
        }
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
    SetBrightness(u8),
    SetMotionMode(MotionMode),
    SetBluetooth { mac: String, connect: bool },
    FocusWindow(u64),
    FocusWorkspace(u8),
    ToggleOverview,
    SetPowerProfile(String),
    ToggleQuestTask(String),
    RestartUserService(String),
    SetWifi(bool),
    SetConnectionActive { name: String, up: bool },
    ConnectWifi(String),
    Refresh { rescan_wifi: bool },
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
    snapshot: CampSnapshot,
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
            snapshot,
        }
    }

    pub fn kind(&self) -> CampScreenKind {
        self.kind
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
        self.clamp_cursor();
    }

    pub fn row_count(&self) -> usize {
        match (&self.kind, &self.snapshot, self.tab) {
            (CampScreenKind::Item, CampSnapshot::Item(s), 0) => s.clipboard.len(),
            (CampScreenKind::Item, CampSnapshot::Item(s), _) => s.recent_files.len(),
            (CampScreenKind::Equip, CampSnapshot::Equip(s), 0) => 1 + s.sinks.len(),
            (CampScreenKind::Equip, CampSnapshot::Equip(s), 1) => {
                let outs = s.display.as_ref().map(|d| d.outputs.len()).unwrap_or(0);
                2 + outs
            }
            (CampScreenKind::Equip, CampSnapshot::Equip(s), _) => s.bluetooth.len(),
            (CampScreenKind::Persona, CampSnapshot::Persona(s), 0) => s.windows.len(),
            (CampScreenKind::Persona, CampSnapshot::Persona(s), _) => 1 + s.workspaces.len(),
            (CampScreenKind::Status, CampSnapshot::Status(_), _) => 1,
            (CampScreenKind::Quest, CampSnapshot::Quest(s), 0) => s.tasks.len(),
            (CampScreenKind::Quest, CampSnapshot::Quest(s), 1) => s.services.len(),
            (CampScreenKind::Quest, CampSnapshot::Quest(_), _) => 2,
            (CampScreenKind::Commu, CampSnapshot::Commu(s), 0) => 1 + s.connections.len(),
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
        } else if self.selected >= self.scroll + layout::VISIBLE_ROWS {
            self.scroll = self.selected + 1 - layout::VISIBLE_ROWS;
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
        if ev == CampEvent::Back {
            return CampOutcome::Back;
        }
        if ev == CampEvent::Refresh {
            return CampOutcome::Run(CampCommand::Refresh {
                rescan_wifi: self.kind == CampScreenKind::Commu,
            });
        }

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
                self.move_cursor(-(layout::VISIBLE_ROWS as isize));
                CampOutcome::None
            }
            CampEvent::PageDown => {
                self.move_cursor(layout::VISIBLE_ROWS as isize);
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
            CampEvent::Left | CampEvent::Right | CampEvent::Confirm => self.apply_action(ev),
            CampEvent::SelectCalendarDay(_) | CampEvent::Refresh | CampEvent::Back => CampOutcome::None,
        }
    }

    fn apply_calendar(&mut self, ev: CampEvent) -> CampOutcome {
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
                CampEvent::Confirm => s
                    .recent_files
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
                            (_, CampEvent::Confirm) => CampOutcome::Run(CampCommand::ToggleMute),
                            _ => CampOutcome::None,
                        }
                    } else if ev == CampEvent::Confirm {
                        s.sinks
                            .get(self.selected - 1)
                            .map(|sink| CampOutcome::Run(CampCommand::SetDefaultSink(sink.id)))
                            .unwrap_or(CampOutcome::None)
                    } else {
                        step_tab(self, ev)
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
                        step_tab(self, ev)
                    }
                }
                _ => {
                    if ev == CampEvent::Confirm {
                        s.bluetooth
                            .get(self.selected)
                            .map(|d| {
                                CampOutcome::Run(CampCommand::SetBluetooth {
                                    mac: d.mac.clone(),
                                    connect: !d.connected,
                                })
                            })
                            .unwrap_or(CampOutcome::None)
                    } else {
                        step_tab(self, ev)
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
                if self.tab == 0 && self.selected == 0 {
                    if matches!(ev, CampEvent::Confirm | CampEvent::Left | CampEvent::Right) {
                        if let Some(enabled) = s.wifi_enabled {
                            return CampOutcome::Run(CampCommand::SetWifi(!enabled));
                        }
                        return CampOutcome::Run(CampCommand::Refresh { rescan_wifi: true });
                    }
                    return CampOutcome::None;
                }
                if ev == CampEvent::Confirm {
                    if self.tab == 0 {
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

#[derive(Debug, Clone, PartialEq)]
pub struct CampScene {
    pub shapes: Vec<SceneItem>,
    pub texts: Vec<TextRun>,
}

fn push_plg(
    plg: &Plg,
    name: &str,
    origin: [f32; 2],
    scale: [f32; 2],
    tint: [u8; 4],
    shapes: &mut Vec<SceneItem>,
) -> Result<(), SceneError> {
    let poly = plg
        .polygon(name)
        .ok_or_else(|| SceneError::MissingPolygon(name.to_string()))?;
    let vertices = poly
        .vertices
        .iter()
        .zip(&poly.colors_packed)
        .map(|(v, c)| SceneVertex {
            pos: [origin[0] + v[0] * scale[0], origin[1] + v[1] * scale[1]],
            uv: [0.0, 0.0],
            rgba: mul(unpack(*c, ColourOrder::Rgba), tint),
        })
        .collect();
    shapes.push(SceneItem {
        name: format!("camp_plg:{name}"),
        vertices,
        indices: poly.indices.clone(),
    });
    Ok(())
}

struct RowSpec {
    left: String,
    right: String,
    active_badge: bool,
    signal_pips: Option<u8>,
}

fn build_list_rows(state: &CampState) -> (Vec<RowSpec>, &'static str) {
    match (&state.kind, &state.snapshot, state.tab) {
        (CampScreenKind::Item, CampSnapshot::Item(s), 0) => (
            s.clipboard
                .iter()
                .enumerate()
                .map(|(i, c)| RowSpec {
                    left: c.preview.clone(),
                    right: if c.id.is_empty() {
                        "ACTIVE".into()
                    } else {
                        format!("#{}", i + 1)
                    },
                    active_badge: i == 0,
                    signal_pips: None,
                })
                .collect(),
            "No clipboard history yet (cliphist / wl-paste empty)",
        ),
        (CampScreenKind::Item, CampSnapshot::Item(s), _) => (
            s.recent_files
                .iter()
                .map(|f| RowSpec {
                    left: f.name.clone(),
                    right: f.folder.clone(),
                    active_badge: false,
                    signal_pips: None,
                })
                .collect(),
            "No recent files found in recently-used.xbel or Downloads/Documents",
        ),
        (CampScreenKind::Equip, CampSnapshot::Equip(s), 0) => {
            let mut rows = Vec::new();
            let vol_str = match &s.audio {
                Ok(a) if a.muted => format!("{}% [MUTED]", a.volume_pct),
                Ok(a) => format!("{}%  ({})", a.volume_pct, a.sink_name),
                Err(e) => format!("Unavailable ({e})"),
            };
            rows.push(RowSpec {
                left: "Master Volume  (Left/Right +/-5%, Enter mute)".into(),
                right: vol_str,
                active_badge: s.audio.as_ref().is_ok_and(|a| !a.muted),
                signal_pips: None,
            });
            for sink in &s.sinks {
                let r = match (sink.is_default, sink.volume_pct, sink.muted) {
                    (true, _, true) => "DEFAULT · MUTED".into(),
                    (true, Some(v), false) => format!("DEFAULT · {v}%"),
                    (true, None, false) => "DEFAULT".into(),
                    (false, Some(v), false) => format!("{v}%"),
                    _ => "INACTIVE".into(),
                };
                rows.push(RowSpec {
                    left: sink.name.clone(),
                    right: r,
                    active_badge: sink.is_default,
                    signal_pips: None,
                });
            }
            (rows, "No PipeWire audio sinks detected")
        }
        (CampScreenKind::Equip, CampSnapshot::Equip(s), 1) => {
            let mut rows = Vec::new();
            let bright = match &s.display {
                Ok(d) => d
                    .brightness_pct
                    .map(|p| format!("{p}%"))
                    .unwrap_or_else(|| "Fixed output".into()),
                Err(e) => e.clone(),
            };
            rows.push(RowSpec {
                left: "Backlight Brightness  (Left/Right +/-5%)".into(),
                right: bright,
                active_badge: true,
                signal_pips: None,
            });
            rows.push(RowSpec {
                left: "Adaptive Motion Budget".into(),
                right: state.motion_mode.label().into(),
                active_badge: true,
                signal_pips: None,
            });
            if let Ok(d) = &s.display {
                for out in &d.outputs {
                    rows.push(RowSpec {
                        left: format!("Output: {out}"),
                        right: "ACTIVE".into(),
                        active_badge: false,
                        signal_pips: None,
                    });
                }
            }
            (rows, "No display outputs reported")
        }
        (CampScreenKind::Equip, CampSnapshot::Equip(s), _) => (
            s.bluetooth
                .iter()
                .map(|b| RowSpec {
                    left: b.name.clone(),
                    right: if b.connected {
                        format!("CONNECTED · {}", b.mac)
                    } else {
                        format!("PAIRED · {}", b.mac)
                    },
                    active_badge: b.connected,
                    signal_pips: None,
                })
                .collect(),
            "No paired Bluetooth devices (bluetoothctl devices empty)",
        ),
        (CampScreenKind::Persona, CampSnapshot::Persona(s), 0) => (
            s.windows
                .iter()
                .map(|w| RowSpec {
                    left: format!("[{}] {}", w.app_id, w.title),
                    right: if w.is_focused {
                        "FOCUSED".into()
                    } else {
                        format!("WS #{}", w.workspace_id.unwrap_or(0))
                    },
                    active_badge: w.is_focused,
                    signal_pips: None,
                })
                .collect(),
            "No open Niri windows",
        ),
        (CampScreenKind::Persona, CampSnapshot::Persona(s), _) => {
            let mut rows = vec![RowSpec {
                left: "Toggle Niri Workspace Overview".into(),
                right: "ACTION".into(),
                active_badge: true,
                signal_pips: None,
            }];
            for ws in &s.workspaces {
                let label = match &ws.name {
                    Some(n) => format!("Workspace {} · {n}", ws.idx),
                    None => format!("Workspace {}", ws.idx),
                };
                let out = ws.output.as_deref().unwrap_or("eDP-1");
                let tag = if ws.is_focused {
                    format!("FOCUSED · {} win · {out}", ws.window_count)
                } else {
                    format!("{} win · {out}", ws.window_count)
                };
                rows.push(RowSpec {
                    left: label,
                    right: tag,
                    active_badge: ws.is_focused,
                    signal_pips: None,
                });
            }
            (rows, "No Niri workspaces available")
        }
        (CampScreenKind::Quest, CampSnapshot::Quest(s), 0) => (
            s.tasks
                .iter()
                .map(|t| RowSpec {
                    left: format!("{}  {}", if t.done { "[CLEAR]" } else { "[ACTIVE]" }, t.title),
                    right: t.detail.clone(),
                    active_badge: !t.done,
                    signal_pips: None,
                })
                .collect(),
            "No quests logged",
        ),
        (CampScreenKind::Quest, CampSnapshot::Quest(s), 1) => (
            s.services
                .iter()
                .map(|svc| RowSpec {
                    left: svc.unit.clone(),
                    right: format!("{}/{}", svc.state, svc.sub_state),
                    active_badge: svc.state == "failed",
                    signal_pips: None,
                })
                .collect(),
            "No systemd user units listed",
        ),
        (CampScreenKind::Quest, CampSnapshot::Quest(s), _) => (
            vec![
                RowSpec {
                    left: "Installed Pacman Packages".into(),
                    right: s
                        .package_count
                        .map(|n| format!("{n} packages"))
                        .unwrap_or_else(|| "unavailable".into()),
                    active_badge: true,
                    signal_pips: None,
                },
                RowSpec {
                    left: "Last Full System Upgrade".into(),
                    right: s
                        .last_upgrade
                        .clone()
                        .unwrap_or_else(|| "not recorded".into()),
                    active_badge: false,
                    signal_pips: None,
                },
            ],
            "Package telemetry unavailable",
        ),
        (CampScreenKind::Commu, CampSnapshot::Commu(s), 0) => {
            let mut rows = vec![RowSpec {
                left: "Wi-Fi Radio Power".into(),
                right: match s.wifi_enabled {
                    Some(true) => "ENABLED".into(),
                    Some(false) => "DISABLED".into(),
                    None => "UNKNOWN".into(),
                },
                active_badge: s.wifi_enabled == Some(true),
                signal_pips: None,
            }];
            for c in &s.connections {
                rows.push(RowSpec {
                    left: format!("{}  ({})", c.name, c.conn_type),
                    right: if c.active {
                        format!("ONLINE · {}", c.device)
                    } else {
                        "SAVED".into()
                    },
                    active_badge: c.active,
                    signal_pips: None,
                });
            }
            (rows, "No saved NetworkManager connections")
        }
        (CampScreenKind::Commu, CampSnapshot::Commu(s), _) => (
            s.wifi_aps
                .iter()
                .map(|ap| RowSpec {
                    left: if ap.in_use {
                        format!("★  {}", ap.ssid)
                    } else {
                        ap.ssid.clone()
                    },
                    right: format!("{}% · {}", ap.signal, ap.security),
                    active_badge: ap.in_use,
                    signal_pips: Some(((ap.signal as usize + 9) / 10).min(10) as u8),
                })
                .collect(),
            "No Wi-Fi access points found (press r to rescan)",
        ),
        _ => (Vec::new(), ""),
    }
}

fn emit_list_panel(state: &CampState, shapes: &mut Vec<SceneItem>, texts: &mut Vec<TextRun>) {
    let (rows, empty_msg) = build_list_rows(state);
    if rows.is_empty() {
        texts.push(TextRun {
            role: "camp_empty",
            text: empty_msg.into(),
            x: layout::ROW_X + 24.0,
            y: layout::ROW_Y0 + 24.0,
            max_width: layout::ROW_W - 48.0,
            h: 40.0,
            px: 26.0,
            color: SUBTLE_CYAN,
            selected: false,
        });
        return;
    }

    let visible = rows
        .len()
        .saturating_sub(state.scroll)
        .min(layout::VISIBLE_ROWS);
    for slot in 0..visible {
        let idx = state.scroll + slot;
        let row = &rows[idx];
        let is_sel = idx == state.selected;
        let y = layout::ROW_Y0 + layout::ROW_STEP * slot as f32;
        shapes.push(rect(
            format!("camp:row_{slot}"),
            layout::ROW_X,
            y,
            layout::ROW_W,
            layout::ROW_H,
            if is_sel { WHITE_BAR } else { NAVY_ROW },
        ));
        if is_sel {
            shapes.push(rect(
                format!("camp:row_bar_{slot}"),
                layout::ROW_X,
                y,
                8.0,
                layout::ROW_H,
                RED_ACCENT,
            ));
        }

        // Social-Link style 10-pip signal meter on Wi-Fi scan rows.
        let right_reserve = if let Some(pips) = row.signal_pips {
            let pip_x0 = layout::ROW_X + layout::ROW_W - 210.0;
            let pip_y = y + 20.0;
            for p in 0..10u8 {
                let color = if p < pips {
                    if is_sel { RED_ACCENT } else { CYAN }
                } else if is_sel {
                    [200, 212, 232, 255]
                } else {
                    [36, 56, 108, 255]
                };
                shapes.push(rect(
                    format!("camp:pip_{slot}_{p}"),
                    pip_x0 + p as f32 * 18.0,
                    pip_y,
                    12.0,
                    18.0,
                    color,
                ));
            }
            410.0
        } else {
            340.0
        };

        let left_max = (layout::ROW_W - right_reserve - 44.0).max(200.0);
        texts.push(TextRun {
            role: "camp_row_left",
            text: row.left.clone(),
            x: layout::ROW_X + 24.0,
            y: y + 10.0,
            max_width: left_max,
            h: 38.0,
            px: 25.0,
            color: if is_sel { DARK_TEXT } else { WHITE_BAR },
            selected: is_sel,
        });

        let rx = if row.signal_pips.is_some() {
            layout::ROW_X + layout::ROW_W - 410.0
        } else {
            layout::ROW_X + layout::ROW_W - 332.0
        };
        let rw = if row.signal_pips.is_some() { 184.0 } else { 310.0 };
        let r_color = if is_sel {
            if row.active_badge { RED_ACCENT } else { DARK_TEXT }
        } else if row.active_badge {
            CYAN
        } else {
            SUBTLE_CYAN
        };
        texts.push(TextRun {
            role: "camp_row_right",
            text: row.right.clone(),
            x: rx,
            y: y + 12.0,
            max_width: rw,
            h: 34.0,
            px: 21.0,
            color: r_color,
            selected: false,
        });
    }

    if rows.len() > layout::VISIBLE_ROWS {
        let info = format!(
            "Showing {}-{} of {}  (PageUp / PageDown / Scroll)",
            state.scroll + 1,
            state.scroll + visible,
            rows.len()
        );
        texts.push(TextRun {
            role: "camp_scroll_info",
            text: info,
            x: layout::ROW_X + 24.0,
            y: layout::PANEL_Y + layout::PANEL_H - 42.0,
            max_width: layout::ROW_W - 48.0,
            h: 28.0,
            px: 19.0,
            color: MUTED_TEXT,
            selected: false,
        });
    }
}

fn emit_status_panel(s: &StatusSnapshot, shapes: &mut Vec<SceneItem>, texts: &mut Vec<TextRun>) {
    let left_x = 736.0;
    let bar_w = 480.0;
    let root_disk = s.disks.first();
    let metrics: [(&str, u8, String); 5] = [
        (
            "CPU LOAD",
            s.cpu_pct,
            format!("{}% · load {:.2} {:.2}", s.cpu_pct, s.load_avg[0], s.load_avg[1]),
        ),
        (
            "MEMORY",
            s.mem_pct,
            format!("{}% · {}/{} MiB", s.mem_pct, s.mem_used_mib, s.mem_total_mib),
        ),
        (
            "STORAGE /",
            root_disk.map(|d| d.pct).unwrap_or(0),
            root_disk
                .map(|d| format!("{}% · {:.0}/{:.0} GiB", d.pct, d.used_gib, d.total_gib))
                .unwrap_or_else(|| "unavailable".into()),
        ),
        (
            "BATTERY",
            s.battery_pct.unwrap_or(100),
            match s.battery_pct {
                Some(p) => format!("{p}% · {}", s.battery_status),
                None => s.battery_status.clone(),
            },
        ),
        (
            "THERMAL",
            s.temp_c
                .map(|t| ((t / 100.0) * 100.0).round().clamp(0.0, 100.0) as u8)
                .unwrap_or(0),
            s.temp_c
                .map(|t| format!("{t:.1} C"))
                .unwrap_or_else(|| "n/a".into()),
        ),
    ];

    for (i, (label, pct, val_str)) in metrics.iter().enumerate() {
        let y = 188.0 + i as f32 * 104.0;
        texts.push(TextRun {
            role: "status_metric_label",
            text: (*label).into(),
            x: left_x,
            y,
            max_width: 180.0,
            h: 32.0,
            px: 23.0,
            color: CYAN,
            selected: false,
        });
        texts.push(TextRun {
            role: "status_metric_val",
            text: val_str.clone(),
            x: left_x + 185.0,
            y,
            max_width: bar_w - 185.0,
            h: 32.0,
            px: 22.0,
            color: WHITE_BAR,
            selected: false,
        });
        shapes.push(rect(
            format!("status:track_{i}"),
            left_x,
            y + 40.0,
            bar_w,
            20.0,
            [26, 44, 98, 230],
        ));
        let fill_w = (bar_w * (*pct as f32 / 100.0)).max(if *pct > 0 { 8.0 } else { 0.0 });
        let warn = if *label == "BATTERY" { *pct <= 20 } else { *pct >= 85 };
        let fill_col = if warn { RED_ACCENT } else { CYAN };
        if fill_w > 0.0 {
            shapes.push(rect(
                format!("status:fill_{i}"),
                left_x,
                y + 40.0,
                fill_w,
                20.0,
                fill_col,
            ));
        }
    }

    let card_x = 1256.0;
    let card_w = 548.0;
    shapes.push(rect("status:hw_card".into(), card_x, 188.0, card_w, 344.0, NAVY_CARD));
    shapes.push(rect("status:hw_rule".into(), card_x, 188.0, card_w, 4.0, CYAN));

    let hw_lines = [
        ("SYSTEM", s.os_name.clone()),
        ("KERNEL", s.kernel.clone()),
        ("UPTIME", s.uptime.clone()),
        ("CPU", s.cpu_model.clone()),
        ("GPU", s.gpu_note.clone()),
    ];
    for (i, (k, v)) in hw_lines.iter().enumerate() {
        let y = 210.0 + i as f32 * 60.0;
        texts.push(TextRun {
            role: "status_hw_k",
            text: (*k).into(),
            x: card_x + 22.0,
            y,
            max_width: 110.0,
            h: 34.0,
            px: 20.0,
            color: SUBTLE_CYAN,
            selected: false,
        });
        texts.push(TextRun {
            role: "status_hw_v",
            text: v.clone(),
            x: card_x + 138.0,
            y,
            max_width: card_w - 158.0,
            h: 34.0,
            px: 21.0,
            color: WHITE_BAR,
            selected: false,
        });
    }

    // Interactive ACPI power profile card at bottom right of Status panel.
    shapes.push(rect("status:pwr_bar".into(), card_x, 560.0, card_w, 72.0, WHITE_BAR));
    shapes.push(rect("status:pwr_accent".into(), card_x, 560.0, 8.0, 72.0, RED_ACCENT));
    let prof_str = match &s.power {
        Ok(p) => p.profile.clone().unwrap_or_else(|| "unavailable".into()),
        Err(_) => "unavailable".into(),
    };
    texts.push(TextRun {
        role: "status_pwr_label",
        text: format!("Power Profile: {prof_str}"),
        x: card_x + 24.0,
        y: 572.0,
        max_width: card_w - 40.0,
        h: 30.0,
        px: 24.0,
        color: DARK_TEXT,
        selected: true,
    });
    texts.push(TextRun {
        role: "status_pwr_hint",
        text: "Left / Right / Enter to cycle ACPI profile".into(),
        x: card_x + 24.0,
        y: 602.0,
        max_width: card_w - 40.0,
        h: 24.0,
        px: 17.0,
        color: RED_ACCENT,
        selected: false,
    });
}

fn month_name(month: u8) -> &'static str {
    match month {
        1 => "JANUARY",
        2 => "FEBRUARY",
        3 => "MARCH",
        4 => "APRIL",
        5 => "MAY",
        6 => "JUNE",
        7 => "JULY",
        8 => "AUGUST",
        9 => "SEPTEMBER",
        10 => "OCTOBER",
        11 => "NOVEMBER",
        _ => "DECEMBER",
    }
}

fn emit_calendar_panel(
    state: &CampState,
    cal: &CalendarSnapshot,
    shapes: &mut Vec<SceneItem>,
    texts: &mut Vec<TextRun>,
) {
    let sel_date = CalendarDate {
        year: state.cal_view_year,
        month: state.cal_view_month,
        day: state.cal_selected_day,
    };
    let moon = moon_phase_for(sel_date);

    // Top month header + Dark Hour Moon countdown pill.
    texts.push(TextRun {
        role: "cal_header",
        text: format!("{}  {}", month_name(state.cal_view_month), state.cal_view_year),
        x: layout::CAL_X,
        y: 162.0,
        max_width: 420.0,
        h: 36.0,
        px: 28.0,
        color: WHITE_BAR,
        selected: false,
    });
    let full = moon.days_to_full_moon == 0;
    shapes.push(rect(
        "cal:moon_pill".into(),
        1428.0,
        162.0,
        384.0,
        38.0,
        if full { RED_ACCENT } else { [24, 48, 110, 230] },
    ));
    let moon_pill_text = if full {
        "FULL MOON  ·  DARK HOUR".into()
    } else {
        format!("{} · Next Full Moon: {}d", moon.name, moon.days_to_full_moon)
    };
    texts.push(TextRun {
        role: "cal_moon_pill",
        text: moon_pill_text,
        x: 1442.0,
        y: 167.0,
        max_width: 356.0,
        h: 28.0,
        px: 19.0,
        color: WHITE_BAR,
        selected: false,
    });

    const DAYS_HEADER: [&str; 7] = ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"];
    for (col, label) in DAYS_HEADER.iter().enumerate() {
        let cx = layout::CAL_X + col as f32 * layout::CAL_CELL_W;
        texts.push(TextRun {
            role: "cal_dow",
            text: (*label).into(),
            x: cx + 10.0,
            y: 202.0,
            max_width: layout::CAL_CELL_W - 12.0,
            h: 24.0,
            px: 18.0,
            color: if col == 6 { WARN_AMBER } else { SUBTLE_CYAN },
            selected: false,
        });
    }

    let first_dow = weekday_mon0(CalendarDate {
        year: state.cal_view_year,
        month: state.cal_view_month,
        day: 1,
    }) as usize;
    let total_days = days_in_month(state.cal_view_year, state.cal_view_month);
    for day in 1..=total_days {
        let slot = first_dow + (day as usize - 1);
        let col = slot % 7;
        let row = slot / 7;
        if row >= 6 {
            continue;
        }
        let x = layout::CAL_X + col as f32 * layout::CAL_CELL_W;
        let y = layout::CAL_Y + row as f32 * layout::CAL_CELL_H;
        let w = layout::CAL_CELL_W - layout::CAL_GAP;
        let h = layout::CAL_CELL_H - layout::CAL_GAP;
        let is_sel = day == state.cal_selected_day;
        let is_today = state.cal_view_year == cal.today.year
            && state.cal_view_month == cal.today.month
            && day == cal.today.day;
        let ymd = format!(
            "{:04}-{:02}-{:02}",
            state.cal_view_year, state.cal_view_month, day
        );
        let has_note = cal.notes.iter().any(|n| n.date == ymd);

        shapes.push(rect(
            format!("cal:cell_{day}"),
            x,
            y,
            w,
            h,
            if is_sel { WHITE_BAR } else { NAVY_ROW },
        ));
        if is_sel {
            shapes.push(rect(format!("cal:sel_{day}"), x, y, w, 5.0, RED_ACCENT));
        } else if is_today {
            shapes.push(rect(format!("cal:today_{day}"), x, y, w, 4.0, CYAN));
        }
        if has_note {
            shapes.push(rect(
                format!("cal:note_{day}"),
                x + w - 16.0,
                y + h - 16.0,
                8.0,
                8.0,
                RED_ACCENT,
            ));
        }
        texts.push(TextRun {
            role: "cal_day",
            text: format!("{day}"),
            x: x + 12.0,
            y: y + 16.0,
            max_width: w - 24.0,
            h: 36.0,
            px: 26.0,
            color: if is_sel {
                DARK_TEXT
            } else if is_today {
                CYAN
            } else {
                WHITE_BAR
            },
            selected: is_sel,
        });
    }

    // Right-hand Agenda + Moon summary card.
    let ax = 1428.0;
    let ay = layout::CAL_Y;
    let aw = 384.0;
    let ah = 442.0;
    shapes.push(rect("cal:agenda_bg".into(), ax, ay, aw, ah, NAVY_CARD));
    shapes.push(rect("cal:agenda_rule".into(), ax, ay, aw, 4.0, RED_ACCENT));

    texts.push(TextRun {
        role: "cal_agenda_date",
        text: format!("Selected: {}", sel_date.ymd_string()),
        x: ax + 20.0,
        y: ay + 18.0,
        max_width: aw - 40.0,
        h: 34.0,
        px: 24.0,
        color: CYAN,
        selected: false,
    });
    texts.push(TextRun {
        role: "cal_agenda_moon",
        text: format!(
            "{} · {}% illuminated (age {:.1}d)",
            moon.name, moon.illumination_pct, moon.age_days
        ),
        x: ax + 20.0,
        y: ay + 58.0,
        max_width: aw - 40.0,
        h: 28.0,
        px: 19.0,
        color: SUBTLE_CYAN,
        selected: false,
    });

    let sel_ymd = sel_date.ymd_string();
    let day_notes: Vec<_> = cal.notes.iter().filter(|n| n.date == sel_ymd).collect();
    if day_notes.is_empty() {
        texts.push(TextRun {
            role: "cal_agenda_empty",
            text: "No scheduled events for this date".into(),
            x: ax + 20.0,
            y: ay + 120.0,
            max_width: aw - 40.0,
            h: 32.0,
            px: 20.0,
            color: MUTED_TEXT,
            selected: false,
        });
    } else {
        for (i, n) in day_notes.iter().take(6).enumerate() {
            let ny = ay + 114.0 + i as f32 * 50.0;
            shapes.push(rect(
                format!("cal:agenda_row_{i}"),
                ax + 16.0,
                ny,
                aw - 32.0,
                40.0,
                [26, 46, 102, 220],
            ));
            texts.push(TextRun {
                role: "cal_agenda_item",
                text: format!("[{}] {}", n.category, n.title),
                x: ax + 26.0,
                y: ny + 7.0,
                max_width: aw - 52.0,
                h: 26.0,
                px: 19.0,
                color: WHITE_BAR,
                selected: false,
            });
        }
    }
}

/// Builds complete geometry + text runs for any of the 7 M10 Camp sub-screens.
pub fn camp_scene(state: &CampState, plg: &Plg) -> Result<CampScene, SceneError> {
    let mut shapes = Vec::new();
    let mut texts = Vec::new();

    // Optional watermark emblem for STATUS behind panel.
    if state.kind == CampScreenKind::Status {
        push_plg(
            plg,
            "Status_STATUS",
            [1650.0, 320.0],
            [0.22, 0.22],
            [106, 248, 253, 38],
            &mut shapes,
        )?;
    }

    // Tab strip.
    let tabs = state.tabs();
    if tabs.len() > 1 {
        for (i, label) in tabs.iter().enumerate() {
            let is_sel = i == state.tab;
            let x = layout::TAB_X + i as f32 * (layout::TAB_W + layout::TAB_GAP);
            shapes.push(rect(
                format!("camp:tab_{i}"),
                x,
                layout::TAB_Y,
                layout::TAB_W,
                layout::TAB_H,
                if is_sel { WHITE_BAR } else { TAB_INACTIVE },
            ));
            if is_sel {
                shapes.push(rect(
                    format!("camp:tab_stripe_{i}"),
                    x,
                    layout::TAB_Y,
                    layout::TAB_W,
                    5.0,
                    RED_ACCENT,
                ));
            }
            texts.push(TextRun {
                role: "camp_tab",
                text: (*label).into(),
                x: x + 18.0,
                y: layout::TAB_Y + 9.0,
                max_width: layout::TAB_W - 36.0,
                h: 34.0,
                px: 24.0,
                color: if is_sel { DARK_TEXT } else { CYAN },
                selected: is_sel,
            });
        }
    }

    // Main panel frame.
    shapes.push(rect(
        "camp:panel_bg".into(),
        layout::PANEL_X,
        layout::PANEL_Y,
        layout::PANEL_W,
        layout::PANEL_H,
        NAVY_PANEL,
    ));
    shapes.push(rect(
        "camp:panel_rule".into(),
        layout::PANEL_X,
        layout::PANEL_Y,
        layout::PANEL_W,
        4.0,
        CYAN,
    ));

    match &state.snapshot {
        CampSnapshot::Status(st) => emit_status_panel(st, &mut shapes, &mut texts),
        CampSnapshot::Calendar(cal) => emit_calendar_panel(state, cal, &mut shapes, &mut texts),
        _ => emit_list_panel(state, &mut shapes, &mut texts),
    }

    // P3R WhiteBoard footer bar + screen's authentic PLG_UI_Camp title polygon.
    push_plg(
        plg,
        "WhiteBoard",
        [0.0, 880.0],
        [1.0, 1.0],
        WHITE_FOOTER,
        &mut shapes,
    )?;

    match state.kind {
        CampScreenKind::Item => {
            push_plg(plg, "Item", [245.0, 966.0], [0.62, 0.62], DARK_TEXT, &mut shapes)?;
        }
        CampScreenKind::Equip => {
            push_plg(plg, "Equip", [255.0, 966.0], [0.36, 0.36], DARK_TEXT, &mut shapes)?;
        }
        CampScreenKind::Persona => {
            push_plg(
                plg,
                "PersonaList_PERSONA",
                [240.0, 1005.0],
                [0.64, 0.64],
                DARK_TEXT,
                &mut shapes,
            )?;
        }
        CampScreenKind::Status => {
            texts.push(TextRun {
                role: "camp_title_text",
                text: "STATUS".into(),
                x: 84.0,
                y: 924.0,
                max_width: 460.0,
                h: 82.0,
                px: 64.0,
                color: DARK_TEXT,
                selected: true,
            });
        }
        CampScreenKind::Quest => {
            push_plg(plg, "QUEST", [245.0, 966.0], [0.56, 0.56], DARK_TEXT, &mut shapes)?;
        }
        CampScreenKind::Commu => {
            push_plg(plg, "COMMU", [280.0, 966.0], [0.46, 0.46], DARK_TEXT, &mut shapes)?;
        }
        CampScreenKind::Calendar => {
            let poly_name = format!("CALENDAR{}", state.cal_view_month.clamp(1, 12));
            push_plg(plg, &poly_name, [185.0, 966.0], [0.38, 0.38], DARK_TEXT, &mut shapes)?;
        }
    }

    texts.push(TextRun {
        role: "camp_subtitle",
        text: state.kind.subtitle().into(),
        x: 640.0,
        y: 912.0,
        max_width: 1200.0,
        h: 34.0,
        px: 26.0,
        color: DARK_TEXT,
        selected: false,
    });

    let help = match state.kind {
        CampScreenKind::Status => "Left/Right/Enter: Cycle Power Profile   r/F5: Refresh   Esc/q: Back",
        CampScreenKind::Calendar => "Arrows/hjkl: Day   Tab/PgUp/PgDn: Month   Home: Today   Esc/q: Back",
        CampScreenKind::Equip => "j/k: Row   Tab: Category   Left/Right: Adjust   Enter: Apply   r: Refresh   Esc: Back",
        _ => "j/k: Move   Tab: Switch Tab   1-9: Slot   Enter: Action   r/F5: Refresh   Esc/q: Back",
    };
    texts.push(TextRun {
        role: "camp_keyhelp",
        text: help.into(),
        x: 640.0,
        y: 954.0,
        max_width: 1200.0,
        h: 30.0,
        px: 21.0,
        color: RED_ACCENT,
        selected: false,
    });

    Ok(CampScene { shapes, texts })
}
