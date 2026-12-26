use p3r_data::Texture;
use p3r_render::{Blend, Policy, RenderError, Renderer, UiItem, UiVertex};
use std::sync::Arc;

fn renderer_or_skip() -> Option<Renderer> {
    match Renderer::new(Policy::intel_igpu()) {
        Ok(r) => Some(r),
        Err(e @ (RenderError::NoLoader(_) | RenderError::Select(_))) => {
            assert!(std::env::var("P3R_REQUIRE_GPU").as_deref() != Ok("1"), "P3R_REQUIRE_GPU=1 but no GPU: {e}");
            eprintln!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("unexpected renderer error: {e}"),
    }
}

fn v(x: f32, y: f32, u: f32, w: f32, rgba: [u8; 4]) -> UiVertex {
    UiVertex { pos: [x, y], uv: [u, w], rgba }
}
fn quad(x0: f32, y0: f32, x1: f32, y1: f32, rgba: [u8; 4]) -> (Vec<UiVertex>, Vec<u32>) {
    (vec![v(x0, y0, 0.0, 0.0, rgba), v(x1, y0, 1.0, 0.0, rgba), v(x1, y1, 1.0, 1.0, rgba), v(x0, y1, 0.0, 1.0, rgba)], vec![0, 1, 2, 0, 2, 3])
}
fn white() -> Arc<Texture> {
    Arc::new(Texture { width: 1, height: 1, srgb: false, rgba8: vec![255; 4] })
}
fn item(vertices: Vec<UiVertex>, indices: Vec<u32>, texture: Arc<Texture>, blend: Blend) -> UiItem {
    UiItem { vertices, indices, texture, texture_id: None, blend, stencil: p3r_render::StencilMode::None }
}
fn px(img: &p3r_render::RenderedImage, x: u32, y: u32) -> [f32; 4] {
    let i = ((y * img.width + x) * 4) as usize;
    [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2], img.rgba[i + 3]]
}
fn near(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1.0 / 255.0)
}

#[test]
fn a_filled_rectangle_covers_exactly_its_pixels() {
    let Some(r) = renderer_or_skip() else { return };
    let (verts, idx) = quad(10.0, 10.0, 50.0, 40.0, [255, 0, 0, 255]);
    let img = r.draw_ui(100, 80, [0.0, 0.0, 0.0, 0.0], &[item(verts, idx, white(), Blend::Alpha)]).unwrap();
    let red = [1.0, 0.0, 0.0, 1.0];
    let covered = (0..80).flat_map(|y| (0..100).map(move |x| (x, y))).filter(|&(x, y)| near(px(&img, x, y), red)).count();
    assert_eq!(covered, 40 * 30);
    assert!(near(px(&img, 30, 20), red) && near(px(&img, 5, 5), [0.0; 4]) && near(px(&img, 60, 50), [0.0; 4]));
    assert!(near(px(&img, 10, 10), red) && near(px(&img, 49, 39), red) && near(px(&img, 50, 40), [0.0; 4]));
}

#[test]
fn a_textured_quad_at_one_to_one_reproduces_the_texture() {
    let Some(r) = renderer_or_skip() else { return };
    let texels: Vec<[u8; 4]> = (0..16).map(|i| [(i * 16) as u8, (255 - i * 16) as u8, (i * 7) as u8, 255]).collect();
    let tex = Arc::new(Texture { width: 4, height: 4, srgb: false, rgba8: texels.iter().flatten().copied().collect() });
    let (verts, idx) = quad(0.0, 0.0, 4.0, 4.0, [255; 4]);
    let img = r.draw_ui(4, 4, [0.0; 4], &[item(verts, idx, tex, Blend::Alpha)]).unwrap();
    for y in 0..4u32 {
        for x in 0..4u32 {
            let t = texels[(y * 4 + x) as usize];
            assert!(near(px(&img, x, y), [t[0] as f32 / 255.0, t[1] as f32 / 255.0, t[2] as f32 / 255.0, 1.0]), "({x},{y})");
        }
    }
}

