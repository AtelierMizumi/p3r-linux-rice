//! Controller flow for System, Config, and Shortcuts screens (pure). End-to-end flows are in `nested_system.rs`.
use p3r_daemon::pointer::ConfigHit;
use p3r_actions::desktop::App;
use p3r_actions::desk::{Desk, Id};
use p3r_actions::system::PowerAction;
use p3r_daemon::input::{Intent, KeyMods, KeyPress, KeyMap};
use p3r_daemon::policy::{Action, Controller, Screen};
use p3r_data::UiCue;
use p3r_ui::{
    categories_from, CampCommand, CampScreenKind, CampSnapshot, CampState, ConfigCommand,
    ConfigGroup, ConfirmChoice, MotionMode, RootEntry, SkillState,
};
use std::time::{Duration, Instant};

fn dummy_skill() -> SkillState {
    let app = App {
        id: "a.desktop".into(),
        name: "Alpha".into(),
        comment: None,
        icon: None,
        categories: vec![],
        exec: "/bin/true".into(),
        try_exec: None,
        terminal: false,
        path: None,
        desktop_file: "/x".into(),
    };
    SkillState::new(categories_from(&[app], &[]), 8)
}

#[test]
fn enter_on_root_system_opens_system_and_escape_returns_to_root_idle() {
    let mut c = Controller::default();
    let t = Instant::now();
    c.shown();
    c.policy.after_present(t);
    assert!(!c.policy.wants_frame(t));

    // Verify returning from Skill clears the LOOP_SECONDS animation timer on Root (M4 deferred minor).
    assert_eq!(c.key_at(Some(Intent::Confirm), t), Action::OpenSkill);
    c.open_skill(dummy_skill(), t);
    c.policy.after_present(t);
    assert!(c.policy.wants_frame(t), "Skill starts crosshair loop animation");
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::None);
    assert_eq!(c.screen, Screen::Root);
    assert!(c.policy.wants_frame(t), "one frame wanted to draw Root");
    c.policy.after_present(t);
    assert!(
        !c.policy.wants_frame(t + Duration::from_millis(50)),
        "Root must be idle after one present (no lingering Skill animation timer)"
    );

    // Navigate up once from Skill to wrap to System, open System, then return to Root and verify idle.
    assert_eq!(c.key_at(Some(Intent::Up), t), Action::None);
    assert_eq!(c.selection, RootEntry::System);
    c.policy.after_present(t);
    assert_eq!(c.key_at(Some(Intent::Confirm), t), Action::OpenSystem);
    c.open_system(t);
    assert_eq!(c.screen, Screen::System);
    assert!(c.system.is_some());
    assert!(c.policy.wants_frame(t));
    c.policy.after_present(t);
    assert!(!c.policy.wants_frame(t));

    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::None);
    assert_eq!(c.screen, Screen::Root);
    assert!(c.system.is_none());
    assert!(c.policy.wants_frame(t));
    c.policy.after_present(t);
    assert!(!c.policy.wants_frame(t + Duration::from_millis(50)));
}

