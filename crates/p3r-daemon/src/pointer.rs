//! Wayland pointer events and backend-neutral canvas hit-testing (`1920x1080`).
use p3r_actions::camp::days_in_month;
use p3r_data::{root_label_sprite, Spr};
use p3r_ui::camp::layout as camp_layout;
use p3r_ui::config::{layout as config_layout, control, Control};
use p3r_ui::system::{confirm_rects, words};
use p3r_ui::skill::layout as skill_layout;
use p3r_ui::detail::ACTS;
use p3r_ui::{act_rect, beside_at, item_act_rect, quest_act_rect, quest_turn_at, turn_at};
use p3r_ui::{
    neighbour_at, CampScreenKind, CampSnapshot, CampState, ConfigGroup, ConfigState, RootData, RootEntry, SkillState,
    SystemData, SystemParams, SystemState,
};

const CANVAS_W: f32 = 1920.0;
const CANVAS_H: f32 = 1080.0;
const ROOT_MENU_ORIGIN: [f32; 2] = [898.0, 396.0];

/// Coalesced pointer events collected from Wayland `wl_pointer` frames.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointerInput {
    Move { x: f32, y: f32 },
    LeftClick { x: f32, y: f32 },
    /// The left button is let go.
    Release,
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ConfigHit {
    Group(usize),
    /// A row of the open group.
    Row(usize),
    /// The track of a row, and how far along it (0 to 1).
    Level(usize, f32),
    /// The switch or the list of a row.
    Press(usize),
    /// One of the values that stand side by side on a row.
    Pick(usize, i32),
    /// One of the values of the open list, which belongs to this row.
    Choice(usize, i32),
    /// Anywhere else while a list is open.
    Beside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CampHit {
    Tab(usize),
    Row(usize),
    Day(u8),
    /// The next card of Stats, or the one before.
    Turn(bool),
    /// One of the things to do with the window shown large.
    Act(usize),
    /// One of the names at the left of the page of Equip.
    Beside(usize),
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
        let [cancel, confirm] = confirm_rects();
        let hit = |r: [f32; 4]| in_rect(canvas, r[0], r[1], r[2], r[3]);
        return if hit(cancel) {
            Some(SystemHit::ConfirmCancel)
        } else if hit(confirm) {
            Some(SystemHit::ConfirmOk)
        } else {
            None
        };
    }
    // The words crowd each other: the one whose middle line is nearest wins.
    let words = words(state, data, params).ok()?;
    let near = words.iter().enumerate().filter_map(|(i, w)| Some((i, w.hit(canvas)?)));
    near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| SystemHit::Entry(i))
}

/// Tests the open list of values of `Screen::Config`, the names of the pages, or the lines and what stands on them.
pub fn hit_test_config(canvas: [f32; 2], state: &ConfigState) -> Option<ConfigHit> {
    let on = |[x, y, w, h]: [f32; 4]| in_rect(canvas, x, y, w, h);
    let popup = state.popup();
    if !popup.is_empty() {
        return Some(popup.iter().find(|p| on(p.1)).map_or(ConfigHit::Beside, |p| ConfigHit::Choice(state.setting_row(), p.0)));
    }
    let names = if state.in_detail() { config_layout::group_rect } else { config_layout::front_rect };
    if let Some(slot) = (0..ConfigGroup::ALL.len()).find(|slot| on(names(*slot))) {
        return Some(ConfigHit::Group(slot));
    }
    if !state.in_detail() {
        return None;
    }
    // The field to try a key: from there on letters are written in it.
    if state.field().is_some_and(on) {
        return Some(ConfigHit::Row(state.setting_row()));
    }
    let line = state.lines().into_iter().find(|l| on(config_layout::row_rect(l.y)))?;
    // The whole height of the row takes the click, and a little more than the width: the controls are small.
    let within = |[x, _, w, _]: [f32; 4]| (x - 14.0..=x + w + 14.0).contains(&canvas[0]);
    let (i, y) = (line.row, line.y);
    Some(match control(&state.entries()[i]) {
        Control::Track => {
            let [x, _, w, _] = config_layout::track_rect(y);
            if within(config_layout::track_rect(y)) { ConfigHit::Level(i, ((canvas[0] - x) / w).clamp(0.0, 1.0)) } else { ConfigHit::Row(i) }
        }
        Control::Switch if within(config_layout::switch_rect(y)) => ConfigHit::Press(i),
        Control::List if within(config_layout::drop_rect(y)) => ConfigHit::Press(i),
        Control::Parts(list) => (0..list.len()).find(|k| on(config_layout::part_rect(y, *k, list.len()))).map_or(ConfigHit::Row(i), |k| ConfigHit::Pick(i, list[k])),
        _ => ConfigHit::Row(i),
    })
}

