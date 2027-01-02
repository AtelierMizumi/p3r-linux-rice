use p3r_actions::desk::{Desk, Id};
use p3r_actions::displays::{Mode, Screen};
use p3r_actions::runner::{ActionError, CmdOutput, CmdRunner};
use p3r_ui::config::{control, layout, Control};
use p3r_ui::{config_scene, warm_white, ConfigCommand, ConfigEvent, ConfigGroup, ConfigOutcome, ConfigState, BARS};

fn shape_box(s: &p3r_ui::SceneItem) -> [f32; 4] {
    s.vertices.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, v| {
        [b[0].min(v.pos[0]), b[1].min(v.pos[1]), b[2].max(v.pos[0]), b[3].max(v.pos[1])]
    })
}

/// No program is called to show the page.
struct Nobody;
impl CmdRunner for Nobody {
    fn run(&self, program: &str, args: &[&str]) -> Result<CmdOutput, ActionError> {
        panic!("{program} {args:?}")
    }
}

fn open(desk: Desk, g: ConfigGroup) -> ConfigState {
    let mut st = ConfigState::at_group(desk, g);
    assert_eq!(st.apply(ConfigEvent::Confirm), ConfigOutcome::None);
    assert!(st.in_detail() && st.selected_group() == g);
    st
}

/// From where to where the words of a run go.
fn words(t: &p3r_ui::TextRun) -> [f32; 2] {
    let w = p3r_ui::art::text_width(&t.text, t.px).min(t.max_width);
    let from = if t.role.ends_with("_right") { t.x + t.max_width - w } else if t.role.ends_with("_centre") { t.x + (t.max_width - w) / 2.0 } else { t.x };
    [from, from + w]
}

fn at(st: &mut ConfigState, id: Id) {
    let i = st.entries().iter().position(|e| e.id == id).unwrap();
    st.apply(ConfigEvent::SelectRow(i));
}

fn set(id: Id, v: i32) -> ConfigOutcome {
    ConfigOutcome::Run(ConfigCommand::Set(id, v))
}

fn texts(st: &ConfigState, role: &str) -> Vec<String> {
    config_scene(st).texts.into_iter().filter(|t| t.role == role).map(|t| t.text).collect()
}

fn count(st: &ConfigState, shape: &str) -> usize {
    config_scene(st).shapes.iter().filter(|s| s.name == shape).count()
}

fn keys(st: &ConfigState) -> Vec<String> {
    config_scene(st).shapes.into_iter().filter(|s| s.name.starts_with("help:")).map(|s| s.name).collect()
}

