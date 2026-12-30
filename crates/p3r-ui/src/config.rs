//! The Config screen (`Audio`, `Display`, `Network`, `Power`, `Input`, `Away`) and read-only `Shortcuts` view.
//!
//! The board, the title and `INFO_POS` are the game's; the list is measured on footage frame 7950: rows 78 apart from y = 201,
//! names ending at x = 570, the white bar from the left edge to x = 687. An open group takes the place of the list and gives the
//! screen its own title, as Sound Settings does in the game. The Shortcuts page follows the game's Tutorial list.

use crate::art::*;
use crate::root::SceneError;
use p3r_actions::prefs::{Prefs, MINUTES};
use p3r_actions::settings::{MotionMode, SettingsSnapshot};
use p3r_data::{Plg, UiLayout};

/// A little calmer than `CYAN`: values and rows that are only read.
const VALUE: Rgba = [117, 205, 247, 255];
const ERROR: Rgba = [255, 150, 165, 255];
const BOARD: Rgba = [17, 26, 66, 238];
const NOT_AVAILABLE: &str = "Not available";

pub mod layout {
    use super::{ConfigGroup, ConfigState};
    pub const ROW_Y: f32 = 201.0;
    pub const ROW_STEP: f32 = 78.0;
    pub const ROW_H: f32 = 72.0;
    /// Rows between the top of the list and the white floor.
    pub const ROWS: usize = 8;

    pub fn row_rect(i: usize, open: bool) -> [f32; 4] {
        [0.0, ROW_Y + ROW_STEP * i as f32, if open { 1190.0 } else { 687.0 }, ROW_H]
    }

