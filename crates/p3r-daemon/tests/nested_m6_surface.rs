//! Nested-niri integration tests for M6 Task 3: key repeat, HiDPI buffer_scale, and focused output.
//! Run with:
//! `P3R_NO_AUDIO=1 P3R_REQUIRE_WAYLAND=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 scripts/in-nested-niri.sh --client "kitty -e sh -c 'echo hi; sleep 300'" -- cargo test --release -p p3r-daemon --test nested_m6_surface -- --test-threads=1`
mod common;

use common::{key, Daemon, VirtualKeyboard};
use p3r_daemon::surface::{physical_size, Surface, Wl};
use serde_json::json;
use std::time::{Duration, Instant};

fn enabled() -> bool {
    if std::env::var("P3R_REQUIRE_WAYLAND").as_deref() != Ok("1") {
        eprintln!("skipped: set P3R_REQUIRE_WAYLAND=1 and run under scripts/in-nested-niri.sh");
        return false;
    }
    true
}

#[test]
fn holding_key_repeats_through_compositor_and_stops_on_release() {
    if !enabled() {
        return;
    }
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

    // Enter Skill screen so held printable key accumulates unambiguously in `skill_filter`.
    kb.tap(key::ENTER);
    d.wait_stat("screen", json!("skill"));

    kb.press(key::B);
    d.wait_for("at least two key repeats while held", Duration::from_secs(3), |d| {
        d.stat("skill_filter")
            .and_then(|v| v.as_str().map(|s| s.len() >= 3 && s.chars().all(|c| c == 'b')))
            .unwrap_or(false)
    });
    kb.release(key::B);

    // Wait briefly for any in-flight event from before release, then confirm repeat has stopped.
    std::thread::sleep(Duration::from_millis(120));
    let len_after_release = d
        .stat("skill_filter")
        .and_then(|v| v.as_str().map(|s| s.len()))
        .expect("skill_filter string");
    std::thread::sleep(Duration::from_millis(250));
    let len_later = d
        .stat("skill_filter")
        .and_then(|v| v.as_str().map(|s| s.len()))
        .expect("skill_filter string");
    assert_eq!(
        len_later, len_after_release,
        "key repeat must stop immediately after key release"
    );
}

#[test]
fn surface_tracks_scale_physical_size_and_zero_idle_repeat_timeout() {
    if !enabled() {
        return;
    }
    common::require_nested();
    let mut wl = Wl::connect().expect("nested compositor");
    assert!(wl.next_repeat_timeout(Instant::now()).is_none());

    let snap = wl.snapshot().expect("snapshot");
    let (lw, lh) = wl.show().expect("show");
    let scale = wl.scale_factor();
    assert!(scale >= 1);
    assert_eq!(wl.physical_size(), Some(physical_size((lw, lh), scale)));
    assert_eq!((snap.width, snap.height), physical_size((lw, lh), scale));
    assert!(!wl.take_scale_changed());
    assert!(wl.next_repeat_timeout(Instant::now()).is_none());

    wl.hide();
}

#[test]
fn a_fractional_scale_gets_every_pixel_of_the_screen() {
    if !enabled() || std::env::var("NIRI_SOCKET").as_deref().unwrap_or("").is_empty() {
        return;
    }
    common::require_nested();
    let _back = ScaleRestoreGuard;
    let set = std::process::Command::new("niri").args(["msg", "output", "winit", "scale", "1.25"]).status().unwrap();
    assert!(set.success());
    std::thread::sleep(std::time::Duration::from_millis(300));
    let mut wl = Wl::connect().expect("nested compositor");
    let snap = wl.snapshot().expect("snapshot");
    let logical = wl.show().expect("show");
    assert_eq!(wl.scale(), 1.25);
    assert!(logical.0 < snap.width);
    assert_eq!(wl.physical_size(), Some((snap.width, snap.height)), "the menu must have the pixels of the screen, logical {logical:?}");
    wl.hide();
}

