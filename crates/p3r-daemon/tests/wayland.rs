//! Needs a Wayland compositor with layer-shell and screencopy (a nested niri: scripts/in-nested-niri.sh).
//! Skipped with a stated reason unless P3R_REQUIRE_WAYLAND=1, then it fails instead.
use p3r_daemon::surface::{check_globals, Surface, SurfaceError, Wl};

fn connect() -> Option<Wl> {
    // Never touch the session the tests happen to run in: these tests map an overlay and capture the screen.
    if std::env::var("P3R_REQUIRE_WAYLAND").as_deref() != Ok("1") {
        eprintln!("skipped: set P3R_REQUIRE_WAYLAND=1 and run under scripts/in-nested-niri.sh");
        return None;
    }
    match Wl::connect() {
        Ok(w) => Some(w),
        Err(e) => {
            assert!(std::env::var("P3R_REQUIRE_WAYLAND").as_deref() != Ok("1"), "no usable Wayland compositor: {e}");
            eprintln!("skipped: no usable Wayland compositor ({e}); set P3R_REQUIRE_WAYLAND=1 to fail instead");
            None
        }
    }
}

#[test]
fn missing_global_is_named() {
    let have: Vec<String> = ["wl_compositor", "wl_shm", "wl_seat", "wl_output", "zwlr_screencopy_manager_v1"].iter().map(|s| s.to_string()).collect();
    assert!(matches!(check_globals(&have), Err(SurfaceError::MissingGlobal("zwlr_layer_shell_v1"))));
    let have: Vec<String> = ["wl_compositor", "wl_shm", "wl_seat", "wl_output", "zwlr_layer_shell_v1"].iter().map(|s| s.to_string()).collect();
    assert!(matches!(check_globals(&have), Err(SurfaceError::MissingGlobal("zwlr_screencopy_manager_v1"))));
    let all: Vec<String> = ["wl_compositor", "wl_shm", "wl_seat", "wl_output", "zwlr_layer_shell_v1", "zwlr_screencopy_manager_v1"].iter().map(|s| s.to_string()).collect();
    assert!(check_globals(&all).is_ok());
}

#[test]
fn snapshot_is_output_sized() {
    let Some(mut wl) = connect() else { return };
    let snap = wl.snapshot().unwrap();
    let (lw, lh) = wl.output_size().expect("output size known after roundtrips");
    assert_eq!((snap.width as i32, snap.height as i32), (lw, lh), "nested niri runs at scale 1");
    assert_eq!(snap.rgba.len(), (snap.width * snap.height * 4) as usize);
    assert!(snap.rgba.chunks_exact(4).all(|p| p[3] == 255), "desktop snapshot is opaque");
    // Run with a client window (scripts/in-nested-niri.sh --client ...): a flat capture means a black overlay bug.
    let first = &snap.rgba[..4];
    assert!(snap.rgba.chunks_exact(4).any(|p| p != first), "the snapshot is one flat colour");
}

#[test]
fn layer_surface_configures_hides_and_shows_again() {
    let Some(mut wl) = connect() else { return };
    let (w, h) = wl.show().unwrap();
    assert!(w > 0 && h > 0);
    assert_eq!(Some((w as i32, h as i32)), wl.output_size());
    assert!(wl.is_visible());
    wl.hide();
    assert!(!wl.is_visible());
    let again = wl.show().unwrap();
    assert_eq!(again, (w, h));
}

#[test]
fn present_draws_resizes_and_survives_hide_and_show() {
    use p3r_render::{Policy, Renderer};
    let Some(mut wl) = connect() else { return };
    // SAFETY: the display belongs to `wl`, which outlives the renderer.
    let r = match unsafe { Renderer::new_for_present(Policy::intel_igpu(), wl.display_ptr()) } {
        Ok(r) => r,
        Err(e) => {
            assert!(std::env::var("P3R_REQUIRE_GPU").as_deref() != Ok("1"), "no GPU: {e}");
            eprintln!("skipped: no usable Intel GPU ({e})");
            return;
        }
    };
    assert_eq!(r.device_info().vendor_id, 0x8086);
    for round in 0..2 {
        let (w, h) = wl.show().unwrap();
        let surface = wl.surface_ptr().unwrap();
        {
            // SAFETY: both pointers are live while the layer surface is shown; the target is dropped before hide.
            let mut t = unsafe { r.present_target(wl.display_ptr(), surface, w, h) }.unwrap();
            assert_eq!(t.extent(), (w, h));
            let (cw, ch) = (w as f32, h as f32);
            t.draw_and_present([cw, ch], [0.0, 0.0, cw, ch], [0.1, 0.2, 0.3, 1.0], &[]).unwrap();
            t.resize(w, h).unwrap();
            t.draw_and_present([cw, ch], [0.0, 0.0, cw, ch], [0.3, 0.2, 0.1, 1.0], &[]).unwrap();
            assert_eq!(t.frames_presented, 2, "round {round}");
            assert!(t.resize(0, h).is_err(), "a zero side never builds a swapchain");
        }
        wl.hide();
    }
}
