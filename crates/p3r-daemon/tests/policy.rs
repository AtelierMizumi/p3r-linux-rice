use p3r_actions::desk::Desk;
use p3r_daemon::input::{map_key, Intent};
use p3r_daemon::ipc::{Command, DeepLinkTarget};
use p3r_daemon::policy::{Action, Controller, FramePolicy, Screen};
use p3r_daemon::pointer::{CampHit, ConfigHit, SkillHit, SystemHit};
use p3r_ui::{
    AppRef, CampCommand, CampScreenKind, CampSnapshot, CampState, Category, ConfigGroup,
    ConfirmChoice, RootEntry, SkillState,
};
use std::time::{Duration, Instant};

#[test]
fn hidden_never_wants_frame() {
    let mut p = FramePolicy::default();
    let t0 = Instant::now();
    p.mark_dirty();
    assert!(!p.wants_frame(t0));
    p.animate_until(t0 + Duration::from_secs(1));
    assert!(!p.wants_frame(t0));
}

#[test]
fn visible_clean_idle_wants_no_frame() {
    let mut p = FramePolicy::default();
    let t0 = Instant::now();
    p.show();
    assert!(p.wants_frame(t0), "first frame after show");
    p.after_present(t0);
    assert!(!p.wants_frame(t0));
    assert!(!p.wants_frame(t0 + Duration::from_secs(10)));
    assert_eq!(p.next_wake(t0), None, "no timer while idle");
}

#[test]
fn dirty_marks_one_frame_only() {
    let mut p = FramePolicy::default();
    let t0 = Instant::now();
    p.show();
    p.after_present(t0);
    p.mark_dirty();
    assert!(p.wants_frame(t0));
    p.after_present(t0);
    assert!(!p.wants_frame(t0));
}

#[test]
fn animating_wants_frames_until_deadline_then_stops() {
    let mut p = FramePolicy::default();
    let t0 = Instant::now();
    let ms = |n| t0 + Duration::from_millis(n);
    p.show();
    p.after_present(t0);
    p.animate_until(ms(500));
    assert!(p.wants_frame(ms(100)));
    p.after_present(ms(100));
    assert!(p.wants_frame(ms(400)), "still animating after a present");
    assert_eq!(p.next_wake(ms(400)), Some(Duration::ZERO), "draw again at once");
    p.after_present(ms(400));
    // The first frame at or after the deadline is the last one.
    assert!(p.wants_frame(ms(600)));
    p.after_present(ms(600));
    assert!(!p.wants_frame(ms(700)));
    assert_eq!(p.next_wake(ms(700)), None);
}

#[test]
fn commands_show_hide_toggle_quit() {
    let mut c = Controller::default();
    assert_eq!(c.command(Command::Hide), Action::None, "hide while hidden does nothing");
    assert_eq!(c.command(Command::Toggle), Action::Show);
    c.shown();
    assert_eq!(c.command(Command::Show), Action::None, "already shown");
    assert_eq!(c.command(Command::Toggle), Action::Hide);
    c.hidden();
    assert_eq!(c.command(Command::Quit), Action::Quit);
}

#[test]
fn selection_wraps_and_marks_exactly_one_frame() {
    let mut c = Controller::default();
    c.shown();
    c.policy.after_present(Instant::now());
    assert_eq!(c.selection, RootEntry::ALL[0]);
    assert_eq!(c.key(map_key(0xff52).map(|i| i)), Action::None);
    assert_eq!(c.selection, *RootEntry::ALL.last().unwrap(), "up from the first wraps to the last");
    assert!(c.policy.wants_frame(Instant::now()));
    c.policy.after_present(Instant::now());
    assert_eq!(c.key(map_key(0xff54)), Action::None);
    assert_eq!(c.selection, RootEntry::ALL[0]);
    assert_eq!(c.key(None), Action::None);
    c.policy.after_present(Instant::now());
    assert!(!c.policy.wants_frame(Instant::now()), "an unmapped key redraws nothing");
}

#[test]
fn escape_hides_only_while_visible() {
    let mut c = Controller::default();
    assert_eq!(c.key(map_key(0xff1b)), Action::None);
    c.shown();
    assert_eq!(c.key(map_key(0xff1b)), Action::Hide);
}

#[test]
fn a_closed_surface_hides_and_can_be_shown_again() {
    let mut c = Controller::default();
    c.shown();
    c.surface_closed();
    assert!(!c.policy.wants_frame(Instant::now()));
    assert_eq!(c.command(Command::Show), Action::Show);
}

