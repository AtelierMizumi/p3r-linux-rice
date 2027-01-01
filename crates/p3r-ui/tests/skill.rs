use p3r_actions::desktop::App;
use p3r_data::{AnimType, CampParamSkill};
use p3r_ui::{
    categories_from, delete_last_word, fuzzy_score, skill_scene, AppRef, Category, Crosshair,
    CrosshairParams, SkillData, SkillEvent, SkillOutcome, SkillState,
};

fn app(id: &str, name: &str, cats: &[&str]) -> App {
    App { id: id.into(), name: name.into(), comment: None, icon: None, categories: cats.iter().map(|s| s.to_string()).collect(), exec: "/bin/true".into(), try_exec: None, terminal: false, path: None, desktop_file: "/x".into() }
}

fn apps(n: usize) -> Vec<App> {
    (0..n).map(|i| app(&format!("a{i}.desktop"), &format!("App {i:04}"), if i % 3 == 0 { &["Game"] } else { &["Utility"] })).collect()
}

fn state(n: usize) -> SkillState {
    SkillState::new(categories_from(&apps(n), &[]), 8)
}

#[test]
fn categories_are_recent_all_games_tools_and_recent_follows_recents() {
    let a = apps(6);
    let cats = categories_from(&a, &["a4.desktop".into(), "a1.desktop".into(), "gone.desktop".into()]);
    let names: Vec<&str> = cats.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, vec!["Recent", "All apps", "Games", "Tools"]);
    let ids = |c: usize| cats[c].apps.iter().map(|x| x.id.as_str()).collect::<Vec<_>>();
    assert_eq!(ids(0), vec!["a4.desktop", "a1.desktop"], "recents in order; ids no longer installed are dropped");
    assert_eq!(ids(1).len(), 6);
    assert_eq!(ids(2), vec!["a0.desktop", "a3.desktop"]);
    assert_eq!(ids(3), vec!["a1.desktop", "a2.desktop", "a4.desktop", "a5.desktop"]);
}

#[test]
fn nine_lists_in_a_fixed_order_and_an_application_in_each_it_belongs_to() {
    let all = [app("w", "Web", &["Network"]), app("m", "Player", &["AudioVideo"]), app("o", "Writer", &["Office"]), app("d", "Editor", &["Development", "Utility"]),
        app("s", "Monitor", &["System"]), app("g", "Chess", &["Game"]), app("x", "Plain", &["Qt"])];
    let cats = categories_from(&all, &[]);
    let names: Vec<&str> = cats.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Recent", "All apps", "Games", "Internet", "Media", "Office", "Development", "System", "Tools"]);
    let of = |n: &str| cats.iter().find(|c| c.name == n).unwrap().apps.iter().map(|a| a.id.as_str()).collect::<Vec<_>>();
    assert_eq!((of("Development"), of("Tools")), (vec!["d"], vec!["d"]));
    assert_eq!(of("All apps").len(), 7);
    // The ninth row ends above the bottom of the screen.
    use p3r_ui::skill::layout::{CAT_H, CAT_STEP, CAT_Y};
    assert!(CAT_Y + CAT_STEP * 8.0 + CAT_H < 1000.0);
}

#[test]
fn down_wraps_within_category_and_up_wraps_back() {
    let mut s = state(3);
    s.apply(SkillEvent::NextCategory, 0.0); // All apps
    assert_eq!(s.selected(), Some(0));
    for _ in 0..3 {
        s.apply(SkillEvent::Down, 0.0);
    }
    assert_eq!(s.selected(), Some(0), "three downs through three apps return to the first");
    s.apply(SkillEvent::Up, 0.0);
    assert_eq!(s.selected(), Some(2));
}

#[test]
fn empty_category_has_no_selection_and_confirm_is_none() {
    let mut s = state(3); // category 0 is Recent, empty
    assert_eq!(s.category_name(), "Recent");
    assert_eq!(s.selected(), None);
    assert_eq!(s.apply(SkillEvent::Confirm, 0.0), SkillOutcome::None);
    s.apply(SkillEvent::Down, 0.0);
    s.apply(SkillEvent::Up, 0.0);
    assert_eq!(s.selected(), None, "movement in an empty list must not panic or invent a selection");
}