/// Tests tabs, list rows, Status power bar, or Calendar grid days in `Screen::Camp(_)`.
pub fn hit_test_camp(canvas: [f32; 2], state: &CampState) -> Option<CampHit> {
    let hit = |r: [f32; 4]| in_rect(canvas, r[0], r[1], r[2], r[3]);
    let kind = state.kind();
    if state.detail().is_open() {
        if let Some(on) = turn_at(state, canvas).filter(|_| matches!(kind, CampScreenKind::Persona | CampScreenKind::Commu)) {
            return Some(CampHit::Turn(on));
        }
        return match kind {
            CampScreenKind::Persona => (0..ACTS.len()).find(|i| hit(act_rect(*i))).map(CampHit::Act),
            CampScreenKind::Item => (0..state.item_acts().len()).find(|i| hit(item_act_rect(*i))).map(CampHit::Act),
            CampScreenKind::Quest => (0..state.quest_acts().len()).find(|i| hit(quest_act_rect(*i))).map(CampHit::Act).or_else(|| quest_turn_at(canvas).map(CampHit::Turn)),
            CampScreenKind::Equip => beside_at(state, canvas).map(CampHit::Beside),
            _ => None,
        };
    }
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
        CampScreenKind::Status if state.stats().on_card() => match state.snapshot() {
            CampSnapshot::Status(s) => neighbour_at(s, state.selected(), canvas).map(CampHit::Turn),
            _ => None,
        },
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
    use p3r_actions::desk::Desk;
    use p3r_data::{AnimType, CampParamSystem, Plg, Spr, SystemSlot, TriangularCursor, UiLayout};
    use p3r_ui::{AppRef, Category, SkillEvent, SystemEvent};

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
        for i in 0..7 {
            sys.apply(SystemEvent::SelectIndex(i));
            for (k, w) in words(&sys, &sys_data, &sys_params).unwrap().iter().enumerate() {
                assert_eq!(hit_test_system(w.centre, &sys, &sys_data, &sys_params), Some(SystemHit::Entry(k)), "{} while {i} is chosen", w.text);
            }
        }
        sys.apply(SystemEvent::SelectIndex(0));
        // LOCK confirmation modal blocks underlying rows and hits Cancel/Confirm buttons cleanly.
        for _ in 0..3 {
            sys.apply(SystemEvent::Down);
        }
        sys.apply(SystemEvent::Confirm);
        assert_eq!(hit_test_system([sys_params.menu_anchor[0] + 40.0, sys_params.menu_anchor[1] + 10.0], &sys, &sys_data, &sys_params), None);
        assert_eq!(hit_test_system([700.0, 610.0], &sys, &sys_data, &sys_params), Some(SystemHit::ConfirmCancel));
        assert_eq!(hit_test_system([1100.0, 610.0], &sys, &sys_data, &sys_params), Some(SystemHit::ConfirmOk));

        let mid = |r: [f32; 4]| [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0];
        let mut cfg = ConfigState::at_group(Desk::default(), ConfigGroup::Pointer);
        for i in 0..ConfigGroup::ALL.len() {
            assert_eq!(hit_test_config(mid(config_layout::front_rect(i)), &cfg), Some(ConfigHit::Group(i)));
        }
        assert_eq!(hit_test_config([1200.0, 240.0], &cfg), None, "no line of the page that is not there yet");
        cfg.apply(p3r_ui::ConfigEvent::Confirm);
        for i in 0..ConfigGroup::ALL.len() {
            assert_eq!(hit_test_config(mid(config_layout::group_rect(i)), &cfg), Some(ConfigHit::Group(i)));
        }
        assert_eq!(hit_test_config([1700.0, 300.0], &cfg), None, "Makoto");
        let ys: Vec<f32> = cfg.lines().iter().map(|l| l.y).collect();
        let [x, y, w, _] = config_layout::track_rect(ys[0]);
        assert_eq!(hit_test_config([x + w / 2.0, y], &cfg), Some(ConfigHit::Level(0, 0.5)));
        assert_eq!(hit_test_config([x + w + 5.0, y], &cfg), Some(ConfigHit::Level(0, 1.0)), "the end is easy to reach");
        assert_eq!(hit_test_config([500.0, ys[0] - 10.0], &cfg), None, "the heading is no line");
        assert_eq!(hit_test_config(mid(config_layout::part_rect(ys[2], 1, 2)), &cfg), Some(ConfigHit::Pick(2, 1)));
        assert_eq!(hit_test_config(mid(config_layout::switch_rect(ys[4])), &cfg), Some(ConfigHit::Press(4)));
        // What is clicked is what is seen, also when the last line is chosen.
        cfg.apply(p3r_ui::ConfigEvent::SelectRow(cfg.entries().len() - 1));
        for l in cfg.lines() {
            assert_eq!(hit_test_config([500.0, l.y + 30.0], &cfg), Some(ConfigHit::Row(l.row)));
        }
        let mut board = ConfigState::at_group(Desk::default(), ConfigGroup::Keyboard);
        assert_eq!(hit_test_config(mid(board.field().unwrap()), &board), None);
        board.apply(p3r_ui::ConfigEvent::Confirm);
        assert_eq!(hit_test_config(mid(board.field().unwrap()), &board), Some(ConfigHit::Row(0)), "to write in the field");
        // An open list lies over the lines and takes every click.
        let mut away = ConfigState::at_group(Desk::default(), ConfigGroup::Away);
        away.apply(p3r_ui::ConfigEvent::Confirm);
        assert_eq!(hit_test_config(mid(config_layout::drop_rect(away.lines()[0].y)), &away), Some(ConfigHit::Press(0)));
        away.apply(p3r_ui::ConfigEvent::Confirm);
        for (v, r, _) in away.popup() {
            assert_eq!(hit_test_config(mid(r), &away), Some(ConfigHit::Choice(0, v)));
        }
        assert_eq!(hit_test_config(mid(config_layout::group_rect(0)), &away), Some(ConfigHit::Beside));
    }

    #[test]
    fn the_mouse_finds_the_devices_and_the_acts_on_an_open_page() {
        use p3r_actions::camp::{BluetoothDevice, ClipboardEntry, EquipSnapshot, ItemSnapshot};
        use p3r_actions::settings::{AudioState, DisplayState};
        use p3r_ui::{CampEvent::*, CampSnapshot};
        let mid = |r: [f32; 4]| [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0];
        let bluetooth = (0..14)
            .map(|i| BluetoothDevice { mac: format!("{i}"), name: format!("Thing {i}"), connected: false, paired: true, battery: None, sort: "phone".into() })
            .collect();
        let gear = EquipSnapshot {
            audio: Ok(AudioState { volume_pct: 50, muted: false, sink_name: "A".into() }),
            sinks: vec![], mics: vec![], display: Ok(DisplayState::default()), bluetooth,
        };
        let mut st = CampState::new(CampScreenKind::Equip, CampSnapshot::Equip(gear));
        for e in [SelectTab(2), SelectRow(2), Info] {
            let _ = st.apply(e);
        }
        assert!(st.detail().is_open());
        let (all, at) = st.beside();
        let n = all.len();
        assert_eq!(n, 14);
        for _ in at..n {
            let (_, at) = st.beside();
            let seen: Vec<usize> = (0..10).filter_map(|i| match hit_test_camp(mid(p3r_ui::beside_rect(i)), &st) { Some(CampHit::Beside(d)) => Some(d), _ => None }).collect();
            assert!(seen.len() == 10 && seen.contains(&at), "{at} is not among {seen:?}");
            let _ = st.apply(Down);
        }
        // What is clicked is what is shown.
        let Some(CampHit::Beside(d)) = hit_test_camp(mid(p3r_ui::beside_rect(3)), &st) else { panic!("a name") };
        let _ = st.apply(Choose(d));
        assert_eq!(st.beside().1, d);
        assert_eq!(hit_test_camp([1500.0, 300.0], &st), None);

        let clipboard = vec![ClipboardEntry { id: "1".into(), preview: "https://persona.atlus.com".into() }];
        let mut st = CampState::new(CampScreenKind::Item, CampSnapshot::Item(ItemSnapshot { clipboard, ..Default::default() }));
        let _ = st.apply(Info);
        let acts = st.item_acts().len();
        assert_eq!(acts, 2);
        for i in 0..acts {
            assert_eq!(hit_test_camp(mid(p3r_ui::item_act_rect(i)), &st), Some(CampHit::Act(i)));
        }
        assert_eq!(hit_test_camp(mid(p3r_ui::item_act_rect(acts)), &st), None);
    }

    #[test]
    fn hit_test_camp_detects_tabs_rows_and_calendar_days() {
        use p3r_actions::camp::{CalendarDate, CalendarSnapshot, ClipboardEntry, ItemSnapshot};
        use p3r_ui::CampSnapshot;

        let items: Vec<ClipboardEntry> = (0..12)
            .map(|i| ClipboardEntry { id: format!("{i}"), preview: format!("clip {i}") })
            .collect();
        let st = CampState::new(
            CampScreenKind::Item,
            CampSnapshot::Item(ItemSnapshot { clipboard: items, recent_files: vec![], folders: Default::default() }),
        );
        let mid = |r: [f32; 4]| [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0];
        for kind in CampScreenKind::ALL {
            for i in 0..kind.tabs().len().min(3) {
                if kind.tabs().len() > 1 {
                    let probe = CampState::new(kind, st.snapshot().clone());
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
                synced: None,
                today: CalendarDate { year: 2026, month: 12, day: 8 },
                notes: vec![],
            }),
        );
        for day in 1..=31 {
            assert_eq!(hit_test_camp(mid(camp_layout::day_rect(2026, 12, day)), &cal), Some(CampHit::Day(day)));
        }
    }
}