#[test]
fn frames_are_paced_to_at_most_sixty_per_second() {
    use p3r_daemon::policy::MIN_FRAME_INTERVAL;
    let mut p = FramePolicy::default();
    let t0 = Instant::now();
    p.show();
    assert!(p.due(t0), "the first frame is due at once");
    p.after_present(t0);
    p.mark_dirty();
    let soon = t0 + MIN_FRAME_INTERVAL / 3;
    assert!(p.wants_frame(soon));
    assert!(!p.due(soon), "too early: it would run faster than the display");
    let wait = p.next_wake(soon).unwrap();
    assert!(wait > Duration::ZERO && wait <= MIN_FRAME_INTERVAL, "{wait:?}");
    assert!(p.due(t0 + MIN_FRAME_INTERVAL));
    assert_eq!(p.next_wake(t0 + MIN_FRAME_INTERVAL * 2), Some(Duration::ZERO));
    p.after_present(t0 + MIN_FRAME_INTERVAL);
    assert_eq!(p.next_wake(t0 + MIN_FRAME_INTERVAL * 5), None, "idle: no timer");
}

#[test]
fn policy_motion_budget_full_balanced_reduced_and_hidden_zero() {
    use p3r_daemon::policy::{
        BALANCED_BOOST_WINDOW, BALANCED_IDLE_INTERVAL, BALANCED_SLEEP_WINDOW, MIN_FRAME_INTERVAL,
    };
    use p3r_ui::MotionMode;

    let mut p = FramePolicy::default();
    let t0 = Instant::now();

    // 1. Balanced: 60fps during boost -> 30fps during ambient window -> 0fps sleep after sleep window -> never while hidden.
    p.set_motion_mode(MotionMode::Balanced);
    p.show_at(t0);
    assert!(p.wants_frame(t0));
    p.after_present(t0);

    let boost_t = t0 + Duration::from_secs(1);
    assert!(boost_t < t0 + BALANCED_BOOST_WINDOW);
    assert!(p.wants_frame(boost_t), "Balanced keeps 60fps within boost window");
    let boost_wake = p.next_wake(t0 + Duration::from_millis(5)).unwrap();
    assert!(boost_wake <= MIN_FRAME_INTERVAL);
    p.after_present(boost_t);

    let ambient_t = t0 + BALANCED_BOOST_WINDOW + Duration::from_millis(500);
    assert!(ambient_t < t0 + BALANCED_SLEEP_WINDOW);
    assert!(p.wants_frame(ambient_t), "Balanced runs 30fps ambient before sleep window");
    let ambient_wake = p.next_wake(ambient_t).unwrap();
    assert_eq!(ambient_wake, Duration::ZERO);
    p.after_present(ambient_t);
    let wait = p.next_wake(ambient_t + Duration::from_millis(1)).unwrap();
    assert!(
        wait > MIN_FRAME_INTERVAL && wait <= BALANCED_IDLE_INTERVAL,
        "expected ~33ms interval in Balanced ambient, got {wait:?}"
    );

    let sleep_t = t0 + BALANCED_SLEEP_WINDOW + Duration::from_millis(200);
    assert!(!p.wants_frame(sleep_t), "Balanced sleeps after inactivity deadline");
    assert_eq!(p.next_wake(sleep_t), None);

    // Input wakes Balanced back up.
    p.mark_activity(sleep_t);
    p.mark_dirty();
    assert!(p.wants_frame(sleep_t));
    p.after_present(sleep_t);

    // 2. Full: continuous 60fps even far past 4.5s.
    p.set_motion_mode(MotionMode::Full);
    let far = t0 + Duration::from_secs(60);
    assert!(p.wants_frame(far), "Full keeps animating while visible");
    p.after_present(far);
    assert!(p.next_wake(far).is_some_and(|w| w > BALANCED_IDLE_INTERVAL / 3 && w <= MIN_FRAME_INTERVAL), "Full keeps the rate of the screen");

    // 3. Reduced: immediately rests after present when clean and no transition deadline.
    p.set_motion_mode(MotionMode::Reduced);
    assert!(!p.wants_frame(far));
    assert_eq!(p.next_wake(far), None);

    // 4. Hidden: ZERO frames in all modes including Full.
    p.set_motion_mode(MotionMode::Full);
    p.hide();
    assert!(!p.wants_frame(far));
    assert_eq!(p.next_wake(far), None);
    assert_eq!(p.motion_mode(), MotionMode::Full, "hide preserves configured MotionMode");
}

