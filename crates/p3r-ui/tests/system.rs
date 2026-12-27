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
    for n in 0..10 {
        polys.push(poly(&format!("Top_Num_{n}"), -365.0, 11.0, -42.0, 181.0));
    }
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

fn bounds(s: &p3r_ui::SceneItem) -> [f32; 4] {
    s.vertices.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, v| {
        [b[0].min(v.pos[0]), b[1].min(v.pos[1]), b[2].max(v.pos[0]), b[3].max(v.pos[1])]
    })
}

#[test]
fn makoto_stands_before_the_disc_and_the_title_and_behind_the_words() {
    use p3r_ui::Piece;
    let sc = system_scene(&SystemState::new(), &system_data(true), &params()).unwrap();
    let plg: Vec<&str> = sc.under.iter().filter_map(|p| if let Piece::Plg { name, .. } = p { Some(*name) } else { None }).collect();
    assert_eq!(plg, ["blue", "white", "SYSTEM"]);
    // Left of the disc and below it the white goes on to the edge of the screen.
    let plates: Vec<_> = sc.under.iter().filter_map(|p| if let Piece::Plate(s) = p { Some(bounds(s)) } else { None }).collect();
    assert!(plates.iter().any(|b| b[0] <= 0.0 && b[1] <= 0.0 && b[3] >= 1080.0));
    assert!(plates.iter().any(|b| b[0] <= 0.0 && b[2] >= 1920.0 && b[3] >= 1080.0));
    assert!(sc.shapes.iter().any(|s| s.name == "item:LOCK"));
}

#[test]
fn every_entry_is_spelled_at_its_place_and_the_chosen_one_is_larger() {
    let data = system_data(true);
    let p = params();
    let mut s = SystemState::new();
    s.apply(SystemEvent::Down); // CONFIG
    let words = p3r_ui::system::words(&s, &data, &p).unwrap();
    assert_eq!(words.map(|w| w.text), SYSTEM_ENTRIES.map(|e| e.label));
    let on = data.layout.row("SYSTEM_ITEM_ON_CONFIG").unwrap();
    assert_eq!((words[1].centre, words[1].angle), ([p.menu_anchor[0] + on.x, p.menu_anchor[1] + on.y], on.angle));
    let off = data.layout.row("SYSTEM_ITEM_OFF_TUTORIAL").unwrap();
    assert_eq!((words[0].centre, words[0].angle), ([p.menu_anchor[0] + off.x, p.menu_anchor[1] + off.y], off.angle));
    assert!(words[1].cap[1] > words[2].cap[1] * 1.2);
    let sc = system_scene(&s, &data, &p).unwrap();
    for e in SYSTEM_ENTRIES {
        let item = sc.shapes.iter().find(|i| i.name == format!("item:{}", e.label)).expect(e.label);
        // Every letter is there: a missing one would leave the word too narrow.
        let b = bounds(item);
        let letters = e.label.chars().filter(|c| *c != ' ').count() as f32;
        assert!(b[2] - b[0] > letters * 24.0, "{}: {b:?}", e.label);
        assert!(b[0] > 620.0 && b[2] < 1920.0 && b[1] > 0.0 && b[3] < 900.0, "{}: {b:?}", e.label);
    }
}

#[test]
fn the_cursor_is_pink_then_white_and_turns_the_word_red_on_it_and_black_beside_it() {
    let data = system_data(true);
    let p = params();
    for i in 0..SYSTEM_ENTRIES.len() {
        let mut s = SystemState::new();
        s.apply(SystemEvent::SelectIndex(i));
        let sc = system_scene(&s, &data, &p).unwrap();
        let at = |n: &str| sc.shapes.iter().position(|x| x.name == n).unwrap_or_else(|| panic!("{n} missing"));
        let label = SYSTEM_ENTRIES[i].label;
        let (r, w, black, red) = (at("cursor_pink"), at("cursor_white"), at(&format!("item:{label}")), at("item_on_cursor"));
        assert!(r < w && w < black && black < red);
        assert_eq!(sc.shapes[black].vertices[0].rgba, [0, 0, 0, 255]);
        assert!(sc.shapes[red].vertices[0].rgba[0] > 240 && sc.shapes[red].vertices[0].rgba[1] < 10);
        // Every other word lies under the cursor in cyan and is drawn again on the white where they meet.
        assert!(sc.shapes.iter().take(r).filter(|x| x.name.starts_with("item:")).count() == 6);
    }
}

