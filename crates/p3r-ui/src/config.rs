//! The Config screen (`Audio`, `Display`, `Network`, `Power`, `Input`) and read-only `Shortcuts` view.
//!
//! Asset-backed & measured values:
//! - `PLG_UI_Camp`: polygons `"BlueBoard"`, `"WhiteBoard"`, and `"CONFIG"`.
//! - `DT_UILayout_CampConfig`: row `"INFO_POS"` (`X = -54.0, Y = 16.0, Scale = 1.0`).
//! - `data/measured/reference-frames.json` (`measured.config.row_bounds`, footage frame `7950` scaled to 1920x1080):
//!   - Selected row bar: `canvasX = [0.0, 685.5]` (`width = 687.0`), `whiteBodyCanvasY = [201.0, 271.5]` (`height = 72.0`),
//!     `redTopStripeCanvasY = [193.5, 196.5]` (`height = 3.0`), vertical step `78.0` px (`cogMean = 78.01 ± 0.11`).
//!   - 5 row `yBounds` / heights: `[219.0, 39.0]`, `[298.5, 37.5]`, `[375.0, 39.0]`, `[453.0, 39.0]`, `[531.0, 39.0]`.
//!   - Sampled colours: white `[255, 255, 255, 255]`, red `[250, 29, 73, 255]`, cyan `[101, 253, 252, 255]`,
//!     blue board `[22, 34, 73, 235]`.
//!
//! Proposals & placeholders (recorded in `data/unknown.json`):
//! - `config.rows_proposal`: the 5 desktop categories (`Audio`, `Display`, `Network`, `Power`, `Input`).
//! - `system.plg_transforms` & `render.chosen_constants.m5`: canvas transforms for `BlueBoard`, `WhiteBoard`, `CONFIG`,
//!   `INFO_POS` anchor `(114.0, 48.0)`, and row label padding/size (`x = 140.0`, `px = 34.0`).
//! - `config.subscreen_layout`: right-hand detail panel (`x = 760.0, y = 140.0, w = 1080.0, h = 680.0`) and `shortcuts_scene`.

use crate::root::{mul, unpack, ColourOrder, SceneError, SceneItem, SceneVertex};
use crate::skill::{rect, TextRun};
use p3r_actions::settings::{MotionMode, SettingsSnapshot};
use p3r_data::{Plg, UiLayout};

const WHITE_BAR: [u8; 4] = [255, 255, 255, 255];
const RED_STRIPE: [u8; 4] = [250, 29, 73, 255];
const CYAN_TEXT: [u8; 4] = [101, 253, 252, 255];
const DARK_TEXT: [u8; 4] = [15, 22, 42, 255];
const BLUE_BOARD: [u8; 4] = [22, 34, 73, 235];
const SUBTLE_CYAN: [u8; 4] = [168, 224, 255, 255];
const ERROR_BG: [u8; 4] = [110, 20, 42, 230];
const ERROR_FG: [u8; 4] = [255, 214, 122, 255];

/// Measured `(y, height)` for the 5 rows in `measured.config.row_bounds` (frame `7950` scaled to 1920x1080).
pub const MEASURED_ROWS: [(f32, f32); 5] = [
    (219.0, 39.0),
    (298.5, 37.5),
    (375.0, 39.0),
    (453.0, 39.0),
    (531.0, 39.0),
];
pub const ROW_STEP_Y: f32 = 78.0;
pub const SEL_BAR_X: f32 = 0.0;
pub const SEL_BAR_W: f32 = 687.0;
const SEL_STRIPE_Y0: f32 = 193.5;
const SEL_STRIPE_H: f32 = 3.0;
const SEL_BODY_Y0: f32 = 201.0;
const SEL_BODY_H: f32 = 72.0;

struct PlgPlacement {
    name: &'static str,
    origin: [f32; 2],
    scale: [f32; 2],
    tint: [u8; 4],
}

/// Placeholder transforms for `PLG_UI_Camp` Config polygons (`system.plg_transforms`, `render.chosen_constants.m5`).
const PLG_PLACEMENTS: [PlgPlacement; 3] = [
    PlgPlacement { name: "BlueBoard", origin: [400.0, 690.0], scale: [0.44, 0.31], tint: BLUE_BOARD },
    PlgPlacement { name: "WhiteBoard", origin: [0.0, 880.0], scale: [1.0, 1.0], tint: [255, 255, 255, 245] },
    PlgPlacement { name: "CONFIG", origin: [28.0, 868.0], scale: [0.92, 0.92], tint: [22, 34, 73, 255] },
];

