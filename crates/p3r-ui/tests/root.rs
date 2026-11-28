use p3r_data::{Plg, TriangularCursor, UiLayout};
use p3r_ui::{ColourOrder, RootBindings, RootData, RootEntry, RootParams, SceneError};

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
    let first_label = s.items.iter().position(|i| i.name.starts_with("label:")).unwrap();
    let last_wedge = s.items.iter().rposition(|i| i.name.starts_with("wedge")).unwrap();
    assert!(last_wedge < first_label, "{:?}", s.items.iter().map(|i| i.name.clone()).collect::<Vec<_>>());
}
