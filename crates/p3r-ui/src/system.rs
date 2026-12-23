//! The SYSTEM screen: state machine, mandatory confirmation gate for power actions, and backend-neutral scene.
//!
//! Asset-backed values:
//! - `DT_UILayout_CampSystem` (`L10N/en`): `SYSTEM_ITEM_ON_*`, `SYSTEM_ITEM_OFF_*`, and `SYSTEM_HELP_*` (`Y == 933.0`).
//! - `DT_UITriangularCursor_CampSystem` (`L10N/en`): `<prefix>_W` and `<prefix>_R` triangular cursor wedges.
//! - `PLG_UI_Camp`: polygons `"blue"`, `"white"`, and `"SYSTEM"`.
//! - `DT_CampParamSystem`: opening parameters and per-slot cursor/text metadata.
//!
//! Proposals & placeholders (recorded in `data/unknown.json`):
//! - `system.labels_proposal`: the 7 desktop labels and actions in `SYSTEM_ENTRIES` are a desktop proposal mapped 1:1
//!   onto the game's 7 `SystemSlot` positions (`Tutorial`..`BackToTitle`).
//! - `ui.root_anchor`: `menu_anchor` defaults to `(1410.0, 164.0)` (visual reading good to ~12 px).
//! - `system.plg_transforms`: screen-space offsets for `"blue"`, `"white"`, and `"SYSTEM"` on the 1920x1080 canvas.
//! - `system.colours` & `render.chosen_constants.m5`: placeholder tints, base text sizes, and confirmation modal geometry.

use crate::root::{mul, unpack, ColourOrder, SceneError, SceneItem, SceneVertex};
use crate::skill::{rect, TextRun};
use p3r_actions::system::PowerAction;
use p3r_data::{CampParamSystem, Plg, SystemSlot, TriangularCursor, UiLayout};

const CANVAS_W: f32 = 1920.0;
const CANVAS_H: f32 = 1080.0;

/// Placeholder base font sizes and margins (`render.chosen_constants.m5`).
const BASE_ITEM_PX: f32 = 44.0;
const BASE_HELP_PX: f32 = 24.0;
const RIGHT_MARGIN: f32 = 36.0;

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
    /// Anchor of the SYSTEM layout rows on the 1920x1080 canvas (`ui.root_anchor`: reading `(1410.0, 164.0)`).
    pub menu_anchor: [f32; 2],
    /// Canvas pixels per `PLG_UI_Camp` unit (`ui.plg_unit_scale`).
    pub plg_unit_scale: f32,
    pub colour_order: ColourOrder,
    pub label_tint: [u8; 4],
    pub label_tint_selected: [u8; 4],
    pub wedge_white: [u8; 4],
    pub wedge_red: [u8; 4],
}

impl Default for SystemParams {
    fn default() -> Self {
        Self {
            menu_anchor: [1410.0, 164.0],
            plg_unit_scale: 1.0,
            colour_order: ColourOrder::Rgba,
            label_tint: [106, 248, 253, 255],
            label_tint_selected: [254, 0, 0, 255],
            wedge_white: [255, 255, 255, 255],
            wedge_red: [250, 29, 73, 255],
        }
    }
}

