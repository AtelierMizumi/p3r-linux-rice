//! The SYSTEM screen: state machine, mandatory confirmation gate for power actions, and backend-neutral scene.
//!
//! The disc, the title, the places and turns of the seven rows and the cursor triangles are the game's
//! (`PLG_UI_Camp`, `DT_UILayout_CampSystem`, `DT_UITriangularCursor_CampSystem`, `DT_CampParamSystem`); anchors and colours are
//! measured on footage frames 7100 to 8651 (`p3r-reload-menu/data/measurements/system-layout.json`). The words are ours.

use crate::art::*;
use crate::root::{SceneError, SceneItem, SceneVertex};
use p3r_actions::system::PowerAction;
use p3r_data::{CampParamSystem, Plg, SystemSlot, TriangularCursor, UiLayout};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemEntryKind {
    Shortcuts,
    OpenConfig,
    Power(PowerAction),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemEntry {
    pub slot: SystemSlot,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: SystemEntryKind,
}

/// Desktop-native proposal (`system.labels_proposal` in `data/unknown.json`) mapped 1:1 onto `SystemSlot::ALL`.
pub const SYSTEM_ENTRIES: [SystemEntry; 7] = [
    SystemEntry {
        slot: SystemSlot::Tutorial,
        label: "SHORTCUTS",
        help: "View key bindings and session shortcuts",
        kind: SystemEntryKind::Shortcuts,
    },
    SystemEntry {
        slot: SystemSlot::Config,
        label: "CONFIG",
        help: "Adjust audio, display, network, power, and input",
        kind: SystemEntryKind::OpenConfig,
    },
    SystemEntry {
        slot: SystemSlot::Dictionary,
        label: "LOCK",
        help: "Lock the current Wayland session",
        kind: SystemEntryKind::Power(PowerAction::Lock),
    },
    SystemEntry {
        slot: SystemSlot::DataLoad,
        label: "SLEEP",
        help: "Suspend the system to RAM",
        kind: SystemEntryKind::Power(PowerAction::Sleep),
    },
    SystemEntry {
        slot: SystemSlot::DataSave,
        label: "LOG OUT",
        help: "End the p3r-niri Wayland session",
        kind: SystemEntryKind::Power(PowerAction::LogOut),
    },
    SystemEntry {
        slot: SystemSlot::Rollback,
        label: "RESTART",
        help: "Reboot the computer",
        kind: SystemEntryKind::Power(PowerAction::Restart),
    },
    SystemEntry {
        slot: SystemSlot::BackToTitle,
        label: "SHUT DOWN",
        help: "Turn the computer off",
        kind: SystemEntryKind::Power(PowerAction::ShutDown),
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmChoice {
    Cancel,
    Confirm,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingConfirm {
    pub action: PowerAction,
    pub label: &'static str,
    pub prompt: String,
    pub choice: ConfirmChoice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemEvent {
    Up,
    Down,
    Left,
    Right,
    SelectIndex(usize),
    SetConfirmChoice(ConfirmChoice),
    Confirm,
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemOutcome {
    None,
    Back,
    OpenConfig,
    OpenShortcuts,
    ExecutePower(PowerAction),
}

fn power_prompt(action: PowerAction) -> String {
    match action {
        PowerAction::Lock => "Lock the current Wayland session?".to_string(),
        PowerAction::Sleep => "Suspend the system to RAM?".to_string(),
        PowerAction::Restart => "Restart the computer?".to_string(),
        PowerAction::ShutDown => "Shut down the computer?".to_string(),
        PowerAction::LogOut => "End the p3r-niri Wayland session?".to_string(),
    }
}

#[derive(Debug, Clone)]
pub struct SystemState {
    selected: usize,
    pending_confirm: Option<PendingConfirm>,
}

impl Default for SystemState {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemState {
    pub fn new() -> Self {
        Self {
            selected: 0,
            pending_confirm: None,
        }
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn selected_entry(&self) -> &'static SystemEntry {
        &SYSTEM_ENTRIES[self.selected]
    }

    pub fn pending_confirm(&self) -> Option<&PendingConfirm> {
        self.pending_confirm.as_ref()
    }

    pub fn apply(&mut self, e: SystemEvent) -> SystemOutcome {
        if let Some(mut pending) = self.pending_confirm.take() {
            match e {
                SystemEvent::Left
                | SystemEvent::Right
                | SystemEvent::Up
                | SystemEvent::Down => {
                    pending.choice = match pending.choice {
                        ConfirmChoice::Cancel => ConfirmChoice::Confirm,
                        ConfirmChoice::Confirm => ConfirmChoice::Cancel,
                    };
                    self.pending_confirm = Some(pending);
                    return SystemOutcome::None;
                }
                SystemEvent::SetConfirmChoice(choice) => {
                    pending.choice = choice;
                    self.pending_confirm = Some(pending);
                    return SystemOutcome::None;
                }
                SystemEvent::Confirm => {
                    return match pending.choice {
                        ConfirmChoice::Cancel => SystemOutcome::None,
                        ConfirmChoice::Confirm => SystemOutcome::ExecutePower(pending.action),
                    };
                }
                SystemEvent::Back => {
                    return SystemOutcome::None;
                }
                SystemEvent::SelectIndex(_) => {
                    self.pending_confirm = Some(pending);
                    return SystemOutcome::None;
                }
            }
        }

        let n = SYSTEM_ENTRIES.len();
        match e {
            SystemEvent::Up => {
                self.selected = (self.selected + n - 1) % n;
                SystemOutcome::None
            }
            SystemEvent::Down => {
                self.selected = (self.selected + 1) % n;
                SystemOutcome::None
            }
            SystemEvent::SelectIndex(idx) => {
                if idx < n {
                    self.selected = idx;
                }
                SystemOutcome::None
            }
            SystemEvent::SetConfirmChoice(_) | SystemEvent::Left | SystemEvent::Right => {
                SystemOutcome::None
            }
            SystemEvent::Confirm => {
                let entry = self.selected_entry();
                match entry.kind {
                    SystemEntryKind::Shortcuts => SystemOutcome::OpenShortcuts,
                    SystemEntryKind::OpenConfig => SystemOutcome::OpenConfig,
                    SystemEntryKind::Power(action) => {
                        // Safety invariant: default confirmation choice MUST be Cancel.
                        self.pending_confirm = Some(PendingConfirm {
                            action,
                            label: entry.label,
                            prompt: power_prompt(action),
                            choice: ConfirmChoice::Cancel,
                        });
                        SystemOutcome::None
                    }
                }
            }
            SystemEvent::Back => SystemOutcome::Back,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemParams {
    /// Where the rows of the SYSTEM layout count from, measured on the footage.
    pub menu_anchor: [f32; 2],
    /// Day of the month. The game hangs its month number there for Makoto to hold on to.
    pub day: Option<u8>,
    /// Where Makoto's raised hand is, on the canvas: the number hangs there.
    pub hand: Option<[f32; 2]>,
    /// Seconds since the screen opened.
    pub elapsed: f32,
}

impl Default for SystemParams {
    fn default() -> Self {
        Self { menu_anchor: [1385.0, 128.0], day: None, hand: None, elapsed: 30.0 }
    }
}

pub struct SystemData {
    pub plg: Plg,
    pub layout: UiLayout,
    pub cursors: TriangularCursor,
    pub param: CampParamSystem,
}

/// The unselected words in the three blues of the game, so that crowded neighbours stay apart; and where the cursor covers them.
const WORDS: [Rgba; 7] = [CLEAR, ICE, CLEAR, DEEP, ICE, CLEAR, DEEP];
const CLEAR: Rgba = [117, 230, 255, 255];
const ICE: Rgba = [218, 252, 255, 255];
const DEEP: Rgba = [40, 204, 250, 255];
const WORD_ON_WHITE: Rgba = [20, 112, 204, 255];
const PINK: Rgba = [249, 45, 180, 255];
const DAY: Rgba = [136, 142, 168, 255];
const NUMBERS: [&str; 10] = ["Top_Num_0", "Top_Num_1", "Top_Num_2", "Top_Num_3", "Top_Num_4", "Top_Num_5", "Top_Num_6", "Top_Num_7", "Top_Num_8", "Top_Num_9"];
const RED: Rgba = [252, 0, 0, 255];
/// Height of a capital at scale 1.
const CAP: f32 = 88.0;
/// The game's own words are at most this wide at scale 1.
const WIDEST: f32 = 560.0;

/// The seven entries as they are spelled on the screen; also what the mouse is tested against.
pub fn words(state: &SystemState, data: &SystemData, params: &SystemParams) -> Result<[Word<'static>; 7], SceneError> {
    let mut out = [Word { text: "", centre: [0.0; 2], cap: [1.0; 2], angle: 0.0 }; 7];
    for (i, e) in SYSTEM_ENTRIES.iter().enumerate() {
        let on = i == state.selected();
        let name = if on { e.slot.on_row() } else { e.slot.off_row() };
        let row = data.layout.row(name).ok_or_else(|| SceneError::MissingRow(name.to_string()))?;
        let k = if on { data.param.cursor_on_text_scale[i] } else { [row.scale; 2] };
        let across = CAP.min(WIDEST / Word::width(e.label));
        out[i] = Word { text: e.label, centre: [params.menu_anchor[0] + row.x, params.menu_anchor[1] + row.y], cap: [across * k[0], CAP * k[1]], angle: row.angle };
    }
    Ok(out)
}

/// Cancel and Confirm.
pub fn confirm_rects() -> [[f32; 4]; 2] {
    [[640.0, 580.0, 280.0, 72.0], [1000.0, 580.0, 280.0, 72.0]]
}

fn confirm(a: &mut Art, p: &PendingConfirm) {
    a.shapes.push(poly("confirm_dim", &[[0.0, 0.0], [1920.0, 0.0], [1920.0, 1080.0], [0.0, 1080.0]], [2, 4, 40, 150]));
    // The band leans, what is read on it does not.
    a.shapes.push(poly("confirm_edge", &[[0.0, 348.0], [1920.0, 288.0], [1920.0, 742.0], [0.0, 802.0]], WHITE));
    a.shapes.push(poly("confirm_red", &[[0.0, 336.0], [1920.0, 270.0], [1920.0, 288.0], [0.0, 348.0]], EDGE_RED));
    a.shapes.push(poly("confirm_band", &[[0.0, 354.0], [1920.0, 294.0], [1920.0, 736.0], [0.0, 796.0]], [8, 7, 74, 255]));
    let word = Word { text: p.label, centre: [960.0, 545.0], cap: [250.0f32.min(1700.0 / Word::width(p.label)), 330.0], angle: -1.8 };
    a.shapes.push(word.shape("confirm_word", [16, 18, 104, 255]));
    a.text("confirm_prompt", &p.prompt, [640.0, 400.0, 900.0, 60.0], 46.0, WHITE);
    let note = match p.action {
        PowerAction::Lock => "Everything keeps running behind the lock.",
        PowerAction::Sleep => "Open apps are still there when it wakes.",
        PowerAction::LogOut | PowerAction::Restart | PowerAction::ShutDown => "Open apps are closed. Unsaved work in them is lost.",
    };
    a.text("confirm_note", note, [640.0, 468.0, 1100.0, 44.0], 29.0, CYAN);
    for (r, label, choice) in [(confirm_rects()[0], "Cancel", ConfirmChoice::Cancel), (confirm_rects()[1], "Confirm", ConfirmChoice::Confirm)] {
        let on = p.choice == choice;
        if on {
            a.focus(r, -12.0);
        } else {
            a.shapes.push(slab("confirm_choice", r, -12.0, BLACK));
        }
        a.text("confirm_button_centre", label, r, 33.0, if on { BLACK } else { WHITE });
        a.texts.last_mut().expect("just added").selected = on;
    }
    a.guide("Are you sure?", &[("\u{2190} \u{2192}", "Choose"), ("Enter", "Answer"), ("Esc", "Cancel")]);
}

/// Where fingers can close over each digit, from its middle at scale 1.15: the upper edge of its lowest stroke, as he holds
/// the 9 in the game. A 7 has none and is held by its stem.
const GRIPS: [[f32; 2]; 10] =
    [[-20.0, 141.0], [-60.0, 135.0], [50.0, 135.0], [-13.0, 141.0], [-7.0, 44.0], [-13.0, 135.0], [-9.0, 136.0], [-70.0, 85.0], [-20.0, 141.0], [-40.0, 127.0]];
/// From the hand's bone to the edge the fingers lie on.
const FINGERS: [f32; 2] = [0.0, -38.0];

/// The day of the month in Makoto's hand. It is drawn over him: only the fingertips show above the edge they hold.
fn day_number(data: &SystemData, params: &SystemParams) -> Result<Vec<SceneItem>, SceneError> {
    let Some(day) = params.day.filter(|d| (1..=31).contains(d)) else { return Ok(Vec::new()) };
    let digits: Vec<u8> = if day > 9 { vec![day / 10, day % 10] } else { vec![day] };
    // The right one, but rather its neighbour than a 7.
    let held = if digits.len() == 2 && digits[1] != 7 { 1 } else { 0 };
    let size = if digits.len() == 1 { 1.35 } else { 1.15 };
    let step = 262.0 * size / 1.15;
    let grip = GRIPS[digits[held] as usize].map(|g| g * size / 1.15);
    let hand = params.hand.unwrap_or([1000.0 + step * (held as f32 + 1.0 - digits.len() as f32) + grip[0] - FINGERS[0], 400.0 + grip[1] - FINGERS[1]]);
    let first = [hand[0] + FINGERS[0] - grip[0] - step * held as f32, hand[1] + FINGERS[1] - grip[1]];
    digits.iter().enumerate().map(|(i, d)| {
        let name = NUMBERS[*d as usize];
        let p = data.plg.polygon(name).ok_or_else(|| SceneError::MissingPolygon(name.into()))?;
        // In the file the numbers lie on their side, each about a middle of its own.
        let [x0, y0, x1, y1] = p.bounds;
        let vertices = p.vertices.iter().map(|v| SceneVertex {
            pos: [first[0] + step * i as f32 + (v[1] - (y0 + y1) / 2.0) * size, first[1] - (v[0] - (x0 + x1) / 2.0) * size],
            uv: [0.0, 0.0],
            rgba: DAY,
        });
        Ok(SceneItem { name: format!("day:{d}"), vertices: vertices.collect(), indices: p.indices.clone().into() })
    }).collect()
}

/// Seconds until the last of the sinking words has left the screen.
pub const WORDS_SINK: f32 = 21.5;

/// The words of the Root menu sink through the water behind everything, once, two and two, as in footage 7130 to 8100.
/// `SystemTopInTopMenuFrame1` is 1200 frames for the way down, `RotFrame` 400 for a swing.
fn sinking_words(elapsed: f32) -> Vec<SceneItem> {
    // Text, place across, start above the first word, lean.
    const WORDS: [(&str, f32, f32, f32); 9] = [
        ("CALENDAR", 772.0, 0.0, 29.0), ("SYSTEM", 742.0, 102.0, 3.0), ("QUEST", 735.0, 330.0, -20.0), ("SOCIAL LINK", 800.0, 455.0, 11.0),
        ("EQUIP", 905.0, 700.0, -24.0), ("STATS", 790.0, 750.0, -8.0), ("PERSONA", 745.0, 960.0, 14.0), ("ITEM", 850.0, 1130.0, -12.0), ("SKILL", 730.0, 1220.0, 18.0),
    ];
    const SPEED: f32 = 114.0; // canvas pixels a second
    WORDS.iter().enumerate().map(|(i, (text, x, behind, lean))| {
        let phase = i as f32 * 2.4;
        let y = elapsed * SPEED - behind - 80.0;
        let swing = ((elapsed / 6.7 * std::f32::consts::TAU) + phase).sin();
        let word = Word { text, centre: [x + 14.0 * swing, y], cap: [46.0, 46.0], angle: lean + 5.0 * swing };
        if y < -60.0 || y > 1140.0 {
            // Still a shape, so that what comes after it keeps its place in the list.
            return SceneItem { name: format!("sinking:{text}"), vertices: Vec::new().into(), indices: Vec::new().into() };
        }
        word.under_water(format!("sinking:{text}"), [0, 4, 48, 215], elapsed + phase, 1.6 + 2.4 * (y / 1080.0).clamp(0.0, 1.0))
    }).collect()
}

/// How far entry `i` has come in: from the bottom up, each from a little above its place (`SystemTopInMenuDist` -50).
fn arrived(i: usize, elapsed: f32) -> f32 {
    let u = ((elapsed - 0.42 - 0.055 * (SYSTEM_ENTRIES.len() - 1 - i) as f32) / 0.25).clamp(0.0, 1.0);
    1.0 - (1.0 - u) * (1.0 - u)
}

/// The disc of water with the seven words, the giant title around it, and the question before a power action.
pub fn system_scene(state: &SystemState, data: &SystemData, params: &SystemParams) -> Result<Art, SceneError> {
    let mut a = Art::default();
    a.under.extend(sinking_words(params.elapsed).into_iter().map(Piece::Shape));
    let game = |name: &str, pos, tint| Ok::<_, SceneError>(SceneItem { name: name.into(), ..plg_shape(&data.plg, name, pos, 1.0, 0.0, tint)? });
    // Places measured on the footage: lettering and disc lie on those of frames 7110 to 7450.
    data.plg.polygon("blue").ok_or_else(|| SceneError::MissingPolygon("blue".into()))?;
    a.under.push(Piece::Plg { name: "blue", pos: [960.0, 540.0], scale: 1.0, angle: 0.0, tint: [0, 10, 77, 245] });
    a.under.push(Piece::Plate(game("white", [960.0, 540.0], WHITE)?));
    // The white plane of the game ends inside a 16:9 screen when it does not swing in; on other shapes it has to go on.
    a.under.push(Piece::Plate(slab("white_left", [-3000.0, -2400.0, 3340.0, 5880.0], 0.0, WHITE)));
    a.under.push(Piece::Plate(slab("white_floor", [-3000.0, 1079.0, 7920.0, 2400.0], 0.0, WHITE)));
    // The disc cuts the letters along its edge.
    a.under.push(Piece::OnPlate(game("SYSTEM", [1550.0, -194.0], BLACK)?));

    a.shapes.extend(day_number(data, params)?);

    let sel = state.selected();
    let words = words(state, data, params)?;
    let corners = |suffix: &str| -> Result<[[f32; 2]; 3], SceneError> {
        let name = format!("{}{suffix}", SYSTEM_ENTRIES[sel].slot.cursor_prefix());
        let row = data.cursors.row(&name).ok_or(SceneError::MissingRow(name))?;
        let k = data.param.cursor_on_cursor_scale[sel];
        let (s, c) = data.param.cursor_on_cursor_angle[sel].to_radians().sin_cos();
        let at = words[sel].centre;
        Ok([0, 1, 2].map(|i| {
            let (x, y) = (row[i][0] * k[0], row[i][1] * k[1]);
            [at[0] + x * c - y * s, at[1] + x * s + y * c]
        }))
    };
    let (pink, white) = (corners("_R")?, corners("_W")?);

    let mut words = words;
    let come: Vec<f32> = (0..words.len()).map(|i| arrived(i, params.elapsed)).collect();
    for (w, u) in words.iter_mut().zip(&come) {
        w.centre[1] -= 50.0 * (1.0 - u);
    }
    let faded = |c: Rgba, u: f32| [c[0], c[1], c[2], (c[3] as f32 * u).round() as u8];
    let cursor = come[0].min(((params.elapsed - 0.85) / 0.08).clamp(0.0, 1.0));

    let others = || words.iter().enumerate().filter(|(i, _)| *i != sel);
    for (i, w) in others() {
        a.shapes.push(w.shape(format!("item:{}", w.text), faded(WORDS[i], come[i])));
    }
    a.shapes.push(poly("cursor_pink", &pink, faded(PINK, cursor)));
    a.shapes.push(poly("cursor_white", &white, faded(WHITE, cursor)));
    for (_, w) in others() {
        a.shapes.push(w.shape_on("item_under_cursor", &white, faded(WORD_ON_WHITE, cursor)));
    }
    a.shapes.push(words[sel].shape(format!("item:{}", words[sel].text), faded(BLACK, come[sel])));
    a.shapes.push(words[sel].shape_on("item_on_cursor", &white, faded(RED, cursor)));

    match state.pending_confirm() {
        Some(p) => confirm(&mut a, p),
        None => a.guide_named("Command", state.selected_entry().help, &[("Enter", "Select"), ("Esc", "Back")]),
    }
    Ok(a)
}