#[test]
fn the_three_blend_modes_give_three_different_results() {
    let Some(r) = renderer_or_skip() else { return };
    let draw = |blend| {
        let (verts, idx) = quad(0.0, 0.0, 4.0, 4.0, [255, 255, 255, 128]);
        r.draw_ui(4, 4, [0.0, 0.0, 1.0, 1.0], &[item(verts, idx, white(), blend)]).unwrap()
    };
    let a = 128.0 / 255.0;
    let (alpha, pre, add) = (px(&draw(Blend::Alpha), 2, 2), px(&draw(Blend::Premultiplied), 2, 2), px(&draw(Blend::Additive), 2, 2));
    // Source (1, 1, 1, a) over a blue clear (0, 0, 1, 1), red and blue channels:
    //   alpha: src*a + dst*(1-a) = (a, 1); premultiplied: src + dst*(1-a) = (1, 2-a); additive: src*a + dst = (a, 1+a).
    let close = |x: f32, y: f32| (x - y).abs() < 3e-3;
    assert!(close(alpha[0], a) && close(alpha[2], 1.0), "alpha {alpha:?}");
    assert!(close(pre[0], 1.0) && close(pre[2], 2.0 - a), "premultiplied {pre:?}");
    assert!(close(add[0], a) && close(add[2], 1.0 + a), "additive {add:?}");
}

#[test]
fn bad_items_are_rejected_before_any_gpu_work() {
    let Some(r) = renderer_or_skip() else { return };
    let (verts, _) = quad(0.0, 0.0, 4.0, 4.0, [255; 4]);
    for (idx, why) in [(vec![0, 1, 4], "index past the vertices"), (vec![0, 1], "partial triangle")] {
        let e = r.draw_ui(4, 4, [0.0; 4], &[item(verts.clone(), idx, white(), Blend::Alpha)]).unwrap_err();
        assert!(matches!(e, RenderError::ShaderInvalid(_)), "{why}: {e:?}");
    }
    let mut nan = verts.clone();
    nan[0].pos[0] = f32::NAN;
    assert!(r.draw_ui(4, 4, [0.0; 4], &[item(nan, vec![0, 1, 2], white(), Blend::Alpha)]).is_err());
    assert!(r.draw_ui(0, 4, [0.0; 4], &[]).is_err());
}

#[test]
fn cached_texture_ids_do_not_change_the_pixels() {
    let Some(r) = renderer_or_skip() else { return };
    let texels: Vec<u8> = (0..16u32).flat_map(|i| [(i * 16) as u8, 0, 255 - (i * 16) as u8, 255]).collect();
    let tex = Arc::new(Texture { width: 4, height: 4, srgb: false, rgba8: texels });
    let (verts, idx) = quad(0.0, 0.0, 4.0, 4.0, [255; 4]);
    let mk = || UiItem { vertices: verts.clone(), indices: idx.clone(), texture: Arc::clone(&tex), texture_id: Some(7), blend: Blend::Alpha, stencil: p3r_render::StencilMode::None };
    let first = r.draw_ui(4, 4, [0.0; 4], &[mk()]).unwrap();
    let second = r.draw_ui(4, 4, [0.0; 4], &[mk()]).unwrap();
    assert_eq!(first.rgba, second.rgba);
}

