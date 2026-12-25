//! Makoto's edges and thin inner lines, measured against a picture drawn far larger and averaged in linear light.
use p3r_data::{CampCameraTable, CampCharaLookAdjust, Clip, Pack, Texture};
use p3r_render::{supersample_for, Blend, HeroAssets, HeroBlitParams, HeroCamera, HeroPass, Policy, RenderError, Renderer, StencilMode, UiItem, UiVertex};
use std::sync::Arc;

const SIZE: (u32, u32) = (640, 360);

fn setup() -> Option<(Pack, Renderer)> {
    let dir = std::path::PathBuf::from(std::env::var("HOME").unwrap()).join(".local/share/p3r-desktop/pack-dev");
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

/// Linear light, over mid blue.
fn draw(r: &Renderer, pack: &Pack, assets: &HeroAssets, screen: &str, anim: &str, factor: f32, scale: u32) -> Vec<[f32; 3]> {
    let cams = CampCameraTable::from_json(&pack.read("Xrd777/UI/Camp/Param/DT_CampCameraTable.json").unwrap()).unwrap();
    let looks = CampCharaLookAdjust::from_json(&pack.read("Astrea/UI/Camp/Param/DT_CampCharaLookAdjust.json").unwrap()).unwrap();
    let clip = Clip::from_glb(&pack.read(&format!("Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA{anim}.glb")).unwrap()).unwrap();
    let mut pass = HeroPass::new(r, assets).unwrap();
    pass.set_supersample(factor);
    let (w, h) = (SIZE.0 * scale, SIZE.1 * scale);
    let cam = HeroCamera::from_camp_row(cams.row(screen).unwrap(), screen);
    let id = pass.render(assets, Some(&clip), 0.0, &cam, looks.for_screen(screen), None, &HeroBlitParams::default(), (w, h)).unwrap();
    let v = |x: f32, y: f32| UiVertex { pos: [x * w as f32, y * h as f32], uv: [x, y], rgba: [255; 4] };
    let item = UiItem {
        vertices: vec![v(0.0, 0.0), v(1.0, 0.0), v(1.0, 1.0), v(0.0, 1.0)],
        indices: vec![0, 1, 2, 0, 2, 3],
        texture_id: Some(id),
        texture: Arc::new(Texture { width: w, height: h, srgb: false, rgba8: vec![] }),
        blend: Blend::Alpha,
        stencil: StencilMode::None,
    };
    let img = r.draw_ui(w, h, [0.0, 0.2, 0.6, 1.0], &[item]).unwrap();
    img.rgba.chunks_exact(4).map(|p| [0, 1, 2].map(|c| p[c].clamp(0.0, 1.0).powf(2.2))).collect()
}

fn averaged(big: &[[f32; 3]], scale: usize) -> Vec<[f32; 3]> {
    let (w, h) = (SIZE.0 as usize, SIZE.1 as usize);
    (0..w * h)
        .map(|i| {
            let (x, y) = (i % w * scale, i / w * scale);
            let mut s = [0f32; 3];
            for k in 0..scale * scale {
                let p = big[(y + k / scale) * w * scale + x + k % scale];
                (0..3).for_each(|c| s[c] += p[c] / (scale * scale) as f32);
            }
            s
        })
        .collect()
}

fn error(a: &[[f32; 3]], b: &[[f32; 3]]) -> f32 {
    let s: f32 = a.iter().zip(b).map(|(a, b)| (0..3).map(|c| (a[c].powf(1.0 / 2.2) - b[c].powf(1.0 / 2.2)).powi(2)).sum::<f32>()).sum();
    (s / a.len() as f32).sqrt()
}

#[test]
fn drawing_larger_lowers_the_error_of_edges_and_thin_lines() {
    let Some((pack, r)) = setup() else { return };
    let assets = HeroAssets::load(&pack).unwrap();
    for (screen, anim) in [("Skill", "0004_BASE_CampSkillLoop"), ("Equip", "0008_BASE_CampequipLoop")] {
        let truth = averaged(&draw(&r, &pack, &assets, screen, anim, 2.0, 4), 4);
        let plain = error(&draw(&r, &pack, &assets, screen, anim, 1.0, 1), &truth);
        let fine = error(&draw(&r, &pack, &assets, screen, anim, 2.0, 1), &truth);
        let mid = error(&draw(&r, &pack, &assets, screen, anim, 1.5, 1), &truth);
        eprintln!("{screen}: 1.5 times {mid:.4}, plain {plain:.4}, twice as large {fine:.4}");
        assert!(fine < plain * 0.55, "{screen}: {fine} against {plain}");
        assert!(mid < plain * 0.65, "{screen}: {mid} against {plain}");
    }
}

#[test]
fn large_screens_need_less_of_it() {
    assert_eq!(supersample_for((1920, 1080)), 1.5);
    assert_eq!(supersample_for((2560, 1440)), 1.0);
    assert_eq!(supersample_for((3840, 2160)), 1.0);
}