#[test]
fn power_action_requires_confirm_and_failure_keeps_menu_open_with_banner() {
    let mut c = Controller::default();
    let t = Instant::now();
    c.shown();
    c.key_at(Some(Intent::Up), t); // System
    assert_eq!(c.key_at(Some(Intent::Confirm), t), Action::OpenSystem);
    c.open_system(t);

    // Move down 2 slots from SHORTCUTS -> CONFIG -> LOCK.
    for _ in 0..2 {
        assert_eq!(c.key_at(Some(Intent::Down), t), Action::None);
    }
    assert_eq!(c.system.as_ref().unwrap().selected_entry().label, "LOCK");

    // Enter opens confirm modal defaulting to Cancel; second Enter cancels safely.
    assert_eq!(c.key_at(Some(Intent::Confirm), t), Action::None);
    assert_eq!(
        c.system.as_ref().unwrap().pending_confirm().unwrap().choice,
        ConfirmChoice::Cancel
    );
    assert_eq!(c.key_at(Some(Intent::Confirm), t), Action::None);
    assert!(c.system.as_ref().unwrap().pending_confirm().is_none());

    // Enter -> Right -> Enter produces ExecutePower(Lock).
    assert_eq!(c.key_at(Some(Intent::Confirm), t), Action::None);
    assert_eq!(c.key_at(Some(Intent::Right), t), Action::None);
    assert_eq!(
        c.system.as_ref().unwrap().pending_confirm().unwrap().choice,
        ConfirmChoice::Confirm
    );
    assert_eq!(
        c.key_at(Some(Intent::Confirm), t),
        Action::ExecutePower(PowerAction::Lock)
    );

    // Failure keeps SYSTEM open with an error banner.
    c.policy.after_present(t);
    assert_eq!(
        c.finish_action(Err("loginctl failed (exit 1): denied".into()), true, t),
        Action::None
    );
    assert!(c.is_visible());
    assert_eq!(c.screen, Screen::System);
    assert!(c.banner(t).unwrap().contains("loginctl failed"));
    assert!(c.policy.wants_frame(t));

    // Success hides menu.
    assert_eq!(c.finish_action(Ok(()), true, t), Action::Hide);
}

#[test]
fn config_command_failure_shows_banner_and_keeps_config_open() {
    let mut c = Controller::default();
    let t = Instant::now();
    c.shown();
    c.open_system(t);
    c.key_at(Some(Intent::Down), t); // CONFIG
    assert_eq!(c.key_at(Some(Intent::Confirm), t), Action::OpenConfig(None));
    c.open_config(None, Desk::default(), t);
    assert_eq!(c.screen, Screen::Config);
    assert_eq!(c.config.as_ref().unwrap().selected_group(), ConfigGroup::Desktop);

    // Enter detail, press Right.
    assert_eq!(c.key_at(Some(Intent::Confirm), t), Action::None);
    assert!(c.config.as_ref().unwrap().in_detail());
    assert_eq!(
        c.key_at(Some(Intent::Right), t),
        Action::RunConfig(ConfigCommand::Set(Id::Motion, 2))
    );

    // Failure shows banner and keeps Config open.
    c.policy.after_present(t);
    assert_eq!(
        c.finish_action(Err("settings.json: denied".into()), false, t),
        Action::None
    );
    assert!(c.is_visible());
    assert_eq!(c.screen, Screen::Config);
    assert!(c.banner(t).unwrap().contains("settings.json"));
    assert!(c.policy.wants_frame(t));

    // Subsequent success clears banner and keeps Config open without lingering animation timer.
    c.policy.after_present(t);
    assert_eq!(c.finish_action(Ok(()), false, t), Action::None);
    assert!(c.is_visible());
    assert_eq!(c.screen, Screen::Config);
    assert!(c.banner(t).is_none());
    assert!(c.policy.wants_frame(t));
    c.policy.after_present(t);
    assert!(!c.policy.wants_frame(t + Duration::from_millis(50)));
}

#[test]
fn escape_walks_config_detail_to_list_to_system_to_root_to_hide() {
    let mut c = Controller::default();
    let t = Instant::now();
    c.shown();
    c.open_system(t);
    c.key_at(Some(Intent::Down), t); // CONFIG
    assert_eq!(c.key_at(Some(Intent::Confirm), t), Action::OpenConfig(None));
    c.open_config(Some(ConfigGroup::Screens), Desk::default(), t);
    assert_eq!(c.config.as_ref().unwrap().selected_group(), ConfigGroup::Screens);
    assert!(!c.config.as_ref().unwrap().in_detail());

    assert_eq!(c.key_at(Some(Intent::Confirm), t), Action::None);
    assert!(c.config.as_ref().unwrap().in_detail());

    // Escape 1: detail -> list
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::None);
    assert_eq!(c.screen, Screen::Config);
    assert!(!c.config.as_ref().unwrap().in_detail());

    // Escape 2: Config list -> System
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::None);
    assert_eq!(c.screen, Screen::System);
    assert!(c.config.is_none());
    assert!(c.system.is_some());

    // Escape 3: System -> Root
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::None);
    assert_eq!(c.screen, Screen::Root);
    assert!(c.system.is_none());

    // Escape 4: Root -> Hide
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::Hide);
    c.hidden();
    assert!(!c.is_visible());
    assert_eq!(c.screen, Screen::Root);
}

