use p3r_actions::system::PowerAction;
use p3r_data::{CampParamSystem, Plg, SystemSlot, TriangularCursor, UiLayout};
use p3r_ui::{
    system_scene, ConfirmChoice, SceneError, SystemData, SystemEntryKind, SystemEvent,
    SystemOutcome, SystemParams, SystemState, SYSTEM_ENTRIES,
};

fn poly(name: &str, min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> String {
    format!(
        r#"{{"Vertices":[{{"X":{min_x},"Y":{min_y},"Z":0.0}},{{"X":{max_x},"Y":{min_y},"Z":0.0}},{{"X":{min_x},"Y":{max_y},"Z":0.0}}],"Indices":[0,1,2],"Colors":[4294967295,4294967295,4294967295],"Name":"{name}","MinX":{min_x},"MinY":{min_y},"MaxX":{max_x},"MaxY":{max_y}}}"#
    )
}

fn system_data(include_system_poly: bool) -> SystemData {
    let mut polys = vec![
        poly("blue", -561.0, 1081.0, -627.0, 691.0),
        poly("white", -1017.0, 1013.0, -609.0, 593.0),
    ];
    if include_system_poly {
        polys.push(poly("SYSTEM", -1256.0, 336.0, 560.0, 1461.0));
    }
    let plg_json = format!(
        r#"{{"exports":[{{"Type":"PlgAsset","Properties":{{"PlgData":{{"PlgDatas":[{}]}}}}}}]}}"#,
        polys.join(",")
    );
    let plg = Plg::from_json(plg_json.as_bytes()).unwrap();

    // Realistic offsets/scales matching DT_UILayout_CampSystem (L10N/en)
    let on_data = [
        (0.0, -20.0, -7.0, 1.0),
        (6.0, 55.0, 1.0, 1.0),
        (50.0, 125.0, -6.0, 1.0),
        (140.0, 205.0, 2.0, 1.0),
        (80.0, 265.0, -4.0, 1.0),
        (110.0, 335.0, 2.0, 1.0),
        (0.0, 420.0, 7.0, 1.0),
    ];
    let off_data = [
        (-30.0, 0.0, -7.0, 0.65),
        (6.0, 55.0, 1.0, 0.70),
        (50.0, 125.0, -6.0, 0.65),
        (140.0, 205.0, 2.0, 0.60),
        (80.0, 265.0, -4.0, 0.70),
        (110.0, 335.0, 2.0, 0.68),
        (0.0, 420.0, 7.0, 0.60),
    ];
    let help_x = [1626.0, 1531.0, 1600.0, 1596.0, 1607.0, 1605.0, 1449.0];

    let mut layout_rows = String::new();
    let mut cursor_rows = String::new();
    for (i, slot) in SystemSlot::ALL.iter().enumerate() {
        let (on_x, on_y, on_a, on_s) = on_data[i];
        let (off_x, off_y, off_a, off_s) = off_data[i];
        layout_rows += &format!(
            r#""{}":{{"X":{on_x},"Y":{on_y},"Angle":{on_a},"Scale":{on_s}}},"{}":{{"X":{off_x},"Y":{off_y},"Angle":{off_a},"Scale":{off_s}}},"{}":{{"X":{},"Y":933.0,"Angle":0.0,"Scale":1.0}},"#,
            slot.on_row(),
            slot.off_row(),
            slot.help_row(),
            help_x[i]
        );
        let p = slot.cursor_prefix();
        let shift = i as f32 * 10.0;
        cursor_rows += &format!(
            r#""{p}_W":{{"X0":{},"Y0":-100.0,"X1":132.0,"Y1":39.0,"X2":-159.0,"Y2":49.0}},"{p}_R":{{"X0":{},"Y0":-86.0,"X1":132.0,"Y1":47.0,"X2":-162.0,"Y2":39.0}},"#,
            250.0 + shift,
            260.0 + shift
        );
    }
    let table = |r: &str| {
        format!(
            r#"{{"exports":[{{"Type":"DataTable","Rows":{{{}}}}}]}}"#,
            r.trim_end_matches(',')
        )
    };
    let layout = UiLayout::from_json(table(&layout_rows).as_bytes()).unwrap();
    let cursors = TriangularCursor::from_json(table(&cursor_rows).as_bytes()).unwrap();

    let param_row = r#"{
      "SystemTopInMenuDist": -50.0,
      "SystemTopInAoItaAnimType": "EOneAnimType::CurveUp2",
      "SystemTopInAoItaFrame": 12,
      "SystemTopInAoItaWait": 0,
      "SystemTopInTitleAnimType": "EOneAnimType::CurveUp2",
      "SystemTopInTitleFrame": 12,
      "SystemTopInTitleWait": 0,
      "Edit_CursorOn_Tutorial_Text_Scale": {"X": 0.95, "Y": 0.92},
      "Edit_CursorOn_Tutorial_Cursor_Scale": {"X": 1.5, "Y": 1.3},
      "Edit_CursorOn_Config_Text_Scale": {"X": 0.9, "Y": 0.9},
      "Edit_CursorOn_Config_Cursor_Scale": {"X": 1.5, "Y": 1.3},
      "Edit_CursorOn_Dictionary_Text_Scale": {"X": 0.9, "Y": 0.9},
      "Edit_CursorOn_Dictionary_Cursor_Scale": {"X": 1.4, "Y": 1.1},
      "Edit_CursorOn_DataLoad_Text_Scale": {"X": 0.95, "Y": 0.95},
      "Edit_CursorOn_DataLoad_Cursor_Scale": {"X": 1.3, "Y": 1.0},
      "Edit_CursorOn_DataSave_Text_Scale": {"X": 0.95, "Y": 0.95},
      "Edit_CursorOn_DataSave_Cursor_Scale": {"X": 1.2, "Y": 1.1},
      "Edit_CursorOn_RollBack_Text_Scale": {"X": 0.9, "Y": 0.9},
      "Edit_CursorOn_RollBack_Cursor_Scale": {"X": 1.3, "Y": 1.3},
      "Edit_CursorOn_ReturnToTitle_Text_Scale": {"X": 0.75, "Y": 0.75},
      "Edit_CursorOn_ReturnToTitle_Cursor_Scale": {"X": 1.3, "Y": 1.0},
      "Edit_CursorOn_Tutorial_Cursor_Angle": 12.5,
      "Edit_CursorOn_Config_Cursor_Angle": 12.0,
      "Edit_CursorOn_Dictionary_Cursor_Angle": 5.0,
      "Edit_CursorOn_DataLoad_Cursor_Angle": 8.0,
      "Edit_CursorOn_DataSave_Cursor_Angle": 10.0,
      "Edit_CursorOn_RollBack_Cursor_Angle": 8.0,
      "Edit_CursorOn_ReturnToTitle_Cursor_Angle": 11.0
    }"#;
    let param = CampParamSystem::from_json(
        format!(r#"{{"exports":[{{"Type":"DataTable","Rows":{{"NewRow":{param_row}}}}}]}}"#)
            .as_bytes(),
    )
    .unwrap();

    SystemData {
        plg,
        layout,
        cursors,
        param,
    }
}

fn params() -> SystemParams {
    SystemParams::default()
}

#[test]
fn up_and_down_wrap_across_7_slots() {
    let mut s = SystemState::new();
    assert_eq!(s.selected(), 0);
    assert_eq!(s.selected_entry().slot, SystemSlot::Tutorial);
    assert_eq!(s.selected_entry().label, "SHORTCUTS");

    assert_eq!(s.apply(SystemEvent::Up), SystemOutcome::None);
    assert_eq!(s.selected(), 6);
    assert_eq!(s.selected_entry().slot, SystemSlot::BackToTitle);
    assert_eq!(s.selected_entry().label, "SHUT DOWN");

    assert_eq!(s.apply(SystemEvent::Down), SystemOutcome::None);
    assert_eq!(s.selected(), 0);

    for expected_idx in 1..=6 {
        s.apply(SystemEvent::Down);
        assert_eq!(s.selected(), expected_idx);
        assert_eq!(s.selected_entry().slot, SystemSlot::ALL[expected_idx]);
    }
    s.apply(SystemEvent::Down);
    assert_eq!(s.selected(), 0);
}

#[test]
fn confirm_on_config_and_shortcuts_returns_open_outcomes() {
    let mut s = SystemState::new();
    assert_eq!(s.apply(SystemEvent::Confirm), SystemOutcome::OpenShortcuts);
    assert!(s.pending_confirm().is_none());

    s.apply(SystemEvent::Down);
    assert_eq!(s.selected_entry().label, "CONFIG");
    assert_eq!(s.apply(SystemEvent::Confirm), SystemOutcome::OpenConfig);
    assert!(s.pending_confirm().is_none());
}

#[test]
fn power_actions_require_explicit_confirm_and_default_to_cancel() {
    let mut s = SystemState::new();
    // Move to LOCK (index 2)
    for _ in 0..2 {
        s.apply(SystemEvent::Down);
    }
    assert_eq!(s.selected_entry().label, "LOCK");
    assert_eq!(
        s.selected_entry().kind,
        SystemEntryKind::Power(PowerAction::Lock)
    );

    // Double-Enter on LOCK: first opens confirm defaulting to Cancel; second cancels.
    assert_eq!(s.apply(SystemEvent::Confirm), SystemOutcome::None);
    let pending = s.pending_confirm().expect("confirm dialog must open");
    assert_eq!(pending.action, PowerAction::Lock);
    assert_eq!(pending.choice, ConfirmChoice::Cancel);
    assert!(!pending.prompt.is_empty());

    assert_eq!(s.apply(SystemEvent::Confirm), SystemOutcome::None);
    assert!(
        s.pending_confirm().is_none(),
        "second Enter on default Cancel must close dialog without executing"
    );

    // Enter -> Right -> Enter executes Lock and clears confirm.
    assert_eq!(s.apply(SystemEvent::Confirm), SystemOutcome::None);
    assert_eq!(s.apply(SystemEvent::Right), SystemOutcome::None);
    assert_eq!(
        s.pending_confirm().unwrap().choice,
        ConfirmChoice::Confirm
    );
    assert_eq!(
        s.apply(SystemEvent::Confirm),
        SystemOutcome::ExecutePower(PowerAction::Lock)
    );
    assert!(s.pending_confirm().is_none());

    // All 4 power actions default to Cancel and toggle via Left/Right/Up/Down.
    for (idx, expected_action) in [
        (2, PowerAction::Lock),
        (3, PowerAction::Sleep),
        (4, PowerAction::LogOut),
        (5, PowerAction::Restart),
        (6, PowerAction::ShutDown),
    ] {
        while s.selected() != idx {
            s.apply(SystemEvent::Down);
        }
        assert_eq!(s.apply(SystemEvent::Confirm), SystemOutcome::None);
        assert_eq!(
            s.pending_confirm().unwrap().choice,
            ConfirmChoice::Cancel,
            "default choice must be Cancel for {expected_action:?}"
        );
        assert_eq!(
            s.pending_confirm().unwrap().action,
            expected_action
        );
        s.apply(SystemEvent::Down);
        assert_eq!(s.pending_confirm().unwrap().choice, ConfirmChoice::Confirm);
        s.apply(SystemEvent::Left);
        assert_eq!(s.pending_confirm().unwrap().choice, ConfirmChoice::Cancel);
        s.apply(SystemEvent::Up);
        assert_eq!(s.pending_confirm().unwrap().choice, ConfirmChoice::Confirm);
        assert_eq!(
            s.apply(SystemEvent::Confirm),
            SystemOutcome::ExecutePower(expected_action)
        );
        assert!(s.pending_confirm().is_none());
    }
}

#[test]
fn escape_cancels_confirm_dialog_before_exiting_system_screen() {
    let mut s = SystemState::new();
    for _ in 0..3 {
        s.apply(SystemEvent::Down);
    }
    assert_eq!(s.apply(SystemEvent::Confirm), SystemOutcome::None);
    s.apply(SystemEvent::Right);
    assert_eq!(
        s.pending_confirm().unwrap().choice,
        ConfirmChoice::Confirm
    );

    // Back cancels the confirmation dialog and keeps us on SYSTEM screen.
    assert_eq!(s.apply(SystemEvent::Back), SystemOutcome::None);
    assert!(s.pending_confirm().is_none());
    assert_eq!(s.selected(), 3);

    // Next Back leaves SYSTEM screen.
    assert_eq!(s.apply(SystemEvent::Back), SystemOutcome::Back);
}

#[test]
fn system_scene_uses_table_on_off_offsets_wedges_and_help_y_933() {
    let data = system_data(true);
    let p = params();
    let mut s = SystemState::new();
    s.apply(SystemEvent::Down); // CONFIG (index 1)

    let sc = system_scene(&s, &data, &p).unwrap();

    assert_eq!(p.plg_unit_scale, 1.0, "SYSTEM PLG polygons are 1:1 canvas-pixel geometry");

    // Backdrop, 1:1 PLG polygons (blue -> white + white border rects -> SYSTEM in dark ink).
    let pos_of = |name: &str| {
        sc.shapes
            .iter()
            .position(|i| i.name == name)
            .unwrap_or_else(|| panic!("missing shape {name}"))
    };
    let backdrop_idx = pos_of("system:backdrop");
    let blue_idx = pos_of("plg:blue");
    let white_idx = pos_of("plg:white");
    let white_left_idx = pos_of("system:white_left");
    let white_bottom_idx = pos_of("system:white_bottom");
    let system_idx = pos_of("plg:SYSTEM");
    assert!(backdrop_idx < blue_idx && blue_idx < white_idx);
    assert!(white_idx < white_left_idx && white_left_idx < system_idx);
    assert!(white_idx < white_bottom_idx && white_bottom_idx < system_idx);

    assert_eq!(sc.shapes[backdrop_idx].vertices[0].rgba, [12, 24, 68, 200]);
    assert_eq!(sc.shapes[blue_idx].vertices[0].rgba, [14, 28, 76, 245]);
    assert_eq!(sc.shapes[white_idx].vertices[0].rgba, [255, 255, 255, 255]);
    assert_eq!(sc.shapes[white_left_idx].vertices[0].rgba, [255, 255, 255, 255]);
    assert_eq!(sc.shapes[white_bottom_idx].vertices[0].rgba, [255, 255, 255, 255]);
    assert_eq!(sc.shapes[system_idx].vertices[0].rgba, [0, 0, 0, 255]);
    assert_eq!(p.label_tint, [106, 248, 253, 255]);
    assert_eq!(p.label_tint_selected, [254, 0, 0, 255]);
    assert_eq!(p.wedge_white, [255, 255, 255, 255]);
    assert_eq!(p.wedge_red, [250, 29, 73, 255]);

    // Verify 1:1 placement spans the SYSTEM layout region without floating at x > 900 only.
    let x_bounds = |idx: usize| -> (f32, f32) {
        sc.shapes[idx]
            .vertices
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(mn, mx), v| {
                (mn.min(v.pos[0]), mx.max(v.pos[0]))
            })
    };
    let (blue_x0, blue_x1) = x_bounds(blue_idx);
    let (white_x0, white_x1) = x_bounds(white_idx);
    let (sys_x0, sys_x1) = x_bounds(system_idx);
    assert!(blue_x0 < 900.0 && blue_x1 > 1920.0, "blue x=[{blue_x0}, {blue_x1}]");
    assert!(white_x0 < 400.0 && white_x1 > 1920.0, "white x=[{white_x0}, {white_x1}]");
    assert!(sys_x0 < 300.0 && sys_x1 > 1500.0, "SYSTEM x=[{sys_x0}, {sys_x1}]");

    assert_eq!(sc.shapes[white_left_idx].vertices[0].pos, [0.0, 0.0]);
    assert_eq!(sc.shapes[white_left_idx].vertices[3].pos, [340.0, 1080.0]);
    assert_eq!(sc.shapes[white_bottom_idx].vertices[0].pos, [0.0, 1015.0]);
    assert_eq!(sc.shapes[white_bottom_idx].vertices[3].pos, [1920.0, 1080.0]);

    // Wedges: _R outer backing then _W inner white foreground at menu_anchor + selected ON row (CONFIG: 6.0, 55.0).
    let w_idx = sc
        .shapes
        .iter()
        .position(|i| i.name.contains("wedge_white"))
        .expect("missing wedge_white");
    let r_idx = sc
        .shapes
        .iter()
        .position(|i| i.name.contains("wedge_red"))
        .expect("missing wedge_red");
    assert!(r_idx < w_idx, "_R outer backing wedge must be emitted before _W inner white wedge");

    let on_cfg = data.layout.row("SYSTEM_ITEM_ON_CONFIG").unwrap();
    let cur_w = data.cursors.row("SYSTEM_CONFIG_W").unwrap();
    let cur_r = data.cursors.row("SYSTEM_CONFIG_R").unwrap();
    assert_eq!(
        sc.shapes[w_idx].vertices[0].pos,
        [
            p.menu_anchor[0] + on_cfg.x + cur_w[0][0],
            p.menu_anchor[1] + on_cfg.y + cur_w[0][1]
        ]
    );
    assert_eq!(
        sc.shapes[r_idx].vertices[0].pos,
        [
            p.menu_anchor[0] + on_cfg.x + cur_r[0][0],
            p.menu_anchor[1] + on_cfg.y + cur_r[0][1]
        ]
    );
    assert_eq!(sc.shapes[w_idx].vertices[0].rgba, p.wedge_white);
    assert_eq!(sc.shapes[r_idx].vertices[0].rgba, p.wedge_red);

    // 7 slot TextRuns: selected uses ON row, unselected use OFF rows.
    let items: Vec<_> = sc.texts.iter().filter(|t| t.role == "system_item").collect();
    assert_eq!(items.len(), 7);
    assert_eq!(items.iter().filter(|t| t.selected).count(), 1);
    let sel_text = items[1];
    let unsel_text = items[0];
    assert!(sel_text.selected);
    assert_eq!(sel_text.text, "CONFIG");
    assert_eq!(
        (sel_text.x, sel_text.y),
        (p.menu_anchor[0] + on_cfg.x, p.menu_anchor[1] + on_cfg.y)
    );
    assert_eq!(sel_text.color, p.label_tint_selected);

    let off_tut = data.layout.row("SYSTEM_ITEM_OFF_TUTORIAL").unwrap();
    assert!(!unsel_text.selected);
    assert_eq!(unsel_text.text, "SHORTCUTS");
    assert_eq!(
        (unsel_text.x, unsel_text.y),
        (p.menu_anchor[0] + off_tut.x, p.menu_anchor[1] + off_tut.y)
    );
    // SHORTCUTS lies partly under CONFIG's cursor here; a label away from it keeps the table's tint.
    assert_eq!(unsel_text.color, p3r_ui::system::LABEL_OVER_CURSOR);
    assert_eq!(items[4].color, p.label_tint);
    assert!(
        (unsel_text.px - sel_text.px * off_tut.scale).abs() < 1e-3,
        "OFF text px ({}) should equal ON px ({}) * off.scale ({})",
        unsel_text.px,
        sel_text.px,
        off_tut.scale
    );

    // Help line at Y == 933.0, safely clamped inside 1920.0, over a dark navy pill for contrast against SYSTEM/white.
    let help = sc.texts.iter().find(|t| t.role == "help").unwrap();
    assert_eq!(help.y, 933.0);
    assert_eq!(help.text, SYSTEM_ENTRIES[1].help);
    assert!(help.x >= 0.0 && help.x + help.max_width <= 1920.0);
    assert_eq!(help.color, [255, 255, 255, 255]);
    let help_bar = sc
        .shapes
        .iter()
        .find(|s| s.name == "system:help_bar")
        .expect("missing system:help_bar");
    assert_eq!(help_bar.vertices[0].rgba, [12, 22, 56, 235]);
    assert!(help_bar.vertices[0].pos[0] <= help.x && help_bar.vertices[3].pos[0] >= help.x + help.max_width);

    // Confirmation modal scene items & Cancel/Confirm highlights.
    s.apply(SystemEvent::Down); // LOCK
    s.apply(SystemEvent::Confirm);
    let modal_cancel = system_scene(&s, &data, &p).unwrap();
    assert!(modal_cancel
        .texts
        .iter()
        .any(|t| t.role == "confirm_prompt" && !t.text.is_empty()));
    let cancel_btn = modal_cancel
        .texts
        .iter()
        .find(|t| t.role == "confirm_button" && t.text == "Cancel")
        .unwrap();
    let confirm_btn = modal_cancel
        .texts
        .iter()
        .find(|t| t.role == "confirm_button" && t.text == "Confirm")
        .unwrap();
    assert!(cancel_btn.selected);
    assert!(!confirm_btn.selected);
    assert!(modal_cancel
        .shapes
        .iter()
        .any(|i| i.name.starts_with("confirm:")));

    s.apply(SystemEvent::Right);
    let modal_confirm = system_scene(&s, &data, &p).unwrap();
    let cancel_btn2 = modal_confirm
        .texts
        .iter()
        .find(|t| t.role == "confirm_button" && t.text == "Cancel")
        .unwrap();
    let confirm_btn2 = modal_confirm
        .texts
        .iter()
        .find(|t| t.role == "confirm_button" && t.text == "Confirm")
        .unwrap();
    assert!(!cancel_btn2.selected);
    assert!(confirm_btn2.selected);
}