#[test]
fn zero_apps_at_all_is_an_empty_state_not_a_crash() {
    let mut s = SkillState::new(categories_from(&[], &[]), 8);
    for e in [SkillEvent::Down, SkillEvent::Up, SkillEvent::NextCategory, SkillEvent::PrevCategory, SkillEvent::Confirm, SkillEvent::Filter(String::new())] {
        s.apply(e, 0.0);
    }
    assert_eq!(s.selected(), None);
}

#[test]
fn single_app_wraps_onto_itself() {
    let mut s = SkillState::new(categories_from(&apps(1), &[]), 8);
    s.apply(SkillEvent::NextCategory, 0.0);
    s.apply(SkillEvent::Down, 0.0);
    s.apply(SkillEvent::Up, 0.0);
    assert_eq!(s.selected(), Some(0));
}

#[test]
fn filter_narrows_case_insensitively_and_resets_selection() {
    let mut s = SkillState::new(categories_from(&[app("a", "Firefox", &[]), app("b", "FILES", &[]), app("c", "Terminal", &[]), app("d", "Tiếng Việt", &[])], &[]), 8);
    s.apply(SkillEvent::NextCategory, 0.0);
    s.apply(SkillEvent::Down, 0.0);
    s.apply(SkillEvent::Filter("fi".into()), 0.0);
    assert_eq!(s.visible().iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), vec!["a", "b"]);
    assert_eq!(s.selected(), Some(0));
    s.apply(SkillEvent::Filter("TIẾNG".into()), 0.0);
    assert_eq!(s.visible().len(), 1, "non-ASCII lowercase matching");
    s.apply(SkillEvent::Filter("zzz".into()), 0.0);
    assert_eq!(s.selected(), None);
}

#[test]
fn back_clears_the_filter_first_then_leaves() {
    let mut s = state(5);
    s.apply(SkillEvent::NextCategory, 0.0);
    s.apply(SkillEvent::Filter("0001".into()), 0.0);
    assert_eq!(s.apply(SkillEvent::Back, 0.0), SkillOutcome::None);
    assert_eq!(s.filter(), "");
    assert_eq!(s.apply(SkillEvent::Back, 0.0), SkillOutcome::Back);
}

#[test]
fn confirm_returns_launch_id_of_the_selected_app() {
    let mut s = state(5);
    s.apply(SkillEvent::NextCategory, 0.0);
    s.apply(SkillEvent::Down, 0.0);
    s.apply(SkillEvent::Down, 0.0);
    assert_eq!(s.apply(SkillEvent::Confirm, 0.0), SkillOutcome::Launch("a2.desktop".into()));
}

#[test]
fn scroll_keeps_selection_visible_for_1000_apps() {
    let mut s = state(1000);
    s.apply(SkillEvent::NextCategory, 0.0);
    let rows = 8;
    for step in 0..1200 {
        s.apply(SkillEvent::Down, 0.0);
        let (sel, scroll) = (s.selected().unwrap(), s.scroll());
        assert!(sel >= scroll && sel < scroll + rows, "step {step}: selected {sel} outside window starting at {scroll}");
        assert!(scroll + rows <= 1000 || scroll == 0, "window past the end at step {step}");
    }
    s.apply(SkillEvent::Up, 0.0);
    s.apply(SkillEvent::Up, 0.0);
    let (sel, scroll) = (s.selected().unwrap(), s.scroll());
    assert!(sel >= scroll && sel < scroll + rows);
}

#[test]
fn selection_changes_start_a_rotation_and_category_changes_do_not_reset_it() {
    let mut s = state(3);
    s.apply(SkillEvent::NextCategory, 0.0);
    assert_eq!(s.crosshair().target_deg(), 0.0, "changing category is not a selection change of the list rows");
    s.apply(SkillEvent::Down, 1.0);
    assert_eq!(s.crosshair().target_deg(), 90.0);
}

