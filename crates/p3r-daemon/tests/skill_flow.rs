//! Controller flow for the Skill screen (pure). End-to-end flows through a real compositor are in `nested_skill.rs`.
use p3r_actions::desktop::App;
use p3r_daemon::input::{intent_from, Intent, KeyPress};
use p3r_daemon::ipc::Command;
use p3r_daemon::policy::{Action, Controller, Screen, BANNER_SECONDS, LOOP_SECONDS};
use p3r_ui::{categories_from, RootEntry, SkillState};
use std::time::{Duration, Instant};

fn app(id: &str, name: &str) -> App {
    App { id: id.into(), name: name.into(), comment: None, icon: None, categories: vec![], exec: "/bin/true".into(), try_exec: None, terminal: false, path: None, desktop_file: "/x".into() }
}

fn skill() -> SkillState {
    SkillState::new(categories_from(&[app("a.desktop", "Alpha"), app("b.desktop", "Beta")], &[]), 8)
}

fn on_skill_entry() -> Controller {
    let mut c = Controller::default();
    c.shown();
    assert_eq!(c.selection, RootEntry::ALL[0], "SKILL is the first entry");
    c
}

#[test]
fn enter_on_skill_opens_skill_and_marks_dirty() {
    let mut c = on_skill_entry();
    let t = Instant::now();
    c.policy.after_present(t);
    assert!(!c.policy.wants_frame(t));
    assert_eq!(c.key_at(Some(Intent::Confirm), t), Action::OpenSkill);
    c.open_skill(skill(), t);
    assert_eq!(c.screen, Screen::Skill);
    assert!(c.policy.wants_frame(t));
}

#[test]
fn all_nine_root_entries_dispatch_expected_actions_and_return_to_root() {
    use p3r_ui::CampScreenKind;
    let t = Instant::now();
    let expected = [
        (RootEntry::Skill, Action::OpenSkill),
        (RootEntry::Item, Action::OpenCamp(CampScreenKind::Item)),
        (RootEntry::Equip, Action::OpenCamp(CampScreenKind::Equip)),
        (RootEntry::Persona, Action::OpenCamp(CampScreenKind::Persona)),
        (RootEntry::Status, Action::OpenCamp(CampScreenKind::Status)),
        (RootEntry::Quest, Action::OpenCamp(CampScreenKind::Quest)),
        (RootEntry::Commu, Action::OpenCamp(CampScreenKind::Commu)),
        (RootEntry::Calendar, Action::OpenCamp(CampScreenKind::Calendar)),
        (RootEntry::System, Action::OpenSystem),
    ];
    let mut c = on_skill_entry();
    for (entry, want) in expected {
        assert_eq!(c.selection, entry);
        assert_eq!(c.key_at(Some(Intent::Confirm), t), want);
        c.key_at(Some(Intent::Down), t);
    }
    assert_eq!(c.selection, RootEntry::Skill);
}

#[test]
fn escape_walks_back_one_screen_then_hides() {
    let mut c = on_skill_entry();
    let t = Instant::now();
    c.open_skill(skill(), t);
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::None, "Escape on Skill returns to Root");
    assert_eq!(c.screen, Screen::Root);
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::Hide, "Escape on Root hides");
}

#[test]
fn escape_clears_a_filter_before_leaving_skill() {
    let mut c = on_skill_entry();
    let t = Instant::now();
    c.open_skill(skill(), t);
    c.key_at(Some(Intent::Right), t); // All apps
    c.key_at(Some(Intent::Text("a".into())), t);
    assert_eq!(c.skill.as_ref().unwrap().filter(), "a");
    c.key_at(Some(Intent::Cancel), t);
    assert_eq!(c.screen, Screen::Skill);
    assert_eq!(c.skill.as_ref().unwrap().filter(), "");
    c.key_at(Some(Intent::Cancel), t);
    assert_eq!(c.screen, Screen::Root);
}

#[test]
fn typing_and_backspace_edit_the_filter() {
    let mut c = on_skill_entry();
    let t = Instant::now();
    c.open_skill(skill(), t);
    c.key_at(Some(Intent::Right), t);
    for ch in ["B", "e"] {
        c.key_at(Some(Intent::Text(ch.into())), t);
    }
    assert_eq!(c.skill.as_ref().unwrap().filter(), "Be");
    assert_eq!(c.skill.as_ref().unwrap().visible().len(), 1);
    c.key_at(Some(Intent::Backspace), t);
    assert_eq!(c.skill.as_ref().unwrap().filter(), "B");
    for _ in 0..5 {
        c.key_at(Some(Intent::Backspace), t); // never underflows
    }
    assert_eq!(c.skill.as_ref().unwrap().filter(), "");
}

#[test]
fn confirm_in_skill_asks_to_launch_the_selected_app() {
    let mut c = on_skill_entry();
    let t = Instant::now();
    c.open_skill(skill(), t);
    c.key_at(Some(Intent::Right), t);
    c.key_at(Some(Intent::Down), t);
    assert_eq!(c.key_at(Some(Intent::Confirm), t), Action::Launch("b.desktop".into()));
}

