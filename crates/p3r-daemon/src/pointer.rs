//! Wayland pointer events and backend-neutral canvas hit-testing (`1920x1080`).
use p3r_actions::camp::days_in_month;
use p3r_data::{root_label_sprite, Spr};
use p3r_ui::camp::layout as camp_layout;
use p3r_ui::config::{ROW_STEP_Y, SEL_BAR_X, SEL_BAR_W};
use p3r_ui::skill::layout as skill_layout;
use p3r_ui::{
    CampScreenKind, CampState, ConfigGroup, ConfigState, RootData, RootEntry, SkillState,
    SystemData, SystemParams, SystemState, SYSTEM_ENTRIES,
};

const CANVAS_W: f32 = 1920.0;
const CANVAS_H: f32 = 1080.0;
const ROOT_MENU_ORIGIN: [f32; 2] = [898.0, 396.0];

/// Coalesced pointer events collected from Wayland `wl_pointer` frames.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointerInput {
    Move { x: f32, y: f32 },
    LeftClick { x: f32, y: f32 },
    RightClick { x: f32, y: f32 },
    Scroll { steps: i32 },
}

/// A menu opened by keyboard appears under a resting mouse. Only a mouse that really moves may choose something.
#[derive(Debug, Default)]
pub struct RestingPointer(Option<(f32, f32)>);

impl RestingPointer {
    /// The surface came under the pointer.
    pub fn enter(&mut self, x: f32, y: f32) {
        self.0 = Some((x, y));
    }