#[test]
fn shortcuts_screen_returns_to_system_on_escape() {
    let mut c = Controller::default();
    let t = Instant::now();
    c.shown();
    c.open_system(t);
    assert_eq!(c.system.as_ref().unwrap().selected_entry().label, "SHORTCUTS");
    assert_eq!(c.key_at(Some(Intent::Confirm), t), Action::OpenShortcuts);

    c.open_shortcuts();
    assert_eq!(c.screen, Screen::Shortcuts);
    assert!(c.policy.wants_frame(t));
    c.policy.after_present(t);
    assert!(!c.policy.wants_frame(t));

    // Other intents are no-ops on Shortcuts.
    for intent in [Intent::Up, Intent::Down, Intent::Left, Intent::Right, Intent::Confirm] {
        assert_eq!(c.key_at(Some(intent.clone()), t), Action::None);
        assert_eq!(c.screen, Screen::Shortcuts);
    }

    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::None);
    assert_eq!(c.screen, Screen::System);
    assert!(c.system.is_some());
    assert!(c.policy.wants_frame(t));
}

#[test]
fn config_shortcuts_and_m10_camp_opened_from_root_return_to_root_on_escape() {
    use p3r_actions::camp::ItemSnapshot;

    let mut c = Controller::default();
    let t = Instant::now();
    c.shown();
    assert_eq!(c.key_at(Some(Intent::Down), t), Action::None);
    assert_eq!(c.selection, RootEntry::Item);
    assert_eq!(
        c.key_at(Some(Intent::Confirm), t),
        Action::OpenCamp(CampScreenKind::Item)
    );
    let camp = CampState::new(
        CampScreenKind::Item,
        CampSnapshot::Item(ItemSnapshot::default()),
    );
    c.open_camp(camp, t);
    assert_eq!(c.screen, Screen::Camp(CampScreenKind::Item));
    assert_eq!(c.key_at(Some(Intent::Refresh), t), Action::RunCamp(CampCommand::Refresh { rescan_wifi: false }));
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::None);
    assert_eq!(c.screen, Screen::Root);
    assert!(c.camp.is_none());

    c.open_config(Some(ConfigGroup::Sound), Desk::default(), t);
    assert_eq!(c.screen, Screen::Config);
    assert!(c.system.is_none());
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::None);
    assert_eq!(c.screen, Screen::Root);

    c.open_shortcuts();
    assert_eq!(c.screen, Screen::Shortcuts);
    assert!(c.system.is_none());
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::None);
    assert_eq!(c.screen, Screen::Root);
}

