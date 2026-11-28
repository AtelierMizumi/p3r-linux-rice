use p3r_daemon::input::map_key;
use p3r_daemon::ipc::Command;
use p3r_daemon::policy::{Action, Controller, FramePolicy};
use p3r_ui::RootEntry;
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