#[test]
fn missing_table_row_returns_scene_error() {
    let p = params();
    let s = SystemState::new();

    // Missing polygon ("SYSTEM")
    let no_sys_poly = system_data(false);
    let err_poly = system_scene(&s, &no_sys_poly, &p).unwrap_err();
    assert_eq!(err_poly, SceneError::MissingPolygon("SYSTEM".into()));

    // Missing layout row
    let mut no_layout = system_data(true);
    no_layout.layout =
        UiLayout::from_json(br#"{"exports":[{"Type":"DataTable","Rows":{}}]}"#).unwrap();
    let err_layout = system_scene(&s, &no_layout, &p).unwrap_err();
    assert!(
        matches!(err_layout, SceneError::MissingRow(_)),
        "expected MissingRow, got {err_layout:?}"
    );

    // Missing cursor row
    let mut no_cursor = system_data(true);
    no_cursor.cursors =
        TriangularCursor::from_json(br#"{"exports":[{"Type":"DataTable","Rows":{}}]}"#).unwrap();
    let err_cursor = system_scene(&s, &no_cursor, &p).unwrap_err();
    assert!(
        matches!(err_cursor, SceneError::MissingRow(_)),
        "expected MissingRow, got {err_cursor:?}"
    );
}

#[test]
fn shut_down_is_last_and_asks_first() {
    let labels: Vec<&str> = SYSTEM_ENTRIES.iter().map(|e| e.label).collect();
    assert_eq!(labels, ["SHORTCUTS", "CONFIG", "LOCK", "SLEEP", "LOG OUT", "RESTART", "SHUT DOWN"]);
    let mut s = SystemState::new();
    s.apply(SystemEvent::SelectIndex(6));
    assert_eq!(s.apply(SystemEvent::Confirm), SystemOutcome::None);
    let p = s.pending_confirm().unwrap();
    assert_eq!((p.prompt.as_str(), p.choice), ("Shut down the computer?", ConfirmChoice::Cancel));
    assert_eq!(s.apply(SystemEvent::Confirm), SystemOutcome::None, "a double Enter cancels");
    s.apply(SystemEvent::Confirm);
    s.apply(SystemEvent::Right);
    assert_eq!(s.apply(SystemEvent::Confirm), SystemOutcome::ExecutePower(PowerAction::ShutDown));
}

#[test]
fn the_shortcuts_page_names_only_keys_the_session_binds() {
    let kdl = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../session/p3r-niri.kdl")).unwrap();
    let bound = |key: &str| {
        let key = key.replace("Super", "Mod").replace("Enter", "Return");
        kdl.lines().any(|l| l.trim_start().split_whitespace().next() == Some(key.as_str()))
    };
    let mut seen = 0;
    for (keys, _) in p3r_ui::config::SHORTCUT_BINDINGS {
        for key in keys.split(" / ").filter(|k| k.starts_with("Super+")) {
            assert!(bound(key), "{key} is not in p3r-niri.kdl");
            seen += 1;
        }
    }
    assert!(seen >= 10, "only {seen} session keys are listed");
    for key in ["Super+Space", "Super+D", "Super+N", "Super+S", "Super+Escape"] {
        let rows = p3r_ui::config::SHORTCUT_BINDINGS.iter().filter(|(k, _)| k.split(" / ").any(|k| k == key)).count();
        assert_eq!(rows, 1, "{key}");
    }
}

#[test]
fn a_label_under_the_cursor_stays_readable_on_white_and_on_navy() {
    let data = system_data(true);
    let p = params();
    let mut s = SystemState::new();
    while s.selected_entry().label != "SHUT DOWN" {
        s.apply(SystemEvent::Down);
    }
    let sc = system_scene(&s, &data, &p).unwrap();
    let colour = |label: &str| sc.texts.iter().find(|t| t.role == "system_item" && t.text == label).unwrap().color;
    assert_ne!(colour("RESTART"), p.label_tint, "cyan on the white cursor cannot be read");
    assert_eq!(colour("LOCK"), p.label_tint, "labels away from the cursor keep the game's cyan");

    let lum = |c: [u8; 4]| {
        let f = |v: u8| { let v = v as f32 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
        0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
    };
    let contrast = |a, b| { let (a, b) = (lum(a), lum(b)); (a.max(b) + 0.05) / (a.min(b) + 0.05) };
    for back in [p.wedge_white, [13, 26, 92, 255]] {
        assert!(contrast(colour("RESTART"), back) >= 3.0, "{back:?}: {}", contrast(colour("RESTART"), back));
    }
}
