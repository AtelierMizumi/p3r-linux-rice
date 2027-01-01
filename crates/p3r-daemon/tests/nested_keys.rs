//! The Shortcuts page through a real compositor: keys pressed there become keys of the session.
//! Run with: P3R_REQUIRE_WAYLAND=1 scripts/in-nested-niri.sh -- cargo test -p p3r-daemon --test nested_keys
mod common;
use common::{key, Daemon, VirtualKeyboard};
use serde_json::json;
use std::time::Duration;

#[test]
fn new_keys_are_pressed_kept_and_given_back() {
    if std::env::var("P3R_REQUIRE_WAYLAND").as_deref() != Ok("1") {
        eprintln!("skipped: set P3R_REQUIRE_WAYLAND=1 and run under scripts/in-nested-niri.sh");
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let (apps, config) = (tmp.path().join("applications"), tmp.path().join("config"));
    std::fs::create_dir_all(&apps).unwrap();
    std::fs::create_dir_all(config.join("p3r-desktop")).unwrap();
    let written = || std::fs::read_to_string(config.join("p3r-desktop/keys.kdl")).unwrap_or_default();
    let mut kb = VirtualKeyboard::connect();
    let d = Daemon::start_with_env(&apps, &tmp.path().join("recents"), &[("XDG_CONFIG_HOME", config.to_str().unwrap())]);
    let secs = Duration::from_secs;
    d.ctl("toggle");
    d.wait_stat("focus", json!(true));
    kb.tap(key::F1);
    d.wait_stat("screen", json!("shortcuts"));
    kb.tap(key::DOWN);
    kb.tap(key::ENTER);
    kb.with_super(key::G);
    d.wait_for("the search to be on Super+G", secs(3), |_| written().contains("Mod+G ") && written().contains("Mod+D hotkey-overlay-title=null"));
    // The same keys again are the menu's own business now, and a letter without Super is refused.
    let before = written();
    kb.tap(key::ENTER);
    kb.tap(key::G);
    kb.tap(key::ENTER);
    kb.tap(key::ESC);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(written(), before);
    d.wait_stat("screen", json!("shortcuts"));
    kb.tap(key::DELETE);
    d.wait_for("the usual keys", secs(3), |_| !written().contains("binds"));
}