#[test]
fn the_mouse_turns_pages_by_click_and_sets_values_at_once() {
    let mut c = Controller::default();
    let t = Instant::now();
    c.shown();
    c.open_config(None, Desk::default(), t);
    c.policy.after_present(t);
    let page = |c: &Controller| c.config.as_ref().unwrap().selected_group();
    c.hover_config(Some(ConfigHit::Group(3)), t);
    assert_eq!((page(&c), c.config.as_ref().unwrap().in_detail()), (ConfigGroup::Pointer, false), "on the front the cursor follows");
    c.click_config(ConfigHit::Group(1), t);
    assert_eq!((page(&c), c.config.as_ref().unwrap().in_detail()), (ConfigGroup::Sound, true));
    c.hover_config(Some(ConfigHit::Group(3)), t);
    assert_eq!(page(&c), ConfigGroup::Sound, "inside, the pointer only passes over the names");
    c.click_config(ConfigHit::Group(0), t);
    c.hover_config(Some(ConfigHit::Row(1)), t);
    assert!(c.config.as_ref().unwrap().in_detail());
    assert_eq!(c.config.as_ref().unwrap().setting_row(), 1);
    c.take_cues();
    assert_eq!(c.click_config(ConfigHit::Row(1), t), Action::None, "a name is only chosen");
    assert_eq!(c.take_cues(), [UiCue::Cursor], "but no click is silent");
    assert_eq!(c.click_config(ConfigHit::Pick(1, 1), t), Action::RunConfig(ConfigCommand::Set(Id::Backdrop, 1)));
    assert_eq!(c.click_config(ConfigHit::Pick(1, 1), t), Action::None, "it is that already");
    c.click_config(ConfigHit::Group(1), t);
    assert_eq!(c.click_config(ConfigHit::Level(0, 0.6), t), Action::RunConfig(ConfigCommand::Set(Id::MenuSound, 60)), "straight from the list of pages");
    c.click_config(ConfigHit::Group(3), t);
    assert_eq!(c.click_config(ConfigHit::Press(4), t), Action::RunConfig(ConfigCommand::Set(Id::Tap, 0)), "a switch");
}

#[test]
fn a_slider_follows_the_pointer_until_the_button_is_let_go() {
    let mut c = Controller::default();
    let t = Instant::now();
    c.shown();
    c.open_config(Some(ConfigGroup::Sound), Desk::default(), t);
    let [x, _, w, _] = p3r_ui::config::layout::track_rect(0.0);
    assert_eq!(c.drag_config(x, t), None, "nothing is held");
    c.click_config(ConfigHit::Level(0, 0.6), t);
    assert_eq!(c.drag_config(x + w * 0.8, t), Some(Action::RunConfig(ConfigCommand::Set(Id::MenuSound, 80))));
    assert_eq!(c.drag_config(x + w * 0.8, t), Some(Action::None), "no further step, nothing to do");
    assert_eq!(c.drag_config(x + w * 9.0, t), Some(Action::RunConfig(ConfigCommand::Set(Id::MenuSound, 100))));
    c.release_pointer();
    assert_eq!(c.drag_config(x, t), None);
}

#[test]
fn an_open_list_takes_a_click_or_closes_beside_it() {
    let mut c = Controller::default();
    let t = Instant::now();
    c.shown();
    c.open_config(Some(ConfigGroup::Away), Desk::default(), t);
    let rows = |c: &Controller| c.config.as_ref().unwrap().popup().len();
    assert_eq!(c.click_config(ConfigHit::Press(0), t), Action::None);
    assert!(rows(&c) > 3);
    c.hover_config(Some(ConfigHit::Choice(0, 5)), t);
    assert!(c.config.as_ref().unwrap().popup().iter().any(|p| p.0 == 5 && p.2));
    c.click_config(ConfigHit::Beside, t);
    assert_eq!((rows(&c), c.screen), (0, Screen::Config));
    c.click_config(ConfigHit::Press(0), t);
    assert_eq!(c.click_config(ConfigHit::Choice(0, 5), t), Action::RunConfig(ConfigCommand::Set(Id::ScreensOff, 5)));
    assert_eq!(rows(&c), 0);
}