fn equip_snapshot() -> p3r_actions::camp::EquipSnapshot {
    p3r_actions::camp::EquipSnapshot { audio: Err("off".into()), sinks: vec![], mics: vec![], display: Err("off".into()), bluetooth: vec![] }
}

#[test]
fn deep_link_commands_show_switch_and_toggle_targets() {
    let mut c = Controller::default();
    assert_eq!(
        c.command(Command::ShowTarget(DeepLinkTarget::Skill)),
        Action::ShowTarget(DeepLinkTarget::Skill)
    );
    c.shown();
    c.open_skill(p3r_ui::SkillState::new(vec![], 8), Instant::now());
    // Links from before Config was for lasting choices alone lead to where these things are now.
    let equip = || CampState::new(CampScreenKind::Equip, CampSnapshot::Equip(equip_snapshot()));
    let open = Action::OpenCamp(CampScreenKind::Equip);
    assert_eq!(c.command(Command::ToggleTarget(DeepLinkTarget::Audio)), open);
    c.open_camp(equip(), Instant::now());
    assert_eq!(c.camp.as_ref().unwrap().tab(), 0);
    assert_eq!(c.command(Command::ToggleTarget(DeepLinkTarget::Audio)), Action::Hide);
    // On the sound page, a link to the displays goes to their page instead of hiding.
    assert_eq!(c.command(Command::ToggleTarget(DeepLinkTarget::Display)), open);
    c.open_camp(equip(), Instant::now());
    assert_eq!(c.camp.as_ref().unwrap().tab(), 1);
    assert_eq!(c.command(Command::ToggleTarget(DeepLinkTarget::Display)), Action::Hide);
    assert_eq!(c.command(Command::ToggleTarget(DeepLinkTarget::Audio)), open, "and back");
    c.open_camp(equip(), Instant::now());
    assert_eq!(c.camp.as_ref().unwrap().tab(), 0);
    assert_eq!(c.command(Command::ToggleTarget(DeepLinkTarget::Network)), Action::OpenCamp(CampScreenKind::Commu));
    assert_eq!(c.command(Command::ToggleTarget(DeepLinkTarget::Power)), Action::OpenCamp(CampScreenKind::Status));
    let stats = || CampState::new(CampScreenKind::Status, CampSnapshot::Status(p3r_actions::camp::StatusSnapshot {
        cpu_model: String::new(), load_avg: [0.0; 3], cpu_pct: 0, mem_used_mib: 0, mem_total_mib: 0, mem_pct: 0, disks: vec![], battery_pct: None, battery_status: String::new(),
        temp_c: None, uptime: String::new(), kernel: String::new(), os_name: String::new(), power: Err(String::new()), swap_used_mib: 0, swap_total_mib: 0, net_bytes: None,
        gpu_mhz: None, machine: Default::default(),
    }));
    c.open_camp(stats(), Instant::now());
    assert_eq!(c.camp.as_ref().map(|s| (s.selected(), s.stats().turns())), Some((p3r_ui::stats::POWER, 0)));
    c.open_camp(stats(), Instant::now());
    assert_eq!(c.camp.as_ref().map(|s| s.selected()), Some(0), "only the page that was asked for");
    assert_eq!(c.command(Command::ToggleTarget(DeepLinkTarget::Input)), Action::OpenConfig(Some(ConfigGroup::Pointer)));
    c.open_config(Some(ConfigGroup::Pointer), Desk::default(), Instant::now());
    c.enter_config(Some(ConfigGroup::Pointer));
    assert!(c.config.as_ref().unwrap().in_detail(), "on the page that was asked for, not before it");
    assert_eq!(c.command(Command::ToggleTarget(DeepLinkTarget::Input)), Action::Hide);
    // ShowTarget(Root) returns to Root cleanly.
    assert_eq!(c.command(Command::ShowTarget(DeepLinkTarget::Root)), Action::None);
    assert_eq!(c.screen, Screen::Root);
    assert_eq!(c.command(Command::ToggleTarget(DeepLinkTarget::Root)), Action::Hide);

    // QuickSearch (`/`) on Root jumps to OpenSkill; JumpSlot(8) selects & opens System.
    assert_eq!(c.key(Some(Intent::QuickSearch)), Action::OpenSkill);
    assert_eq!(c.selection, RootEntry::Skill);
    assert_eq!(c.key(Some(Intent::JumpSlot(8))), Action::OpenSystem);
    assert_eq!(c.selection, RootEntry::System);
}