/// The page over files of its own: `niri` is the owner's own `niri.kdl`.
fn desk_with(name: &str, settings: &str, niri: &str, screens: &[Screen]) -> Desk {
    let dir = std::env::temp_dir().join(format!("p3r-config-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("settings.json"), settings).unwrap();
    std::fs::write(dir.join("niri.kdl"), niri).unwrap();
    let d = Desk::load(&dir.join("settings.json"), screens, &Nobody);
    std::fs::remove_dir_all(&dir).unwrap();
    d
}

#[test]
fn the_pages_go_round_and_escape_leaves() {
    let mut st = ConfigState::new(Desk::default());
    assert_eq!(st.selected_group(), ConfigGroup::Desktop);
    st.apply(ConfigEvent::Up);
    assert_eq!(st.selected_group(), ConfigGroup::Away);
    for g in ConfigGroup::ALL {
        st.apply(ConfigEvent::Down);
        assert_eq!((st.selected_group(), st.in_detail()), (g, false));
    }
    assert_eq!(st.apply(ConfigEvent::Back), ConfigOutcome::Back);
}

#[test]
fn enter_or_right_goes_into_the_page_and_escape_back_to_the_list() {
    let mut st = open(Desk::default(), ConfigGroup::Sound);
    st.apply(ConfigEvent::Down);
    assert_eq!((st.selected_group(), st.setting_row()), (ConfigGroup::Sound, 1));
    st.apply(ConfigEvent::NextGroup);
    assert_eq!((st.selected_group(), st.in_detail(), st.setting_row()), (ConfigGroup::Screens, true, 0));
    st.apply(ConfigEvent::PrevGroup);
    assert_eq!(st.apply(ConfigEvent::Back), ConfigOutcome::None);
    assert_eq!((st.selected_group(), st.in_detail()), (ConfigGroup::Sound, false));
    st.apply(ConfigEvent::Right);
    assert!(st.in_detail());
    st.apply(ConfigEvent::Back);
    assert_eq!(st.apply(ConfigEvent::Back), ConfigOutcome::Back);
}

/// As in the game: first the names of the pages, here with what is set on them.
#[test]
fn first_come_the_names_of_the_pages_with_what_is_set() {
    for g in ConfigGroup::ALL {
        let st = ConfigState::at_group(Desk::default(), g);
        assert_eq!(texts(&st, "front_row_right"), ConfigGroup::ALL.map(|g| g.label()));
        let said = texts(&st, "front_value");
        assert!(said.len() == ConfigGroup::ALL.len() && said.iter().all(|s| !s.is_empty()), "{said:?}");
        assert_eq!(count(&st, "focus"), 1, "one place for the keys");
        assert!(texts(&st, "setting").is_empty() && texts(&st, "config_title").is_empty() && config_scene(&st).picture.is_none());
    }
}

/// As in the settings of a desktop: inside, the other pages stay in reach.
#[test]
fn an_open_page_stands_beside_the_names_of_the_others() {
    for g in ConfigGroup::ALL {
        let st = open(Desk::default(), g);
        assert_eq!(texts(&st, "config_row"), ConfigGroup::ALL.map(|g| g.label()));
        assert_eq!(texts(&st, "config_title"), [g.label()]);
        assert_eq!(texts(&st, "setting").len(), st.lines().len());
        assert_eq!(count(&st, "focus"), 1);
        assert!(texts(&st, "front_row_right").is_empty(), "the front is behind it");
    }
}

#[test]
fn a_click_opens_a_page_and_another_one_from_inside() {
    let mut st = ConfigState::new(Desk::default());
    st.apply(ConfigEvent::OpenGroup(2));
    assert_eq!((st.selected_group(), st.in_detail()), (ConfigGroup::Screens, true));
    st.apply(ConfigEvent::SelectRow(1));
    st.apply(ConfigEvent::OpenGroup(4));
    assert_eq!((st.selected_group(), st.in_detail(), st.setting_row()), (ConfigGroup::Keyboard, true, 0));
    st.apply(ConfigEvent::OpenGroup(99));
    assert_eq!(st.selected_group(), ConfigGroup::Keyboard);
}

/// Enter and Esc in quick turn: it goes on from where it is, never past its ends, and stands still at them.
#[test]
fn a_page_comes_and_goes_from_wherever_it_is() {
    let mut st = ConfigState::new(Desk::default());
    st.slide(0.0);
    assert_eq!(st.openness(), 0.0);
    st.apply(ConfigEvent::Confirm);
    let mut last = 0.0;
    for _ in 0..5 {
        st.slide(0.016);
        assert!(st.openness() > last && st.openness() < 1.0);
        last = st.openness();
    }
    let sc = config_scene(&st);
    assert!(sc.texts.iter().any(|t| t.role == "config_title") && !sc.under.is_empty(), "both are there on the way");
    st.apply(ConfigEvent::Back);
    st.slide(0.016);
    assert!(st.openness() < last && st.openness() > last - 0.2, "turns round without a jump");
    st.slide(5.0);
    assert_eq!(st.openness(), 0.0);
    assert!(!st.sliding());
    st.apply(ConfigEvent::Confirm);
    st.slide(5.0);
    assert_eq!(st.openness(), 1.0);
}

#[test]
fn power_tells_what_happens_while_away() {
    let mut desk = Desk::default();
    let told = |d: &Desk| (texts(&open(d.clone(), ConfigGroup::Away), "strip_centre"), texts(&open(d.clone(), ConfigGroup::Away), "strip_mark"));
    assert_eq!(told(&desk), (vec!["On".to_string()], vec!["Now".to_string()]));
    desk.put(Id::ScreensOff, 5);
    desk.put(Id::Lock, 10);
    assert_eq!(told(&desk).0, ["On", "Screen off", "Off and locked"]);
    assert_eq!(told(&desk).1, ["Now", "5 minutes", "10 minutes"]);
    desk.put(Id::Lock, 1);
    assert_eq!(told(&desk).0, ["On", "Locked", "Off and locked"]);
    desk.put(Id::Lock, 5);
    assert_eq!(told(&desk).0, ["On", "Off and locked"]);
}

#[test]
fn menu_tells_what_the_chosen_animation_does() {
    let mut desk = Desk::default();
    let mut seen = Vec::new();
    for v in 0..3 {
        desk.put(Id::Motion, v);
        seen.push(texts(&open(desk.clone(), ConfigGroup::Desktop), "strip_centre"));
    }
    assert_eq!(seen.iter().map(Vec::len).collect::<Vec<_>>(), [1, 3, 1]);
    assert!(seen[0] != seen[2]);
}

#[test]
fn arrows_change_enter_switches_and_a_value_counts_before_its_command_has_run() {
    let mut st = open(Desk::default(), ConfigGroup::Sound);
    let first = st.desk().get(Id::MenuSound);
    assert_eq!(st.apply(ConfigEvent::Right), set(Id::MenuSound, first + 5));
    assert_eq!(st.apply(ConfigEvent::Right), set(Id::MenuSound, first + 10));
    assert_eq!(st.apply(ConfigEvent::Confirm), ConfigOutcome::None, "a number has no next one");
    at(&mut st, Id::VolumeStep);
    assert_eq!(st.apply(ConfigEvent::Right), set(Id::VolumeStep, 10));
    assert_eq!(st.apply(ConfigEvent::Right), set(Id::VolumeStep, 1), "a choice goes round");

    let mut st = open(Desk::default(), ConfigGroup::Desktop);
    assert_eq!(st.apply(ConfigEvent::Confirm), set(Id::Motion, 2));
    assert_eq!(st.apply(ConfigEvent::Confirm), set(Id::Motion, 0), "also with Enter where all values are in sight");

    let mut st = open(Desk::default(), ConfigGroup::Pointer);
    at(&mut st, Id::Tap);
    for (e, v) in [(ConfigEvent::Left, 0), (ConfigEvent::Right, 1), (ConfigEvent::Confirm, 0)] {
        assert_eq!(st.apply(e), set(Id::Tap, v));
    }
    let mut st = open(Desk::default(), ConfigGroup::Keyboard);
    at(&mut st, Id::RepeatRate);
    assert_eq!(st.apply(ConfigEvent::Right), set(Id::RepeatRate, 35));
}

#[test]
fn space_turns_a_sound_off_and_brings_it_back() {
    let mut st = open(Desk::default(), ConfigGroup::Sound);
    st.apply(ConfigEvent::SetLevel(0, 0.05));
    // Two quick presses count twice, even before the first has been carried out.
    assert_eq!((st.apply(ConfigEvent::Right), st.apply(ConfigEvent::Right)), (set(Id::MenuSound, 10), set(Id::MenuSound, 15)));
    assert_eq!(st.apply(ConfigEvent::Mute), set(Id::MenuSound, 0));
    assert_eq!(st.apply(ConfigEvent::Left), ConfigOutcome::None);
    assert_eq!(st.apply(ConfigEvent::Mute), set(Id::MenuSound, 40), "Space brings it back");
    let mut st = open(Desk::default(), ConfigGroup::Pointer);
    at(&mut st, Id::Tap);
    assert_eq!(st.apply(ConfigEvent::Mute), set(Id::Tap, 0), "elsewhere Space is Enter, as on the other pages");
}

#[test]
fn a_number_at_its_end_sends_nothing_more() {
    let mut st = open(Desk::default(), ConfigGroup::Pointer);
    assert_eq!(st.apply(ConfigEvent::SetLevel(0, 7.0)), set(Id::PadSpeed, 100));
    assert_eq!(st.apply(ConfigEvent::Right), ConfigOutcome::None);
    assert_eq!(st.apply(ConfigEvent::SetLevel(0, -1.0)), set(Id::PadSpeed, -100));
}

#[test]
fn a_click_on_a_track_sets_the_value_and_a_switch_has_none() {
    let mut st = open(Desk::default(), ConfigGroup::Pointer);
    assert_eq!(st.apply(ConfigEvent::SetLevel(6, 1.0)), set(Id::MouseSpeed, 100));
    assert_eq!(st.setting_row(), 6);
    assert_eq!(st.apply(ConfigEvent::SetLevel(3, 0.5)), ConfigOutcome::None);
    assert_eq!(st.apply(ConfigEvent::SelectRow(99)), ConfigOutcome::None, "no such row");
    assert_eq!(st.setting_row(), 6);
}

#[test]
fn del_brings_the_first_value_back_and_is_only_named_where_it_does_something() {
    let mut st = open(Desk::default(), ConfigGroup::Pointer);
    let named = |st: &ConfigState| keys(st).iter().any(|k| k.contains("Default"));
    assert_eq!(st.apply(ConfigEvent::Reset), ConfigOutcome::None, "it is the first value already");
    assert!(!named(&st));
    st.apply(ConfigEvent::Right);
    assert!(named(&st), "{:?}", keys(&st));
    assert_eq!(st.apply(ConfigEvent::Reset), set(Id::PadSpeed, 0));
    assert!(!named(&st));
}

#[test]
fn every_line_can_be_reached_and_every_control_ends_at_the_same_edge() {
    for g in ConfigGroup::ALL {
        let mut desk = desk_with("reach", "{}", "", &[screen("eDP-1", Some(false)), screen("DP-1", Some(true))]);
        desk.put(Id::NightOn, 1);
        let mut st = open(desk, g);
        for (i, e) in st.entries().iter().enumerate() {
            let sc = config_scene(&st);
            let rows: Vec<_> = sc.texts.iter().filter(|t| t.role == "setting").collect();
            assert_eq!(rows.iter().filter(|r| r.selected).map(|r| r.text.as_str()).collect::<Vec<_>>(), [e.label.as_str()], "{g:?} {i}");
            assert!(sc.texts.iter().filter(|t| t.role.starts_with("setting") || t.role.starts_with("preview")).all(|r| r.y + r.h <= layout::END_Y && r.x >= layout::BOX_X && r.x + r.max_width <= layout::RIGHT + 0.5));
            for s in sc.shapes.iter().filter(|s| ["switch", "parts", "drop"].contains(&s.name.as_str())) {
                assert!((shape_box(s)[2] - layout::RIGHT).abs() < 0.5, "{g:?} {}", s.name);
            }
            st.apply(ConfigEvent::Down);
        }
        assert_eq!((st.setting_row(), st.scroll()), (0, 0), "the last line goes on to the first");
    }
}

#[test]
fn no_name_or_description_runs_into_its_control() {
    for g in ConfigGroup::ALL {
        for e in desk_with("fits", "{}", "", &[screen("DP-1", Some(true)), screen("HDMI-A-1", Some(true))]).entries(g) {
            let from = match control(&e) {
                Control::Track => layout::track_rect(0.0)[0],
                Control::Switch => layout::switch_rect(0.0)[0],
                Control::Parts(l) => layout::part_rect(0.0, 0, l.len())[0],
                Control::List => layout::drop_rect(0.0)[0],
            };
            let ends = |t: &str, px: f32| layout::TEXT_X + p3r_ui::art::text_width(t, px);
            assert!(ends(&e.label, 30.0) < from - 16.0 && ends(&e.info, 21.0) < from - 16.0, "{:?}", e.id);
        }
    }
}

/// Drawn with an ellipsis, a value cannot be read.
#[test]
fn every_value_fits_its_control() {
    let wide = |t: &str, px: f32| p3r_ui::art::text_width(t, px);
    let desk = Desk::default();
    for e in ConfigGroup::ALL.into_iter().flat_map(|g| desk.entries(g)) {
        let (values, px, room) = match (control(&e), e.kind) {
            (Control::Switch, _) => continue,
            (Control::Track, p3r_actions::desk::Kind::Range { min, max, .. }) => (vec![min, max, desk.get(e.id)], 28.0, { let [x, _, w, _] = layout::track_rect(0.0); layout::RIGHT - x - w - 16.0 }),
            (Control::Parts(l), _) => (l.to_vec(), 26.0, layout::part_rect(0.0, 0, l.len())[2] - 12.0),
            _ => (e.values(), 27.0, layout::drop_rect(0.0)[2] - 62.0),
        };
        for v in values {
            let t = desk.shown_as(e.id, v);
            assert!(wide(&t, px) <= room, "{:?} {t:?}: {} in {room}", e.id, wide(&t, px));
        }
    }
}

#[test]
fn a_page_that_is_too_long_scrolls_no_further_than_it_must() {
    let names: Vec<String> = (0..9).map(|i| format!("DP-{i}")).collect();
    let mut st = open(desk_with("long", "{}", "", &names.iter().map(|n| screen(n, Some(false))).collect::<Vec<_>>()), ConfigGroup::Screens);
    let (n, seen) = (st.entries().len(), st.lines().len());
    assert!(n > seen && seen >= 6, "the picture under them keeps its room");
    for _ in 1..seen {
        st.apply(ConfigEvent::Down);
    }
    assert_eq!(st.scroll(), 0);
    st.apply(ConfigEvent::Down);
    let moved = st.scroll();
    assert!((1..=2).contains(&moved), "{moved}");
    assert_eq!(st.lines().last().unwrap().row, seen);
    st.apply(ConfigEvent::Up);
    assert_eq!(st.scroll(), moved, "rows do not move under a pointer without need");
    st.apply(ConfigEvent::SelectRow(n - 1));
    assert_eq!(st.lines().last().unwrap().row, n - 1);
    assert!(st.lines()[0].head.is_some(), "the heading stays, also when its first line is out of sight");
}

#[test]
fn lines_stand_under_the_name_of_their_device() {
    let heads = |g| open(Desk::default(), g).lines().iter().filter_map(|l| l.head).collect::<Vec<_>>();
    assert_eq!(heads(ConfigGroup::Pointer), ["Touchpad", "Mouse"]);
    assert_eq!(heads(ConfigGroup::Screens), ["Screen"], "the switch of the night light names its own");
    assert!(heads(ConfigGroup::Keyboard).is_empty(), "one device needs no name");
}

#[test]
fn few_values_stand_side_by_side_and_a_click_takes_one() {
    let mut st = open(Desk::default(), ConfigGroup::Desktop);
    assert_eq!(texts(&st, "setting_value_centre"), ["Balanced", "Open windows"]);
    assert_eq!(texts(&st, "setting_other_centre"), ["Reduced", "Full", "Wallpaper"]);
    assert_eq!(st.apply(ConfigEvent::Pick(0, 0)), set(Id::Motion, 0));
    assert_eq!(st.apply(ConfigEvent::Pick(0, 0)), ConfigOutcome::None);
    assert_eq!(st.apply(ConfigEvent::Pick(0, 9)), ConfigOutcome::None, "no such value");
}

#[test]
fn many_values_open_as_a_list_that_only_enter_or_a_click_takes_from() {
    let mut st = open(Desk::default(), ConfigGroup::Away);
    assert!(st.popup().is_empty());
    assert_eq!(st.apply(ConfigEvent::Confirm), ConfigOutcome::None);
    let marked = |st: &ConfigState| st.popup().iter().find(|p| p.2).map(|p| p.0);
    assert_eq!((marked(&st), texts(&st, "setting_choice").len()), (Some(0), st.popup().len()));
    st.apply(ConfigEvent::Down);
    assert_eq!((marked(&st), st.desk().get(Id::ScreensOff), st.setting_row()), (Some(1), 0, 0), "only marked");
    st.apply(ConfigEvent::Back);
    assert!(st.popup().is_empty() && st.in_detail() && st.desk().get(Id::ScreensOff) == 0, "Escape closes just the list");
    st.apply(ConfigEvent::Confirm);
    for e in [ConfigEvent::Right, ConfigEvent::Left, ConfigEvent::Reset] {
        assert_eq!(st.apply(e), ConfigOutcome::None, "{e:?}");
        assert_eq!((marked(&st), st.desk().get(Id::ScreensOff)), (Some(0), 0), "{e:?} would make Cancel a lie");
    }
    st.apply(ConfigEvent::Down);
    assert_eq!(st.apply(ConfigEvent::Mute), set(Id::ScreensOff, 1), "Space takes it, as Enter does");
    assert!(st.popup().is_empty());
    st.apply(ConfigEvent::Confirm);
    st.apply(ConfigEvent::Down);
    assert_eq!(st.apply(ConfigEvent::Confirm), set(Id::ScreensOff, 2));
    assert!(st.popup().is_empty());

    // Half hours of a day: more than can be seen, and the last can be reached.
    let mut desk = Desk::default();
    desk.put(Id::NightOn, 1);
    let mut st = open(desk, ConfigGroup::Screens);
    at(&mut st, Id::WarmUntil);
    st.apply(ConfigEvent::Confirm);
    for _ in 0..60 {
        st.apply(ConfigEvent::Down);
        assert_eq!(st.popup().len(), layout::POPUP_ROWS);
        assert!(marked(&st).is_some() && st.popup().iter().all(|p| p.1[1] + p.1[3] <= layout::END_Y));
    }
    assert_eq!(marked(&st), Some(23 * 60 + 30));
    st.apply(ConfigEvent::NextGroup);
    assert!(st.popup().is_empty(), "another page leaves no list behind");
}

/// Words are drawn over all shapes, so none may be left where the list is.
#[test]
fn nothing_shines_through_an_open_list() {
    let mut desk = Desk::default();
    desk.put(Id::NightOn, 1);
    let mut st = open(desk, ConfigGroup::Screens);
    at(&mut st, Id::WarmFrom);
    st.apply(ConfigEvent::Confirm);
    let rows = st.popup();
    let (x, top, foot) = (rows[0].1[0], rows[0].1[1], rows.last().unwrap().1[1] + rows[0].1[3]);
    let sc = config_scene(&st);
    for t in sc.texts.iter().filter(|t| t.role != "setting_choice" && !t.role.starts_with("guide") && !t.role.starts_with("help")) {
        let mid = t.y + t.h * 0.5;
        assert!(words(t)[1] <= x || mid < top || mid > foot, "{} {:?}", t.role, t.text);
    }
}

#[test]
fn without_night_light_its_lines_wait_and_one_switch_wakes_them() {
    let mut desk = Desk::default();
    desk.put(Id::NightOn, 0);
    let mut st = open(desk, ConfigGroup::Screens);
    at(&mut st, Id::Warmth);
    assert_eq!(st.apply(ConfigEvent::Right), ConfigOutcome::Refused);
    at(&mut st, Id::NightOn);
    assert_eq!(st.apply(ConfigEvent::Confirm), set(Id::NightOn, 1));
    at(&mut st, Id::Warmth);
    assert!(matches!(st.apply(ConfigEvent::Right), ConfigOutcome::Run(_)));
}

#[test]
fn what_the_owners_own_file_sets_is_shown_as_such_and_not_changed() {
    let mut st = open(desk_with("locked", "{}", "input { touchpad { accel-speed 0.4; } }", &[]), ConfigGroup::Pointer);
    for e in [ConfigEvent::Left, ConfigEvent::Right, ConfigEvent::Confirm, ConfigEvent::Reset, ConfigEvent::SetLevel(0, 1.0)] {
        assert_eq!(st.apply(e), ConfigOutcome::Refused, "{e:?}");
    }
    assert_eq!(st.desk().get(Id::PadSpeed), 0);
    assert_eq!(texts(&st, "setting_info")[0], "Set in niri.kdl");
    assert!(!keys(&st).iter().any(|k| k.contains("Adjust")));
    at(&mut st, Id::MouseSpeed);
    assert_eq!(st.apply(ConfigEvent::Right), set(Id::MouseSpeed, 10), "the mouse is not in that file");
}

fn screen(name: &str, vrr: Option<bool>) -> Screen {
    let mode = Mode { width: 1920, height: 1080, mhz: 60_000 };
    Screen { name: name.into(), label: name.into(), id: format!("id {name}"), mode: Some(mode), modes: vec![mode], scale: 100, pos: (0, 0), width: 1920, level: None, vrr }
}

#[test]
fn only_screens_that_can_follow_the_picture_have_a_line_for_it() {
    let desk = desk_with("vrr", "{}", "", &[screen("eDP-1", Some(false)), screen("HDMI-A-1", None)]);
    let mut st = open(desk, ConfigGroup::Screens);
    assert_eq!(st.entries().iter().filter(|e| matches!(e.id, Id::Vrr(_))).count(), 1);
    at(&mut st, Id::Vrr(0));
    assert_eq!(st.apply(ConfigEvent::Confirm), set(Id::Vrr(0), 1));
}

#[test]
fn displays_shows_the_classroom_in_the_chosen_warmth() {
    let mut desk = Desk::default();
    desk.put(Id::NightOn, 1);
    let mut st = open(desk, ConfigGroup::Screens);
    let picture = |st: &ConfigState| config_scene(st).picture.unwrap();
    let light = picture(&st).light;
    assert_eq!((picture(&st).day, light), ([1.0; 3], warm_white(4500)));
    at(&mut st, Id::Warmth);
    st.apply(ConfigEvent::SetLevel(1, 0.0));
    assert!(picture(&st).light[2] < light[2], "warmer has less blue");
}

/// Toggling the light, dragging its temperature, an open list of hours, a scrolled page: the picture is there through all.
#[test]
fn the_picture_of_the_night_light_never_goes_away() {
    for screens in 0..5 {
        let list: Vec<Screen> = (0..screens).map(|i| screen(&format!("DP-{i}"), Some(false))).collect();
        for on in [0, 1] {
            for warmed in [None, Some(2500), Some(4500), Some(6000)] {
                let mut desk = desk_with(&format!("stays{screens}{on}"), "{}", "", &list);
                desk.put(Id::NightOn, on);
                let n = desk.entries(ConfigGroup::Screens).len();
                for row in 0..n {
                    for popup in [false, true] {
                        let mut st = open(desk.clone(), ConfigGroup::Screens);
                        st.live.warmed = warmed;
                        st.apply(ConfigEvent::SelectRow(row));
                        if popup && matches!(control(&st.entries()[row]), Control::List) {
                            st.apply(ConfigEvent::Confirm);
                        }
                        let what = format!("{screens} screens, on {on}, warmed {warmed:?}, row {row}, list {popup}");
                        let p = config_scene(&st).picture.unwrap_or_else(|| panic!("no picture: {what}"));
                        let [x, y, w, h] = p.rect;
                        assert!(h > 200.0 && x >= layout::BOX_X && y + h <= layout::END_Y, "{what}: {:?}", p.rect);
                        assert!(st.lines().iter().all(|l| l.y + layout::ROW_H < y), "over a line: {what}");
                        assert!(st.popup().iter().all(|(_, r, _)| r[0] - 3.0 >= x + w), "under the list: {what}");
                        assert!(p.day.iter().chain(&p.light).all(|c| (0.0..=1.0).contains(c)), "{what}: {p:?}");
                    }
                }
            }
        }
    }
}

/// While the screens are warmed the picture is drawn against it: what reaches the eye is still day at the left and the
/// chosen light at the right.
#[test]
fn on_a_warmed_screen_the_picture_still_compares_day_with_evening() {
    let mut desk = Desk::default();
    desk.put(Id::NightOn, 1);
    let mut st = open(desk, ConfigGroup::Screens);
    for warmed in [3500, 4500, 6000] {
        st.live.warmed = Some(warmed);
        let p = config_scene(&st).picture.unwrap();
        let seen = |c: [f32; 3]| { let w = warm_white(warmed); [c[0] * w[0], c[1] * w[1], c[2] * w[2]] };
        let (day, eve, want) = (seen(p.day), seen(p.light), warm_white(4500));
        let blue = |c: [f32; 3]| c[2] / c[0];
        assert!(blue(day) > blue(eve) + 0.1, "{warmed}: {day:?} {eve:?}");
        if warmed >= 4500 {
            assert!((blue(day) - 1.0).abs() < 0.02 && (blue(eve) - want[2]).abs() < 0.02, "{warmed}: {day:?} {eve:?}");
        }
        assert!(p.day.iter().all(|c| *c >= 0.54), "too dark to judge: {p:?}");
    }
}

#[test]
fn a_lower_temperature_is_always_a_warmer_white() {
    let day = warm_white(6500);
    assert!(day.iter().all(|c| *c > 0.98), "{day:?}");
    let mut last = day;
    for k in [6000, 5000, 4500, 4000, 3500, 3000, 2500] {
        let c = warm_white(k);
        assert!(c[0] == 1.0 && c[1] < last[1] && c[2] < last[2] && c[1] > c[2], "{k}: {c:?}");
        last = c;
    }
}

#[test]
fn sound_shows_what_is_playing_and_rests_in_silence() {
    let mut st = open(Desk::default(), ConfigGroup::Sound);
    let bars = |st: &ConfigState| config_scene(st).shapes.iter().filter(|s| s.name == "band").map(shape_box).collect::<Vec<_>>();
    let quiet = bars(&st);
    assert!(quiet.len() == BARS && quiet.iter().all(|b| b[3] - b[1] < 4.0));
    st.live.heard = std::array::from_fn(|i| i as f32 / (BARS - 1) as f32);
    let b = bars(&st);
    assert!(b[2..].windows(2).all(|w| w[1][1] < w[0][1]), "louder is taller");
    assert!(b.iter().all(|b| b[0] >= layout::BOX_X && b[2] <= layout::BOX_X + layout::BOX_W && b[3] <= layout::END_Y));
}

#[test]
fn what_was_typed_stays_while_the_keys_are_set_and_is_forgotten_with_the_page() {
    let mut st = open(Desk::default(), ConfigGroup::Keyboard);
    let empty = texts(&st, "preview_typed");
    for _ in 0..200 {
        st.live.type_in("a");
    }
    let typed = texts(&st, "preview_typed");
    assert!(typed[0].starts_with("aaaaa") && typed[0].len() < 60, "{typed:?}");
    st.apply(ConfigEvent::Down);
    assert_eq!(texts(&st, "preview_typed"), typed, "to compare one speed with the next");
    st.apply(ConfigEvent::NextGroup);
    st.apply(ConfigEvent::PrevGroup);
    assert_eq!(texts(&st, "preview_typed"), empty);
}

#[test]
fn the_keys_show_the_letters_of_the_chosen_layout() {
    let mut st = open(Desk::default(), ConfigGroup::Keyboard);
    let before = texts(&st, "preview_key_centre");
    at(&mut st, Id::Layout);
    st.apply(ConfigEvent::Right);
    assert!(before.len() > 40 && texts(&st, "preview_key_centre") != before);
}

#[test]
fn the_bar_glides_to_the_line_and_then_everything_rests() {
    let mut st = open(Desk::default(), ConfigGroup::Pointer);
    let bar = |st: &ConfigState| shape_box(config_scene(st).shapes.iter().find(|s| s.name == "focus").unwrap())[1];
    let (first, turns) = (bar(&st), st.turns());
    st.apply(ConfigEvent::Down);
    assert!(st.turns() != turns);
    st.age = 0.0;
    assert_eq!(bar(&st), first);
    st.age = 0.05;
    assert!(bar(&st) > first && bar(&st) < first + layout::ROW_H);
    st.age = 0.2;
    assert_eq!(bar(&st), first + layout::ROW_H, "soon enough not to be waited for");
}

#[test]
fn nothing_happens_while_away_until_the_owner_wants_it() {
    let mut st = open(Desk::default(), ConfigGroup::Away);
    assert_eq!(texts(&st, "setting_value"), ["Never", "Never"]);
    assert_eq!(st.apply(ConfigEvent::Right), set(Id::ScreensOff, 1));
    at(&mut st, Id::Lock);
    assert_eq!(st.apply(ConfigEvent::Left), set(Id::Lock, 60), "round the other way");
    assert_eq!(texts(&st, "setting_value"), ["1 minute", "1 hour"]);
}