pub struct SystemData {
    pub plg: Plg,
    pub layout: UiLayout,
    pub cursors: TriangularCursor,
    pub param: CampParamSystem,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemScene {
    pub shapes: Vec<SceneItem>,
    pub texts: Vec<TextRun>,
}

/// Readable on the white cursor and on the navy behind it alike (about 4:1 on both).
pub const LABEL_OVER_CURSOR: [u8; 4] = [31, 128, 216, 255];

fn in_triangle(p: [f32; 2], t: &[[f32; 2]; 3]) -> bool {
    let side = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
    let (a, b, c) = (side(t[0], t[1]), side(t[1], t[2]), side(t[2], t[0]));
    (a >= 0.0 && b >= 0.0 && c >= 0.0) || (a <= 0.0 && b <= 0.0 && c <= 0.0)
}

/// Canvas anchors (`system.plg_transforms`) and tints (`measured.ui.colours` `giantBlackSystemText` `[0,0,0]` for `"SYSTEM"`).
const PLG_PLACEMENTS: [(&str, [f32; 2], [u8; 4]); 3] = [
    ("blue", [1410.0, 420.0], [14, 28, 76, 245]),
    ("white", [1345.0, 425.0], [255, 255, 255, 255]),
    ("SYSTEM", [1410.0, -180.0], [0, 0, 0, 255]),
];

fn push_plg_polygon(
    data: &SystemData,
    params: &SystemParams,
    name: &str,
    origin: [f32; 2],
    tint: [u8; 4],
    shapes: &mut Vec<SceneItem>,
) -> Result<(), SceneError> {
    let k = params.plg_unit_scale;
    let poly = data
        .plg
        .polygon(name)
        .ok_or_else(|| SceneError::MissingPolygon(name.to_string()))?;
    let vertices = poly
        .vertices
        .iter()
        .zip(&poly.colors_packed)
        .map(|(v, c)| SceneVertex {
            pos: [origin[0] + v[0] * k, origin[1] + v[1] * k],
            uv: [0.0, 0.0],
            rgba: mul(unpack(*c, params.colour_order), tint),
        })
        .collect();
    shapes.push(SceneItem {
        name: format!("plg:{name}"),
        vertices,
        indices: poly.indices.clone(),
    });
    Ok(())
}

fn emit_plg_polygons(
    data: &SystemData,
    params: &SystemParams,
    shapes: &mut Vec<SceneItem>,
) -> Result<(), SceneError> {
    shapes.push(rect(
        "system:backdrop".into(),
        0.0,
        0.0,
        CANVAS_W,
        CANVAS_H,
        [12, 24, 68, 200],
    ));
    let (blue_name, blue_origin, blue_tint) = PLG_PLACEMENTS[0];
    push_plg_polygon(data, params, blue_name, blue_origin, blue_tint, shapes)?;
    let (white_name, white_origin, white_tint) = PLG_PLACEMENTS[1];
    push_plg_polygon(data, params, white_name, white_origin, white_tint, shapes)?;
    shapes.push(rect(
        "system:white_left".into(),
        0.0,
        0.0,
        340.0,
        CANVAS_H,
        [255, 255, 255, 255],
    ));
    shapes.push(rect(
        "system:white_bottom".into(),
        0.0,
        1015.0,
        CANVAS_W,
        CANVAS_H - 1015.0,
        [255, 255, 255, 255],
    ));
    let (sys_name, sys_origin, sys_tint) = PLG_PLACEMENTS[2];
    push_plg_polygon(data, params, sys_name, sys_origin, sys_tint, shapes)?;
    Ok(())
}

fn emit_confirm_modal(
    pending: &PendingConfirm,
    shapes: &mut Vec<SceneItem>,
    texts: &mut Vec<TextRun>,
) {
    // Placeholder confirmation modal geometry (`render.chosen_constants.m5`).
    const PANEL_X: f32 = 560.0;
    const PANEL_Y: f32 = 340.0;
    const PANEL_W: f32 = 800.0;
    const PANEL_H: f32 = 380.0;
    const BTN_Y: f32 = 560.0;
    const BTN_W: f32 = 280.0;
    const BTN_H: f32 = 72.0;
    const CANCEL_X: f32 = 640.0;
    const CONFIRM_X: f32 = 1000.0;

    shapes.push(rect(
        "confirm:backdrop".into(),
        0.0,
        0.0,
        CANVAS_W,
        CANVAS_H,
        [5, 10, 28, 190],
    ));
    shapes.push(rect(
        "confirm:panel".into(),
        PANEL_X,
        PANEL_Y,
        PANEL_W,
        PANEL_H,
        [12, 24, 68, 245],
    ));
    shapes.push(rect(
        "confirm:stripe".into(),
        PANEL_X,
        PANEL_Y,
        PANEL_W,
        6.0,
        [250, 29, 73, 255],
    ));

    texts.push(TextRun {
        role: "confirm_prompt",
        text: pending.prompt.clone(),
        x: PANEL_X + 50.0,
        y: PANEL_Y + 60.0,
        max_width: PANEL_W - 100.0,
        h: 60.0,
        px: 32.0,
        color: [255, 255, 255, 255],
        selected: false,
    });

    for (name, label, bx, is_selected) in [
        (
            "confirm:cancel",
            "Cancel",
            CANCEL_X,
            pending.choice == ConfirmChoice::Cancel,
        ),
        (
            "confirm:confirm",
            "Confirm",
            CONFIRM_X,
            pending.choice == ConfirmChoice::Confirm,
        ),
    ] {
        let bg = if is_selected {
            [250, 29, 73, 255]
        } else {
            [22, 34, 73, 230]
        };
        let fg = if is_selected {
            [255, 255, 255, 255]
        } else {
            [207, 234, 255, 255]
        };
        shapes.push(rect(name.into(), bx, BTN_Y, BTN_W, BTN_H, bg));
        texts.push(TextRun {
            role: "confirm_button",
            text: label.to_string(),
            x: bx + 20.0,
            y: BTN_Y,
            max_width: BTN_W - 40.0,
            h: BTN_H,
            px: 30.0,
            color: fg,
            selected: is_selected,
        });
    }
}

/// Builds the SYSTEM screen scene: background/title polygons (`blue`, `white`, `SYSTEM`), `_W` and `_R`
/// triangular cursor wedges for the selected slot, all 7 slot labels (`ON`/`OFF` layout offsets and scales),
/// the bottom help line (`Y == 933.0`, safely clamped inside `1920.0`), and the confirmation modal when active.
pub fn system_scene(
    state: &SystemState,
    data: &SystemData,
    params: &SystemParams,
) -> Result<SystemScene, SceneError> {
    let mut shapes = Vec::new();
    let mut texts = Vec::new();

    // Keep param consumed cleanly while transition curves remain unimplemented (`ui.anim_curves`).
    let _ = data.param.in_menu_dist;

    emit_plg_polygons(data, params, &mut shapes)?;

    let sel_idx = state.selected();
    let sel_entry = state.selected_entry();
    let sel_on_name = sel_entry.slot.on_row();
    let sel_on_row = data
        .layout
        .row(sel_on_name)
        .ok_or_else(|| SceneError::MissingRow(sel_on_name.to_string()))?;

    let mut white = [[0.0; 2]; 3];
    for (suffix, kind, colour) in [
        ("_R", "wedge_red", params.wedge_red),
        ("_W", "wedge_white", params.wedge_white),
    ] {
        let row_name = format!("{}{suffix}", sel_entry.slot.cursor_prefix());
        let corners = data
            .cursors
            .row(&row_name)
            .ok_or_else(|| SceneError::MissingRow(row_name.clone()))?;
        let vertices = corners
            .iter()
            .map(|c| SceneVertex {
                pos: [
                    params.menu_anchor[0] + sel_on_row.x + c[0],
                    params.menu_anchor[1] + sel_on_row.y + c[1],
                ],
                uv: [0.0, 0.0],
                rgba: colour,
            })
            .collect::<Vec<_>>();
        if suffix == "_W" {
            for (corner, v) in white.iter_mut().zip(&vertices) {
                *corner = v.pos;
            }
        }
        shapes.push(SceneItem {
            name: format!("{kind}:{}", sel_entry.label),
            vertices,
            indices: vec![0, 1, 2],
        });
    }

    for (i, entry) in SYSTEM_ENTRIES.iter().enumerate() {
        let is_sel = i == sel_idx;
        let row_name = if is_sel {
            entry.slot.on_row()
        } else {
            entry.slot.off_row()
        };
        let row = data
            .layout
            .row(row_name)
            .ok_or_else(|| SceneError::MissingRow(row_name.to_string()))?;
        let x = params.menu_anchor[0] + row.x;
        let y = params.menu_anchor[1] + row.y;
        let px = BASE_ITEM_PX * row.scale;
        let h = px * 1.25;
        let max_width = (CANVAS_W - x - 24.0).max(120.0);
        // The cursor may reach under a neighbour, whose cyan would vanish on its white.
        let est_w = entry.label.chars().count() as f32 * px * 0.62;
        let on_white = (0..=8).any(|k| {
            let at = x + est_w * k as f32 / 8.0;
            [0.35, 0.6, 0.85].iter().any(|f| in_triangle([at, y + h * f], &white))
        });
        let color = if is_sel {
            params.label_tint_selected
        } else if on_white {
            LABEL_OVER_CURSOR
        } else {
            params.label_tint
        };
        texts.push(TextRun {
            role: "system_item",
            text: entry.label.to_string(),
            x,
            y,
            max_width,
            h,
            px,
            color,
            selected: is_sel,
        });
    }

    let help_row_name = sel_entry.slot.help_row();
    let help_row = data
        .layout
        .row(help_row_name)
        .ok_or_else(|| SceneError::MissingRow(help_row_name.to_string()))?;
    let help_px = BASE_HELP_PX * help_row.scale;
    let help_h = help_px * 1.25;
    let est_w = (sel_entry.help.chars().count() as f32 * help_px * 0.60).max(240.0);
    let help_x = help_row
        .x
        .min(CANVAS_W - RIGHT_MARGIN - est_w)
        .max(RIGHT_MARGIN);
    let help_max_w = (CANVAS_W - RIGHT_MARGIN - help_x).max(120.0);
    shapes.push(rect(
        "system:help_bar".into(),
        help_x - 16.0,
        help_row.y - 6.0,
        help_max_w + 32.0,
        help_h + 12.0,
        [12, 22, 56, 235],
    ));
    texts.push(TextRun {
        role: "help",
        text: sel_entry.help.to_string(),
        x: help_x,
        y: help_row.y,
        max_width: help_max_w,
        h: help_h,
        px: help_px,
        color: [255, 255, 255, 255],
        selected: false,
    });

    if let Some(pending) = state.pending_confirm() {
        emit_confirm_modal(pending, &mut shapes, &mut texts);
    }

    Ok(SystemScene { shapes, texts })
}