#[test]
fn f1_shows_every_key_and_goes_back_to_where_it_was_pressed() {
    let mut c = Controller::default();
    c.shown();
    c.open_system(Instant::now());
    assert_eq!(c.key(Some(Intent::Help)), Action::None);
    assert_eq!(c.screen, Screen::Shortcuts);
    assert_eq!(c.key(Some(Intent::Cancel)), Action::None);
    assert_eq!(c.screen, Screen::System);
    c.command(Command::ShowTarget(DeepLinkTarget::Root));
    c.key(Some(Intent::Help));
    c.key(Some(Intent::Help));
    assert_eq!(c.screen, Screen::Root);
}

#[test]
fn pointer_hover_suppresses_redundant_redraws_and_click_scroll_navigate() {
    let mut c = Controller::default();
    let t0 = Instant::now();
    c.shown();
    c.policy.after_present(t0);
    assert!(!c.policy.wants_frame(t0));

    // Hovering same entry or None triggers zero redraws.
    c.hover_root(None, t0);
    assert!(!c.policy.wants_frame(t0));
    c.hover_root(Some(RootEntry::Skill), t0);
    assert!(!c.policy.wants_frame(t0));

    // Hovering a different Root entry marks dirty once and updates selection.
    c.hover_root(Some(RootEntry::System), t0);
    assert_eq!(c.selection, RootEntry::System);
    assert!(c.policy.wants_frame(t0));
    c.policy.after_present(t0);

    // Click on Root entry opens it.
    assert_eq!(c.click_root(RootEntry::Skill, t0), Action::OpenSkill);

    // Skill hover, click category/row, scroll, and right-click back.
    let apps = vec![
        AppRef { id: "a".into(), name: "Alpha".into() },
        AppRef { id: "b".into(), name: "Beta".into() },
    ];
    let sk = SkillState::new(
        vec![Category { name: "Recent".into(), apps: vec![] }, Category { name: "All".into(), apps }],
        8,
    );
    c.open_skill(sk, t0);
    let t1 = t0 + Duration::from_secs(5);
    c.policy.after_present(t1);
    assert!(!c.policy.wants_frame(t1));
    c.hover_skill(Some(SkillHit::Category(0)), t1);
    assert!(!c.policy.wants_frame(t1), "hovering active category 0 does not redraw");
    c.hover_skill(Some(SkillHit::Category(1)), t1);
    assert!(c.policy.wants_frame(t1), "hovering new category switches and redraws");
    c.policy.after_present(t1);

    assert_eq!(c.click_skill(SkillHit::Row(1), t1), Action::Launch("b".into()));

    // System hover + modal button hover/click.
    c.open_system(t0);
    c.policy.after_present(t0);
    c.hover_system(Some(SystemHit::Entry(0)), t0);
    assert!(!c.policy.wants_frame(t0));
    c.hover_system(Some(SystemHit::Entry(3)), t0); // LOCK
    assert!(c.policy.wants_frame(t0));
    c.policy.after_present(t0);
    assert_eq!(c.click_system(SystemHit::Entry(3), t0), Action::None); // Opens confirm modal
    c.hover_system(Some(SystemHit::ConfirmOk), t0);
    assert_eq!(c.system.as_ref().unwrap().pending_confirm().unwrap().choice, ConfirmChoice::Confirm);
    assert_eq!(
        c.click_system(SystemHit::ConfirmCancel, t0),
        Action::None
    );
    assert!(c.system.as_ref().unwrap().pending_confirm().is_none());

    // Scroll & right-click back.
    c.scroll_active(2, t0);
    assert_eq!(c.system.as_ref().unwrap().selected(), 5);
    assert_eq!(c.key_at(Some(Intent::Cancel), t0), Action::None);
    assert_eq!(c.screen, Screen::Root);
    let _ = ConfigHit::Group(0);
}