#[test]
fn rotation_advances_90_degrees_per_change_and_never_double_rotates() {
    let mut c = Crosshair::new(5.0 / 60.0);
    assert_eq!(c.angle_deg(0.0), 0.0);
    c.change(0.0);
    assert_eq!(c.angle_deg(5.0 / 60.0), 90.0);
    assert!(c.angle_deg(2.0 / 60.0) > 0.0 && c.angle_deg(2.0 / 60.0) < 90.0);
    // A second change before the first finished: the angle stays continuous, and ends at 180, not 90 or 270.
    let mut d = Crosshair::new(5.0 / 60.0);
    d.change(0.0);
    let mid = d.angle_deg(2.0 / 60.0);
    d.change(2.0 / 60.0);
    assert!((d.angle_deg(2.0 / 60.0) - mid).abs() < 1e-3, "no jump when a second change arrives");
    assert_eq!(d.angle_deg(2.0 / 60.0 + 5.0 / 60.0), 180.0);
    assert_eq!(d.angle_deg(100.0), 180.0);
}

fn param(anim: &str) -> CampParamSkill {
    let row = format!(r#"{{"SkillInDist":-100.0,"SkillListAnimType":"EOneAnimType::CurveUp1","SkillListFrame":10,"SkillListWait":0,"GunRefRotAnimType":"EOneAnimType::{anim}","GunRefInFrame":8,"GunRefInWait":8,"GunRefNextFrame":5,"GunRefPos":{{"X":120.0,"Y":15.0}},"GunRefOffset":150.0}}"#);
    CampParamSkill::from_json(format!(r#"{{"exports":[{{"Type":"DataTable","Rows":{{"NewRow":{row}}}}}]}}"#).as_bytes()).unwrap()
}

fn data(anim: &str) -> SkillData {
    SkillData { param: param(anim), crosshair: CrosshairParams { anchor: [1000.0, 300.0], scale: 2.0 } }
}

#[test]
fn the_three_light_streaks_of_the_game_and_no_marks_of_our_own() {
    use p3r_ui::art::Piece;
    let mut s = state(3);
    s.apply(SkillEvent::NextCategory, 0.0);
    let turns = |s: &SkillState, t: f32| {
        let sc = skill_scene(s, &data("EaseInOut"), t).unwrap();
        assert!(!sc.shapes.iter().any(|i| i.name.starts_with("crosshair") || i.name == "hair"));
        // His dark sleeve is painted with the water behind him: a streak behind him ends at the sleeve, which the game's
        // does not (footage frames 300 to 490, below the grip).
        assert!(!sc.under.iter().any(|p| matches!(p, Piece::Sprite(_))), "none is behind him");
        assert_eq!(sc.front.iter().map(|a| a.id).collect::<Vec<_>>(), [173, 171, 172]);
        assert!(sc.front.iter().all(|a| a.pos == sc.front[0].pos), "one centre");
        sc.front[1].angle
    };
    // They sweep in from 150 degrees back and rest at 52.
    assert_eq!((turns(&s, 0.0), turns(&s, 1.0)), (52.0 - 150.0, 52.0));
    s.apply(SkillEvent::Down, 2.0);
    assert_eq!((turns(&s, 2.0), turns(&s, 2.5)), (52.0 - 90.0, 52.0));
}

#[test]
fn unknown_anim_type_is_reported_not_guessed() {
    let s = state(3);
    let e = skill_scene(&s, &data("Mystery"), 0.0).unwrap_err().to_string();
    assert!(e.contains("Mystery"), "{e}");
    assert_eq!(param("EaseInOut").gun_rot_anim, AnimType::EaseInOut);
}

#[test]
fn rows_become_text_runs_with_the_selected_one_marked_and_only_the_visible_window() {
    let mut s = state(100);
    s.apply(SkillEvent::NextCategory, 0.0);
    for _ in 0..20 {
        s.apply(SkillEvent::Down, 0.0);
    }
    let sc = skill_scene(&s, &data("EaseInOut"), 0.0).unwrap();
    let rows: Vec<_> = sc.texts.iter().filter(|t| t.role == "row").collect();
    assert_eq!(rows.len(), 8);
    assert_eq!(rows.iter().filter(|t| t.selected).count(), 1);
    assert_eq!(rows.iter().find(|t| t.selected).unwrap().text, "App 0020");
    assert!(rows.iter().all(|t| t.max_width > 0.0));
}

#[test]
fn empty_list_draws_an_empty_state_line() {
    let s = state(3); // Recent is empty
    let sc = skill_scene(&s, &data("EaseInOut"), 0.0).unwrap();
    assert!(sc.texts.iter().any(|t| t.role == "empty"), "{:?}", sc.texts);
}

#[test]
fn the_typed_filter_is_drawn_above_the_list_and_only_when_there_is_one() {
    let mut s = state(5);
    s.apply(SkillEvent::NextCategory, 0.0);
    let none = skill_scene(&s, &data("EaseInOut"), 0.0).unwrap();
    assert!(none.texts.iter().all(|t| t.role != "filter"));
    s.apply(SkillEvent::Filter("0001".into()), 0.0);
    let sc = skill_scene(&s, &data("EaseInOut"), 0.0).unwrap();
    let f: Vec<_> = sc.texts.iter().filter(|t| t.role == "filter").collect();
    assert_eq!(f.len(), 1);
    assert!(f[0].text.contains("0001"));
    let first_row_y = sc.texts.iter().find(|t| t.role == "row").unwrap().y;
    assert!(f[0].y < first_row_y, "above the list");
}

#[test]
fn skill_scene_renders_live_ime_preedit_even_when_committed_filter_is_empty() {
    let mut s = state(5);
    s.apply(SkillEvent::NextCategory, 0.0);
    s.set_preedit(Some("あい".into()));
    let sc = skill_scene(&s, &data("EaseInOut"), 0.0).unwrap();
    let f: Vec<_> = sc.texts.iter().filter(|t| t.role == "filter").collect();
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].text, "Filter: [あい]");

    s.apply(SkillEvent::Filter("app".into()), 0.0);
    s.set_preedit(Some("あい".into()));
    let sc2 = skill_scene(&s, &data("EaseInOut"), 0.0).unwrap();
    let f2: Vec<_> = sc2.texts.iter().filter(|t| t.role == "filter").collect();
    assert_eq!(f2[0].text, "Filter: app[あい]");

    s.set_preedit(None);
    let sc3 = skill_scene(&s, &data("EaseInOut"), 0.0).unwrap();
    let f3: Vec<_> = sc3.texts.iter().filter(|t| t.role == "filter").collect();
    assert_eq!(f3[0].text, "Filter: app");
}

#[test]
fn skill_scene_uses_measured_footage_colours() {
    let mut s = state(5);
    s.apply(SkillEvent::NextCategory, 0.0); // "All apps" selected, row 0 selected
    s.apply(SkillEvent::Filter("a".into()), 0.0);
    let sc = skill_scene(&s, &data("EaseInOut"), 0.0).unwrap();
    let shape = |n: &str| sc.shapes.iter().find(|i| i.name == n).unwrap_or_else(|| panic!("no {n}"));
    // Lists are black slanted bars with one white one, as the party rows are (footage frame 440).
    assert_eq!(shape("category-0").vertices[0].rgba, [0, 0, 0, 255]);
    assert_eq!(shape("category-1").vertices[0].rgba, [255, 255, 255, 255]);
    assert!(shape("category-1").vertices[1].pos[0] > shape("category-1").vertices[2].pos[0], "the right end is cut at a slant");
    // Apps: one white bar with a red upper edge, no plate behind the others.
    assert_eq!(shape("focus").vertices[0].rgba, [255, 255, 255, 255]);
    assert_eq!(shape("focus_edge").vertices[0].rgba, [235, 0, 0, 255]);
    assert!(sc.shapes.iter().all(|i| !i.name.starts_with("row-") && i.name != "skill:scrim"));
    let rows: Vec<_> = sc.texts.iter().filter(|t| t.role == "row").collect();
    assert_eq!(rows[0].color, [0, 0, 0, 255]);
    assert_eq!(rows[1].color, [0, 252, 255, 255]);
    assert!(rows[1].x < rows[0].x, "each row starts 9 px further left");
    assert!(sc.shapes.iter().any(|s| s.name == "help:Back"));
    assert!(sc.under.len() >= 4, "three white planes and the title stand behind Makoto");
}

#[test]
fn fuzzy_ranking_prefers_exact_then_prefix_then_acronym_then_subsequence() {
    assert!(fuzzy_score("Firefox", "frfx").is_some());
    assert!(fuzzy_score("Firefox", "zqx").is_none());

    let apps = vec![
        AppRef { id: "vsc".into(), name: "VS Code".into() },
        AppRef { id: "code_oss".into(), name: "Code OSS".into() },
        AppRef { id: "offline".into(), name: "Offline Reference".into() },
        AppRef { id: "fastfetch".into(), name: "Fast Fetch".into() },
        AppRef { id: "ff".into(), name: "Firefox".into() },
        AppRef { id: "code".into(), name: "Code".into() },
    ];
    let mut s = SkillState::new(vec![Category { name: "All".into(), apps }], 8);

    s.apply(SkillEvent::Filter("code".into()), 0.0);
    let code_names: Vec<&str> = s.visible().into_iter().map(|a| a.name.as_str()).collect();
    assert_eq!(code_names, vec!["Code", "Code OSS", "VS Code"]);

    s.apply(SkillEvent::Filter("ff".into()), 0.0);
    let ff_names: Vec<&str> = s.visible().into_iter().map(|a| a.name.as_str()).collect();
    assert_eq!(ff_names, vec!["Fast Fetch", "Offline Reference", "Firefox"]);

    s.apply(SkillEvent::Filter("frfx".into()), 0.0);
    let sub_names: Vec<&str> = s.visible().into_iter().map(|a| a.name.as_str()).collect();
    assert_eq!(sub_names, vec!["Firefox"]);
}

#[test]
fn delete_word_and_clear_filter_and_page_jump_events_work_utf8_safely() {
    assert_eq!(delete_last_word("visual studio code  "), "visual studio ");
    assert_eq!(delete_last_word("tiếng việt"), "tiếng ");
    assert_eq!(delete_last_word("single"), "");
    assert_eq!(delete_last_word("   "), "");

    let mut s = state(25);
    s.apply(SkillEvent::SelectCategory(1), 0.0);
    assert_eq!(s.category_index(), 1);

    s.apply(SkillEvent::Filter("app 00".into()), 0.0);
    s.apply(SkillEvent::DeleteWord, 0.0);
    assert_eq!(s.filter(), "app ");
    s.apply(SkillEvent::ClearFilter, 0.0);
    assert_eq!(s.filter(), "");

    s.apply(SkillEvent::Last, 0.0);
    assert_eq!(s.selected(), Some(24));
    s.apply(SkillEvent::First, 0.0);
    assert_eq!(s.selected(), Some(0));
    s.apply(SkillEvent::PageDown, 0.0);
    assert_eq!(s.selected(), Some(7));
    s.apply(SkillEvent::PageUp, 0.0);
    assert_eq!(s.selected(), Some(0));
    s.apply(SkillEvent::SelectIndex(12), 0.1);
    assert_eq!(s.selected(), Some(12));
}

#[test]
fn searching_from_the_first_tab_covers_everything_once() {
    let a = |id: &str, name: &str| AppRef { id: id.into(), name: name.into() };
    let cats = vec![
        Category { name: "Recent".into(), apps: vec![a("kitty", "Kitty")] },
        Category { name: "All apps".into(), apps: vec![a("firefox", "Firefox"), a("kitty", "Kitty")] },
        Category { name: "Games".into(), apps: vec![] },
    ];
    let mut s = SkillState::new(cats, 8);
    s.set_extras(vec![a("window:7", "Fire report")]);
    let ids = |s: &SkillState| s.visible().iter().map(|x| x.id.clone()).collect::<Vec<_>>();

    assert_eq!(ids(&s), ["kitty"], "without a filter the tab is just Recent");
    s.apply(SkillEvent::Filter("kitty".into()), 0.0);
    assert_eq!(ids(&s), ["kitty"], "listed once though two tabs hold it");
    s.apply(SkillEvent::Filter("fire".into()), 0.0);
    let found = ids(&s);
    assert!(found.contains(&"firefox".into()) && found.contains(&"window:7".into()), "{found:?}");
    s.apply(SkillEvent::SelectCategory(2), 0.0);
    assert!(s.visible().is_empty(), "other tabs keep narrowing");
}

#[test]
fn skill_opens_on_the_first_list_with_something_in_it() {
    let mut s = SkillState::new(categories_from(&apps(3), &[]), 8);
    s.start_on_filled_list();
    assert_eq!(s.visible().len(), 3);
    let mut none = SkillState::new(categories_from(&[], &[]), 8);
    none.start_on_filled_list();
    assert!(none.visible().is_empty());
}