/// Placeholder anchor for `DT_UILayout_CampConfig::INFO_POS` (`render.chosen_constants.m5`).
const INFO_ANCHOR: [f32; 2] = [114.0, 48.0];

/// Right-hand subscreen panel constants (`config.subscreen_layout`).
const PANEL_X: f32 = 760.0;
const PANEL_Y: f32 = 140.0;
const PANEL_W: f32 = 1080.0;
const PANEL_H: f32 = 680.0;
const PANEL_PAD_X: f32 = 44.0;
const CONTENT_X: f32 = PANEL_X + PANEL_PAD_X;
const CONTENT_W: f32 = PANEL_W - PANEL_PAD_X * 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConfigGroup {
    Audio,
    Display,
    Network,
    Power,
    Input,
}

impl ConfigGroup {
    pub const ALL: [ConfigGroup; 5] = [
        ConfigGroup::Audio,
        ConfigGroup::Display,
        ConfigGroup::Network,
        ConfigGroup::Power,
        ConfigGroup::Input,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ConfigGroup::Audio => "Audio",
            ConfigGroup::Display => "Display",
            ConfigGroup::Network => "Network",
            ConfigGroup::Power => "Power",
            ConfigGroup::Input => "Input",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            ConfigGroup::Audio => "Adjust volume and mute state for the default audio sink",
            ConfigGroup::Display => "Adjust screen brightness and inspect active outputs",
            ConfigGroup::Network => "Toggle Wi-Fi radio and inspect active connections",
            ConfigGroup::Power => "Switch ACPI platform power profile and inspect battery",
            ConfigGroup::Input => "Inspect fcitx5 input method status and keyboard layout",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigEvent {
    Up,
    Down,
    Left,
    Right,
    SelectGroup(usize),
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
    SetPowerProfile(String),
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
    display_row: usize,
    motion_mode: MotionMode,
    snapshot: SettingsSnapshot,
}

impl ConfigState {
    pub fn new(snapshot: SettingsSnapshot) -> Self {
        Self {
            selected: 0,
            in_detail: false,
            display_row: 0,
            motion_mode: MotionMode::Balanced,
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
            display_row: 0,
            motion_mode: MotionMode::Balanced,
            snapshot,
        }
    }

    pub fn motion_mode(&self) -> MotionMode {
        self.motion_mode
    }

    pub fn set_motion_mode(&mut self, mode: MotionMode) {
        self.motion_mode = mode;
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
                ConfigEvent::Left => ConfigOutcome::None,
            };
        }

        if let ConfigEvent::SelectGroup(idx) = e {
            if idx < ConfigGroup::ALL.len() {
                self.selected = idx;
                self.in_detail = false;
                self.display_row = 0;
            }
            return ConfigOutcome::None;
        }

        if e == ConfigEvent::Back {
            self.in_detail = false;
            self.display_row = 0;
            return ConfigOutcome::None;
        }

        match self.selected_group() {
            ConfigGroup::Audio => self.apply_audio(e),
            ConfigGroup::Display => self.apply_display(e),
            ConfigGroup::Network => self.apply_network(e),
            ConfigGroup::Power => self.apply_power(e),
            ConfigGroup::Input => match e {
                ConfigEvent::Confirm => ConfigOutcome::Run(ConfigCommand::Refresh),
                _ => ConfigOutcome::None,
            },
        }
    }