#[test]
fn all_nine_root_entries_and_seven_m10_camp_screens_route_and_settle_idle() {
    use p3r_actions::camp::{ClipboardEntry, ItemSnapshot};

    let mut c = Controller::default();
    let t0 = Instant::now();
    c.shown();

    let expected = [
        (0, Action::OpenSkill),
        (1, Action::OpenCamp(CampScreenKind::Item)),
        (2, Action::OpenCamp(CampScreenKind::Equip)),
        (3, Action::OpenCamp(CampScreenKind::Persona)),
        (4, Action::OpenCamp(CampScreenKind::Status)),
        (5, Action::OpenCamp(CampScreenKind::Quest)),
        (6, Action::OpenCamp(CampScreenKind::Commu)),
        (7, Action::OpenCamp(CampScreenKind::Calendar)),
        (8, Action::OpenSystem),
    ];
    for (slot, act) in expected {
        assert_eq!(c.key_at(Some(Intent::JumpSlot(slot)), t0), act);
    }

    for (target, kind) in [
        (DeepLinkTarget::Item, CampScreenKind::Item),
        (DeepLinkTarget::Equip, CampScreenKind::Equip),
        (DeepLinkTarget::Persona, CampScreenKind::Persona),
        (DeepLinkTarget::Status, CampScreenKind::Status),
        (DeepLinkTarget::Quest, CampScreenKind::Quest),
        (DeepLinkTarget::Commu, CampScreenKind::Commu),
        (DeepLinkTarget::Calendar, CampScreenKind::Calendar),
    ] {
        assert_eq!(c.command(Command::ToggleTarget(target)), Action::OpenCamp(kind));
    }

    let snap = ItemSnapshot {
        clipboard: vec![
            ClipboardEntry { id: "1".into(), preview: "first".into() },
            ClipboardEntry { id: "2".into(), preview: "second".into() },
        ],
        recent_files: vec![], folders: Default::default(),
    };
    c.open_camp(CampState::new(CampScreenKind::Item, CampSnapshot::Item(snap.clone())), t0);
    c.policy.after_present(t0);
    assert!(!c.policy.wants_frame(t0));
    assert_eq!(c.command(Command::ToggleTarget(DeepLinkTarget::Item)), Action::Hide);

    // Same-row hover does zero redraws; new-row hover selects cleanly; click emits command.
    c.hover_camp(Some(CampHit::Row(0)), t0);
    assert!(!c.policy.wants_frame(t0));
    c.hover_camp(Some(CampHit::Row(1)), t0);
    assert!(c.policy.wants_frame(t0));
    c.policy.after_present(t0);
    assert_eq!(
        c.click_camp(CampHit::Row(1), t0),
        Action::RunCamp(CampCommand::CopyClipboard(snap.clipboard[1].clone()))
    );
}

#[test]
fn a_direct_open_goes_back_to_work_not_to_root() {
    let t = Instant::now();
    let skill = || SkillState::new(vec![], 8);
    let mut c = Controller::default();
    c.shown();
    c.mark_direct();
    c.open_skill(skill(), t);
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::Hide);

    // Switching directly to another screen keeps the way back.
    assert_eq!(c.command(Command::ToggleTarget(DeepLinkTarget::System)), Action::OpenSystem);
    c.open_system(t);
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::Hide);

    // Going to Root on purpose makes it an ordinary visit again.
    assert_eq!(c.command(Command::ToggleTarget(DeepLinkTarget::Root)), Action::None);
    c.open_skill(skill(), t);
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::None);
    assert_eq!(c.screen, Screen::Root);

    c.mark_direct();
    c.hidden();
    c.shown();
    c.open_skill(skill(), t);
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::None, "closing forgets it");
}

#[test]
fn every_direct_screen_goes_back_to_work() {
    let t = Instant::now();
    let items = p3r_actions::camp::ItemSnapshot { clipboard: vec![], recent_files: vec![], folders: Default::default() };
    let direct = || {
        let mut c = Controller::default();
        c.shown();
        c.mark_direct();
        c
    };
    let mut c = direct();
    c.open_camp(CampState::new(CampScreenKind::Item, CampSnapshot::Item(items)), t);
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::Hide, "camp");
    let mut c = direct();
    c.open_shortcuts();
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::Hide, "shortcuts");
    let mut c = direct();
    c.open_config(None, Desk::default(), t);
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::Hide, "config");

    // Inside SYSTEM, a page still goes back to SYSTEM first.
    let mut c = direct();
    c.open_system(t);
    c.open_shortcuts();
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::None);
    assert_eq!(c.screen, Screen::System);
    // But switching from SYSTEM to CONFIG with its own key does not leave SYSTEM in the way.
    assert_eq!(c.command(Command::ToggleTarget(DeepLinkTarget::Config)), Action::OpenConfig(None));
    c.open_config(None, Desk::default(), t);
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::Hide);
}

