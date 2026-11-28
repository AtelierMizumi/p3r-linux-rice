use p3r_render::{Policy, RenderError, Renderer, SelectError, SpirvModule};

/// When `P3R_REQUIRE_GPU=1`, a skip becomes a failure so CI or the owner can demand real GPU runs.
fn skip(reason: &str) {
    if std::env::var("P3R_REQUIRE_GPU").as_deref() == Ok("1") {
        panic!("P3R_REQUIRE_GPU=1 but test would be skipped: {reason}");
    }
    eprintln!("SKIPPED: {reason}");
}

/// Returns a renderer, or skips (see `skip`) when this machine has no usable Vulkan device.
fn renderer_or_skip() -> Option<Renderer> {
    match Renderer::new(Policy::intel_igpu()) {
        Ok(r) => Some(r),
        Err(e @ (RenderError::NoLoader(_) | RenderError::Select(_))) => {
            skip(&e.to_string());
            None
        }
        Err(e) => panic!("unexpected renderer error: {e}"),
    }
}

#[test]
fn clear_color_reads_back_exactly() {
    let Some(r) = renderer_or_skip() else { return };
    let t = r.offscreen(64, 64).unwrap();
    let px = r.clear_and_read(&t, [1.0, 0.0, 0.5, 1.0]).unwrap();
    assert_eq!(px.len(), 64 * 64 * 4);
    assert!(px.chunks_exact(4).all(|p| p == [255, 0, 128, 255]));
}

#[test]
fn intel_device_is_used() {
    let Some(r) = renderer_or_skip() else { return };
    assert_eq!(r.device_info().vendor_id, 0x8086);
}

#[test]
fn non_matching_vendor_policy_is_an_error() {
    // Asking for a vendor that is not present must fail, never fall back to another device.
    let policy = Policy { vendor_id: 0xDEAD, min_api: (1, 3) };
    match Renderer::new(policy) {
        Err(RenderError::Select(SelectError::NoMatchingVendor { wanted: 0xDEAD, .. })) => {}
        Err(RenderError::NoLoader(e)) => skip(&e),
        other => panic!("expected NoMatchingVendor, got {:?}", other.map(|_| ())),
    }
}

#[test]
fn zero_or_oversized_targets_are_errors() {
    let Some(r) = renderer_or_skip() else { return };
    assert!(matches!(r.offscreen(0, 10), Err(RenderError::Vulkan(_))));
    assert!(matches!(r.offscreen(10, 0), Err(RenderError::Vulkan(_))));
    assert!(matches!(r.offscreen(1_000_000, 10), Err(RenderError::Vulkan(_))));
}

#[test]
fn target_from_another_renderer_is_rejected() {
    let (Some(a), Some(b)) = (renderer_or_skip(), renderer_or_skip()) else { return };
    let t = b.offscreen(8, 8).unwrap();
    assert!(matches!(a.clear_and_read(&t, [0.0; 4]), Err(RenderError::Vulkan(_))));
}

fn compile(dir: &std::path::Path, src: &str) -> Option<SpirvModule> {
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let out = dir.join(format!("{src}.spv"));
    match std::process::Command::new("glslangValidator").args(["-V", "-o"]).arg(&out).arg(fixtures.join(src)).output() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            skip("glslangValidator not found");
            None
        }
        Err(e) => panic!("cannot run glslangValidator: {e}"),
        // The tool exists, so a failure is a broken fixture, not a reason to skip.
        Ok(o) if !o.status.success() => panic!("glslangValidator failed on {src}: {}", String::from_utf8_lossy(&o.stdout)),
        Ok(_) => Some(SpirvModule::from_bytes(&std::fs::read(out).unwrap()).unwrap()),
    }
}

fn assert_gradient(px: &[u8], w: u32, h: u32) {
    assert_eq!(px.len(), (w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let want_r = (((x as f32 + 0.5) / w as f32) * 255.0).round() as i32;
            let want_g = (((y as f32 + 0.5) / h as f32) * 255.0).round() as i32;
            assert!((px[i] as i32 - want_r).abs() <= 1, "r at {x},{y}: {} vs {want_r}", px[i]);
            assert!((px[i + 1] as i32 - want_g).abs() <= 1, "g at {x},{y}: {} vs {want_g}", px[i + 1]);
            assert_eq!((px[i + 2], px[i + 3]), (0, 255));
        }
    }
}

fn gradient_at(w: u32, h: u32) {
    let Some(r) = renderer_or_skip() else { return };
    let tmp = tempfile::tempdir().unwrap();
    let (Some(vs), Some(fs)) = (compile(tmp.path(), "fullscreen.vert"), compile(tmp.path(), "gradient.frag")) else { return };
    let t = r.offscreen(w, h).unwrap();
    assert_gradient(&r.draw_fullscreen(&t, &vs, &fs).unwrap(), w, h);
}

#[test]
fn gradient_matches_cpu_reference() {
    gradient_at(128, 64);
}

/// A gradient (not a flat colour) so a row-pitch mistake would shift pixels and be caught.
#[test]
fn odd_size_gradient_has_no_row_shear() {
    gradient_at(1281, 721);
}