    /// Where a click sets the value. `None` for rows without a track.
    pub fn track_rect(state: &ConfigState, i: usize) -> Option<[f32; 4]> {
        let has = match state.selected_group() {
            ConfigGroup::Audio | ConfigGroup::Display => i == 0,
            ConfigGroup::Input => i <= 1,
            _ => false,
        };
        has.then_some([640.0, ROW_Y + ROW_STEP * i as f32 + 28.0, 360.0, 16.0])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConfigGroup {
    Audio,
    Display,
    Network,
    Power,
    Input,
    Away,
}

impl ConfigGroup {
    pub const ALL: [ConfigGroup; 6] = [
        ConfigGroup::Audio,
        ConfigGroup::Display,
        ConfigGroup::Network,
        ConfigGroup::Power,
        ConfigGroup::Input,
        ConfigGroup::Away,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ConfigGroup::Audio => "Audio",
            ConfigGroup::Display => "Display",
            ConfigGroup::Network => "Network",
            ConfigGroup::Power => "Power",
            ConfigGroup::Input => "Input",
            ConfigGroup::Away => "Away",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            ConfigGroup::Audio => "How loud this computer is",
            ConfigGroup::Display => "Brightness, motion of the menu, connected screens",
            ConfigGroup::Network => "Wi-Fi and what you are connected to",
            ConfigGroup::Power => "Speed against battery life",
            ConfigGroup::Input => "Touchpad, mouse and keyboard",
            ConfigGroup::Away => "What the computer does while nobody is there",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ConfigEvent {
    Up,
    Down,
    Left,
    Right,
    SelectGroup(usize),
    /// A row of the open group.
    SelectRow(usize),
    /// A row of the open group and how far along its track (0 to 1).
    SetLevel(usize, f32),
    Confirm,
    Back,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigCommand {
    SetVolume(u8),
    ToggleMute,
    SetBrightness(u8),
    SetMotionMode(MotionMode),
    SetWifi(bool),
    OpenNetworkSettings,
    SetPowerProfile(String),
    /// All of them, one changed.
    SetPrefs(Prefs),
    Refresh,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigOutcome {
    None,
    Back,
    Run(ConfigCommand),
}

#[derive(Debug, Clone)]
pub struct ConfigState {
    selected: usize,
    in_detail: bool,
    row: usize,
    motion_mode: MotionMode,
    prefs: Prefs,
    snapshot: SettingsSnapshot,
}

impl ConfigState {
    pub fn new(snapshot: SettingsSnapshot) -> Self {
        Self {
            selected: 0,
            in_detail: false,
            row: 0,
            motion_mode: MotionMode::Balanced,
            prefs: Prefs::default(),
            snapshot,
        }
    }

    pub fn open_group(snapshot: SettingsSnapshot, group: ConfigGroup) -> Self {
        let selected = ConfigGroup::ALL
            .iter()
            .position(|g| *g == group)
            .unwrap_or(0);
        Self {
            selected,
            in_detail: false,
            row: 0,
            motion_mode: MotionMode::Balanced,
            prefs: Prefs::default(),
            snapshot,
        }
    }

    pub fn motion_mode(&self) -> MotionMode {
        self.motion_mode
    }

    pub fn set_motion_mode(&mut self, mode: MotionMode) {
        self.motion_mode = mode;
    }

    pub fn prefs(&self) -> Prefs {
        self.prefs
    }

    pub fn set_prefs(&mut self, prefs: Prefs) {
        self.prefs = prefs;
    }

    pub fn update_snapshot(&mut self, snapshot: SettingsSnapshot) {
        self.snapshot = snapshot;
    }

    pub fn selected_group(&self) -> ConfigGroup {
        ConfigGroup::ALL[self.selected]
    }

    pub fn in_detail(&self) -> bool {
        self.in_detail
    }

    pub fn snapshot(&self) -> &SettingsSnapshot {
        &self.snapshot
    }

    pub fn apply(&mut self, e: ConfigEvent) -> ConfigOutcome {
        if !self.in_detail {
            let n = ConfigGroup::ALL.len();
            return match e {
                ConfigEvent::Up => {
                    self.selected = (self.selected + n - 1) % n;
                    ConfigOutcome::None
                }
                ConfigEvent::Down => {
                    self.selected = (self.selected + 1) % n;
                    ConfigOutcome::None
                }
                ConfigEvent::SelectGroup(idx) => {
                    if idx < n {
                        self.selected = idx;
                    }
                    ConfigOutcome::None
                }
                ConfigEvent::Confirm | ConfigEvent::Right => {
                    self.in_detail = true;
                    ConfigOutcome::None
                }
                ConfigEvent::Back => ConfigOutcome::Back,
                ConfigEvent::Left | ConfigEvent::SelectRow(_) | ConfigEvent::SetLevel(..) => ConfigOutcome::None,
            };
        }

        if let ConfigEvent::SelectGroup(idx) = e {
            if idx < ConfigGroup::ALL.len() {
                self.selected = idx;
                self.in_detail = false;
                self.row = 0;
            }
            return ConfigOutcome::None;
        }

        if e == ConfigEvent::Back {
            self.in_detail = false;
            self.row = 0;
            return ConfigOutcome::None;
        }

        let n = self.editable_rows();
        match e {
            ConfigEvent::Down if n > 1 => {
                self.row = (self.row + 1) % n;
                return ConfigOutcome::None;
            }
            ConfigEvent::Up if n > 1 => {
                self.row = (self.row + n - 1) % n;
                return ConfigOutcome::None;
            }
            ConfigEvent::SelectRow(i) => {
                if i < n {
                    self.row = i;
                }
                return ConfigOutcome::None;
            }
            ConfigEvent::SetLevel(i, at) => {
                if layout::track_rect(self, i).is_none() {
                    return ConfigOutcome::None;
                }
                self.row = i;
                let at = at.clamp(0.0, 1.0);
                let to = |max: f32| ((at * max / 5.0).round() * 5.0) as u8;
                return match (self.selected_group(), &self.snapshot) {
                    (ConfigGroup::Audio, SettingsSnapshot { audio: Ok(_), .. }) => ConfigOutcome::Run(ConfigCommand::SetVolume(to(VOLUME_MAX))),
                    (ConfigGroup::Display, SettingsSnapshot { display: Ok(d), .. }) if d.brightness_pct.is_some() => {
                        ConfigOutcome::Run(ConfigCommand::SetBrightness(to(100.0).max(1)))
                    }
                    (ConfigGroup::Input, _) => {
                        let speed = (at * 20.0).round() as i32 * 10 - 100;
                        ConfigOutcome::Run(ConfigCommand::SetPrefs(if i == 0 { Prefs { pad_speed: speed, ..self.prefs } } else { Prefs { mouse_speed: speed, ..self.prefs } }))
                    }
                    _ => ConfigOutcome::None,
                };
            }
            _ => {}
        }

        match self.selected_group() {
            ConfigGroup::Audio => self.apply_audio(e),
            ConfigGroup::Display => self.apply_display(e),
            ConfigGroup::Network => self.apply_network(e),
            ConfigGroup::Power => self.apply_power(e),
            ConfigGroup::Input | ConfigGroup::Away => self.apply_prefs(e),
        }
    }

    /// Rows of the open group that can be chosen; the others are only read.
    pub fn editable_rows(&self) -> usize {
        match self.selected_group() {
            ConfigGroup::Audio | ConfigGroup::Display | ConfigGroup::Network => 2,
            ConfigGroup::Power => 1,
            ConfigGroup::Input => 7,
            ConfigGroup::Away => 2,
        }
    }

    pub fn setting_row(&self) -> usize {
        self.row
    }

    fn apply_audio(&self, e: ConfigEvent) -> ConfigOutcome {
        if self.row == 1 && self.snapshot.audio.is_ok() && matches!(e, ConfigEvent::Left | ConfigEvent::Right) {
            return ConfigOutcome::Run(ConfigCommand::ToggleMute);
        }
        match (&self.snapshot.audio, e) {
            (Ok(audio), ConfigEvent::Left) => {
                let next = audio.volume_pct.saturating_sub(5).min(150);
                ConfigOutcome::Run(ConfigCommand::SetVolume(next))
            }
            (Ok(audio), ConfigEvent::Right) => {
                let next = audio.volume_pct.saturating_add(5).min(150);
                ConfigOutcome::Run(ConfigCommand::SetVolume(next))
            }
            (Ok(_), ConfigEvent::Confirm) => ConfigOutcome::Run(ConfigCommand::ToggleMute),
            (Err(_), ConfigEvent::Confirm) => ConfigOutcome::Run(ConfigCommand::Refresh),
            _ => ConfigOutcome::None,
        }
    }

    fn apply_display(&self, e: ConfigEvent) -> ConfigOutcome {
        if self.row == 1 {
            return match e {
                ConfigEvent::Left => {
                    let prev = self.motion_mode.next().next();
                    ConfigOutcome::Run(ConfigCommand::SetMotionMode(prev))
                }
                ConfigEvent::Right | ConfigEvent::Confirm => {
                    ConfigOutcome::Run(ConfigCommand::SetMotionMode(self.motion_mode.next()))
                }
                _ => ConfigOutcome::None,
            };
        }
        match (&self.snapshot.display, e) {
            (Ok(display), ConfigEvent::Left) => match display.brightness_pct {
                Some(b) => ConfigOutcome::Run(ConfigCommand::SetBrightness(
                    b.saturating_sub(5).clamp(1, 100),
                )),
                None => ConfigOutcome::None,
            },
            (Ok(display), ConfigEvent::Right) => match display.brightness_pct {
                Some(b) => ConfigOutcome::Run(ConfigCommand::SetBrightness(
                    b.saturating_add(5).clamp(1, 100),
                )),
                None => ConfigOutcome::None,
            },
            (_, ConfigEvent::Confirm) => ConfigOutcome::Run(ConfigCommand::Refresh),
            _ => ConfigOutcome::None,
        }
    }

    fn apply_prefs(&self, e: ConfigEvent) -> ConfigOutcome {
        let step = match e {
            ConfigEvent::Left => -1,
            ConfigEvent::Right => 1,
            ConfigEvent::Confirm => 0,
            _ => return ConfigOutcome::None,
        };
        let (mut p, normal) = (self.prefs, Prefs::default());
        // Enter takes a speed back to normal, turns a switch over, and goes on to the next number of minutes.
        let range = |v: &mut i32, by: i32, low: i32, high: i32, normal: i32| *v = if step == 0 { normal } else { (*v + step * by).clamp(low, high) };
        let minutes = |v: &mut i32| {
            let n = MINUTES.len();
            let at = MINUTES.iter().rposition(|m| m <= v).unwrap_or(0);
            *v = MINUTES[(at + if step < 0 { n - 1 } else { 1 }) % n];
        };
        match (self.selected_group(), self.row) {
            (ConfigGroup::Input, 0) => range(&mut p.pad_speed, 10, -100, 100, normal.pad_speed),
            (ConfigGroup::Input, 2) => p.tap = !p.tap,
            (ConfigGroup::Input, 3) => p.natural_scroll = !p.natural_scroll,
            (ConfigGroup::Input, 4) => p.rest_while_typing = !p.rest_while_typing,
            (ConfigGroup::Input, 1) => range(&mut p.mouse_speed, 10, -100, 100, normal.mouse_speed),
            (ConfigGroup::Input, 5) => range(&mut p.repeat_rate, 5, 5, 80, normal.repeat_rate),
            (ConfigGroup::Input, _) => range(&mut p.repeat_delay, 50, 100, 1000, normal.repeat_delay),
            (_, 0) => minutes(&mut p.screens_off),
            _ => minutes(&mut p.lock),
        }
        ConfigOutcome::Run(ConfigCommand::SetPrefs(p))
    }

    fn apply_network(&self, e: ConfigEvent) -> ConfigOutcome {
        if self.row == 1 {
            return if e == ConfigEvent::Confirm { ConfigOutcome::Run(ConfigCommand::OpenNetworkSettings) } else { ConfigOutcome::None };
        }
        match e {
            ConfigEvent::Confirm | ConfigEvent::Left | ConfigEvent::Right => {
                match &self.snapshot.network {
                    Ok(net) => match net.wifi_enabled {
                        Some(current) => ConfigOutcome::Run(ConfigCommand::SetWifi(!current)),
                        None => ConfigOutcome::Run(ConfigCommand::Refresh),
                    },
                    Err(_) => ConfigOutcome::Run(ConfigCommand::Refresh),
                }
            }
            _ => ConfigOutcome::None,
        }
    }

    fn apply_power(&self, e: ConfigEvent) -> ConfigOutcome {
        match (&self.snapshot.power, e) {
            (Ok(power), ConfigEvent::Left | ConfigEvent::Right) => {
                let len = power.choices.len();
                if len == 0 {
                    return ConfigOutcome::None;
                }
                let cur_idx = power
                    .profile
                    .as_deref()
                    .and_then(|cur| power.choices.iter().position(|c| c == cur));
                let next_idx = match (cur_idx, e) {
                    (Some(i), ConfigEvent::Right) => (i + 1) % len,
                    (Some(i), ConfigEvent::Left) => (i + len - 1) % len,
                    (None, ConfigEvent::Right) => 0,
                    (None, ConfigEvent::Left) => len - 1,
                    _ => unreachable!(),
                };
                ConfigOutcome::Run(ConfigCommand::SetPowerProfile(
                    power.choices[next_idx].clone(),
                ))
            }
            (_, ConfigEvent::Confirm) => ConfigOutcome::Run(ConfigCommand::Refresh),
            _ => ConfigOutcome::None,
        }
    }
}

pub struct ConfigData {
    pub plg: Plg,
    pub layout: UiLayout,
}

const VOLUME_MAX: f32 = 150.0;

/// One line of an open group.
struct Setting {
    label: String,
    value: String,
    /// How full the track is.
    level: Option<f32>,
    /// What the line under the title says while the row is chosen.
    info: &'static str,
}

fn setting(label: impl Into<String>, value: impl Into<String>, level: Option<f32>, info: &'static str) -> Setting {
    Setting { label: label.into(), value: value.into(), level, info }
}

/// "Balanced (Adaptive ...)" without what is in brackets.
fn short(mode: MotionMode) -> &'static str {
    mode.label().split(" (").next().unwrap_or_default()
}

fn percent(v: Option<u8>) -> String {
    v.map_or(NOT_AVAILABLE.into(), |v| format!("{v} %"))
}

fn on_off(v: Option<bool>) -> &'static str {
    match v {
        Some(true) => "On",
        Some(false) => "Off",
        None => NOT_AVAILABLE,
    }
}

/// "low-power" as "Low power".
fn spoken(s: &str) -> String {
    let s = s.replace('-', " ");
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn minutes(m: i32) -> String {
    match m {
        0 => "Never".into(),
        1 => "1 minute".into(),
        60 => "1 hour".into(),
        m => format!("{m} minutes"),
    }
}

/// The rows of a group, those that can be changed first, and why it could not be read.
fn settings(state: &ConfigState) -> (Vec<Setting>, Option<&str>) {
    let s = state.snapshot();
    let motion = || setting("Motion", short(state.motion_mode()), None, "How much the menu moves while nothing happens");
    let more = || setting("More", "Open", None, "Hidden networks, school and work accounts, DNS, VPN: in a window of its own");
    match state.selected_group() {
        ConfigGroup::Audio => match &s.audio {
            Ok(a) => (
                vec![
                    setting("Volume", percent(Some(a.volume_pct)), Some(a.volume_pct as f32 / VOLUME_MAX), "Louder than 100 % can distort"),
                    setting("Sound", on_off(Some(!a.muted)), None, "Off keeps the volume for later"),
                    setting("Output", &a.sink_name, None, ""),
                ],
                None,
            ),
            Err(e) => (vec![], Some(e)),
        },
        ConfigGroup::Display => match &s.display {
            Ok(d) => {
                let mut v = vec![setting("Brightness", percent(d.brightness_pct), d.brightness_pct.map(|b| b as f32 / 100.0), if d.screens.len() > 1 { "Of all screens, by the same share" } else { "Of the built-in screen" }), motion()];
                v.extend(d.outputs.iter().take(layout::ROWS - 2).enumerate().map(|(i, o)| setting(if i == 0 { "Connected" } else { "" }, o, None, "")));
                (v, None)
            }
            Err(e) => (vec![setting("Brightness", NOT_AVAILABLE, None, ""), motion()], Some(e)),
        },
        ConfigGroup::Network => match &s.network {
            Ok(n) => {
                let mut v = vec![setting("Wi-Fi", on_off(n.wifi_enabled), None, "Off cuts every wireless connection"), more()];
                if n.active_connections.is_empty() {
                    v.push(setting("Connected", "Nothing", None, ""));
                }
                v.extend(n.active_connections.iter().take(layout::ROWS - 2).enumerate().map(|(i, c)| setting(if i == 0 { "Connected" } else { "" }, c, None, "")));
                (v, None)
            }
            Err(e) => (vec![setting("Wi-Fi", NOT_AVAILABLE, None, ""), more()], Some(e)),
        },
        ConfigGroup::Power => match &s.power {
            Ok(p) => (
                vec![
                    setting("Profile", p.profile.as_deref().map_or(NOT_AVAILABLE.into(), spoken), None, "Performance is faster, warmer and shorter on battery"),
                    setting("Battery", p.battery_summary.as_deref().unwrap_or("None"), None, ""),
                ],
                None,
            ),
            Err(e) => (vec![], Some(e)),
        },
        ConfigGroup::Input => {
            let p = state.prefs();
            let speed = |v: i32| if v == 0 { "Normal".to_string() } else { format!("{v:+} %") };
            let track = |v: i32| Some((v + 100) as f32 / 200.0);
            let mut v = vec![
                setting("Touchpad speed", speed(p.pad_speed), track(p.pad_speed), "How far the pointer goes for the same stroke"),
                setting("Mouse speed", speed(p.mouse_speed), track(p.mouse_speed), "How far the pointer goes for the same movement"),
                setting("Tap to click", on_off(Some(p.tap)), None, "Off: the touchpad has to be pressed down"),
                setting("Natural scrolling", on_off(Some(p.natural_scroll)), None, "The page follows the fingers, as on a phone"),
                setting("Rest while typing", on_off(Some(p.rest_while_typing)), None, "The touchpad ignores the palm while keys are pressed"),
                setting("Key repeat", format!("{} a second", p.repeat_rate), None, "How fast a held key repeats"),
                setting("Before it repeats", format!("{} ms", p.repeat_delay), None, "How long a key is held until it repeats"),
            ];
            match &s.input {
                Ok(i) => {
                    v.push(setting("Keyboard", format!("{}, input method {}", i.keyboard_layout, i.ime_status), None, ""));
                    (v, None)
                }
                Err(e) => (v, Some(e)),
            }
        }
        ConfigGroup::Away => {
            let p = state.prefs();
            (
                vec![
                    setting("Screens off after", minutes(p.screens_off), None, "Any key or the mouse brings them back; a film keeps them on"),
                    setting("Lock after", minutes(p.lock), None, "Asks for your password when you come back; a film holds it off"),
                ],
                None,
            )
        }
    }
}

/// What a closed group is set to.
fn summary(s: &SettingsSnapshot, p: Prefs, g: ConfigGroup) -> Option<String> {
    match g {
        ConfigGroup::Audio => s.audio.as_ref().ok().map(|a| if a.muted { "Off".into() } else { percent(Some(a.volume_pct)) }),
        ConfigGroup::Display => s.display.as_ref().ok().and_then(|d| d.brightness_pct).map(|b| percent(Some(b))),
        ConfigGroup::Network => s.network.as_ref().ok().map(|n| match n.active_connections.first() {
            // "Home (802-11-wireless: wlan0)"
            Some(c) => c.split(" (").next().unwrap_or(c).to_string(),
            None => "Not connected".into(),
        }),
        ConfigGroup::Power => s.power.as_ref().ok().and_then(|p| p.profile.as_deref()).map(spoken),
        ConfigGroup::Input => s.input.as_ref().ok().map(|i| i.keyboard_layout.clone()),
        ConfigGroup::Away => Some(match (p.screens_off, p.lock) {
            (0, 0) => "Stays on".into(),
            (_, 0) => "Screens off".into(),
            _ => "Locks".into(),
        }),
    }
}

/// The white bar with round ends of the Config list.
fn bar(a: &mut Art, [x, y, w, h]: [f32; 4]) {
    a.shapes.push(pill("focus_edge", [x - 20.0, y - 7.0, w + 24.0, h * 0.8], 10.0, EDGE_RED));
    a.shapes.push(pill("focus", [x - 20.0, y, w + 20.0, h], 10.0, WHITE));
}

fn track(a: &mut Art, [x, y, w, h]: [f32; 4], level: f32, chosen: bool, mark: Option<f32>) {
    let lean = -h * 0.5;
    a.shapes.push(slab("track", [x, y, w, h], lean, if chosen { [178, 186, 205, 255] } else { [50, 66, 128, 255] }));
    a.shapes.push(slab("track_fill", [x, y, w * level.clamp(0.0, 1.0), h], lean, if chosen { [0, 120, 230, 255] } else { CYAN }));
    if let Some(m) = mark {
        a.shapes.push(slab("track_mark", [x + w * m - 1.5, y - 7.0, 3.0, h + 14.0], lean - 7.0, if chosen { BLACK } else { WHITE }));
    }
}

/// The five groups with what each is set to; or, once one is open, its settings.
pub fn config_scene(state: &ConfigState, data: &ConfigData) -> Result<Art, SceneError> {
    let mut a = Art::default();
    for name in ["BlueBoard", "CONFIG"] {
        data.plg.polygon(name).ok_or_else(|| SceneError::MissingPolygon(name.to_string()))?;
    }
    let info = data.layout.row("INFO_POS").ok_or_else(|| SceneError::MissingRow("INFO_POS".into()))?;
    let group = state.selected_group();
    let open = state.in_detail();
    a.under.push(Piece::Plg { name: "BlueBoard", pos: [610.0, 540.0], scale: 1.15, angle: 18.0, tint: BOARD });
    a.under.push(Piece::Plate(slab("floor", [0.0, 846.0, 1920.0, 234.0], 0.0, WHITE)));
    if open {
        let w = Word { text: group.label(), centre: [30.0 + Word::width(group.label()) * 105.0, 957.0], cap: [210.0, 210.0], angle: 0.0 };
        a.under.push(Piece::Shape(w.shape(format!("title:{}", group.label()), TITLE_GREY)));
    } else {
        a.under.push(Piece::Plg { name: "CONFIG", pos: [0.0, 850.0], scale: 1.0, angle: 0.0, tint: TITLE_GREY });
    }

    a.shapes.push(glow("player_glow", [1500.0, 800.0], [250.0, 180.0], [30, 235, 255, 165]));

    let (rows, error) = settings(state);
    let chosen = rows.get(state.setting_row()).filter(|_| open && state.setting_row() < state.editable_rows());
    let line = chosen.map(|r| r.info).filter(|i| !i.is_empty()).unwrap_or(group.description());
    let (x, y) = (294.0 + info.x, 48.0 + info.y);
    a.sprite_at(sprite::INFO, [x - 90.0, y + 5.0], 0.95, CYAN);
    a.text("config_info", line, [x, y, 900.0, 40.0], 29.0, CYAN);

    if !open {
        for (i, g) in ConfigGroup::ALL.iter().enumerate() {
            let r = layout::row_rect(i, false);
            let on = *g == group;
            if on {
                bar(&mut a, r);
            }
            a.text("config_row_right", g.label(), [60.0, r[1], 510.0, r[3]], 35.0, if on { BLACK } else { CYAN });
            a.texts.last_mut().expect("just added").selected = on;
            a.text("config_value", summary(state.snapshot(), state.prefs(), *g).unwrap_or(NOT_AVAILABLE.into()), [730.0, r[1], 330.0, r[3]], 29.0, if on { WHITE } else { VALUE });
        }
        a.guide("Which do you want to change?", &[("Enter", "Open"), ("Esc", "Back")]);
        return Ok(a);
    }

    for (i, s) in rows.iter().enumerate() {
        let r = layout::row_rect(i, true);
        let editable = i < state.editable_rows();
        let on = editable && i == state.setting_row();
        if on {
            bar(&mut a, r);
        }
        let c = if on { BLACK } else if editable { CYAN } else { VALUE };
        a.text("setting", &s.label, [176.0, r[1], 440.0, r[3]], 34.0, c);
        a.texts.last_mut().expect("just added").selected = on;
        match (s.level, layout::track_rect(state, i)) {
            (Some(level), Some(t)) => {
                track(&mut a, t, level, on, match group {
                    ConfigGroup::Audio => Some(100.0 / VOLUME_MAX),
                    ConfigGroup::Input => Some(0.5),
                    _ => None,
                });
                a.text("setting_value_right", &s.value, [1020.0, r[1], 130.0, r[3]], 32.0, c);
            }
            _ if editable => {
                a.text("setting_value_centre", &s.value, [700.0, r[1], 390.0, r[3]], 32.0, c);
                if on && s.value != NOT_AVAILABLE && !(group == ConfigGroup::Network && i == 1) {
                    a.chevrons([670.0, r[1] + 36.0], [1120.0, r[1] + 36.0], 0.42);
                }
            }
            _ => a.text("setting_value", &s.value, [640.0, r[1], 540.0, r[3]], 29.0, c),
        }
    }
    if let Some(e) = error {
        let y = layout::ROW_Y + layout::ROW_STEP * rows.len() as f32 + 16.0;
        for (i, l) in wrap(&format!("{} could not be read: {e}", group.label()), 31.0, 860.0, (((846.0 - y) / 44.0) as usize).clamp(1, 3)).into_iter().enumerate() {
            a.text(if i == 0 { "detail_error" } else { "detail_error_more" }, l, [176.0, y + 44.0 * i as f32, 920.0, 44.0], 31.0, ERROR);
        }
    }
    let arrows = "\u{2190} \u{2192}";
    let (question, keys): (_, &[(&str, &str)]) = match (group, state.setting_row()) {
        _ if error.is_some() && group != ConfigGroup::Input && !(matches!(group, ConfigGroup::Display | ConfigGroup::Network) && state.setting_row() == 1) => ("Try again?", &[("Enter", "Try again"), ("Esc", "Back")]),
        (ConfigGroup::Audio, 0) => ("How loud should it be?", &[(arrows, "Volume"), ("Enter", "Mute"), ("Esc", "Back")]),
        (ConfigGroup::Audio, _) => ("Do you want sound?", &[("Enter", "Switch"), ("Esc", "Back")]),
        (ConfigGroup::Display, 0) => ("How bright should it be?", &[(arrows, "Brightness"), ("Esc", "Back")]),
        (ConfigGroup::Display, _) => ("How much should move?", &[(arrows, "Motion"), ("Esc", "Back")]),
        (ConfigGroup::Network, 1) => ("Is something missing?", &[("Enter", "Open"), ("Esc", "Back")]),
        (ConfigGroup::Network, _) => ("Do you want Wi-Fi?", &[("Enter", "Switch"), ("Esc", "Back")]),
        (ConfigGroup::Power, _) => ("Fast or quiet?", &[(arrows, "Profile"), ("Esc", "Back")]),
        (ConfigGroup::Input, 2..=4) => ("How should it feel?", &[("Enter", "Switch"), ("Esc", "Back")]),
        (ConfigGroup::Input, _) => ("How should it feel?", &[(arrows, "Adjust"), ("Enter", "Normal"), ("Esc", "Back")]),
        (ConfigGroup::Away, _) => ("How long should it wait?", &[(arrows, "Time"), ("Esc", "Back")]),
    };
    a.guide(question, keys);
    Ok(a)
}

/// Every session key here is checked against `session/p3r-niri.kdl` by a test.
pub const SHORTCUT_BINDINGS: [(&str, &str); 14] = [
    ("Super+Space / Super+D", "Camp menu / Search apps, windows, pages"),
    ("Super+S / Super+Shift+V", "Sound, Bluetooth, brightness / Clipboard"),
    ("Super+BackSpace", "Typing: English, Vietnamese, Japanese in turn"),
    ("Super+Alt+Space / Super+Shift+Space", "Typing: straight to Vietnamese / Japanese"),
    ("Super+W / Super+P", "Wi-Fi, WARP, Bluetooth / Screens"),
    ("Super+N / Super+Shift+N", "Messages / Quiet: only count them"),
    ("Super+Tab / Super+O / Super+Enter", "Floors / All windows / Terminal"),
    ("Super+Q / Super+F / Super+V", "Close / Maximize / Float window"),
    ("Super+Left / Super+Shift+Left", "Go to the window beside / Move this one"),
    ("Super+1 / Super+Shift+1", "Go to workspace 1-9 / Take the window there"),
    ("Super+Alt+S / Super+Escape", "Settings / Lock"),
    ("Super+Slash / F1", "This page, from the desktop / In the menu"),
    ("Arrows, Tab, 1-9, letters", "Move in the menu; letters start a search"),
    ("Esc / Right-click", "Back, or straight back to your work"),
];

/// The keys of the session and the menu, drawn as keys. The board and the title that climbs along it are the Tutorial list's.
pub fn shortcuts_scene() -> Art {
    let mut a = Art::default();
    a.under.push(Piece::Shape(poly("board", &[[0.0, 0.0], [1790.0, 0.0], [1140.0, 1080.0], [0.0, 1080.0]], [13, 20, 60, 242])));
    a.under.push(Piece::Shape(poly("wedge", &[[0.0, 0.0], [170.0, 0.0], [0.0, 182.0]], WHITE)));
    let word = "SHORTCUTS";
    let w = Word { text: word, centre: [1545.0, 610.0], cap: [1230.0 / Word::width(word), 215.0], angle: -59.0 };
    a.under.push(Piece::Shape(w.shape(format!("title:{word}"), TITLE_GREY)));
    for (i, (keys, what)) in SHORTCUT_BINDINGS.iter().enumerate() {
        let y = 88.0 + 63.0 * i as f32;
        if i > 0 {
            a.shapes.push(slab("rule", [110.0, y, 1090.0 - 5.0 * i as f32, 1.5], 0.0, [117, 205, 247, 60]));
        }
        let mut x = 110.0;
        for (k, combo) in keys.split(" / ").flat_map(|k| k.split(", ")).enumerate() {
            if k > 0 {
                x += 20.0;
            }
            for (j, key) in combo.split('+').enumerate() {
                if j > 0 {
                    x += 5.0;
                }
                let w = (text_width(key, 23.0) + 24.0).max(42.0);
                a.shapes.push(pill("cap_low", [x, y + 17.0, w, 40.0], 7.0, [92, 112, 176, 255]));
                a.shapes.push(pill("cap", [x, y + 12.0, w, 40.0], 7.0, WHITE));
                a.text("shortcut_key_centre", key, [x, y + 12.0, w, 40.0], 23.0, BLACK);
                x += w;
            }
        }
        a.text("shortcut_action", *what, [690.0, y, 620.0 - 6.0 * i as f32, 66.0], 27.0, CYAN);
    }
    a.guide("Which keys do what?", &[("Esc", "Back")]);
    a
}
