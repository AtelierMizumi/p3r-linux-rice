//! Skill flows through a real compositor: a virtual keyboard drives the daemon inside a nested niri.
//! Run with: P3R_REQUIRE_WAYLAND=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 scripts/in-nested-niri.sh -- cargo test --release -p p3r-daemon --test nested_skill
mod common;
use common::{key, Daemon, VirtualKeyboard};
use serde_json::json;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

fn enabled() -> bool {
    if std::env::var("P3R_REQUIRE_WAYLAND").as_deref() != Ok("1") {
        eprintln!("skipped: set P3R_REQUIRE_WAYLAND=1 and run under scripts/in-nested-niri.sh");
        return false;
    }
    true
}

fn stub(dir: &Path, name: &str, body: &str) -> String {
    let p = dir.join(name);
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p.display().to_string()
}

fn desktop(dir: &Path, id: &str, name: &str, exec: &str, extra: &str) {
    std::fs::write(dir.join(id), format!("[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\n{extra}")).unwrap();
}

struct Fixture {
    _tmp: tempfile::TempDir,
    apps: std::path::PathBuf,
    marker: std::path::PathBuf,
    recents: std::path::PathBuf,
}

fn fixture() -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let apps = tmp.path().join("applications");
    std::fs::create_dir_all(&apps).unwrap();
    let marker = tmp.path().join("launched");
    let ok = stub(tmp.path(), "ok.sh", &format!("echo started > {}", marker.display()));
    desktop(&apps, "alpha.desktop", "Alpha Stub", &ok, "Categories=Utility;\n");
    desktop(&apps, "beta.desktop", "Beta Tiếng Việt 日本語 with a very long name that cannot fit in the row at all", &ok, "");
    desktop(&apps, "broken.desktop", "Broken", "/definitely/not/installed --x", "");
    let recents = tmp.path().join("recents");
    Fixture { _tmp: tmp, apps, marker, recents }
}

/// Starts the daemon, shows it and opens the Skill screen on "All apps".
fn open_skill(f: &Fixture, kb: &mut VirtualKeyboard) -> Daemon {
    let d = Daemon::start(&f.apps, &f.recents);
    d.ctl("show");
    d.wait_stat("visible", json!(true));
    d.wait_stat("focus", json!(true));
    kb.tap(key::ENTER);
    d.wait_stat("screen", json!("skill"));
    // Nothing was started yet, so the empty Recent list is passed over.
    d.wait_stat("skill_category", json!("All apps"));
    d
}

#[test]
fn keys_reach_the_menu_end_to_end() {
    if !enabled() {
        return;
    }
    let f = fixture();
    let mut kb = VirtualKeyboard::connect();
    let d = Daemon::start(&f.apps, &f.recents);
    d.ctl("show");
    d.wait_stat("visible", json!(true));
    d.wait_stat("focus", json!(true)); // keys sent before the compositor grants focus are lost
    assert_eq!(d.stat("root_selection"), Some(json!("Skill")));
    kb.tap(key::DOWN);
    d.wait_stat("root_selection", json!("Item"));
    kb.tap(key::DOWN);
    d.wait_stat("root_selection", json!("Equip"));
    kb.tap(key::ESC);
    d.wait_stat("visible", json!(false));
}

#[test]
fn skill_lists_filters_and_goes_back_one_screen_at_a_time() {
    if !enabled() {
        return;
    }
    let f = fixture();
    let mut kb = VirtualKeyboard::connect();
    let d = open_skill(&f, &mut kb);
    d.wait_stat("skill_selected", json!("alpha.desktop"));
    kb.tap(key::DOWN);
    d.wait_stat("skill_selected", json!("beta.desktop"));
    kb.tap(key::B);
    kb.tap(key::E); // "be" matches only Beta ("b" alone also matches "Alpha Stub")
    d.wait_stat("skill_filter", json!("be"));
    d.wait_stat("skill_selected", json!("beta.desktop"));
    kb.tap(key::ESC); // clears the filter
    d.wait_stat("skill_filter", json!(""));
    d.wait_stat("screen", json!("skill"));
    kb.tap(key::ESC); // back to Root
    d.wait_stat("screen", json!("root"));
    kb.tap(key::ESC); // hides
    d.wait_stat("visible", json!(false));
}

#[test]
fn confirm_launches_the_stub_records_it_and_hides_the_menu() {
    if !enabled() {
        return;
    }
    let f = fixture();
    let mut kb = VirtualKeyboard::connect();
    let d = open_skill(&f, &mut kb);
    kb.tap(key::ENTER); // Alpha Stub
    d.wait_stat("visible", json!(false));
    d.wait_for("the stub to have run", Duration::from_secs(3), |_| f.marker.exists());
    let rec = std::fs::read_to_string(&f.recents).unwrap();
    assert!(rec.contains("alpha.desktop"), "{rec}");
}

#[test]
fn a_failed_launch_shows_a_message_and_keeps_the_menu_open() {
    if !enabled() {
        return;
    }
    let f = fixture();
    let mut kb = VirtualKeyboard::connect();
    let d = open_skill(&f, &mut kb);
    kb.tap(key::UP); // wraps to the last entry: Broken
    d.wait_stat("skill_selected", json!("broken.desktop"));
    kb.tap(key::ENTER);
    d.wait_for("the banner", Duration::from_secs(3), |d| d.stat("banner").is_some_and(|b| b.as_str().is_some_and(|s| s.contains("Broken"))));
    assert_eq!(d.stat("visible"), Some(json!(true)));
    assert_eq!(d.stat("screen"), Some(json!("skill")));
    assert!(!f.marker.exists());
}

#[test]
fn the_nested_guard_accepts_only_the_nested_display() {
    assert!(common::is_nested(Some("wayland-2\n"), Some("wayland-2")));
    assert!(!common::is_nested(Some("wayland-2"), Some("wayland-1")), "the host display is refused");
    assert!(!common::is_nested(None, Some("wayland-2")), "no ready file means not launched by in-nested-niri.sh");
    assert!(!common::is_nested(Some(""), Some("")));
    assert!(!common::is_nested(Some("wayland-2"), None));
}
