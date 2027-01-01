//! Windows and desktop pages in search (pure).
use p3r_actions::camp::NiriWindow;
use p3r_daemon::input::Intent;
use p3r_daemon::ipc::DeepLinkTarget;
use p3r_daemon::pointer::SkillHit;
use p3r_daemon::policy::{Action, Controller};
use p3r_daemon::search::{extras, parse_id, SearchTarget, PAGES};
use p3r_ui::{AppRef, CampCommand, CampScreenKind, Category, SkillState};
use std::time::Instant;

fn window(id: u64, title: &str) -> NiriWindow {
    NiriWindow { id, title: title.into(), app_id: "libreoffice".into(), workspace_id: Some(1), is_focused: false, place: Some((1, 1)), size: (952, 1008), pid: None }
}

#[test]
fn ids_round_trip() {
    assert_eq!(parse_id("window:42"), SearchTarget::Window(42));
    assert_eq!(parse_id("go:item"), SearchTarget::Go(DeepLinkTarget::Item));
    for id in ["firefox.desktop", "window:x", "go:nosuch"] {
        assert_eq!(parse_id(id), SearchTarget::App(id.into()));
    }
    for row in extras(&[]) {
        assert!(matches!(parse_id(&row.id), SearchTarget::Go(_)), "{row:?}");
    }
}

#[test]
fn extras_name_windows_and_pages() {
    let rows = extras(&[window(42, "Report")]);
    assert_eq!(rows.len(), 1 + PAGES.len());
    assert_eq!((rows[0].id.as_str(), rows[0].name.as_str()), ("window:42", "Report  \u{b7}  window"));
    assert_eq!(extras(&[window(1, " ")])[0].name, "libreoffice  \u{b7}  window");
    assert_eq!(extras(&[]).len(), 9);
}

fn searching(id: &str) -> Controller {
    let t = Instant::now();
    let cats = vec![Category { name: "Recent".into(), apps: vec![] }];
    let mut s = SkillState::new(cats, 8);
    s.set_extras(vec![AppRef { id: id.into(), name: "Report".into() }]);
    let mut c = Controller::default();
    c.shown();
    c.open_skill(s, t);
    c.key_at(Some(Intent::Text("rep".into())), t);
    c
}

#[test]
fn choosing_a_row_does_the_right_thing() {
    let t = Instant::now();
    for (id, want) in [
        ("window:42", Action::RunCamp(CampCommand::FocusWindow(42))),
        ("go:item", Action::OpenCamp(CampScreenKind::Item)),
        ("firefox", Action::Launch("firefox".into())),
    ] {
        assert_eq!(searching(id).key_at(Some(Intent::Confirm), t), want);
        assert_eq!(searching(id).click_skill(SkillHit::Row(0), t), want);
    }
}

#[test]
fn a_window_that_is_gone_shows_a_banner() {
    let t = Instant::now();
    let mut c = searching("window:42");
    assert_eq!(c.finish_action(Err("That window is already closed".into()), true, t), Action::None);
    assert!(c.banner(t).is_some());
}
