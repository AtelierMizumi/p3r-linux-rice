use p3r_data::{Pack, Texture};
use p3r_render::{
    BackdropParams, BackdropPass, BackdropTextures, Blend, Policy, RenderError, Renderer,
    StencilMode, UiItem, UiVertex, BACKDROP_FINAL_UI_ID,
};
use std::path::PathBuf;
use std::sync::Arc;

fn setup() -> Option<(Pack, Renderer)> {
    let dir = PathBuf::from(std::env::var("HOME").unwrap()).join(".local/share/p3r-desktop/pack-dev");
    let pack = match Pack::open(&dir) {
        Ok(p) => p,
        Err(e) => {
            assert!(std::env::var("P3R_REQUIRE_ASSETS").as_deref() != Ok("1"), "pack missing: {e}");
            return None;
        }
    };
    match Renderer::new(Policy::intel_igpu()) {
        Ok(r) => Some((pack, r)),
        Err(e @ (RenderError::NoLoader(_) | RenderError::Select(_))) => {
            assert!(std::env::var("P3R_REQUIRE_GPU").as_deref() != Ok("1"), "no gpu: {e}");
            None
        }
        Err(e) => panic!("unexpected renderer error: {e}"),
    }
}

fn load_tex(pack: &Pack, stem: &str) -> Texture {
    let png = pack.read(&format!("{stem}.png")).unwrap();
    let meta = pack.read(&format!("{stem}.tex.json")).unwrap();
    Texture::from_png_and_meta(&png, &meta).unwrap()
}

#[test]
fn backdrop_pass_transforms_neutral_snapshot_to_p3r_cobalt_and_animates() {
    let Some((pack, r)) = setup() else { return };
    let color_curve = load_tex(&pack, "Xrd777/UI/Camp/Material/CA_UI_CampColorCurve");
    let wave_warp_0 = load_tex(&pack, "Xrd777/UI/Facility/DAY_WAVE/Texture/Wave/T_UI_Field_Day_Wave_Warp_00");
    let wave_warp_1 = load_tex(&pack, "Xrd777/UI/Facility/DAY_WAVE/Texture/Wave/T_UI_Field_Day_Wave_Warp_01");
    let caustics = load_tex(&pack, "Xrd777/UI/Camp/Root/Texture/T_UI_Camp_Caustics_00");
    let hologram_mask = load_tex(&pack, "Xrd777/UI/Camp/Material/Textures/Hologram/T_UI_HologramMask_A_00_Alp");

    let mut pass = BackdropPass::new(
        &r,
        BackdropTextures {
            color_curve: &color_curve,
            wave_warp_0: &wave_warp_0,
            wave_warp_1: &wave_warp_1,
            caustics: &caustics,
            hologram_mask: &hologram_mask,
        },
    )
    .unwrap();

    // Neutral grey + bright stripe desktop snapshot.
    let (w, h) = (160u32, 90u32);
    let mut rgba8 = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let v = if (x / 16 + y / 16) % 2 == 0 { 110u8 } else { 200u8 };
            rgba8.extend_from_slice(&[v, v, v, 255]);
        }
    }
    let snap = Texture { width: w, height: h, srgb: false, rgba8 };
    let params = BackdropParams::default();

    let draw_at = |pass: &mut BackdropPass<'_>, t: f32| {
        let id = pass.render(Some(101), &snap, (w, h), t, &params).unwrap();
        assert_eq!(id, BACKDROP_FINAL_UI_ID);
        let dummy = Arc::new(Texture { width: w, height: h, srgb: false, rgba8: vec![] });
        let v = |px: f32, py: f32, u: f32, v_uv: f32| UiVertex { pos: [px, py], uv: [u, v_uv], rgba: [255; 4] };
        let item = UiItem {
            vertices: vec![v(0.0, 0.0, 0.0, 0.0), v(w as f32, 0.0, 1.0, 0.0), v(w as f32, h as f32, 1.0, 1.0), v(0.0, h as f32, 0.0, 1.0)],
            indices: vec![0, 1, 2, 0, 2, 3],
            texture: dummy,
            texture_id: Some(id),
            blend: Blend::Alpha,
            stencil: StencilMode::None,
        };
        r.draw_ui(w, h, [0.0, 0.0, 0.0, 1.0], &[item]).unwrap()
    };

    let img0 = draw_at(&mut pass, 0.0);
    let img1 = draw_at(&mut pass, 2.5);

    assert!(img0.rgba.iter().all(|c| c.is_finite()));
    let mut r_sum = 0.0f64;
    let mut g_sum = 0.0f64;
    let mut b_sum = 0.0f64;
    let mut diff_sum = 0.0f64;
    for (p0, p1) in img0.rgba.chunks_exact(4).zip(img1.rgba.chunks_exact(4)) {
        r_sum += p0[0] as f64;
        g_sum += p0[1] as f64;
        b_sum += p0[2] as f64;
        diff_sum += (p0[0] - p1[0]).abs() as f64 + (p0[1] - p1[1]).abs() as f64 + (p0[2] - p1[2]).abs() as f64;
    }
    let n = (w * h) as f64;
    let (mr, mg, mb) = (r_sum / n, g_sum / n, b_sum / n);
    assert!(mb > mr + 0.15 && mb > mg + 0.08, "expected cobalt blue dominance, got R={mr:.3} G={mg:.3} B={mb:.3}");
    assert!(diff_sum / n > 0.002, "expected animated caustics/wave change over 2.5s, got diff={}", diff_sum / n);
}
