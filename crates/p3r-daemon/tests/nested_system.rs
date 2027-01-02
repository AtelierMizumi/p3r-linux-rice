//! System, Config, and Shortcuts flows through a real compositor using stubbed host CLIs only.
//! Run with: P3R_REQUIRE_WAYLAND=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 scripts/in-nested-niri.sh -- cargo test --release -p p3r-daemon --test nested_system
mod common;
use common::{key, Daemon, VirtualKeyboard};
use serde_json::json;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn enabled() -> bool {
    if std::env::var("P3R_REQUIRE_WAYLAND").as_deref() != Ok("1") {
        eprintln!("skipped: set P3R_REQUIRE_WAYLAND=1 and run under scripts/in-nested-niri.sh");
        return false;
    }
    true
}

fn write_stub(dir: &Path, name: &str, body: &str) {
    let p = dir.join(name);
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

struct StubFixture {
    _tmp: tempfile::TempDir,
    apps: PathBuf,
    recents: PathBuf,
    stub_path: String,
    loginctl_log: PathBuf,
    systemctl_log: PathBuf,
}

fn fixture() -> StubFixture {
    let tmp = tempfile::tempdir().unwrap();
    let apps = tmp.path().join("applications");
    let bin = tmp.path().join("bin");
    std::fs::create_dir_all(&apps).unwrap();
    std::fs::create_dir_all(&bin).unwrap();
    let recents = tmp.path().join("recents");

    let loginctl_log = tmp.path().join("loginctl.log");
    let systemctl_log = tmp.path().join("systemctl.log");
    let wpctl_vol = tmp.path().join("wpctl_vol");
    std::fs::write(&wpctl_vol, "0.50\n").unwrap();

    write_stub(
        &bin,
        "loginctl",
        &format!("printf '%s\\n' \"$*\" >> '{}'", loginctl_log.display()),
    );
    write_stub(
        &bin,
        "systemctl",
        &format!("printf '%s\\n' \"$*\" >> '{}'", systemctl_log.display()),
    );
    write_stub(
        &bin,
        "wpctl",
        &format!(
            "case \"$1\" in\n  get-volume)\n    printf 'Volume: %s\\n' \"$(cat '{}')\"\n    ;;\n  inspect)\n    echo '  node.description = \"Stub Audio Sink\"'\n    ;;\n  set-volume)\n    pct=\"${{3%\\%}}\"\n    awk -v p=\"$pct\" 'BEGIN {{ printf \"%.2f\\n\", p / 100.0 }}' > '{}'\n    ;;\nesac",
            wpctl_vol.display(),
            wpctl_vol.display()
        ),
    );
    write_stub(
        &bin,
        "brightnessctl",
        "case \"$1\" in\n  get) echo 500 ;;\n  max) echo 1000 ;;\n  set) exit 0 ;;\nesac",
    );
    write_stub(
        &bin,
        "nmcli",
        "if [ \"$1\" = \"radio\" ] && [ \"$2\" = \"wifi\" ] && [ \"$#\" -eq 2 ]; then\n  echo enabled\nelif [ \"$1\" = \"-t\" ]; then\n  echo 'StubWiFi:802-11-wireless:wlan0'\nfi",
    );
    write_stub(
        &bin,
        "niri",
        "case \"$*\" in\n  *outputs*) echo '{\"eDP-1\":{\"logical\":{\"width\":1920,\"height\":1080}}}' ;;\n  *keyboard-layouts*) echo '{\"names\":[\"English (US)\"],\"current_idx\":0}' ;;\nesac",
    );
    write_stub(&bin, "fcitx5-remote", "echo 1");

    let orig_path = std::env::var("PATH").unwrap_or_default();
    let stub_path = format!("{}:{orig_path}", bin.display());

    StubFixture {
        _tmp: tmp,
        apps,
        recents,
        stub_path,
        loginctl_log,
        systemctl_log,
    }
}

fn open_system(f: &StubFixture, kb: &mut VirtualKeyboard) -> Daemon {
    // Never the owner's own settings.
    let config = f._tmp.path().join("config");
    std::fs::create_dir_all(&config).unwrap();
    let d = Daemon::start_with_env(&f.apps, &f.recents, &[("PATH", &f.stub_path), ("NIRI_SOCKET", ""), ("XDG_CONFIG_HOME", config.to_str().unwrap())]);
    d.ctl("show");
    d.wait_stat("visible", json!(true));
    d.wait_stat("focus", json!(true));
    kb.tap(key::UP); // wrap from Skill (first) to System (last of 9 entries)
    d.wait_stat("root_selection", json!("System"));
    kb.tap(key::ENTER);
    d.wait_stat("screen", json!("system"));
    d
}

#[test]
fn root_to_system_and_confirm_lock_invokes_stub_only_after_explicit_confirm() {
    if !enabled() {
        return;
    }
    let f = fixture();
    let mut kb = VirtualKeyboard::connect();
    let d = open_system(&f, &mut kb);
    d.wait_stat("system_selected", json!("SHORTCUTS"));

    // Move down 2 slots: CONFIG -> LOCK.
    for _ in 0..2 {
        kb.tap(key::DOWN);
    }
    d.wait_stat("system_selected", json!("LOCK"));

    // First Enter opens confirmation dialog defaulting to Cancel; second Enter cancels safely.
    kb.tap(key::ENTER);
    d.wait_stat("system_confirm", json!("Cancel"));
    kb.tap(key::ENTER);
    d.wait_stat("system_confirm", json!(serde_json::Value::Null));
    assert!(!f.loginctl_log.exists(), "Cancel must not invoke loginctl");

    // Re-open dialog, move to Confirm, press Enter -> invokes stub loginctl lock-session and hides.
    kb.tap(key::ENTER);
    d.wait_stat("system_confirm", json!("Cancel"));
    kb.tap(key::RIGHT);
    d.wait_stat("system_confirm", json!("Confirm"));
    kb.tap(key::ENTER);
    d.wait_stat("visible", json!(false));

    d.wait_for("stub loginctl lock-session", Duration::from_secs(3), |_| {
        std::fs::read_to_string(&f.loginctl_log).is_ok_and(|s| s.contains("lock-session"))
    });
    // The menu reads the list of services for Quest ahead; nothing else may be asked of systemd.
    let asked = std::fs::read_to_string(&f.systemctl_log).unwrap_or_default();
    assert!(asked.lines().all(|l| l.starts_with("--user list-units ")), "{asked}");
}

#[test]
fn system_to_config_keeps_a_choice_and_reports_one_that_cannot_be_kept() {
    if !enabled() {
        return;
    }
    let f = fixture();
    let config = f._tmp.path().join("config");
    let settings = config.join("p3r-desktop/settings.json");
    let mut kb = VirtualKeyboard::connect();
    let d = open_system(&f, &mut kb);

    kb.tap(key::DOWN); // CONFIG
    d.wait_stat("system_selected", json!("CONFIG"));
    kb.tap(key::ENTER);
    d.wait_stat("screen", json!("config"));
    d.wait_stat("config_group", json!("Menu"));
    d.wait_stat("config_detail", json!(false));

    kb.tap(key::ENTER);
    d.wait_stat("config_detail", json!(true));
    kb.tap(key::DOWN); // Behind the menu
    kb.tap(key::RIGHT);
    d.wait_for("the choice in settings.json", Duration::from_secs(3), |_| {
        std::fs::read_to_string(&settings).is_ok_and(|s| s.contains("menu_backdrop"))
    });

    // A folder where the file belongs: nothing can be kept. A banner says so and the menu stays open.
    std::fs::remove_file(&settings).unwrap();
    std::fs::create_dir_all(settings.join("in-the-way")).unwrap();
    kb.tap(key::RIGHT);
    d.wait_for("config failure banner", Duration::from_secs(3), |d| d.stat("banner").is_some_and(|b| b.is_string()));
    assert_eq!(d.stat("visible"), Some(json!(true)));
    assert_eq!(d.stat("screen"), Some(json!("config")));
}