#[test]
fn tab_goes_to_the_next_group_del_to_the_first_value_and_space_mutes() {
    let mut c = Controller::default();
    let t = Instant::now();
    c.shown();
    c.open_config(Some(ConfigGroup::Sound), Desk::default(), t);
    c.key_at(Some(Intent::Confirm), t);
    c.take_cues();
    assert_eq!(c.key_at(Some(Intent::Mute), t), Action::RunConfig(ConfigCommand::Set(Id::MenuSound, 0)));
    assert_eq!(c.key_at(Some(Intent::Delete), t), Action::RunConfig(ConfigCommand::Set(Id::MenuSound, 40)));
    c.take_cues();
    c.key_at(Some(Intent::NextTab), t);
    assert_eq!((c.config.as_ref().unwrap().selected_group(), c.take_cues()), (ConfigGroup::Screens, vec![UiCue::Page]));
    c.key_at(Some(Intent::PrevTab), t);
    assert_eq!(c.config.as_ref().unwrap().selected_group(), ConfigGroup::Sound);
    c.key_at(Some(Intent::Last), t);
    assert_eq!(c.config.as_ref().unwrap().setting_row(), 2);
}

/// The keys of the game, as its `DefaultInput.ini` names them.
const INI: &str = concat!(
    "[/Script/Engine.InputSettings]\n",
    "+ActionMappings=(ActionName=\"PM_LU\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=W)\n",
    "+ActionMappings=(ActionName=\"PM_LD\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=S)\n",
    "+ActionMappings=(ActionName=\"PM_LL\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=A)\n",
    "+ActionMappings=(ActionName=\"PM_LR\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=D)\n",
    "+ActionMappings=(ActionName=\"PM_RR\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=SpaceBar)\n",
    "+ActionMappings=(ActionName=\"PM_RD\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=L)\n",
    "+ActionMappings=(ActionName=\"PM_RL\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=K)\n",
    "+ActionMappings=(ActionName=\"PM_RU\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=O)\n",
    "+ActionMappings=(ActionName=\"PM_L1\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=Z)\n",
    "+ActionMappings=(ActionName=\"PM_R1\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=M)\n",
    "+ActionMappings=(ActionName=\"PM_OPTION\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=E)\n",
    "+ActionMappings=(ActionName=\"PM_TOUCH\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=R)\n",
);

#[test]
fn letters_go_to_the_field_of_the_keyboard_page_and_nowhere_else() {
    let mut c = Controller::default();
    let t = Instant::now();
    c.shown();
    c.open_config(Some(ConfigGroup::Pointer), Desk::default(), t);
    let live = |c: &Controller| c.config.as_ref().unwrap().live.clone();
    let clean = live(&c);
    let map = KeyMap::from_pack_and_config(INI.as_bytes(), None).unwrap();
    let press = |c: &mut Controller, sym: u32, text: &str| c.press(&map, &KeyPress { keysym: sym, text: Some(text.into()) }, KeyMods::default(), t);
    press(&mut c, 'e' as u32, "e");
    assert!(live(&c) == clean);
    c.hover_config(Some(ConfigHit::Group(4)), t);
    // In the list of pages the letters still move, as everywhere in the menu.
    press(&mut c, 'l' as u32, "l");
    assert!(c.config.as_ref().unwrap().in_detail() && live(&c) == clean);
    // On the page they are letters, also those that move elsewhere: on Layout, l would change the keyboard.
    for l in "hjklwasdzme ".chars() {
        let before = live(&c);
        assert_eq!(press(&mut c, l as u32, &l.to_string()), Action::None, "{l:?}");
        assert!(live(&c) != before, "{l:?}");
        assert_eq!(c.config.as_ref().unwrap().setting_row(), 0, "{l:?}");
    }
    let typed = live(&c);
    press(&mut c, 0xff54, "");
    assert_eq!((c.config.as_ref().unwrap().setting_row(), live(&c) == typed), (1, true), "arrows still move");
    c.click_config(ConfigHit::Press(0), t);
    press(&mut c, 'j' as u32, "j");
    assert!(live(&c) == typed && c.config.as_ref().unwrap().popup().iter().any(|p| p.2 && p.0 == 1), "in an open list they move again");
    c.key_at(Some(Intent::Cancel), t);
    c.click_config(ConfigHit::Group(3), t);
    assert!(live(&c) == clean, "another page forgets it");
}