    /// True when this motion is the hand's. Compositors may repeat the entry position as a motion.
    pub fn moved(&mut self, x: f32, y: f32) -> bool {
        if let Some((ex, ey)) = self.0 {
            if (x - ex).abs() < 1.0 && (y - ey).abs() < 1.0 {
                return false;
            }
            self.0 = None;
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillHit {
    Category(usize),
    Row(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemHit {
    Entry(usize),
    ConfirmCancel,
    ConfirmOk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigHit {
    Group(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CampHit {
    Tab(usize),
    Row(usize),
    Day(u8),
}

/// Converts surface-local logical coordinates `(x, y)` to `1920x1080` canvas coordinates.
/// Returns `None` if `viewport` has non-positive size or the pointer falls outside it.
pub fn surface_to_canvas(x: f32, y: f32, scale: f32, viewport: [f32; 4]) -> Option<[f32; 2]> {
    if viewport[2] <= 0.0 || viewport[3] <= 0.0 {
        return None;
    }
    let scale = scale.max(0.1);
    let px = x * scale;
    let py = y * scale;
    if px < viewport[0]
        || px > viewport[0] + viewport[2]
        || py < viewport[1]
        || py > viewport[1] + viewport[3]
    {
        return None;
    }
    Some([
        (px - viewport[0]) / viewport[2] * CANVAS_W,
        (py - viewport[1]) / viewport[3] * CANVAS_H,
    ])
}

fn in_rect(pt: [f32; 2], x: f32, y: f32, w: f32, h: f32) -> bool {
    pt[0] >= x && pt[0] <= x + w && pt[1] >= y && pt[1] <= y + h
}

/// Tests which Root menu entry (rotated bounding box) contains `canvas`, prioritizing `selected`.
pub fn hit_test_root(
    canvas: [f32; 2],
    data: &RootData,
    spr: &Spr,
    selected: RootEntry,
) -> Option<RootEntry> {
    let candidates = std::iter::once(selected).chain(RootEntry::ALL.into_iter().filter(|&e| e != selected));
    for entry in candidates {
        let Some(row) = data.layout.row(&entry.layout_row()) else {
            continue;
        };
        let Some(sprite) = root_label_sprite(spr, entry.crisp_sprite_index()) else {
            continue;
        };
        let scale = if entry == selected { 1.0 } else { row.scale };
        let hw = sprite.width * 0.5 * scale;
        let hh = sprite.height * 0.5 * scale;
        let dx = canvas[0] - (ROOT_MENU_ORIGIN[0] + row.x);
        let dy = canvas[1] - (ROOT_MENU_ORIGIN[1] + row.y);
        let (sin, cos) = row.angle.to_radians().sin_cos();
        let lx = dx * cos + dy * sin;
        let ly = -dx * sin + dy * cos;
        if lx.abs() <= hw && ly.abs() <= hh {
            return Some(entry);
        }
    }
    None
}

/// Tests category tabs and visible app rows in `Screen::Skill`.
pub fn hit_test_skill(canvas: [f32; 2], state: &SkillState) -> Option<SkillHit> {
    for i in 0..state.categories().len() {
        let y = skill_layout::CAT_Y + skill_layout::CAT_STEP * i as f32;
        if in_rect(canvas, skill_layout::CAT_X, y, skill_layout::CAT_W, skill_layout::CAT_H) {
            return Some(SkillHit::Category(i));
        }
    }
    let visible_len = state.visible().len();
    let count = visible_len.saturating_sub(state.scroll()).min(state.rows());
    for slot in 0..count {
        let y = skill_layout::LIST_Y + skill_layout::ROW_STEP * slot as f32;
        if in_rect(canvas, skill_layout::LIST_X, y, skill_layout::LIST_W, skill_layout::ROW_H) {
            return Some(SkillHit::Row(state.scroll() + slot));
        }
    }
    None
}

/// Tests `SYSTEM` entries or active confirmation modal buttons in `Screen::System`.
pub fn hit_test_system(
    canvas: [f32; 2],
    state: &SystemState,
    data: &SystemData,
    params: &SystemParams,
) -> Option<SystemHit> {
    if state.pending_confirm().is_some() {
        const BTN_Y: f32 = 560.0;
        const BTN_W: f32 = 280.0;
        const BTN_H: f32 = 72.0;
        const CANCEL_X: f32 = 640.0;
        const CONFIRM_X: f32 = 1000.0;
        if in_rect(canvas, CANCEL_X, BTN_Y, BTN_W, BTN_H) {
            return Some(SystemHit::ConfirmCancel);
        }
        if in_rect(canvas, CONFIRM_X, BTN_Y, BTN_W, BTN_H) {
            return Some(SystemHit::ConfirmOk);
        }
        return None;
    }

    let sel_idx = state.selected();
    for (i, entry) in SYSTEM_ENTRIES.iter().enumerate() {
        let row_name = if i == sel_idx {
            entry.slot.on_row()
        } else {
            entry.slot.off_row()
        };
        let Some(row) = data.layout.row(row_name) else {
            continue;
        };
        let x = params.menu_anchor[0] + row.x;
        let y = params.menu_anchor[1] + row.y;
        let h = (44.0 * row.scale * 1.25).max(36.0);
        let w = (CANVAS_W - x).max(200.0);
        if in_rect(canvas, x - 16.0, y, w + 16.0, h) {
            return Some(SystemHit::Entry(i));
        }
    }
    None
}

/// Tests left-hand Config category rows in `Screen::Config`.
pub fn hit_test_config(canvas: [f32; 2], _state: &ConfigState) -> Option<ConfigHit> {
    for i in 0..ConfigGroup::ALL.len() {
        let y0 = 201.0 + i as f32 * ROW_STEP_Y;
        if in_rect(canvas, SEL_BAR_X, y0, SEL_BAR_W, 72.0) {
            return Some(ConfigHit::Group(i));
        }
    }
    None
}

/// Tests tabs, list rows, Status power bar, or Calendar grid days in `Screen::Camp(_)`.
pub fn hit_test_camp(canvas: [f32; 2], state: &CampState) -> Option<CampHit> {
    let hit = |r: [f32; 4]| in_rect(canvas, r[0], r[1], r[2], r[3]);
    let kind = state.kind();
    let tabs = state.tabs().len();
    if tabs > 1 {
        if let Some(i) = (0..tabs).find(|i| hit(camp_layout::tab_rect(kind, *i))) {
            return Some(CampHit::Tab(i));
        }
    }
    match kind {
        CampScreenKind::Calendar => {
            let (y, m) = (state.cal_view_year(), state.cal_view_month());
            (1..=days_in_month(y, m)).find(|d| hit(camp_layout::day_rect(y, m, *d))).map(CampHit::Day)
        }
        CampScreenKind::Status => hit(camp_layout::power_rect()).then_some(CampHit::Row(0)),
        _ => {
            let count = state.row_count().saturating_sub(state.scroll()).min(camp_layout::visible_rows(kind));
            (0..count).find(|slot| hit(camp_layout::row_rect(kind, *slot))).map(|slot| CampHit::Row(state.scroll() + slot))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resting_mouse_chooses_nothing_until_it_moves() {
        let mut p = RestingPointer::default();
        p.enter(960.0, 540.0);
        assert!(!p.moved(960.0, 540.0), "the entry position repeated");
        assert!(p.moved(962.0, 540.0));
        assert!(p.moved(960.0, 540.0), "once moving, every position counts");
        p.enter(10.0, 10.0);
        assert!(!p.moved(10.4, 10.0), "every opening starts at rest");
    }
    use p3r_actions::settings::{
        AudioState, DisplayState, InputState, NetworkState, PowerState, SettingsSnapshot,
    };
    use p3r_data::{AnimType, CampParamSystem, Plg, Spr, SystemSlot, TriangularCursor, UiLayout};
    use p3r_ui::{AppRef, Category, SkillEvent, SystemEvent};

    fn stub_snapshot() -> SettingsSnapshot {
        SettingsSnapshot {
            audio: Ok(AudioState { volume_pct: 50, muted: false, sink_name: "Stub".into() }),
            display: Ok(DisplayState { brightness_pct: Some(50), outputs: vec![] }),
            network: Ok(NetworkState { wifi_enabled: Some(true), active_connections: vec![] }),
            power: Ok(PowerState { profile: Some("balanced".into()), choices: vec![], battery_summary: None }),
            input: Ok(InputState { ime_status: "inactive".into(), keyboard_layout: "US".into() }),
        }
    }

    fn root_fixture() -> (RootData, Spr) {
        let mut layout_rows = String::new();
        let mut cursor_rows = String::new();
        for (i, e) in RootEntry::ALL.iter().enumerate() {
            let y = i as f32 * 60.0;
            let ang = if *e == RootEntry::Skill { -28.0 } else if *e == RootEntry::System { 10.0 } else { 0.0 };
            layout_rows += &format!(r#""{}":{{"X":0.0,"Y":{y},"Angle":{ang},"Scale":0.6}},"#, e.layout_row());
            let p = e.cursor_row();
            cursor_rows += &format!(r#""{p}_W":{{"X0":0.0,"Y0":0.0,"X1":10.0,"Y1":0.0,"X2":0.0,"Y2":10.0}},"{p}_R":{{"X0":0.0,"Y0":0.0,"X1":8.0,"Y1":0.0,"X2":0.0,"Y2":8.0}},"#);
        }
        let tbl = |s: &str| format!(r#"{{"exports":[{{"Type":"DataTable","Rows":{{{}}}}}]}}"#, s.trim_end_matches(','));
        let plg = Plg::from_json(br#"{"exports":[{"Type":"PlgAsset","Properties":{"PlgData":{"PlgDatas":[{"Vertices":[{"X":0.0,"Y":0.0,"Z":0.0},{"X":1.0,"Y":0.0,"Z":0.0},{"X":0.0,"Y":1.0,"Z":0.0}],"Indices":[0,1,2],"Colors":[4294967295,4294967295,4294967295],"Name":"Dummy","MinX":0.0,"MinY":0.0,"MaxX":1.0,"MaxY":1.0}]}}}]}"#).unwrap();
        let layout = UiLayout::from_json(tbl(&layout_rows).as_bytes()).unwrap();
        let cursors = TriangularCursor::from_json(tbl(&cursor_rows).as_bytes()).unwrap();

        let spr_entries: Vec<String> = (0..=23)
            .map(|_| r#"{"Width":300.0,"Height":100.0,"U0":0.0,"V0":0.0,"U1":0.2,"V1":0.2,"Texture":{"ObjectName":"Texture2D'T_UI_Camp_00_texture'"},"RGBA":4294967295,"RGBA[1]":4294967295,"RGBA[2]":4294967295,"RGBA[3]":4294967295}"#.to_string())
            .collect();
        let spr_json = format!(
            r#"{{"exports":[{{"Type":"SprAsset","Properties":{{"mTexArray":[{{"ObjectName":"Texture2D'T_UI_Camp_00_texture'"}}],"SprDatas":[{{"Key":"0","Value":{{"SprDatas":[{}]}}}}]}}}}]}}"#,
            spr_entries.join(",")
        );
        (RootData { plg, layout, cursors }, Spr::from_json(spr_json.as_bytes()).unwrap())
    }

    fn system_fixture() -> (SystemData, SystemParams) {
        let mut layout_rows = String::new();
        let mut cursor_rows = String::new();
        for (i, slot) in SystemSlot::ALL.iter().enumerate() {
            let y = i as f32 * 70.0;
            layout_rows += &format!(
                r#""{}":{{"X":0.0,"Y":{y},"Angle":0.0,"Scale":1.0}},"{}":{{"X":0.0,"Y":{y},"Angle":0.0,"Scale":0.65}},"{}":{{"X":1000.0,"Y":933.0,"Angle":0.0,"Scale":1.0}},"#,
                slot.on_row(),
                slot.off_row(),
                slot.help_row(),
            );
            let p = slot.cursor_prefix();
            cursor_rows += &format!(
                r#""{p}_W":{{"X0":0.0,"Y0":0.0,"X1":10.0,"Y1":0.0,"X2":0.0,"Y2":10.0}},"{p}_R":{{"X0":0.0,"Y0":0.0,"X1":8.0,"Y1":0.0,"X2":0.0,"Y2":8.0}},"#
            );
        }
        let tbl = |s: &str| format!(r#"{{"exports":[{{"Type":"DataTable","Rows":{{{}}}}}]}}"#, s.trim_end_matches(','));
        let plg = Plg::from_json(br#"{"exports":[{"Type":"PlgAsset","Properties":{"PlgData":{"PlgDatas":[{"Vertices":[{"X":0.0,"Y":0.0,"Z":0.0},{"X":1.0,"Y":0.0,"Z":0.0},{"X":0.0,"Y":1.0,"Z":0.0}],"Indices":[0,1,2],"Colors":[4294967295,4294967295,4294967295],"Name":"Dummy","MinX":0.0,"MinY":0.0,"MaxX":1.0,"MaxY":1.0}]}}}]}"#).unwrap();
        let param = CampParamSystem {
            in_menu_dist: -50.0,
            ao_ita_anim: AnimType::CurveUp2,
            ao_ita_frame: 12,
            ao_ita_wait: 0,
            title_anim: AnimType::CurveUp2,
            title_frame: 12,
            title_wait: 0,
            cursor_on_text_scale: [[1.0, 1.0]; 7],
            cursor_on_cursor_scale: [[1.0, 1.0]; 7],
            cursor_on_cursor_angle: [0.0; 7],
        };
        (
            SystemData {
                plg,
                layout: UiLayout::from_json(tbl(&layout_rows).as_bytes()).unwrap(),
                cursors: TriangularCursor::from_json(tbl(&cursor_rows).as_bytes()).unwrap(),
                param,
            },
            SystemParams::default(),
        )
    }

    #[test]
    fn surface_to_canvas_handles_hidpi_scaling_and_pillarboxing() {
        // 2x HiDPI 1920x1080 logical -> 3840x2160 physical viewport.
        let vp = [0.0, 0.0, 3840.0, 2160.0];
        let pt = surface_to_canvas(960.0, 540.0, 2.0, vp).unwrap();
        assert!((pt[0] - 960.0).abs() < 1e-3);
        assert!((pt[1] - 540.0).abs() < 1e-3);

        // Ultrawide letterbox viewport: x=320..2240; point at logical x=100 falls outside.
        let uw_vp = [320.0, 0.0, 1920.0, 1080.0];
        assert_eq!(surface_to_canvas(100.0, 500.0, 1.0, uw_vp), None);
        assert_eq!(surface_to_canvas(320.0, 540.0, 1.0, uw_vp), Some([0.0, 540.0]));
    }

    #[test]
    fn hit_test_root_respects_rotation_and_selected_priority() {
        let (data, spr) = root_fixture();
        // Rotated tip of SKILL (-28 degrees, selected scale 1.0 -> half-width 150, cos(-28)~0.883, sin(-28)~-0.469).
        let (sin, cos) = (-28.0f32).to_radians().sin_cos();
        let tip = [ROOT_MENU_ORIGIN[0] + 140.0 * cos, ROOT_MENU_ORIGIN[1] + 140.0 * sin];
        assert_eq!(hit_test_root(tip, &data, &spr, RootEntry::Skill), Some(RootEntry::Skill));
        assert_eq!(
            hit_test_root([ROOT_MENU_ORIGIN[0], ROOT_MENU_ORIGIN[1] + 480.0], &data, &spr, RootEntry::Skill),
            Some(RootEntry::System)
        );
        assert_eq!(hit_test_root([100.0, 100.0], &data, &spr, RootEntry::Skill), None);
    }

    #[test]
    fn hit_test_skill_detects_categories_and_scrolled_rows() {
        let apps: Vec<AppRef> = (0..12)
            .map(|i| AppRef { id: format!("a{i}"), name: format!("App {i}") })
            .collect();
        let mut state = SkillState::new(
            vec![Category { name: "Recent".into(), apps: vec![] }, Category { name: "All".into(), apps }],
            8,
        );
        assert_eq!(hit_test_skill([100.0, 210.0], &state), Some(SkillHit::Category(1)));
        state.apply(SkillEvent::NextCategory, 0.0);
        for _ in 0..9 {
            state.apply(SkillEvent::Down, 0.0);
        }
        // Now scrolled (scroll > 0): top visible slot points to `state.scroll()`.
        let scroll = state.scroll();
        assert!(scroll > 0);
        assert_eq!(
            hit_test_skill([skill_layout::LIST_X + 50.0, skill_layout::LIST_Y + 20.0], &state),
            Some(SkillHit::Row(scroll))
        );
        assert_eq!(hit_test_skill([950.0, 500.0], &state), None);
    }

    #[test]
    fn hit_test_system_and_config_cover_rows_and_confirm_modal() {
        let (sys_data, sys_params) = system_fixture();
        let mut sys = SystemState::new();
        assert_eq!(
            hit_test_system([sys_params.menu_anchor[0] + 40.0, sys_params.menu_anchor[1] + 145.0], &sys, &sys_data, &sys_params),
            Some(SystemHit::Entry(2))
        );
        // LOCK confirmation modal blocks underlying rows and hits Cancel/Confirm buttons cleanly.
        for _ in 0..3 {
            sys.apply(SystemEvent::Down);
        }
        sys.apply(SystemEvent::Confirm);
        assert_eq!(hit_test_system([sys_params.menu_anchor[0] + 40.0, sys_params.menu_anchor[1] + 10.0], &sys, &sys_data, &sys_params), None);
        assert_eq!(hit_test_system([700.0, 590.0], &sys, &sys_data, &sys_params), Some(SystemHit::ConfirmCancel));
        assert_eq!(hit_test_system([1100.0, 590.0], &sys, &sys_data, &sys_params), Some(SystemHit::ConfirmOk));

        let cfg = ConfigState::new(stub_snapshot());
        assert_eq!(hit_test_config([200.0, 230.0], &cfg), Some(ConfigHit::Group(0)));
        assert_eq!(hit_test_config([200.0, 230.0 + ROW_STEP_Y * 4.0], &cfg), Some(ConfigHit::Group(4)));
        assert_eq!(hit_test_config([900.0, 230.0], &cfg), None);
    }

    #[test]
    fn hit_test_camp_detects_tabs_rows_and_calendar_days() {
        use p3r_actions::camp::{CalendarDate, CalendarSnapshot, ClipboardEntry, ItemSnapshot};
        use p3r_ui::{CampSnapshot, MotionMode};

        let items: Vec<ClipboardEntry> = (0..12)
            .map(|i| ClipboardEntry { id: format!("{i}"), preview: format!("clip {i}") })
            .collect();
        let st = CampState::new(
            CampScreenKind::Item,
            CampSnapshot::Item(ItemSnapshot { clipboard: items, recent_files: vec![], folders: Default::default() }),
            MotionMode::Balanced,
        );
        let mid = |r: [f32; 4]| [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0];
        for kind in CampScreenKind::ALL {
            for i in 0..kind.tabs().len().min(3) {
                if kind.tabs().len() > 1 {
                    let probe = CampState::new(kind, st.snapshot().clone(), MotionMode::Balanced);
                    assert_eq!(hit_test_camp(mid(camp_layout::tab_rect(kind, i)), &probe), Some(CampHit::Tab(i)), "{kind:?} tab {i}");
                }
            }
        }
        for slot in 0..camp_layout::visible_rows(CampScreenKind::Item) {
            assert_eq!(hit_test_camp(mid(camp_layout::row_rect(CampScreenKind::Item, slot)), &st), Some(CampHit::Row(slot)));
        }

        let cal = CampState::new(
            CampScreenKind::Calendar,
            CampSnapshot::Calendar(CalendarSnapshot {
                today: CalendarDate { year: 2026, month: 12, day: 8 },
                notes: vec![],
            }),
            MotionMode::Balanced,
        );
        for day in 1..=31 {
            assert_eq!(hit_test_camp(mid(camp_layout::day_rect(2026, 12, day)), &cal), Some(CampHit::Day(day)));
        }
    }
}
