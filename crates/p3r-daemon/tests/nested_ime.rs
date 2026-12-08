//! Nested-niri integration tests for M6 Task 4 (`zwp_text_input_v3` & `fcitx5` IME gating).
//! Run with:
//! `P3R_NO_AUDIO=1 P3R_REQUIRE_WAYLAND=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 scripts/in-nested-niri.sh --client "kitty -e sh -c 'echo hi; sleep 300'" -- cargo test --release -p p3r-daemon --test nested_ime -- --test-threads=1`
mod common;

use common::{key, Daemon, VirtualKeyboard};
use p3r_daemon::surface::Wl;
use serde_json::json;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn enabled() -> bool {
    if std::env::var("P3R_REQUIRE_WAYLAND").as_deref() != Ok("1") {
        eprintln!("skipped: set P3R_REQUIRE_WAYLAND=1 and run under scripts/in-nested-niri.sh");
        return false;
    }
    true
}

struct ChildGuard(Option<Child>);
impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut c) = self.0.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

#[test]
fn text_input_v3_does_not_swallow_root_or_system_navigation_and_works_on_skill() {
    if !enabled() {
        return;
    }
    common::require_nested();

    let wl = Wl::connect().expect("nested compositor");
    assert!(
        wl.has_text_input(),
        "nested niri must advertise zwp_text_input_manager_v3"
    );
    drop(wl);

    let tmp = tempfile::tempdir().unwrap();
    let apps = tmp.path().join("applications");
    std::fs::create_dir_all(&apps).unwrap();
    std::fs::write(
        apps.join("alpha.desktop"),
        "[Desktop Entry]\nType=Application\nName=Alpha\nExec=/bin/true\n",
    )
    .unwrap();
    let recents = tmp.path().join("recents");

    let mut kb = VirtualKeyboard::connect();
    let d = Daemon::start(&apps, &recents);
    d.ctl("show");
    d.wait_stat("visible", json!(true));
    d.wait_stat("focus", json!(true));

    // Printable keys navigate on Root (IME disabled on Root).
    kb.tap(key::DOWN);
    d.wait_stat("root_selection", json!("Item"));
    kb.tap(key::UP);
    d.wait_stat("root_selection", json!("Skill"));

    // Enter Skill (IME enabled on Skill) -> typing still reaches Filter cleanly.
    kb.tap(key::ENTER);
    d.wait_stat("screen", json!("skill"));
    kb.tap(key::A);
    d.wait_stat("skill_filter", json!("a"));

    // Back clears filter, then returns to Root where navigation still works.
    kb.tap(key::ESC);
    d.wait_stat("skill_filter", json!(""));
    kb.tap(key::ESC);
    d.wait_stat("screen", json!("root"));
    kb.tap(key::DOWN);
    d.wait_stat("root_selection", json!("Item"));
}

#[test]
fn fcitx5_live_composition_in_nested_niri_or_skip_with_reason() {
    if !enabled() {
        return;
    }
    common::require_nested();

    let has_dbus = Command::new("which")
        .arg("dbus-daemon")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    let has_fcitx = Command::new("which")
        .arg("fcitx5")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !has_dbus || !has_fcitx {
        eprintln!("skipped: dbus-daemon or fcitx5 not available on PATH");
        return;
    }

    let tmp = tempfile::tempdir().unwrap();
    let xdg_cfg = tmp.path().join("config");
    let xdg_data = tmp.path().join("data");
    std::fs::create_dir_all(&xdg_cfg).unwrap();
    std::fs::create_dir_all(&xdg_data).unwrap();
    let dbus_addr_file = tmp.path().join("dbus.addr");
    let dbus_sock = tmp.path().join("dbus.sock");

    let dbus = Command::new("dbus-daemon")
        .args([
            "--session",
            "--nofork",
            &format!("--address=unix:path={}", dbus_sock.display()),
            "--print-address=1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut dbus_child) = dbus else {
        eprintln!("skipped: failed to spawn isolated dbus-daemon");
        return;
    };
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline && !dbus_sock.exists() {
        std::thread::sleep(Duration::from_millis(20));
    }
    if !dbus_sock.exists() {
        let _ = dbus_child.kill();
        let _ = dbus_child.wait();
        eprintln!("skipped: isolated dbus-daemon socket did not appear");
        return;
    }
    let _dbus_guard = ChildGuard(Some(dbus_child));
    let _ = dbus_addr_file;
    let dbus_addr = format!("unix:path={}", dbus_sock.display());

    // Start isolated fcitx5 pointing at the nested WAYLAND_DISPLAY and isolated dbus/XDG dirs.
    let fcitx = Command::new("fcitx5")
        .args(["--disable=all", "--enable=wayland,waylandim,keyboard"])
        .env("DBUS_SESSION_BUS_ADDRESS", &dbus_addr)
        .env("XDG_CONFIG_HOME", &xdg_cfg)
        .env("XDG_DATA_HOME", &xdg_data)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let Ok(fcitx_child) = fcitx else {
        eprintln!("skipped: failed to launch isolated fcitx5");
        return;
    };
    let _fcitx_guard = ChildGuard(Some(fcitx_child));
    std::thread::sleep(Duration::from_millis(250));

    let apps = tmp.path().join("applications");
    std::fs::create_dir_all(&apps).unwrap();
    std::fs::write(
        apps.join("alpha.desktop"),
        "[Desktop Entry]\nType=Application\nName=Alpha\nExec=/bin/true\n",
    )
    .unwrap();
    let recents = tmp.path().join("recents");
    let mut kb = VirtualKeyboard::connect();
    let d = Daemon::start_with_env(&apps, &recents, &[("DBUS_SESSION_BUS_ADDRESS", &dbus_addr)]);
    d.ctl("show");
    d.wait_stat("visible", json!(true));
    d.wait_stat("focus", json!(true));

    kb.tap(key::ENTER);
    d.wait_stat("screen", json!("skill"));
    kb.tap(key::A);
    d.wait_for("typing reaches skill_filter with isolated fcitx5 running", Duration::from_secs(3), |d| {
        d.stat("skill_filter") == Some(json!("a"))
    });
}
