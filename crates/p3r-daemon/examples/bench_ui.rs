//! Microbenchmark measuring CPU/frame time of 120 offscreen Skill frames with scrolling marquee text.
//! Usage: cargo run --release --example bench_ui -p p3r-daemon -- [FRAMES=120]
use p3r_actions::desktop::App;
use p3r_data::{CampParamSkill, Pack, Plg, Spr, Texture, Uim};
use p3r_daemon::screens::{
    backdrop_item_cached, build_skill_items, fit_viewport, load_sheet, placeholder_crosshair, snapshot_texture,
};
use p3r_daemon::snapshot::SnapshotImage;
use p3r_render::text::FontSet;
use p3r_render::{Policy, Renderer};
use p3r_ui::{categories_from, SkillData, SkillEvent, SkillState};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

const CAMP: &str = "Xrd777/UI/Camp";

fn default_pack() -> PathBuf {
    if let Some(p) = std::env::var_os("P3R_PACK") {
        return PathBuf::from(p);
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join(".local/share/p3r-desktop/pack-dev")
}

fn main() -> Result<(), String> {
    let frames: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(120);
    let pack = Pack::open(&default_pack()).map_err(|e| e.to_string())?;
    let read = |id: &str| pack.read(id).map_err(|e| format!("{id}: {e}"));
    let param = CampParamSkill::from_json(&read(&format!("{CAMP}/Param/DT_CampParamSkill.json"))?)
        .map_err(|e| e.to_string())?;
    let gun_loop = Uim::from_json(&read(&format!("{CAMP}/Skill/Uim/UIM_UI_Camp_Skill_Gun_Loop.json"))?)
        .map_err(|e| e.to_string())?;
    let spr = Spr::from_json(&read(&format!("{CAMP}/Root/Texture/SPR_UI_Camp.json"))?).map_err(|e| e.to_string())?;
    let sheet = load_sheet(&pack, &spr).map_err(|e| e.to_string())?;
    let icons = p3r_daemon::icon_sheet::IconSheet::default();
    let plg = Plg::from_json(&read(&format!("{CAMP}/Root/Plg/PLG_UI_Camp.json"))?).map_err(|e| e.to_string())?;
    let skill_data = SkillData {
        crosshair: placeholder_crosshair(&param),
        param,
        gun_loop,
    };
    let font_bytes: Result<Vec<Vec<u8>>, String> =
        ["Amrys-Medium", "FOT-SkipPro-E", "Font_FOT-SkipStd-E"]
            .iter()
            .map(|n| read(&format!("Xrd777/Font/{n}.otf")))
            .collect();
    let mut fonts = FontSet::load(font_bytes?).map_err(|e| e.to_string())?;

    let apps: Vec<App> = (0..12)
        .map(|i| App {
            id: format!("app{i}.desktop"),
            name: if i == 0 {
                "Beta Tiếng Việt 日本語 with a very long application name that scrolls continuously in marquee".into()
            } else {
                format!("Application Entry Number {i:02} With Moderately Long Label")
            },
            comment: None,
            icon: None,
            categories: vec!["Utility".into()],
            exec: "/bin/true".into(),
            try_exec: None,
            terminal: false,
            path: None,
            desktop_file: "/x".into(),
        })
        .collect();
    let mut st = SkillState::new(categories_from(&apps, &[]), 8);
    st.apply(SkillEvent::NextCategory, 0.0);

    let (w, h) = (1920u32, 1080u32);
    let vp = fit_viewport((w, h));
    let snap = snapshot_texture(SnapshotImage {
        width: w,
        height: h,
        rgba: vec![32u8; (w * h * 4) as usize],
    });
    let white = Arc::new(Texture {
        width: 1,
        height: 1,
        srgb: false,
        rgba8: vec![255; 4],
    });
    let renderer = Renderer::new(Policy::intel_igpu()).map_err(|e| e.to_string())?;
    let mut atlas_id: Option<u64> = None;

    // Warm-up 2 frames so font shaping and GPU cache settle.
    for i in 0..2 {
        let clock = i as f32 / 60.0;
        let mut items = vec![backdrop_item_cached(&snap, Some(100), (w, h))];
        let l = build_skill_items(&st, &skill_data, &plg, &sheet, &icons, clock, 0.0, None, &white, vp).map_err(|e| e.to_string())?;
        items.extend(l.under);
        items.extend(l.over);
        let specs = l.specs;
        let (text_item, _) = fonts.build(&specs).map_err(|e| e.to_string())?;
        items.extend(text_item);
        if let Some(old) = atlas_id.replace(fonts.atlas_texture_id()) {
            if old != fonts.atlas_texture_id() {
                renderer.forget_ui_texture(old);
            }
        }
        let _ = renderer
            .draw_ui(w, h, [0.0, 0.0, 0.0, 1.0], &items)
            .map_err(|e| e.to_string())?;
    }

    let mut samples_ms = Vec::with_capacity(frames);
    let t_total = Instant::now();
    for i in 0..frames {
        let t0 = Instant::now();
        let clock = (i + 2) as f32 / 60.0;
        let mut items = vec![backdrop_item_cached(&snap, Some(100), (w, h))];
        let l = build_skill_items(&st, &skill_data, &plg, &sheet, &icons, clock, 0.0, None, &white, vp).map_err(|e| e.to_string())?;
        items.extend(l.under);
        items.extend(l.over);
        let specs = l.specs;
        let (text_item, _) = fonts.build(&specs).map_err(|e| e.to_string())?;
        items.extend(text_item);
        if let Some(old) = atlas_id.replace(fonts.atlas_texture_id()) {
            if old != fonts.atlas_texture_id() {
                renderer.forget_ui_texture(old);
            }
        }
        let _ = renderer
            .draw_ui(w, h, [0.0, 0.0, 0.0, 1.0], &items)
            .map_err(|e| e.to_string())?;
        samples_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    let total_ms = t_total.elapsed().as_secs_f64() * 1000.0;
    samples_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mean = samples_ms.iter().sum::<f64>() / samples_ms.len() as f64;
    let median = samples_ms[samples_ms.len() / 2];
    let p95 = samples_ms[(samples_ms.len() * 95) / 100];
    println!(
        "bench_ui frames={} total_ms={:.2} mean_ms={:.3} median_ms={:.3} p95_ms={:.3}",
        frames, total_ms, mean, median, p95
    );
    Ok(())
}
