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

fn is_wanted() -> bool {
    let wanted = std::env::var("P3R_REQUIRE_WAYLAND").as_deref() == Ok("1");
    if !wanted {
        eprintln!("skipped: set P3R_REQUIRE_WAYLAND=1 and run under scripts/in-nested-niri.sh");
    }
    wanted
}

/// The daemon with a home of its own. No program that could change or tell something about this machine is reached.
fn start(t: &Path) -> Daemon {
    for dir in ["bin", "applications", "config"] {
        std::fs::create_dir_all(t.join(dir)).unwrap();
    }
    stub(t, "pactl", "exit 1");
    for name in ["bluetoothctl", "nmcli", "pacman", "warp-cli", "df", "cliphist", "wl-paste"] {
        stub(t, name, "");
    }
    stub(t, "systemctl", "echo 'demo.service loaded active running Demo'");
    stub(t, "brightnessctl", "case \"$1\" in get) echo 500 ;; max) echo 1000 ;; esac");
    stub(t, "niri", "echo '{}'");
    let path = format!("{}:{}", t.join("bin").display(), std::env::var("PATH").unwrap_or_default());
    let config = t.join("config");
    let config = config.to_str().unwrap();
    Daemon::start_with_env(
        &t.join("applications"),
        &t.join("recents"),
        &[("PATH", &path), ("NIRI_SOCKET", ""), ("P3R_MOTION_MODE", "full"), ("XDG_CONFIG_HOME", config), ("XDG_STATE_HOME", config), ("XDG_CACHE_HOME", config), ("XDG_DATA_HOME", config)],
    )
}

fn show(d: &Daemon, args: &[&str]) {
    assert!(std::process::Command::new(env!("CARGO_BIN_EXE_p3r-daemon")).args(args).env("XDG_RUNTIME_DIR", d.runtime.path()).status().unwrap().success());
}

#[test]
fn the_picture_goes_on_while_volume_and_brightness_are_changed() {
    if !is_wanted() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let t = tmp.path();
    std::fs::create_dir_all(t.join("bin")).unwrap();
    let vol = t.join("vol");
    std::fs::write(&vol, "50").unwrap();
    let v = vol.display();
    stub(t, "wpctl", &format!("case \"$1\" in\n get-volume) echo \"Volume: $(awk '{{print $1/100}}' {v})\" ;;\n inspect) echo '  node.description = \"Stub\"' ;;\n set-volume) echo \"$3\" | tr -d % > {v} ;;\nesac"));
    let mut kb = VirtualKeyboard::connect();
    let d = start(t);
    let told = |what: &str| std::fs::read_to_string(t.join("log")).unwrap_or_default().lines().filter(|l| l.contains(what)).map(String::from).collect::<Vec<_>>();
    show(&d, &["show", "equip"]);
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

#[test]
fn the_picture_goes_on_while_pages_open_and_a_task_is_ticked() {
    if !is_wanted() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let t = tmp.path();
    let mut kb = VirtualKeyboard::connect();
    let d = start(t);
    stub(t, "wpctl", "exit 1");
    let quests = t.join("config/p3r-desktop/quests.json");
    std::fs::create_dir_all(quests.parent().unwrap()).unwrap();
    std::fs::write(&quests, r#"[{"id":"a","title":"A task","detail":"","done":false}]"#).unwrap();
    std::fs::write(t.join("slow"), "").unwrap();
    show(&d, &["show"]);
    d.wait_stat("screen", json!("root"));
    d.wait_stat("focus", json!(true));
    // As long as the slowest page takes to be read.
    std::thread::sleep(Duration::from_secs(5));
    // Down to Equip, and from there page after page.
    (0..2).for_each(|_| kb.tap(key::DOWN));
    for page in ["equip", "persona", "status", "quest", "commu"] {
        let waited = longest_wait(&d, || kb.tap(key::ENTER));
        assert_eq!(d.stat("screen"), Some(json!(page)));
        assert!(waited < Duration::from_millis(150), "no new frame for {waited:?} while {page} opened");
        if page == "quest" {
            let waited = longest_wait(&d, || (0..3).for_each(|_| kb.tap(key::ENTER)));
            assert!(waited < Duration::from_millis(150), "no new frame for {waited:?} while a task was ticked");
            d.wait_for("the task ticked three times", Duration::from_secs(5), |_| std::fs::read_to_string(&quests).unwrap().contains("true"));
        }
        kb.tap(key::ESC);
        d.wait_stat("screen", json!("root"));
        std::thread::sleep(Duration::from_millis(300));
        kb.tap(key::DOWN);
    }
}