#[test]
fn launch_failure_sets_banner_and_keeps_menu_open() {
    let mut c = on_skill_entry();
    let t = Instant::now();
    c.open_skill(skill(), t);
    c.policy.after_present(t);
    assert_eq!(c.finish_launch(Err("cannot start /nope: No such file".into()), t), Action::None);
    assert_eq!(c.screen, Screen::Skill, "the menu stays open");
    assert!(c.banner(t).unwrap().contains("/nope"));
    assert!(c.policy.wants_frame(t), "the banner must be drawn");
}

#[test]
fn banner_expires_and_stops_frames() {
    let mut c = on_skill_entry();
    let t = Instant::now();
    c.open_skill(skill(), t);
    c.finish_launch(Err("boom".into()), t);
    let late = t + Duration::from_secs_f32(BANNER_SECONDS + 0.1);
    c.expire(late);
    assert!(c.banner(late).is_none());
    assert!(c.policy.wants_frame(late), "one more frame to erase it");
    c.policy.after_present(late);
    assert!(!c.policy.wants_frame(late + Duration::from_secs(5)), "then idle");
}

#[test]
fn successful_launch_hides_the_menu_and_resets_to_root() {
    let mut c = on_skill_entry();
    let t = Instant::now();
    c.open_skill(skill(), t);
    assert_eq!(c.finish_launch(Ok(()), t), Action::Hide);
    c.hidden();
    assert_eq!(c.screen, Screen::Root);
    assert!(c.skill.is_none());
    assert_eq!(c.command(Command::Show), Action::Show);
}

#[test]
fn the_crosshair_loop_runs_one_cycle_after_input_then_rests_at_frame_zero() {
    let mut c = on_skill_entry();
    let t = Instant::now();
    c.open_skill(skill(), t);
    c.key_at(Some(Intent::Right), t);
    let (_, loop0) = c.skill_time(t);
    assert_eq!(loop0, 0.0);
    let (_, mid) = c.skill_time(t + Duration::from_secs_f32(1.0));
    assert!((mid - 1.0).abs() < 1e-3);
    let (_, after) = c.skill_time(t + Duration::from_secs_f32(LOOP_SECONDS + 0.5));
    assert_eq!(after, 0.0, "back at rest once the cycle is over");
    // Frames are requested for the cycle and not beyond it.
    c.policy.after_present(t);
    c.key_at(Some(Intent::Down), t);
    assert!(c.policy.wants_frame(t));
    let end = t + Duration::from_secs_f32(LOOP_SECONDS + 0.01);
    c.policy.after_present(end);
    assert!(!c.policy.wants_frame(end + Duration::from_secs(3)));
}

#[test]
fn key_presses_become_intents_text_only_for_printable_characters() {
    let k = |keysym, text: Option<&str>| KeyPress { keysym, text: text.map(String::from) };
    assert_eq!(intent_from(&k(0xff0d, Some("\r"))), Some(Intent::Confirm));
    assert_eq!(intent_from(&k(0xff52, None)), Some(Intent::Up));
    assert_eq!(intent_from(&k(0xff51, None)), Some(Intent::Left));
    assert_eq!(intent_from(&k(0xff53, None)), Some(Intent::Right));
    assert_eq!(intent_from(&k(0xff08, Some("\u{8}"))), Some(Intent::Backspace));
    assert_eq!(intent_from(&k(0x61, Some("a"))), Some(Intent::Text("a".into())));
    assert_eq!(intent_from(&k(0x1ea1, Some("ạ"))), Some(Intent::Text("ạ".into())));
    assert_eq!(intent_from(&k(0xffe1, None)), None, "Shift alone");
    assert_eq!(intent_from(&k(0xff09, Some("\t"))), None, "control characters are not text");
}

#[test]
fn a_frame_built_before_the_banner_deadline_but_presented_after_it_still_gets_the_erasing_frame() {
    let mut c = on_skill_entry();
    let t = Instant::now();
    c.open_skill(skill(), t);
    c.finish_launch(Err("boom".into()), t);
    let built = t + Duration::from_secs_f32(BANNER_SECONDS - 0.01);
    // The caller passes the time the scene was built (not the time the present returned).
    c.policy.after_present(built);
    let later = t + Duration::from_secs_f32(BANNER_SECONDS + 0.05);
    assert!(c.policy.wants_frame(later), "the banner must be erased by a later frame");
    c.expire(later);
    assert!(c.banner(later).is_none());
    c.policy.after_present(later);
    assert!(!c.policy.wants_frame(later + Duration::from_secs(5)));
}

#[test]
fn going_back_to_root_clears_a_banner() {
    let mut c = on_skill_entry();
    let t = Instant::now();
    c.open_skill(skill(), t);
    c.finish_launch(Err("boom".into()), t);
    c.key_at(Some(Intent::Cancel), t);
    assert_eq!(c.screen, Screen::Root);
    assert!(c.banner(t).is_none());
}

