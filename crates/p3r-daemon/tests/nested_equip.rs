//! Equip through a real compositor, with programs for sound and light that take their time: the picture must not wait.
//! Run with: P3R_REQUIRE_WAYLAND=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 scripts/in-nested-niri.sh -- cargo test --release -p p3r-daemon --test nested_equip
mod common;
use common::{key, Daemon, VirtualKeyboard};
use serde_json::json;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

/// A program that writes down what it is told and, once `slow` exists, takes a third of a second for everything.
fn stub(dir: &Path, name: &str, body: &str) {
    let p = dir.join("bin").join(name);
    let d = dir.display();
    std::fs::write(&p, format!("#!/bin/sh\necho \"{name} $*\" >> {d}/log\n[ -e {d}/slow ] && sleep 0.3\n{body}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// The longest time without a new frame while `act` runs and for a second after it.
fn longest_wait(d: &Daemon, act: impl FnOnce() + Send) -> Duration {
    std::thread::scope(|s| {
        let doing = s.spawn(act);
        let (mut last, mut seen, mut longest) = (d.stat("frames_presented"), Instant::now(), Duration::ZERO);
        let mut end = None;
        while end.is_none_or(|e| Instant::now() < e) {
            if end.is_none() && doing.is_finished() {
                end = Some(Instant::now() + Duration::from_secs(1));
            }
            let now = d.stat("frames_presented");
            if now.is_some() && now != last {
                (last, seen) = (now, Instant::now());
            }
            longest = longest.max(seen.elapsed());
            std::thread::sleep(Duration::from_millis(2));
        }
        longest
    })
}

#[test]
fn the_picture_goes_on_while_volume_and_brightness_are_changed() {
    if std::env::var("P3R_REQUIRE_WAYLAND").as_deref() != Ok("1") {
        eprintln!("skipped: set P3R_REQUIRE_WAYLAND=1 and run under scripts/in-nested-niri.sh");
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let t = tmp.path();
    for dir in ["bin", "applications", "config"] {
        std::fs::create_dir_all(t.join(dir)).unwrap();
    }
    let vol = t.join("vol");
    std::fs::write(&vol, "50").unwrap();
    let v = vol.display();
    stub(t, "wpctl", &format!("case \"$1\" in\n get-volume) echo \"Volume: $(awk '{{print $1/100}}' {v})\" ;;\n inspect) echo '  node.description = \"Stub\"' ;;\n set-volume) echo \"$3\" | tr -d % > {v} ;;\nesac"));
    stub(t, "pactl", "exit 1");
    stub(t, "bluetoothctl", "");
    stub(t, "brightnessctl", "case \"$1\" in get) echo 500 ;; max) echo 1000 ;; esac");
    stub(t, "niri", "echo '{}'");
    let path = format!("{}:{}", t.join("bin").display(), std::env::var("PATH").unwrap_or_default());
    let mut kb = VirtualKeyboard::connect();
    let config = t.join("config");
    let d = Daemon::start_with_env(
        &t.join("applications"),
        &t.join("recents"),
        &[("PATH", &path), ("NIRI_SOCKET", ""), ("P3R_MOTION_MODE", "full"), ("XDG_CONFIG_HOME", config.to_str().unwrap()), ("XDG_STATE_HOME", config.to_str().unwrap())],
    );
    let told = |what: &str| std::fs::read_to_string(t.join("log")).unwrap_or_default().lines().filter(|l| l.contains(what)).map(String::from).collect::<Vec<_>>();
    assert!(std::process::Command::new(env!("CARGO_BIN_EXE_p3r-daemon")).args(["show", "equip"]).env("XDG_RUNTIME_DIR", d.runtime.path()).status().unwrap().success());
    d.wait_stat("screen", json!("equip"));
    d.wait_stat("focus", json!(true));
    std::thread::sleep(Duration::from_millis(800));

    std::fs::write(t.join("slow"), "").unwrap();
    let waited = longest_wait(&d, || (0..4).for_each(|_| kb.tap(key::RIGHT)));
    assert!(waited < Duration::from_millis(150), "no new frame for {waited:?} while the volume changed");
    d.wait_for("the last volume", Duration::from_secs(5), |_| std::fs::read_to_string(&vol).unwrap().trim() == "70");

    kb.tap(key::TAB);
    std::thread::sleep(Duration::from_millis(1500));
    let waited = longest_wait(&d, || (0..3).for_each(|_| kb.tap(key::LEFT)));
    assert!(waited < Duration::from_millis(150), "no new frame for {waited:?} while the brightness changed");
    d.wait_for("the last brightness", Duration::from_secs(8), |_| told("brightnessctl").iter().any(|l| l.contains("35%")));
}