#[test]
fn committed_ui_shaders_match_a_fresh_compile_of_their_sources() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("shaders");
    let out = std::env::temp_dir().join(format!("p3r-ui-shader-{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    for name in [
        "ui.vert",
        "ui.frag",
        "fullscreen.vert",
        "backdrop_mono.frag",
        "backdrop_water.frag",
        "chara_toon.vert",
        "chara_toon.frag",
        "chara_outline.vert",
        "chara_outline.frag",
        "chara_blit.frag",
    ] {
        let fresh = out.join(format!("{name}.spv"));
        match std::process::Command::new("glslc").arg("-O").arg(dir.join(name)).arg("-o").arg(&fresh).status() {
            Ok(s) if s.success() => assert_eq!(std::fs::read(&fresh).unwrap(), std::fs::read(dir.join(format!("{name}.spv"))).unwrap(), "{name}.spv is stale: run scripts/build-ui-shaders.sh"),
            Ok(s) => panic!("glslc failed on {name}: {s}"),
            Err(e) => eprintln!("SKIPPED: glslc unavailable: {e}"),
        }
    }
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn a_texture_whose_byte_count_wraps_in_32_bits_is_rejected() {
    let Some(r) = renderer_or_skip() else { return };
    let (verts, idx) = quad(0.0, 0.0, 4.0, 4.0, [255; 4]);
    // 65536 x 16384 x 4 bytes is 2^32: a 32-bit product wraps to 0 and would match an empty buffer.
    let tex = Arc::new(Texture { width: 65536, height: 16384, srgb: false, rgba8: Vec::new() });
    assert!(matches!(r.draw_ui(4, 4, [0.0; 4], &[item(verts, idx, tex, Blend::Alpha)]), Err(RenderError::ShaderInvalid(_))));
}

#[test]
fn diagonal_edge_is_antialiased_with_msaa() {
    let Some(r) = renderer_or_skip() else { return };
    assert!(r.msaa_samples() >= 2, "expected MSAA >= 2x on Intel iGPU, got {}", r.msaa_samples());
    let verts = vec![
        v(4.0, 4.0, 0.0, 0.0, [255, 255, 255, 255]),
        v(60.0, 20.0, 0.0, 0.0, [255, 255, 255, 255]),
        v(18.0, 60.0, 0.0, 0.0, [255, 255, 255, 255]),
    ];
    let img = r.draw_ui(64, 64, [0.0, 0.0, 0.0, 1.0], &[item(verts, vec![0, 1, 2], white(), Blend::Alpha)]).unwrap();
    let partial = img
        .rgba
        .chunks_exact(4)
        .filter(|p| p[0] > 0.05 && p[0] < 0.95)
        .count();
    assert!(partial >= 10, "expected anti-aliased boundary pixels, found only {partial}");
}

#[test]
fn stencil_write_and_test_splits_label_into_two_colours() {
    let Some(r) = renderer_or_skip() else { return };
    // Right-half wedge writes stencil ref=1.
    let (wv, wi) = quad(32.0, 0.0, 64.0, 64.0, [255, 255, 255, 255]);
    let mut wedge = item(wv, wi, white(), Blend::Alpha);
    wedge.stencil = p3r_render::StencilMode::WriteRef(1);

    // Full-canvas label drawn black outside wedge (stencil != 1) and red inside wedge (stencil == 1).
    let (bv, bi) = quad(8.0, 16.0, 56.0, 48.0, [0, 0, 0, 255]);
    let mut outside = item(bv, bi, white(), Blend::Alpha);
    outside.stencil = p3r_render::StencilMode::TestNotEqual(1);

    let (rv, ri) = quad(8.0, 16.0, 56.0, 48.0, [255, 0, 0, 255]);
    let mut inside = item(rv, ri, white(), Blend::Alpha);
    inside.stencil = p3r_render::StencilMode::TestEqual(1);

    let img = r.draw_ui(64, 64, [0.0, 0.0, 1.0, 1.0], &[wedge, outside, inside]).unwrap();
    assert!(near(px(&img, 16, 32), [0.0, 0.0, 0.0, 1.0]), "outside wedge should be black: {:?}", px(&img, 16, 32));
    assert!(near(px(&img, 44, 32), [1.0, 0.0, 0.0, 1.0]), "inside wedge should be red: {:?}", px(&img, 44, 32));
}

#[test]
fn drawing_on_an_opaque_picture_keeps_it_opaque() {
    // A see-through edge in the output lets the desktop shine through as a stray line round Makoto.
    let Some(r) = renderer_or_skip() else { return };
    for blend in [Blend::Alpha, Blend::Premultiplied, Blend::Additive, Blend::Absorb] {
        let (verts, idx) = quad(0.0, 0.0, 4.0, 4.0, [100, 100, 100, 128]);
        let img = r.draw_ui(4, 4, [0.0, 0.0, 1.0, 1.0], &[item(verts, idx, white(), blend)]).unwrap();
        assert!((px(&img, 2, 2)[3] - 1.0).abs() < 1e-3, "alpha {}", px(&img, 2, 2)[3]);
    }
}

#[test]
fn absorb_takes_colour_away_from_what_is_below() {
    let Some(r) = renderer_or_skip() else { return };
    let (verts, idx) = quad(0.0, 0.0, 4.0, 4.0, [255, 0, 51, 255]);
    let img = r.draw_ui(4, 4, [1.0, 1.0, 1.0, 1.0], &[item(verts, idx, white(), Blend::Absorb)]).unwrap();
    assert!(near(px(&img, 2, 2), [0.0, 1.0, 0.8, 1.0]), "{:?}", px(&img, 2, 2));
}

#[test]
fn a_flat_quad_takes_only_the_shape_from_its_texture() {
    let Some(r) = renderer_or_skip() else { return };
    // Left texel opaque red, right one empty: as a silhouette it is a green left half.
    let tex = Arc::new(Texture { width: 2, height: 1, srgb: false, rgba8: vec![255, 0, 0, 255, 0, 0, 255, 0] });
    let (mut verts, idx) = quad(0.0, 0.0, 80.0, 40.0, [0, 255, 0, 255]);
    for v in &mut verts {
        v.uv[0] += p3r_render::FLAT_U;
    }
    let img = r.draw_ui(80, 40, [0.0, 0.0, 0.0, 1.0], &[item(verts, idx, tex, Blend::Alpha)]).unwrap();
    assert!(near(px(&img, 5, 20), [0.0, 1.0, 0.0, 1.0]), "{:?}", px(&img, 5, 20));
    assert!(near(px(&img, 75, 20), [0.0, 0.0, 0.0, 1.0]), "{:?}", px(&img, 75, 20));
}

#[test]
fn a_picture_shown_small_leaves_the_rest_of_its_quad_empty() {
    // The glass of the Camp pages lies on a quad as large as the screen, its mask on a small part of it: `u` runs far past 1.
    // That must never be taken for a flat silhouette, which would fill the page with the colour of the glass.
    let Some(r) = renderer_or_skip() else { return };
    let mut rgba8 = vec![0, 0, 0, 255].repeat(16);
    for i in [5, 6, 9, 10] {
        rgba8[i * 4..i * 4 + 3].fill(255);
    }
    let tex = Arc::new(Texture { width: 4, height: 4, srgb: false, rgba8 });
    let (mut verts, idx) = quad(0.0, 0.0, 80.0, 80.0, [255, 0, 255, 255]);
    for v in &mut verts {
        v.uv = [v.uv[0] * 10.0 - 4.0, v.uv[1] * 10.0 - 4.0];
    }
    for blend in [Blend::Additive, Blend::Absorb] {
        let img = r.draw_ui(80, 80, [0.0, 0.5, 0.0, 1.0], &[item(verts.clone(), idx.clone(), Arc::clone(&tex), blend)]).unwrap();
        for x in [2, 20, 50, 60, 78] {
            assert!((px(&img, x, 36)[0]).abs() < 0.01 && (px(&img, x, 36)[1] - 0.5).abs() < 0.01, "{blend:?} at {x}: {:?}", px(&img, x, 36));
        }
    }
    let img = r.draw_ui(80, 80, [0.0, 0.0, 0.0, 1.0], &[item(verts, idx, tex, Blend::Additive)]).unwrap();
    assert!(px(&img, 36, 36)[0] > 0.9, "the picture itself is gone: {:?}", px(&img, 36, 36));
}

#[test]
fn a_flat_quad_moved_to_the_left_stays_flat() {
    // Makoto's shadow is taken from beside his picture, which puts `u` a little below FLAT_U.
    let Some(r) = renderer_or_skip() else { return };
    let tex = Arc::new(Texture { width: 1, height: 1, srgb: false, rgba8: vec![255, 0, 0, 255] });
    let (mut verts, idx) = quad(0.0, 0.0, 80.0, 40.0, [0, 255, 0, 255]);
    for v in &mut verts {
        v.uv[0] += p3r_render::FLAT_U - 0.1;
    }
    let img = r.draw_ui(80, 40, [0.0, 0.0, 0.0, 1.0], &[item(verts, idx, tex, Blend::Alpha)]).unwrap();
    assert!(near(px(&img, 2, 20), [0.0, 1.0, 0.0, 1.0]), "{:?}", px(&img, 2, 20));
}
