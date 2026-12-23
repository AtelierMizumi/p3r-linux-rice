//! Time of one Makoto and one water frame at the size of the screen, for each supersampling factor. The least of many
//! runs, taken in turn, so a busy machine does not decide the result. Usage: bench_hero [WIDTH HEIGHT]
use p3r_data::{CampCameraTable, Clip, Pack, Texture};
use p3r_render::{BackdropParams, BackdropPass, BackdropTextures, HeroAssets, HeroBlitParams, HeroCamera, HeroPass, Policy, Renderer};
use std::time::Instant;

fn main() {
    let a: Vec<u32> = std::env::args().skip(1).filter_map(|v| v.parse().ok()).collect();
    let size = if a.len() == 2 { (a[0], a[1]) } else { (1920, 1080) };
    let pack = Pack::open(&std::path::PathBuf::from(std::env::var("HOME").unwrap()).join(".local/share/p3r-desktop/pack-dev")).unwrap();
    let r = Renderer::new(Policy::intel_igpu()).unwrap();
    let assets = HeroAssets::load(&pack).unwrap();
    let cams = CampCameraTable::from_json(&pack.read("Xrd777/UI/Camp/Param/DT_CampCameraTable.json").unwrap()).unwrap();
    let clip = Clip::from_glb(&pack.read("Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0004_BASE_CampSkillLoop.glb").unwrap()).unwrap();
    let cam = HeroCamera::from_camp_row(cams.row("Skill").unwrap(), "Skill");
    let grey = Texture { width: 256, height: 256, srgb: false, rgba8: vec![128; 256 * 256 * 4] };
    let mut water = BackdropPass::new(&r, BackdropTextures { wave_warp_0: &grey, wave_warp_1: &grey, caustics: &grey, water_light: &grey }).unwrap();
    let mut best_water = f32::MAX;
    let mut best = [f32::MAX; 3];
    // One factor at a time: every pass registers its picture under the same name.
    for (k, f) in [1.0, 1.5, 2.0].into_iter().enumerate() {
        let mut p = HeroPass::new(&r, &assets).unwrap();
        p.set_supersample(f);
        for i in 0..60 {
            let t = Instant::now();
            water.render(Some(1), &grey, size, i as f32 * 0.02, &BackdropParams::default()).unwrap();
            if i > 0 {
                best_water = best_water.min(t.elapsed().as_secs_f32() * 1e3);
            }
            let view = water.final_view().map(|v| v.0);
            let t = Instant::now();
            p.render(&assets, Some(&clip), i as f32 * 0.02, &cam, None, view, &HeroBlitParams::default(), size).unwrap();
            best[k] = best[k].min(t.elapsed().as_secs_f32() * 1e3);
        }
    }
    println!("{size:?}: water {best_water:.2} ms, Makoto 1x {:.2}, 1.5x {:.2}, 2x {:.2} ms", best[0], best[1], best[2]);
}