struct ScaleRestoreGuard;
impl Drop for ScaleRestoreGuard {
    fn drop(&mut self) {
        let _ = std::process::Command::new("niri")
            .args(["msg", "output", "winit", "scale", "1"])
            .status();
    }
}

#[test]
fn hidpi_scale_2_and_dynamic_scale_change_present_cleanly() {
    use p3r_render::{Policy, Renderer};
    if !enabled() {
        return;
    }
    common::require_nested();
    if std::env::var("NIRI_SOCKET").as_deref().unwrap_or("").is_empty() {
        eprintln!("skipped: nested NIRI_SOCKET unavailable for dynamic output scaling");
        return;
    }

    let _restore = ScaleRestoreGuard;
    let status = std::process::Command::new("niri")
        .args(["msg", "output", "winit", "scale", "2"])
        .status()
        .expect("niri msg output winit scale 2");
    assert!(status.success(), "nested niri must allow setting winit scale 2");

    // Wait until wl_output reflects scale 2 (avoids fixed-sleep flakes under heavy host load).
    let mut wl = Wl::connect().expect("nested compositor");
    let scale2_deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if wl.scale_factor() == 2 {
            break;
        }
        let (lw_probe, lh_probe) = wl.show().expect("probe show");
        if wl.scale_factor() == 2 {
            let _ = (lw_probe, lh_probe);
            wl.hide();
            break;
        }
        wl.hide();
        if Instant::now() >= scale2_deadline {
            panic!("timed out waiting for nested winit output to reach scale 2");
        }
        std::thread::sleep(Duration::from_millis(50));
        wl = Wl::connect().expect("reconnect for scale 2");
    }
    let r = match unsafe { Renderer::new_for_present(Policy::intel_igpu(), wl.display_ptr()) } {
        Ok(r) => r,
        Err(e) => {
            assert!(std::env::var("P3R_REQUIRE_GPU").as_deref() != Ok("1"), "no GPU: {e}");
            eprintln!("skipped: no usable Intel GPU ({e})");
            return;
        }
    };

    let snap = wl.snapshot().expect("2x snapshot");
    let (lw, lh) = wl.show().expect("2x show");
    assert_eq!(wl.scale_factor(), 2);
    let phys = wl.physical_size().expect("physical size");
    assert_eq!(phys, (lw * 2, lh * 2));
    assert_eq!((snap.width, snap.height), phys);

    let surface = wl.surface_ptr().expect("surface ptr");
    {
        let mut t = unsafe { r.present_target(wl.display_ptr(), surface, phys.0, phys.1) }.unwrap();
        assert_eq!(t.extent(), phys);
        t.draw_and_present(
            [phys.0 as f32, phys.1 as f32],
            [0.0, 0.0, phys.0 as f32, phys.1 as f32],
            [0.1, 0.2, 0.3, 1.0],
            &[],
        )
        .unwrap();

        // Dynamically switch back to scale 1 while the overlay is mapped and verify no premature commit error.
        let status = std::process::Command::new("niri")
            .args(["msg", "output", "winit", "scale", "1"])
            .status()
            .expect("niri msg output winit scale 1");
        assert!(status.success());

        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline && (wl.scale_factor() != 1 || wl.size() == Some((lw, lh))) {
            let _ = wl.wait(None, Some(Duration::from_millis(50)));
        }
        assert_eq!(wl.scale_factor(), 1);
        assert_ne!(wl.size(), Some((lw, lh)), "logical configure size must update when scale drops from 2 to 1");
        assert!(wl.take_scale_changed());
        let new_phys = wl.physical_size().expect("1x physical size");
        t.resize(new_phys.0, new_phys.1).unwrap();
        t.draw_and_present(
            [new_phys.0 as f32, new_phys.1 as f32],
            [0.0, 0.0, new_phys.0 as f32, new_phys.1 as f32],
            [0.2, 0.1, 0.3, 1.0],
            &[],
        )
        .unwrap();
    }
    wl.hide();
}