/// Drawing takes its share of the frame, it is not added to it: measured from the end of a frame, 10 ms of drawing made
/// 27 ms frames, and those miss every second refresh of a 60 Hz screen.
#[test]
fn time_spent_drawing_counts_towards_the_frame() {
    let ms = |n| Duration::from_millis(n);
    let mut p = FramePolicy::default();
    p.set_motion_mode(p3r_ui::MotionMode::Full);
    let t0 = Instant::now();
    p.show_at(t0);
    p.after_frame(t0, t0 + ms(10), ms(10));
    let wait = p.next_wake(t0 + ms(10)).unwrap();
    assert!(wait <= ms(7), "the next frame begins one refresh after this one began, not after it ended: {wait:?}");
    // Drawing longer than a refresh leaves nothing to wait for.
    p.after_frame(t0, t0 + ms(20), ms(10));
    assert_eq!(p.next_wake(t0 + ms(20)), Some(Duration::ZERO));
}

#[test]
fn frames_follow_the_refresh_rate_of_the_screen() {
    let us = Duration::from_micros;
    let next = |mhz: Option<i32>, work: Duration| {
        let mut p = FramePolicy::default();
        p.set_motion_mode(p3r_ui::MotionMode::Full);
        p.set_refresh(mhz);
        let t0 = Instant::now();
        p.show_at(t0);
        p.after_frame(t0, t0, work);
        p.next_wake(t0).unwrap()
    };
    let quick = us(2_000);
    let near = |got: Duration, hz: f64| {
        let want = 1.0 / hz;
        // A little early, never late: the swapchain waits for the screen, a timer that is late misses it.
        assert!(got.as_secs_f64() <= want && got.as_secs_f64() > want * 0.85, "{hz} Hz: {got:?}");
    };
    near(next(Some(60_000), quick), 60.0);
    near(next(Some(119_982), quick), 120.0);
    near(next(Some(144_000), quick), 144.0);
    for unknown in [None, Some(0), Some(-1)] {
        near(next(unknown, quick), 60.0);
    }
    // 10 ms of work does not fit in 7: every second refresh, evenly, instead of now one and now two.
    near(next(Some(144_000), us(10_000)), 72.0);
    // A busy machine must not turn 60 into 30.
    near(next(Some(60_000), us(18_000)), 60.0);
    near(next(Some(59_940), us(40_000)), 59.94);
    near(next(Some(119_982), us(30_000)), 59.99);
    // One slow frame among quick ones (a page being read) does not halve the rate.
    let mut p = FramePolicy::default();
    p.set_motion_mode(p3r_ui::MotionMode::Full);
    p.set_refresh(Some(144_000));
    let mut t = Instant::now();
    p.show_at(t);
    for work in [quick, quick, quick, us(40_000), quick] {
        p.after_frame(t, t, work);
        t += us(10_000);
    }
    p.after_frame(t, t, quick);
    near(p.next_wake(t).unwrap(), 144.0);
}

#[test]
fn while_a_screen_mode_waits_for_an_answer_a_held_key_and_the_mouse_do_nothing() {
    use p3r_actions::camp::EquipSnapshot;
    use p3r_actions::displays::Screen;
    use p3r_actions::settings::DisplayState;
    let snap = EquipSnapshot {
        audio: Err("none".into()),
        sinks: vec![],
        mics: vec![],
        display: Ok(DisplayState { brightness_pct: Some(50), screens: ["A", "B"].map(|n| Screen { name: n.into(), label: n.into(), id: n.into(), modes: vec![], mode: None, scale: 100, pos: (0, 0), width: 1920, level: Some(50_000), vrr: None }).to_vec(), ..Default::default() }),
        bluetooth: vec![],
    };
    let mut camp = CampState::new(CampScreenKind::Equip, CampSnapshot::Equip(snap));
    camp.apply(p3r_ui::CampEvent::SelectTab(1));
    let mut c = Controller::default();
    let now = Instant::now();
    c.shown();
    c.open_camp(camp, now);
    assert!(c.takes_repeats());
    c.hover_camp(Some(CampHit::Row(1)), now);
    assert!(!c.take_cues().is_empty());

    c.camp.as_mut().unwrap().set_trial(Some(15));
    assert!(!c.takes_repeats());
    c.hover_camp(Some(CampHit::Row(0)), now);
    assert!(c.take_cues().is_empty());
    assert_eq!(c.click_camp(CampHit::Row(0), now), Action::None, "a click elsewhere is not an answer");
    assert_eq!(c.camp.as_ref().unwrap().selected(), 1);
    assert_eq!(c.key_at(Some(Intent::Confirm), now), Action::RunCamp(p3r_ui::CampCommand::KeepScreen));
}