#[test]
fn the_help_and_the_question_are_straight_text_inside_the_screen() {
    let data = system_data(true);
    let mut s = SystemState::new();
    s.apply(SystemEvent::SelectIndex(5));
    let sc = system_scene(&s, &data, &params()).unwrap();
    let help = bounds(sc.shapes.iter().find(|s| s.name == format!("guide:{}", SYSTEM_ENTRIES[5].help)).unwrap());
    assert!(help[0] >= 0.0 && help[2] <= 1920.0 && help[1] > 900.0);

    s.apply(SystemEvent::Confirm);
    for (press, cancel) in [(None, true), (Some(SystemEvent::Right), false)] {
        if let Some(e) = press {
            s.apply(e);
        }
        let sc = system_scene(&s, &data, &params()).unwrap();
        assert!(sc.texts.iter().any(|t| t.role == "confirm_prompt" && t.text == "Restart the computer?"));
        assert!(sc.texts.iter().any(|t| t.role == "confirm_note" && t.text.contains("Unsaved")));
        let on = |l: &str| sc.texts.iter().find(|t| t.role == "confirm_button_centre" && t.text == l).unwrap().selected;
        assert_eq!((on("Cancel"), on("Confirm")), (cancel, !cancel));
        let focus: Vec<_> = sc.shapes.iter().filter(|x| x.name == "focus").map(bounds).collect();
        assert_eq!(focus.len(), 1, "one white focus on the screen");
        let r = p3r_ui::system::confirm_rects()[usize::from(!cancel)];
        assert!(focus[0][0] >= r[0] - 20.0 && focus[0][2] <= r[0] + r[2] + 20.0);
    }
}

#[test]
fn missing_table_row_returns_scene_error() {
    let p = params();
    let s = SystemState::new();

    // Missing polygon ("SYSTEM")
    let err_poly = system_scene(&s, &system_data(false), &p).unwrap_err();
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
    for key in ["Super+Space", "Super+D", "Super+N", "Super+S", "Super+Tab", "Super+Escape"] {
        let rows = p3r_ui::config::SHORTCUT_BINDINGS.iter().filter(|(k, _)| k.split(" / ").any(|k| k == key)).count();
        assert_eq!(rows, 1, "{key}");
    }
}