#[test]
fn makoto_and_the_words_are_gone_from_system_before_the_menu_may_rest() {
    let t0 = Instant::now();
    let fall = Duration::from_secs_f32(p3r_daemon::screens::SYSTEM_FALL);
    let open = |mode| {
        let mut c = Controller::default();
        c.policy.set_motion_mode(mode);
        c.shown();
        c.open_system(t0);
        c.policy.after_present(t0);
        c
    };
    let mut c = open(MotionMode::Balanced);
    let nearly = t0 + fall - Duration::from_millis(100);
    assert!(c.policy.wants_frame(nearly), "still falling");
    c.policy.after_present(t0 + fall);
    // The words behind him are still on their way down: resting now would leave them standing in the water.
    assert!(c.policy.wants_frame(t0 + fall + Duration::from_secs(1)), "the words still sink");
    let empty = t0 + Duration::from_secs_f32(p3r_ui::system::WORDS_SINK);
    c.policy.after_present(empty);
    assert!(!c.policy.wants_frame(empty + Duration::from_secs(1)), "then it rests");
    assert!(!open(MotionMode::Reduced).policy.wants_frame(t0 + Duration::from_secs(1)));
}

#[test]
fn new_keys_are_taken_as_pressed_and_every_way_out_says_so() {
    use p3r_ui::KeyRow;
    let mut c = Controller::default();
    let t = Instant::now();
    c.shown();
    c.open_shortcuts();
    let row = |id, what: &str| KeyRow { id, keys: "Super+D".into(), what: what.into(), changed: false };
    // Both stand under the first tab.
    c.keys.set_rows(vec![row("search", "Search"), row("clipboard", "Clipboard")]);
    let _ = c.take_cues();
    assert!(!c.waits_for_keys());
    assert_eq!(c.key_at(Some(Intent::Confirm), t), Action::None);
    assert!(c.waits_for_keys());
    c.hover_keys(Some(1), t);
    c.scroll_active(1, t);
    assert!(c.waits_for_keys(), "a passing pointer does not end it");
    assert_eq!(c.take_combo(Ok("Mod+G".into()), t), Action::SetKey("search", Some("Mod+G".into())));
    assert!(!c.waits_for_keys(), "one press is enough");
    c.told_key(Ok("Search is now on Super+G".into()), t);
    assert_eq!(c.banner(t), Some("Search is now on Super+G"));

    assert_eq!(c.click_keys(1, t), Action::None);
    assert!(c.waits_for_keys() && c.keys.chosen() == 1, "a click chooses the row and asks at once");
    let _ = c.take_cues();
    assert_eq!(c.take_combo(Ok("Escape".into()), t), Action::None);
    assert!(!c.waits_for_keys() && c.screen == Screen::Shortcuts && !c.take_cues().is_empty());
    assert_eq!(c.key_at(Some(Intent::Delete), t), Action::SetKey("clipboard", None));
    c.key_at(Some(Intent::Confirm), t);
    assert_eq!(c.take_combo(Err(()), t), Action::None);
    assert!(c.banner(t).is_some_and(|b| b.contains("cannot be used")));
    c.key_at(Some(Intent::Last), t);
    let _ = c.take_cues();
    assert_eq!(c.key_at(Some(Intent::Confirm), t), Action::None);
    assert!(!c.waits_for_keys() && !c.take_cues().is_empty(), "a key that stays is not silent");
}

#[test]
fn left_and_right_turn_the_pages_of_the_shortcuts() {
    let mut c = Controller::default();
    let t = Instant::now();
    c.shown();
    c.open_shortcuts();
    c.keys.set_rows(vec![]);
    for (intent, page) in [(Intent::Right, 1), (Intent::NextTab, 2), (Intent::Left, 1), (Intent::PrevTab, 0)] {
        assert_eq!(c.key_at(Some(intent.clone()), t), Action::None);
        assert_eq!(c.keys.group(), page, "{intent:?}");
    }
    assert_eq!(c.click_key_group(2, t), Action::None);
    assert_eq!(c.keys.group(), 2);
}