/// Social Link, Wi-Fi page: "Home" in use, "Cafe" new with a password.
fn on_wifi_page(t: Instant) -> Controller {
    use p3r_actions::camp::{CommuSnapshot, SavedConnection, WifiAp};
    let ap = |ssid: &str, in_use| WifiAp { in_use, ssid: ssid.into(), signal: 80, security: "WPA2".into(), ..Default::default() };
    let snap = CommuSnapshot { wifi_enabled: Some(true), wifi_aps: vec![ap("Home", true), ap("Cafe", false)],
        connections: vec![SavedConnection { name: "Home".into(), conn_type: "802-11-wireless".into(), active: true, uuid: "u-1".into(), ..Default::default() }], ..Default::default() };
    let mut c = Controller::default();
    c.shown();
    c.open_camp(CampState::new(CampScreenKind::Commu, CampSnapshot::Commu(snap)), t);
    c.click_camp(CampHit::Tab(1), t);
    c
}

#[test]
fn a_double_click_on_a_network_is_one_click() {
    let t = Instant::now();
    let ms = Duration::from_millis;
    let mut c = on_wifi_page(t);
    assert_eq!(c.click_camp(CampHit::Row(0), t + ms(600)), Action::None);
    assert_eq!(c.click_camp(CampHit::Row(0), t + ms(750)), Action::None, "it must not disconnect");
    assert!(c.camp.as_ref().unwrap().asks_again() && !c.takes_repeats(), "nor may a held Enter");
    assert_eq!(c.click_camp(CampHit::Row(0), t + ms(2000)), Action::RunCamp(CampCommand::SetConnectionActive { name: "Home".into(), uuid: "u-1".into(), up: false }));
}

#[test]
fn every_letter_of_a_password_is_a_letter_and_the_mouse_does_not_close_the_field() {
    use p3r_daemon::input::{KeyMods, KeyPress};
    let t = Instant::now();
    let mut c = on_wifi_page(t);
    let camp = Screen::Camp(CampScreenKind::Commu);
    assert_eq!(c.key_screen(), camp);
    c.click_camp(CampHit::Row(1), t);
    assert!(c.camp.as_ref().unwrap().typing());
    assert_eq!(c.key_screen(), Screen::Skill);
    let ini: String = [("LU", "W"), ("LD", "S"), ("LL", "A"), ("LR", "D"), ("RR", "SpaceBar"), ("RD", "L"), ("RL", "K"), ("RU", "O"), ("L1", "Z"), ("R1", "M"), ("OPTION", "E"), ("TOUCH", "R")]
        .map(|(a, k)| format!("+ActionMappings=(ActionName=\"PM_{a}\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key={k})\n"))
        .concat();
    let keys = p3r_daemon::input::KeyMap::from_pack_and_config(format!("[/Script/Engine.InputSettings]\n{ini}").as_bytes(), None).unwrap();
    for ch in "qjkr /?1".chars() {
        let press = KeyPress { keysym: ch as u32, text: Some(ch.to_string()) };
        let intent = keys.intent_for(c.key_screen(), &press, KeyMods::default());
        assert_eq!(c.key_at(intent, t), Action::None);
    }
    c.hover_camp(Some(CampHit::Row(0)), t);
    c.scroll_active(1, t);
    c.key_at(Some(Intent::Help), t);
    c.key_at(Some(Intent::Down), t);
    assert_eq!(c.screen, camp);
    let Action::RunCamp(CampCommand::ConnectWifi(j)) = c.key_at(Some(Intent::Confirm), t) else { panic!() };
    assert_eq!((j.ssid.as_str(), j.password.unwrap().0.as_str()), ("Cafe", "qjkr /?1"));

    c.key_at(Some(Intent::Confirm), t);
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::None);
    assert_eq!((c.screen, c.camp.as_ref().unwrap().typing()), (camp, false), "Escape closes the field, not the page");
}