#[test]
fn apply_ime_updates_preedit_commits_and_deletes_surrounding_only_on_skill() {
    use p3r_daemon::ime::ImeOutput;
    let mut c = on_skill_entry();
    let t = Instant::now();
    // Ignored on Root.
    c.apply_ime(
        ImeOutput {
            preedit: Some("あ".into()),
            committed: Some("a".into()),
            delete_before: 0,
        },
        t,
    );
    assert_eq!(c.screen, Screen::Root);

    c.open_skill(skill(), t);
    c.policy.after_present(t);
    c.apply_ime(
        ImeOutput {
            preedit: Some("あい".into()),
            committed: None,
            delete_before: 0,
        },
        t,
    );
    assert_eq!(c.skill.as_ref().unwrap().preedit(), Some("あい"));
    assert_eq!(c.skill.as_ref().unwrap().filter(), "");
    assert!(c.policy.wants_frame(t));

    // Commit "あ" and clear preedit, then delete_before UTF-8 bytes + commit "Việt".
    c.apply_ime(
        ImeOutput {
            preedit: None,
            committed: Some("あ".into()),
            delete_before: 0,
        },
        t,
    );
    assert_eq!(c.skill.as_ref().unwrap().filter(), "あ");
    assert_eq!(c.skill.as_ref().unwrap().preedit(), None);

    c.apply_ime(
        ImeOutput {
            preedit: Some("x".into()),
            committed: Some("Việt".into()),
            delete_before: 3, // deletes 3-byte "あ"
        },
        t,
    );
    assert_eq!(c.skill.as_ref().unwrap().filter(), "Việt");
    assert_eq!(c.skill.as_ref().unwrap().preedit(), Some("x"));
}

#[test]
fn category_switch_and_cancel_with_active_preedit_request_ime_reset() {
    use p3r_daemon::ime::ImeOutput;
    let mut c = on_skill_entry();
    let t = Instant::now();
    c.open_skill(skill(), t);
    assert!(!c.take_ime_reset());

    // Without preedit, category switch does not request IME reset.
    c.key_at(Some(Intent::Right), t);
    assert!(!c.take_ime_reset());

    // With active preedit, category switch requests IME reset once.
    c.apply_ime(
        ImeOutput {
            preedit: Some("あい".into()),
            committed: None,
            delete_before: 0,
        },
        t,
    );
    c.key_at(Some(Intent::Right), t);
    assert!(c.take_ime_reset());
    assert!(!c.take_ime_reset(), "reset flag must drain once");

    // With active preedit, Cancel requests IME reset too.
    c.apply_ime(
        ImeOutput {
            preedit: Some("viê".into()),
            committed: None,
            delete_before: 0,
        },
        t,
    );
    c.key_at(Some(Intent::Cancel), t);
    assert!(c.take_ime_reset());
}

#[test]
fn cancel_from_skill_stops_60fps_crosshair_loop_after_present() {
    let mut c = on_skill_entry();
    let t0 = Instant::now();
    c.open_skill(skill(), t0);
    c.policy.after_present(t0);
    assert!(c.policy.next_wake(t0).is_some(), "Skill should schedule crosshair loop ticks");

    let t1 = t0 + Duration::from_millis(16);
    assert_eq!(c.key_at(Some(Intent::Cancel), t1), Action::None);
    assert_eq!(c.screen, Screen::Root);
    c.policy.after_present(t1);
    assert!(!c.policy.wants_frame(t1), "Root must be idle after returning from Skill");
    assert_eq!(c.policy.next_wake(t1), None, "Root must stop the 60 fps crosshair loop");
}

#[test]
fn letters_typed_on_root_all_reach_the_search_box() {
    let mut c = on_skill_entry();
    let t = Instant::now();
    assert_eq!(c.key_at(Some(Intent::Text("f".into())), t), Action::OpenSkill);
    assert_eq!(c.key_at(Some(Intent::Text("i".into())), t), Action::None, "opening is already asked for");
    c.open_skill(skill(), t);
    assert_eq!(c.skill.as_ref().unwrap().filter(), "fi");
    c.key_at(Some(Intent::Text("r".into())), t);
    assert_eq!(c.skill.as_ref().unwrap().filter(), "fir");
}

#[test]
fn other_keys_do_nothing_while_search_is_opening_and_typed_letters_are_not_kept() {
    let mut c = on_skill_entry();
    let t = Instant::now();
    assert_eq!(c.key_at(Some(Intent::Text("f".into())), t), Action::OpenSkill);
    assert_eq!(c.key_at(Some(Intent::Confirm), t), Action::None, "Enter must not open a second screen");
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::None);
    c.open_skill(skill(), t);
    c.key_at(Some(Intent::Cancel), t); // clears the filter
    c.key_at(Some(Intent::Cancel), t); // back to Root
    assert_eq!(c.screen, Screen::Root);
    assert_eq!(c.key_at(Some(Intent::QuickSearch), t), Action::OpenSkill);
    c.open_skill(skill(), t);
    assert_eq!(c.skill.as_ref().unwrap().filter(), "", "an earlier search is not remembered");
}
