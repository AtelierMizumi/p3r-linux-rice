use p3r_data::{CampParamTop, Plg, TriangularCursor, UiLayout, Uim};
use p3r_ui::{
    evaluate_anim_frames, root_vfx_scene, ColourOrder, RootAnimClock, RootBindings,
    RootCursorAnim, RootData, RootEntry, RootParams, RootStatusText, SceneError,
    ROOT_CRISP_SPRITES,
};

fn poly(name: &str, verts: &[(f32, f32)], rgba: u32) -> String {
    let v: Vec<String> = verts.iter().map(|(x, y)| format!(r#"{{"X":{x},"Y":{y},"Z":0.0}}"#)).collect();
    let c: Vec<String> = verts.iter().map(|_| rgba.to_string()).collect();
    format!(r#"{{"Vertices":[{}],"Indices":[0,1,2],"Colors":[{}],"Name":"{name}","MinX":0.0,"MinY":0.0,"MaxX":0.0,"MaxY":0.0}}"#, v.join(","), c.join(","))
}
fn data(polys: &[String]) -> RootData {
    let plg = Plg::from_json(format!(r#"{{"exports":[{{"Type":"PlgAsset","Properties":{{"PlgData":{{"PlgDatas":[{}]}}}}}}]}}"#, polys.join(",")).as_bytes()).unwrap();
    let mut rows = String::new();
    let mut cur = String::new();
    for (i, e) in RootEntry::ALL.iter().enumerate() {
        let n = e.layout_row();
        rows += &format!(r#""{n}":{{"X":{},"Y":{},"Angle":{},"Scale":0.5}},"#, i * 10, i * 100, i);
        let c = e.cursor_row();
        cur += &format!(r#""{c}_W":{{"X0":1.0,"Y0":2.0,"X1":3.0,"Y1":4.0,"X2":5.0,"Y2":6.0}},"{c}_R":{{"X0":10.0,"Y0":20.0,"X1":30.0,"Y1":40.0,"X2":50.0,"Y2":60.0}},"#);
    }
    let table = |r: &str| format!(r#"{{"exports":[{{"Type":"DataTable","Rows":{{{}}}}}]}}"#, r.trim_end_matches(','));
    RootData { plg, layout: UiLayout::from_json(table(&rows).as_bytes()).unwrap(), cursors: TriangularCursor::from_json(table(&cur).as_bytes()).unwrap() }
}
fn params() -> RootParams {
    RootParams { anchor: [1000.0, 500.0], plg_unit_scale: 2.0, colour_order: ColourOrder::Rgba, label_tint: [10, 20, 30, 255], label_tint_selected: [255, 255, 255, 255], wedge_white: [255, 255, 255, 255], wedge_red: [200, 0, 0, 255] }
}
fn two() -> Vec<String> {
    vec![poly("Skill", &[(0.0, 0.0), (10.0, 0.0), (0.0, 10.0)], 0xFFFF_FFFF), poly("Item", &[(0.0, 0.0), (4.0, 0.0), (0.0, 4.0)], 0xFFFF_FFFF)]
}
fn bindings() -> RootBindings {
    RootBindings::from_pairs(&[(RootEntry::Skill, "Skill"), (RootEntry::Item, "Item")])
}

#[test]
fn a_bound_entry_is_placed_by_its_layout_row_scale_and_unit() {
    let d = data(&two());
    let s = p3r_ui::root_scene(&d, &params(), &bindings(), RootEntry::Item).unwrap();
    // Item is the second entry in ALL: row X 10, Y 100, angle 1 degree, scale 0.5, unit 2.0 -> vertex (4, 0) = (4, 0) after x4... see below.
    let item = s.items.iter().find(|i| i.name == "label:Item").unwrap();
    let a = 1.0f32.to_radians();
    let (x, y) = (4.0 * 1.0 * a.cos(), 4.0 * 1.0 * a.sin()); // vertex * (0.5 * 2.0), rotated by the row angle
    let v = item.vertices[1];
    assert!((v.pos[0] - (1000.0 + 10.0 + x)).abs() < 1e-3 && (v.pos[1] - (500.0 + 100.0 + y)).abs() < 1e-3, "{:?}", v.pos);
}
#[test]
fn only_the_selected_entry_gets_the_two_wedges_and_its_own_tint() {
    let d = data(&two());
    let s = p3r_ui::root_scene(&d, &params(), &bindings(), RootEntry::Skill).unwrap();
    let names: Vec<&str> = s.items.iter().map(|i| i.name.as_str()).collect();
    assert!(names.contains(&"wedge_white:Skill") && names.contains(&"wedge_red:Skill"), "{names:?}");
    assert!(!names.iter().any(|n| n.starts_with("wedge") && n.ends_with("Item")), "{names:?}");
    let red = s.items.iter().find(|i| i.name == "wedge_red:Skill").unwrap();
    assert_eq!((red.vertices[0].pos, red.vertices[0].rgba), ([1010.0, 520.0], [200, 0, 0, 255]));
    let skill = s.items.iter().find(|i| i.name == "label:Skill").unwrap();
    let item = s.items.iter().find(|i| i.name == "label:Item").unwrap();
    assert_eq!(skill.vertices[0].rgba, [255, 255, 255, 255]);
    assert_eq!(item.vertices[0].rgba, [10, 20, 30, 255]);
}
#[test]
fn changing_the_selection_changes_only_the_wedges_and_tints() {
    let d = data(&two());
    let a = p3r_ui::root_scene(&d, &params(), &bindings(), RootEntry::Skill).unwrap();
    let b = p3r_ui::root_scene(&d, &params(), &bindings(), RootEntry::Item).unwrap();
    let geom = |s: &p3r_ui::RootScene| s.items.iter().filter(|i| i.name.starts_with("label:")).map(|i| i.vertices.iter().map(|v| v.pos).collect::<Vec<_>>()).collect::<Vec<_>>();
    assert_eq!(geom(&a), geom(&b));
    assert_ne!(a.items.iter().map(|i| i.name.clone()).collect::<Vec<_>>(), b.items.iter().map(|i| i.name.clone()).collect::<Vec<_>>());
}
#[test]
fn entries_without_a_binding_are_reported_not_drawn() {
    let d = data(&two());
    let s = p3r_ui::root_scene(&d, &params(), &bindings(), RootEntry::Skill).unwrap();
    assert_eq!(s.unbound.len(), 7);
    assert!(s.unbound.contains(&RootEntry::System));
    assert!(!s.items.iter().any(|i| i.name == "label:System"));
}
#[test]
fn a_bound_polygon_missing_from_the_data_names_it() {
    let d = data(&two());
    let b = RootBindings::from_pairs(&[(RootEntry::Skill, "Skill"), (RootEntry::Item, "NoSuchPolygon")]);
    let e = p3r_ui::root_scene(&d, &params(), &b, RootEntry::Skill).unwrap_err();
    assert_eq!(e, SceneError::MissingPolygon("NoSuchPolygon".into()));
}
#[test]
fn a_missing_layout_row_names_it() {
    let mut d = data(&two());
    d.layout = UiLayout::from_json(br#"{"exports":[{"Type":"DataTable","Rows":{}}]}"#).unwrap();
    let e = p3r_ui::root_scene(&d, &params(), &bindings(), RootEntry::Skill).unwrap_err();
    assert!(matches!(e, SceneError::MissingRow(r) if r == "TOP_ITEM_SKILL"));
}
#[test]
fn packed_colours_follow_the_chosen_byte_order() {
    let polys = vec![poly("Skill", &[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)], 0x1122_3344), poly("Item", &[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)], 0xFFFF_FFFF)];
    let d = data(&polys);
    let rgba = |order| {
        let mut p = params();
        p.colour_order = order;
        p.label_tint = [255; 4];
        let s = p3r_ui::root_scene(&d, &p, &bindings(), RootEntry::Item).unwrap();
        s.items.iter().find(|i| i.name == "label:Skill").unwrap().vertices[0].rgba
    };
    assert_eq!(rgba(ColourOrder::Rgba), [0x11, 0x22, 0x33, 0x44]);
    assert_eq!(rgba(ColourOrder::Abgr), [0x44, 0x33, 0x22, 0x11]);
}

#[test]
fn wedges_follow_the_selected_entrys_row() {
    // Seen on footage frame 4300 (STATS selected): the wedge sits at the entry's row, not at the anchor.
    let d = data(&two());
    let s = p3r_ui::root_scene(&d, &params(), &bindings(), RootEntry::Item).unwrap();
    let red = s.items.iter().find(|i| i.name == "wedge_red:Item").unwrap();
    // Item is the second entry: row X 10, Y 100; red corner 0 is (10, 20); anchor (1000, 500).
    assert_eq!(red.vertices[0].pos, [1000.0 + 10.0 + 10.0, 500.0 + 100.0 + 20.0]);
}
#[test]
fn wedges_are_drawn_before_the_labels_so_the_selected_label_stays_visible() {
    let d = data(&two());
    let s = p3r_ui::root_scene(&d, &params(), &bindings(), RootEntry::Skill).unwrap();
    let r_idx = s.items.iter().position(|i| i.name.starts_with("wedge_red:")).unwrap();
    let w_idx = s.items.iter().position(|i| i.name.starts_with("wedge_white:")).unwrap();
    let first_label = s.items.iter().position(|i| i.name.starts_with("label:")).unwrap();
    let last_wedge = s.items.iter().rposition(|i| i.name.starts_with("wedge")).unwrap();
    assert!(r_idx < w_idx, "_R outer backing wedge must precede _W inner white foreground wedge");
    assert!(last_wedge < first_label, "{:?}", s.items.iter().map(|i| i.name.clone()).collect::<Vec<_>>());
}

fn vfx_fixture() -> (RootData, CampParamTop, RootCursorAnim) {
    let mut polys = vec![
        poly("Skill", &[(0.0, 0.0), (10.0, 0.0), (0.0, 10.0)], 0xFFFF_FFFF),
        poly("TitleLogo_MAIN", &[(-100.0, 0.0), (0.0, 0.0), (0.0, 400.0)], 0xFFFF_FFFF),
    ];
    for idx in 0..=9 {
        polys.push(poly(&format!("Top_Num_{idx}"), &[(-100.0, 0.0), (0.0, 0.0), (0.0, 150.0)], 0xFFFF_FFFF));
    }
    let mut d = data(&polys);
    let mut rows = String::new();
    let mut cur = String::new();
    for (i, e) in RootEntry::ALL.iter().enumerate() {
        let n = e.layout_row();
        rows += &format!(r#""{n}":{{"X":{},"Y":{},"Angle":{},"Scale":0.6}},"#, i * 10, i * 60, -28 + i as i32 * 4);
        let c = e.cursor_row();
        cur += &format!(r#""{c}_W":{{"X0":1.0,"Y0":2.0,"X1":3.0,"Y1":4.0,"X2":5.0,"Y2":6.0}},"{c}_R":{{"X0":10.0,"Y0":20.0,"X1":30.0,"Y1":40.0,"X2":50.0,"Y2":60.0}},"#);
    }
    let table = |r: &str| format!(r#"{{"exports":[{{"Type":"DataTable","Rows":{{{}}}}}]}}"#, r.trim_end_matches(','));
    d.layout = UiLayout::from_json(table(&rows).as_bytes()).unwrap();
    d.cursors = TriangularCursor::from_json(table(&cur).as_bytes()).unwrap();

    let top_json = br#"{"exports":[{"Type":"DataTable","Rows":{"NewRow":{"TopInTitleFrame":10,"TopInTitleWait":8,"TopInMenuFrame":24,"TopInMenuWait":0,"TopInMenuInterval":2,"TopInWhiteCursorFrame":10,"TopInWhiteCursorWait":20,"TopInRedCursorFrame":10,"TopInRedCursorWait":28,"TopInDist":-1150.0,"TopInMenuDist":-50.0}}}]}"#;
    let param_top = CampParamTop::from_json(top_json).unwrap();

    let uim_box = br#"{"exports":[{"Type":"UimAsset","Properties":{"UimData":{"frameNum":4,"vertexNum":4,"polygonNum":2,"indexNum":6,"geomFormat":1,"animFormat":1,"p2DGeomVertex":[{"x":-100.0,"y":50.0},{"x":100.0,"y":50.0},{"x":-100.0,"y":-50.0},{"x":100.0,"y":-50.0}],"p2DAnimVertex":[{"x":0.0,"y":0.0},{"x":0.0,"y":0.0},{"x":0.0,"y":0.0},{"x":0.0,"y":0.0},{"x":10.0,"y":5.0},{"x":10.0,"y":5.0},{"x":10.0,"y":-5.0},{"x":10.0,"y":-5.0},{"x":5.0,"y":2.0},{"x":5.0,"y":2.0},{"x":5.0,"y":-2.0},{"x":5.0,"y":-2.0},{"x":0.0,"y":0.0},{"x":0.0,"y":0.0},{"x":0.0,"y":0.0},{"x":0.0,"y":0.0}],"Indices":[0,1,2,2,1,3]}}}]}"#;
    let cursor_anim = RootCursorAnim {
        bounce: Uim::from_json(uim_box).unwrap(),
        pulse: Uim::from_json(uim_box).unwrap(),
        txt_on: Uim::from_json(uim_box).unwrap(),
    };
    (d, param_top, cursor_anim)
}

#[test]
fn root_crisp_sprites_cover_all_9_entries_15_to_23() {
    assert_eq!(ROOT_CRISP_SPRITES.len(), 9);
    for (i, entry) in RootEntry::ALL.iter().enumerate() {
        assert_eq!(entry.crisp_sprite_index(), 15 + i);
        assert_eq!(entry.slot_number(), i + 1);
    }
}

#[test]
fn evaluate_anim_frames_respects_wait_and_clamps_to_unit_interval() {
    assert_eq!(evaluate_anim_frames(0.0, 8, 10), 0.0);
    assert_eq!(evaluate_anim_frames(8.0, 8, 10), 0.0);
    let mid = evaluate_anim_frames(13.0, 8, 10);
    assert!(mid > 0.5 && mid < 1.0, "CurveUp2 ease-out mid={mid}");
    assert_eq!(evaluate_anim_frames(18.0, 8, 10), 1.0);
    assert_eq!(evaluate_anim_frames(99.0, 8, 10), 1.0);
    assert_eq!(evaluate_anim_frames(5.0, 5, 0), 1.0);
}

#[test]
fn root_vfx_scene_steady_emits_pre_hero_wedge_title_top_num_and_dual_color_selected_label() {
    let (data, param_top, cursor_anim) = vfx_fixture();
    let status = RootStatusText {
        primary: "THU 12/03  05:20".into(),
        secondary: "BAT 100% · VOL 50%".into(),
    };
    let spec = root_vfx_scene(
        &data,
        &param_top,
        &cursor_anim,
        RootEntry::System,
        &RootAnimClock::steady(),
        &status,
        Some("SYSTEM"),
    )
    .unwrap();

    let pre_names: Vec<&str> = spec.pre_hero_shapes.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        pre_names,
        vec![
            "root:left_white_strip",
            "root:left_white_wedge",
            "root:title_main",
            "root:top_num_0",
            "root:top_num_9",
        ]
    );
    assert_eq!(spec.base_labels.len(), 9);
    for (i, lbl) in spec.base_labels.iter().enumerate() {
        assert_eq!(lbl.sprite_index, 15 + i);
        if lbl.entry == RootEntry::System {
            assert_eq!(lbl.rgba, [0, 0, 0, 255]);
            assert!((lbl.scale - 1.0).abs() < 1e-4);
        } else {
            assert_eq!(lbl.rgba, [117, 230, 255, 255]);
        }
    }
    assert_eq!(spec.selected_red_label.entry, RootEntry::System);
    assert_eq!(spec.selected_red_label.sprite_index, 23);
    assert_eq!(spec.selected_red_label.rgba, [252, 0, 0, 255]);
    assert!(spec.red_cursor.is_some());
    assert!(spec.white_cursor.is_some());
    assert_eq!(spec.suiteki_sprite_index, None);
    assert!(!spec.badge_shapes.is_empty());
    assert!(spec.texts.iter().any(|t| t.text.contains("THU 12/03")));
}

#[test]
fn root_vfx_scene_initial_enter_staggers_items_slides_wedge_and_emits_suiteki() {
    let (data, param_top, cursor_anim) = vfx_fixture();
    let status = RootStatusText {
        primary: "THU 12/03  05:20".into(),
        secondary: "VOL 50%".into(),
    };
    let clock = RootAnimClock {
        is_initial_enter: true,
        elapsed_enter_sec: 3.0 / 60.0, // frame 3: siroIta mid-slide, item 0 ahead of item 8, cursors waiting, suiteki active
        elapsed_select_sec: 3.0 / 60.0,
    };
    let spec = root_vfx_scene(&data, &param_top, &cursor_anim, RootEntry::Skill, &clock, &status, None).unwrap();

    assert!(spec.suiteki_sprite_index.is_some());
    let wedge = spec
        .pre_hero_shapes
        .iter()
        .find(|s| s.name == "root:left_white_wedge")
        .unwrap();
    assert!(wedge.vertices[0].pos[0] < 0.0, "wedge must start left of 0 during slide-in");
    // Item 0 (wait=0) has progressed further toward its steady X than Item 8 (wait=16, still at -50 offset).
    let steady = root_vfx_scene(
        &data,
        &param_top,
        &cursor_anim,
        RootEntry::Skill,
        &RootAnimClock::steady(),
        &status,
        None,
    )
    .unwrap();
    // When desktop_hint is None (e.g. error banner active), neither hint nor bottom controls should be emitted.
    assert!(steady.guide.is_empty(), "the banner takes the place of the guide");
    let dx0 = spec.base_labels[0].center[0] - steady.base_labels[0].center[0];
    let dx8 = spec.base_labels[8].center[0] - steady.base_labels[8].center[0];
    assert!(dx0 > dx8, "expected dx0 ({dx0}) > dx8 ({dx8})");
    // At frame 3, red cursor (wait=28) and white cursor (wait=20) are still hidden.
    assert!(spec.red_cursor.is_none());
    assert!(spec.white_cursor.is_none());
}

#[test]
fn the_main_menu_says_what_an_entry_does_as_the_game_does() {
    let (data, param_top, cursor_anim) = vfx_fixture();
    let status = RootStatusText { primary: "THU 12/03  05:20".into(), secondary: "BAT 100% (AC) \u{b7} VOL 50%".into() };
    let spec = root_vfx_scene(&data, &param_top, &cursor_anim, RootEntry::Skill, &RootAnimClock::steady(), &status, Some("Search apps")).unwrap();
    for name in ["guide:Search apps", "guide_label:Command", "help:Open", "help:Close"] {
        assert!(spec.guide.iter().any(|s| s.name == name), "no {name}");
    }
    assert!(spec.badge_shapes.iter().any(|s| s.name == "root:badge_note" && !s.vertices.is_empty()));
    assert_eq!(spec.texts.len(), 1, "only the date is set in the font of the lists");
}