#[test]
fn stats_cards_are_opened_turned_and_closed_by_the_pointer_and_each_has_its_sound() {
    use p3r_data::UiCue;
    let snap = p3r_actions::camp::StatusSnapshot {
        cpu_model: String::new(), load_avg: [0.0; 3], cpu_pct: 0, mem_used_mib: 0, mem_total_mib: 0, mem_pct: 0, disks: vec![], battery_pct: None, battery_status: String::new(),
        temp_c: None, uptime: String::new(), kernel: String::new(), os_name: String::new(), power: Err(String::new()), swap_used_mib: 0, swap_total_mib: 0, net_bytes: None,
        gpu_mhz: None, machine: Default::default(),
    };
    let now = Instant::now();
    let mut c = Controller::default();
    c.policy.show();
    c.open_camp(CampState::new(CampScreenKind::Status, CampSnapshot::Status(snap)), now);
    c.take_cues();
    c.hover_camp(Some(CampHit::Row(3)), now);
    assert_eq!(c.take_cues(), [UiCue::Cursor]);
    c.policy.after_present(now);
    assert_eq!(c.click_camp(CampHit::Row(3), now), Action::None);
    assert!(c.camp.as_ref().unwrap().stats().on_card() && c.policy.wants_frame(now));
    assert_eq!(c.take_cues(), [UiCue::Confirm]);
    c.click_camp(CampHit::Turn(true), now);
    assert_eq!((c.camp.as_ref().unwrap().selected(), c.take_cues()), (4, vec![UiCue::Page]));
    c.click_camp(CampHit::Turn(false), now);
    assert_eq!((c.camp.as_ref().unwrap().selected(), c.take_cues()), (3, vec![UiCue::Page]));
    assert_eq!(c.key(Some(Intent::Cancel)), Action::None);
    assert!(!c.camp.as_ref().unwrap().stats().on_card() && c.screen == Screen::Camp(CampScreenKind::Status));
    assert_eq!(c.take_cues(), [UiCue::Cancel]);
}

#[test]
fn the_second_layer_of_persona_answers_the_mouse_and_has_its_sounds() {
    use p3r_actions::camp::{NiriWindow, PersonaSnapshot};
    use p3r_daemon::pointer::{hit_test_camp, CampHit};
    use p3r_data::UiCue;
    use p3r_ui::detail::{WindowAct, ACTS};
    use p3r_ui::CampCommand;
    let window = |id| NiriWindow { id, title: "t".into(), app_id: "kitty".into(), workspace_id: Some(1), is_focused: false, place: None, size: (9, 9), pid: None };
    let now = Instant::now();
    let mut c = Controller::default();
    c.policy.show();
    c.open_camp(CampState::new(CampScreenKind::Persona, CampSnapshot::Persona(PersonaSnapshot { windows: vec![window(1), window(2)], workspaces: vec![] })), now);
    c.take_cues();
    let mid = |[x, y, w, h]: [f32; 4]| [x + w / 2.0, y + h / 2.0];
    let hit = |c: &Controller, at| hit_test_camp(at, c.camp.as_ref().unwrap());
    let close = ACTS.len() - 1;
    assert_ne!(hit(&c, mid(p3r_ui::act_rect(close))), Some(CampHit::Act(close)), "only the list is there");

    c.key(Some(Intent::Mute));
    assert_eq!((c.camp.as_ref().unwrap().detail().is_open(), c.take_cues()), (true, vec![UiCue::Confirm]));
    c.key(Some(Intent::Right));
    assert_eq!((c.camp.as_ref().unwrap().selected(), c.take_cues()), (1, vec![UiCue::Page]));
    for i in 0..ACTS.len() {
        assert_eq!(hit(&c, mid(p3r_ui::act_rect(i))), Some(CampHit::Act(i)));
    }
    // The arrow at the left end of the sheet, and a place of the list that is not to be seen now.
    assert_eq!(hit(&c, [22.0, 276.0]), Some(CampHit::Turn(false)));
    assert_eq!(hit(&c, [1700.0, 500.0]), None);

    c.hover_camp(Some(CampHit::Act(close)), now);
    assert_eq!((c.camp.as_ref().unwrap().detail().act(), c.take_cues()), (close, vec![UiCue::Cursor]));
    assert_eq!(c.click_camp(CampHit::Act(close), now), Action::None, "it asks first");
    // The mouse may tremble between the two clicks.
    c.hover_camp(Some(CampHit::Act(close)), now);
    assert_eq!(c.click_camp(CampHit::Act(close), now), Action::RunCamp(CampCommand::Window { id: 2, act: WindowAct::Close }));
    c.take_cues();
    c.key(Some(Intent::Cancel));
    assert_eq!((c.camp.as_ref().unwrap().detail().is_open(), c.take_cues()), (false, vec![UiCue::Cancel]));
}