    fn apply_audio(&self, e: ConfigEvent) -> ConfigOutcome {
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

    fn apply_display(&mut self, e: ConfigEvent) -> ConfigOutcome {
        match e {
            ConfigEvent::Up | ConfigEvent::Down => {
                self.display_row = (self.display_row + 1) % 2;
                return ConfigOutcome::None;
            }
            _ => {}
        }
        if self.display_row == 1 {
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

    fn apply_network(&self, e: ConfigEvent) -> ConfigOutcome {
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

#[derive(Debug, Clone, PartialEq)]
pub struct ConfigScene {
    pub shapes: Vec<SceneItem>,
    pub texts: Vec<TextRun>,
}

fn emit_config_polygons(data: &ConfigData, shapes: &mut Vec<SceneItem>) -> Result<(), SceneError> {
    for p in PLG_PLACEMENTS {
        let poly = data
            .plg
            .polygon(p.name)
            .ok_or_else(|| SceneError::MissingPolygon(p.name.to_string()))?;
        let vertices = poly
            .vertices
            .iter()
            .zip(&poly.colors_packed)
            .map(|(v, c)| SceneVertex {
                pos: [p.origin[0] + v[0] * p.scale[0], p.origin[1] + v[1] * p.scale[1]],
                uv: [0.0, 0.0],
                rgba: mul(unpack(*c, ColourOrder::Rgba), p.tint),
            })
            .collect();
        shapes.push(SceneItem {
            name: format!("plg:{}", p.name),
            vertices,
            indices: poly.indices.clone(),
        });
    }
    Ok(())
}

fn emit_info_header(
    data: &ConfigData,
    message: &str,
    shapes: &mut Vec<SceneItem>,
    texts: &mut Vec<TextRun>,
) -> Result<(), SceneError> {
    let info_row = data
        .layout
        .row("INFO_POS")
        .ok_or_else(|| SceneError::MissingRow("INFO_POS".into()))?;
    let x = (INFO_ANCHOR[0] + info_row.x).max(24.0);
    let y = (INFO_ANCHOR[1] + info_row.y).max(16.0);
    let px = 26.0 * info_row.scale;
    let h = px * 1.3;
    shapes.push(rect(
        "config:info_bar".into(),
        0.0,
        y - 8.0,
        720.0,
        h + 16.0,
        [12, 22, 56, 210],
    ));
    texts.push(TextRun {
        role: "info",
        text: message.to_string(),
        x,
        y,
        max_width: 660.0,
        h,
        px,
        color: [232, 246, 255, 255],
        selected: false,
    });
    Ok(())
}

fn push_detail_text(
    texts: &mut Vec<TextRun>,
    role: &'static str,
    text: String,
    y: f32,
    px: f32,
    color: [u8; 4],
    selected: bool,
) {
    texts.push(TextRun {
        role,
        text,
        x: CONTENT_X,
        y,
        max_width: CONTENT_W,
        h: px * 1.35,
        px,
        color,
        selected,
    });
}

fn emit_detail_error(
    shapes: &mut Vec<SceneItem>,
    texts: &mut Vec<TextRun>,
    label: &str,
    msg: &str,
) {
    shapes.push(rect(
        "config:detail_error_bg".into(),
        CONTENT_X,
        310.0,
        CONTENT_W,
        96.0,
        ERROR_BG,
    ));
    push_detail_text(
        texts,
        "detail_error",
        format!("{label} unavailable: {msg}"),
        336.0,
        26.0,
        ERROR_FG,
        false,
    );
}

fn emit_slider(
    shapes: &mut Vec<SceneItem>,
    name_prefix: &str,
    y: f32,
    value: u8,
    max_value: u8,
    fill_rgba: [u8; 4],
) {
    const TRACK_W: f32 = 640.0;
    const TRACK_H: f32 = 20.0;
    let ratio = (value.min(max_value) as f32) / (max_value.max(1) as f32);
    shapes.push(rect(
        format!("{name_prefix}_track"),
        CONTENT_X,
        y,
        TRACK_W,
        TRACK_H,
        [30, 50, 100, 255],
    ));
    if ratio > 0.0 {
        shapes.push(rect(
            format!("{name_prefix}_fill"),
            CONTENT_X,
            y,
            TRACK_W * ratio,
            TRACK_H,
            fill_rgba,
        ));
    }
}

fn emit_panel_frame(
    shapes: &mut Vec<SceneItem>,
    texts: &mut Vec<TextRun>,
    panel_name: &str,
    stripe_name: &str,
    active: bool,
    title: String,
    description: String,
) {
    shapes.push(rect(
        panel_name.into(),
        PANEL_X,
        PANEL_Y,
        PANEL_W,
        PANEL_H,
        [12, 24, 64, 228],
    ));
    shapes.push(rect(
        stripe_name.into(),
        PANEL_X,
        PANEL_Y,
        PANEL_W,
        5.0,
        if active { RED_STRIPE } else { CYAN_TEXT },
    ));
    push_detail_text(texts, "detail_title", title, 168.0, 42.0, WHITE_BAR, active);
    push_detail_text(
        texts,
        "detail_desc",
        description,
        232.0,
        24.0,
        SUBTLE_CYAN,
        false,
    );
}

fn emit_detail_panel(
    state: &ConfigState,
    shapes: &mut Vec<SceneItem>,
    texts: &mut Vec<TextRun>,
) {
    let group = state.selected_group();
    emit_panel_frame(
        shapes,
        texts,
        "config:detail_panel",
        "config:detail_stripe",
        state.in_detail(),
        group.label().to_string(),
        group.description().to_string(),
    );

    let snap = state.snapshot();
    match group {
        ConfigGroup::Audio => match &snap.audio {
            Ok(a) => {
                push_detail_text(
                    texts,
                    "detail_item",
                    format!("Volume: {}%", a.volume_pct),
                    300.0,
                    30.0,
                    WHITE_BAR,
                    false,
                );
                let fill = if a.muted {
                    [140, 150, 175, 255]
                } else {
                    CYAN_TEXT
                };
                emit_slider(shapes, "config:audio", 354.0, a.volume_pct, 150, fill);
                let badge_bg = if a.muted {
                    RED_STRIPE
                } else {
                    [28, 48, 96, 255]
                };
                shapes.push(rect(
                    "config:audio_mute_badge".into(),
                    CONTENT_X,
                    404.0,
                    220.0,
                    46.0,
                    badge_bg,
                ));
                texts.push(TextRun {
                    role: "detail_item",
                    text: if a.muted {
                        "Mute: MUTED".into()
                    } else {
                        "Mute: ACTIVE".into()
                    },
                    x: CONTENT_X + 18.0,
                    y: 410.0,
                    max_width: 184.0,
                    h: 34.0,
                    px: 24.0,
                    color: WHITE_BAR,
                    selected: a.muted,
                });
                push_detail_text(
                    texts,
                    "detail_item",
                    format!("Output sink: {}", a.sink_name),
                    480.0,
                    26.0,
                    SUBTLE_CYAN,
                    false,
                );
            }
            Err(msg) => emit_detail_error(shapes, texts, "Audio", msg),
        },
        ConfigGroup::Display => match &snap.display {
            Ok(d) => {
                let brightness_selected = state.in_detail() && state.display_row == 0;
                let b_text = match d.brightness_pct {
                    Some(b) => format!("Brightness: {b}%"),
                    None => "Brightness: unavailable (no backlight device)".into(),
                };
                push_detail_text(
                    texts,
                    "detail_item",
                    b_text,
                    300.0,
                    30.0,
                    if brightness_selected { CYAN_TEXT } else { WHITE_BAR },
                    brightness_selected,
                );
                if let Some(b) = d.brightness_pct {
                    emit_slider(shapes, "config:display", 354.0, b, 100, CYAN_TEXT);
                }
                let out_y = if d.brightness_pct.is_some() { 408.0 } else { 366.0 };
                if d.outputs.is_empty() {
                    push_detail_text(
                        texts,
                        "detail_item",
                        "Outputs: none reported".into(),
                        out_y,
                        26.0,
                        SUBTLE_CYAN,
                        false,
                    );
                } else {
                    push_detail_text(
                        texts,
                        "detail_item",
                        "Outputs:".into(),
                        out_y,
                        26.0,
                        SUBTLE_CYAN,
                        false,
                    );
                    for (idx, out) in d.outputs.iter().take(5).enumerate() {
                        push_detail_text(
                            texts,
                            "detail_item",
                            format!("  - {out}"),
                            out_y + 42.0 + idx as f32 * 38.0,
                            24.0,
                            WHITE_BAR,
                            false,
                        );
                    }
                }
                let motion_y = out_y
                    + if d.outputs.is_empty() {
                        44.0
                    } else {
                        42.0 + d.outputs.iter().take(5).count() as f32 * 38.0 + 16.0
                    };
                let motion_selected = state.in_detail() && state.display_row == 1;
                push_detail_text(
                    texts,
                    "detail_item",
                    format!("Motion Budget: {}", state.motion_mode().label()),
                    motion_y,
                    28.0,
                    if motion_selected { CYAN_TEXT } else { WHITE_BAR },
                    motion_selected,
                );
            }
            Err(msg) => {
                emit_detail_error(shapes, texts, "Display", msg);
                let motion_selected = state.in_detail() && state.display_row == 1;
                push_detail_text(
                    texts,
                    "detail_item",
                    format!("Motion Budget: {}", state.motion_mode().label()),
                    430.0,
                    28.0,
                    if motion_selected { CYAN_TEXT } else { WHITE_BAR },
                    motion_selected,
                );
            }
        },
        ConfigGroup::Network => match &snap.network {
            Ok(n) => {
                let wifi_text = match n.wifi_enabled {
                    Some(true) => "Wi-Fi: ON",
                    Some(false) => "Wi-Fi: OFF",
                    None => "Wi-Fi: unavailable",
                };
                push_detail_text(
                    texts,
                    "detail_item",
                    wifi_text.into(),
                    300.0,
                    30.0,
                    WHITE_BAR,
                    n.wifi_enabled == Some(true),
                );
                if n.active_connections.is_empty() {
                    push_detail_text(
                        texts,
                        "detail_item",
                        "Active connections: none".into(),
                        366.0,
                        26.0,
                        SUBTLE_CYAN,
                        false,
                    );
                } else {
                    push_detail_text(
                        texts,
                        "detail_item",
                        "Active connections:".into(),
                        366.0,
                        26.0,
                        SUBTLE_CYAN,
                        false,
                    );
                    for (idx, conn) in n.active_connections.iter().take(6).enumerate() {
                        push_detail_text(
                            texts,
                            "detail_item",
                            format!("  - {conn}"),
                            408.0 + idx as f32 * 38.0,
                            24.0,
                            WHITE_BAR,
                            false,
                        );
                    }
                }
            }
            Err(msg) => emit_detail_error(shapes, texts, "Network", msg),
        },
        ConfigGroup::Power => match &snap.power {
            Ok(p) => {
                push_detail_text(
                    texts,
                    "detail_item",
                    format!(
                        "Active profile: {}",
                        p.profile.as_deref().unwrap_or("unavailable")
                    ),
                    300.0,
                    30.0,
                    WHITE_BAR,
                    false,
                );
                if p.choices.is_empty() {
                    push_detail_text(
                        texts,
                        "detail_item",
                        "Profiles: none exposed by ACPI".into(),
                        364.0,
                        26.0,
                        SUBTLE_CYAN,
                        false,
                    );
                } else {
                    push_detail_text(
                        texts,
                        "detail_item",
                        format!("Available profiles: {}", p.choices.join("  |  ")),
                        364.0,
                        24.0,
                        CYAN_TEXT,
                        false,
                    );
                }
                push_detail_text(
                    texts,
                    "detail_item",
                    format!(
                        "Battery: {}",
                        p.battery_summary.as_deref().unwrap_or("none")
                    ),
                    426.0,
                    26.0,
                    SUBTLE_CYAN,
                    false,
                );
            }
            Err(msg) => emit_detail_error(shapes, texts, "Power", msg),
        },
        ConfigGroup::Input => match &snap.input {
            Ok(inp) => {
                push_detail_text(
                    texts,
                    "detail_item",
                    format!("fcitx5 IME: {}", inp.ime_status),
                    300.0,
                    30.0,
                    WHITE_BAR,
                    false,
                );
                push_detail_text(
                    texts,
                    "detail_item",
                    format!("Keyboard layout: {}", inp.keyboard_layout),
                    364.0,
                    28.0,
                    CYAN_TEXT,
                    false,
                );
            }
            Err(msg) => emit_detail_error(shapes, texts, "Input", msg),
        },
    }

    let hint = if state.in_detail() {
        match group {
            ConfigGroup::Audio => "Left / Right: volume   Enter: toggle mute   Esc: group list",
            ConfigGroup::Display => {
                "Up / Down: focus   Left / Right / Enter: adjust   Esc: group list"
            }
            ConfigGroup::Network => "Enter / Left / Right: toggle Wi-Fi   Esc: group list",
            ConfigGroup::Power => "Left / Right: cycle profile   Enter: refresh   Esc: group list",
            ConfigGroup::Input => "Enter: refresh input status   Esc: group list",
        }
    } else {
        "Enter / Right: edit settings   Up / Down: switch category   Esc: back"
    };
    push_detail_text(
        texts,
        "detail_hint",
        hint.into(),
        760.0,
        22.0,
        if state.in_detail() {
            CYAN_TEXT
        } else {
            SUBTLE_CYAN
        },
        false,
    );
}

/// Builds the Config screen scene: `BlueBoard`, `WhiteBoard`, `CONFIG` polygons, `INFO_POS` info header,
/// 5 measured rows with the selected red top stripe and white bar, and the right-hand control panel.
pub fn config_scene(state: &ConfigState, data: &ConfigData) -> Result<ConfigScene, SceneError> {
    let mut shapes = Vec::new();
    let mut texts = Vec::new();

    emit_config_polygons(data, &mut shapes)?;
    emit_info_header(data, "Change the basic settings", &mut shapes, &mut texts)?;

    let sel_group = state.selected_group();
    let sel_idx = ConfigGroup::ALL
        .iter()
        .position(|g| *g == sel_group)
        .unwrap_or(0);

    let stripe_y = SEL_STRIPE_Y0 + sel_idx as f32 * ROW_STEP_Y;
    let bar_y = SEL_BODY_Y0 + sel_idx as f32 * ROW_STEP_Y;
    shapes.push(rect(
        "config:selected_stripe".into(),
        SEL_BAR_X,
        stripe_y,
        SEL_BAR_W,
        SEL_STRIPE_H,
        RED_STRIPE,
    ));
    shapes.push(rect(
        "config:selected_bar".into(),
        SEL_BAR_X,
        bar_y,
        SEL_BAR_W,
        SEL_BODY_H,
        WHITE_BAR,
    ));

    for (i, group) in ConfigGroup::ALL.iter().enumerate() {
        let is_sel = i == sel_idx;
        let (y, h) = MEASURED_ROWS[i];
        texts.push(TextRun {
            role: "config_row",
            text: group.label().to_string(),
            x: 140.0,
            y,
            max_width: 500.0,
            h,
            px: 34.0,
            color: if is_sel { DARK_TEXT } else { CYAN_TEXT },
            selected: is_sel,
        });
    }

    emit_detail_panel(state, &mut shapes, &mut texts);

    Ok(ConfigScene { shapes, texts })
}

/// Every session key here is checked against `session/p3r-niri.kdl` by a test.
pub const SHORTCUT_BINDINGS: [(&str, &str); 8] = [
    ("Super+Space / Super+D", "Camp menu / Search apps, windows, pages"),
    ("Super+S / Super+Shift+V", "Sound, Bluetooth, brightness / Clipboard"),
    ("Super+N / Super+Shift+N", "Messages / Quiet: only count them"),
    ("Super+Enter / Super+O", "Terminal / Overview of workspaces"),
    ("Super+Q / Super+F / Super+V", "Close / Maximize / Float window"),
    ("Super+Alt+S / Super+Escape", "Settings / Lock"),
    ("Arrows, Tab, 1-9, letters", "Move in the menu; letters start a search"),
    ("Esc / Right-click", "Back, or straight back to your work"),
];

/// Builds the read-only Shortcuts overlay reusing the Config background/title polygons (`config.subscreen_layout`).
pub fn shortcuts_scene(data: &ConfigData) -> Result<ConfigScene, SceneError> {
    let mut shapes = Vec::new();
    let mut texts = Vec::new();

    emit_config_polygons(data, &mut shapes)?;
    emit_info_header(
        data,
        "Session key bindings and controls",
        &mut shapes,
        &mut texts,
    )?;

    emit_panel_frame(
        &mut shapes,
        &mut texts,
        "shortcuts:panel",
        "shortcuts:stripe",
        false,
        "Shortcuts".into(),
        "Read-only reference of active menu and session bindings".into(),
    );

    for (i, (key, action)) in SHORTCUT_BINDINGS.iter().enumerate() {
        let y = 296.0 + i as f32 * 58.0;
        shapes.push(rect(
            format!("shortcuts:row_{i}"),
            CONTENT_X,
            y,
            CONTENT_W,
            46.0,
            [22, 38, 88, 210],
        ));
        texts.push(TextRun {
            role: "shortcut_key",
            text: (*key).to_string(),
            x: CONTENT_X + 18.0,
            y: y + 7.0,
            max_width: 340.0,
            h: 32.0,
            px: 23.0,
            color: CYAN_TEXT,
            selected: false,
        });
        texts.push(TextRun {
            role: "shortcut_action",
            text: (*action).to_string(),
            x: CONTENT_X + 372.0,
            y: y + 7.0,
            max_width: CONTENT_W - 390.0,
            h: 32.0,
            px: 23.0,
            color: WHITE_BAR,
            selected: false,
        });
    }

    push_detail_text(
        &mut texts,
        "detail_hint",
        "Press Escape to return to SYSTEM".into(),
        760.0,
        22.0,
        SUBTLE_CYAN,
        false,
    );

    Ok(ConfigScene { shapes, texts })
}