#[test]
fn a_word_under_the_cursor_is_drawn_dark_where_the_white_covers_it() {
    let data = system_data(true);
    let sc = system_scene(&SystemState::new(), &data, &params()).unwrap();
    let over: Vec<_> = sc.shapes.iter().filter(|x| x.name == "item_under_cursor" && !x.vertices.is_empty()).collect();
    assert!(!over.is_empty(), "CONFIG reaches under the cursor of SHORTCUTS");
    let lum = |c: [u8; 4]| {
        let f = |v: u8| { let v = v as f32 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
        0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
    };
    for o in over {
        assert!(1.05 / (lum(o.vertices[0].rgba) + 0.05) >= 3.0);
    }
}

#[test]
fn the_day_hangs_in_the_disc_beside_the_words() {
    let data = system_data(true);
    let days = |day| {
        let p = SystemParams { day, ..params() };
        let sc = system_scene(&SystemState::new(), &data, &p).unwrap();
        sc.shapes.iter().filter_map(|s| s.name.strip_prefix("day:").map(|d| (d.to_string(), bounds(s)))).collect::<Vec<_>>()
    };
    let names = |v: &[(String, [f32; 4])]| v.iter().map(|d| d.0.clone()).collect::<String>();
    assert_eq!(names(&days(Some(23))), "23");
    assert_eq!(names(&days(Some(7))), "7");
    assert!(days(None).is_empty() && days(Some(0)).is_empty() && days(Some(32)).is_empty());
    // On its side in the file: its left end (-365) is the foot. The fixture's first corner is (left, top) there.
    let foot = |d| {
        let p = SystemParams { day: Some(d), ..params() };
        let sc = system_scene(&SystemState::new(), &data, &p).unwrap();
        sc.shapes.iter().find_map(|s| s.name.starts_with("day:").then(|| s.vertices[0].pos)).unwrap()
    };
    let b = days(Some(7))[0].1;
    assert_eq!(foot(7), [b[0], b[3]], "upright, neither turned over nor mirrored");
    let two = days(Some(31));
    assert!(two[0].1[2] <= two[1].1[0], "the digits stand side by side");
    for (_, b) in two {
        assert!(b[0] > 560.0 && b[2] < 1160.0 && b[1] > 150.0 && b[3] < 660.0 && b[3] - b[1] > b[2] - b[0], "{b:?}");
    }
}

#[test]
fn the_number_follows_the_hand_and_lies_over_makoto() {
    let data = system_data(true);
    let at = |hand| {
        let sc = system_scene(&SystemState::new(), &data, &SystemParams { day: Some(27), hand: Some(hand), ..params() }).unwrap();
        assert!(sc.shapes[0].name.starts_with("day:"), "over him, under the words");
        bounds(&sc.shapes[0])
    };
    let (a, b) = (at([900.0, 300.0]), at([940.0, 380.0]));
    assert!((b[0] - a[0] - 40.0).abs() < 0.01 && (b[1] - a[1] - 80.0).abs() < 0.01);
    assert!(a[0] < 900.0 && a[2] > 900.0 && a[1] < 300.0 && a[3] > 300.0, "the hand is on the 2, not on the 7: {a:?}");
}

#[test]
fn the_words_of_the_root_menu_sink_behind_everything() {
    use p3r_ui::Piece;
    let data = system_data(true);
    let calendar = |elapsed| {
        let sc = system_scene(&SystemState::new(), &data, &SystemParams { elapsed, ..params() }).unwrap();
        let Piece::Shape(s) = &sc.under[0] else { panic!("not the first") };
        assert_eq!(s.name, "sinking:CALENDAR");
        // Its middle: the ends go up and down as it swings.
        (bounds(s)[1] + bounds(s)[3]) / 2.0
    };
    assert!(calendar(0.2) < 0.0, "above the screen at first");
    assert!((calendar(4.0) - calendar(3.0) - 114.0).abs() < 8.0, "slowly, as in the game");
    // Every word goes down once; after that the water is empty, and drawing them costs nothing.
    let sc = system_scene(&SystemState::new(), &data, &SystemParams { elapsed: p3r_ui::system::WORDS_SINK, ..params() }).unwrap();
    let words = sc.under.iter().filter_map(|p| if let Piece::Shape(s) = p { s.name.starts_with("sinking:").then_some(s.indices.len()) } else { None });
    assert_eq!(words.collect::<Vec<_>>(), vec![0; 9]);
}

#[test]
fn the_entries_come_in_from_the_bottom_up() {
    let data = system_data(true);
    let alpha = |elapsed: f32, word: &str| {
        let sc = system_scene(&SystemState::new(), &data, &SystemParams { elapsed, ..params() }).unwrap();
        sc.shapes.iter().find(|s| s.name == format!("item:{word}")).unwrap().vertices[0].rgba[3]
    };
    assert_eq!((alpha(0.3, "SHUT DOWN"), alpha(5.0, "CONFIG")), (0, 255));
    assert!(alpha(0.6, "SHUT DOWN") > alpha(0.6, "CONFIG"));
}
