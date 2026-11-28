//! `p3r-golden fit-pose`: fits camera and clip time to a footage frame by silhouette overlap.
use crate::camera::Camera;
use crate::fit::{fit, to_vec, FitParams, FitResult, FitSteps, PARAM_NAMES};
use crate::image::{Region, Rgb8Image};
use crate::raster::{blur, otsu_threshold, rasterize, soft_iou, Mask};
use crate::scene::Scene;
use glam::Vec3;
use p3r_data::{Clip, Pack, SkinnedMesh};
use serde_json::json;

pub struct Args {
    pub pack: String,
    pub footage: String,
    pub region: Region,
    pub clip: String,
    pub meshes: Vec<String>,
    pub looped: bool,
    pub time_range: (f32, f32),
    /// Extra start from the asset table: camera position, character position, character yaw (degrees).
    /// The table's units are not established; they are used as metres.
    pub prior: Option<(Vec3, Vec3, f32)>,
    /// Use this luma threshold instead of Otsu (the value used is always reported).
    pub min_luma: Option<u8>,
    pub exclude_bone_prefixes: Vec<String>,
}

/// Radii of the blur schedule: wide basins first, the plain mask last.
pub const BLUR_RADII: [u32; 4] = [10, 4, 1, 0];

/// Coarse-to-fine fit shared by the CLI and its tests. The rendered silhouette is cropped to `region`
/// (in the target's pixel units), because the target mask is empty outside it. The returned score is the
/// plain IoU of the last stage (radius 0), at the target's resolution.
pub fn staged_fit(scene: &Scene, target: &Mask, region: Region, start: FitParams, base: &FitSteps) -> FitResult {
    let (w, h) = (target.width, target.height);
    let mut cur = start;
    let mut evals = 0u32;
    let mut score = 0.0;
    for radius in BLUR_RADII {
        let tf = blur(target, radius);
        let obj = |p: &FitParams| {
            let m = rasterize(&scene.project_triangles(p, w, h), w, h).restrict(region);
            soft_iou(&blur(&m, radius), &tf).unwrap()
        };
        let r = fit(&obj, cur, base);
        cur = r.params;
        score = r.score;
        evals += r.evaluations;
    }
    FitResult { params: cur, score, evaluations: evals }
}

pub fn run(a: &Args) -> Result<serde_json::Value, String> {
    let pack = Pack::open(std::path::Path::new(&a.pack)).map_err(|e| e.to_string())?;
    let meshes: Vec<SkinnedMesh> = a
        .meshes
        .iter()
        .map(|id| SkinnedMesh::from_glb(&pack.read(id).map_err(|e| e.to_string())?).map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    let clip = Clip::from_glb(&pack.read(&a.clip).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let img = Rgb8Image::from_png(&std::fs::read(&a.footage).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;

    let threshold = match a.min_luma {
        Some(t) => t,
        None => otsu_threshold(&img, a.region).map_err(|e| e.to_string())?,
    };
    let full = Mask::from_luma_threshold(&img, a.region, threshold).map_err(|e| e.to_string())?;
    let factor = (img.width / 320).max(1);
    let target = full.downsample(factor);
    let (w, h) = (target.width, target.height);
    let region = Region { x: a.region.x / factor, y: a.region.y / factor, w: a.region.w / factor, h: a.region.h / factor };
    let scene = Scene { meshes: meshes.iter().collect(), clip: Some(&clip), looped: a.looped, exclude_bone_prefixes: a.exclude_bone_prefixes.clone() };

    // Starting cameras are guesses used only to start the search: look at the posed (non-prop) bounding box
    // from +Z at one of two distances, with four roll angles and three clip times. Every start is scored alike.
    let (t_lo, t_hi) = a.time_range;
    let times: Vec<f32> = if t_hi > t_lo { (0..3).map(|i| t_lo + (t_hi - t_lo) * i as f32 / 2.0).collect() } else { vec![t_lo] };
    let aspect = w as f32 / h as f32;
    let fov = 30f32;
    let mut starts: Vec<(String, FitParams, f32)> = Vec::new();
    for &t in &times {
        let (lo, hi) = scene.visible_bounds(t).ok_or("no visible vertices")?;
        let (c, ext) = ((lo + hi) * 0.5, hi - lo);
        let fit_dist = (0.5 * ext.y.max(ext.x / aspect) / (fov.to_radians() * 0.5).tan()) * 1.3 + ext.z;
        for (label, dist) in [("fit", fit_dist), ("close", fit_dist * 0.5)] {
            for roll in [0.0f32, 90.0, 180.0, 270.0] {
                let cam = Camera { position: c + Vec3::new(0.0, 0.0, dist), yaw_deg: 0.0, pitch_deg: 0.0, roll_deg: roll, fov_y_deg: fov };
                starts.push((format!("bbox-{label} t={t:.2} roll={roll}"), FitParams { camera: cam, clip_time: t, chara_pos: Vec3::ZERO, chara_yaw_deg: 0.0 }, dist));
            }
        }
        if let Some((cam_pos, chara_pos, yaw)) = a.prior {
            for roll in [0.0f32, 180.0] {
                let cam = Camera { position: cam_pos, yaw_deg: 0.0, pitch_deg: 0.0, roll_deg: roll, fov_y_deg: fov };
                starts.push((format!("asset-prior t={t:.2} roll={roll}"), FitParams { camera: cam, clip_time: t, chara_pos, chara_yaw_deg: yaw }, cam_pos.length().max(1.0)));
            }
        }
    }

    let time_bounds = (t_hi > t_lo).then_some((t_lo, t_hi));
    let results: Vec<(String, FitParams, FitParams, f64, u32, FitSteps)> = std::thread::scope(|s| {
        let handles: Vec<_> = starts
            .into_iter()
            .map(|(name, start, d)| {
                let (scene, target) = (&scene, &target);
                s.spawn(move || {
                    let free_chara = start.chara_pos != Vec3::ZERO;
                    let steps = FitSteps {
                        camera_pos: d * 0.03,
                        angle_deg: 2.0,
                        fov_deg: 3.0,
                        time: if t_hi > t_lo { (t_hi - t_lo) / 10.0 } else { 0.0 },
                        chara_pos: if free_chara { d * 0.03 } else { 0.0 },
                        chara_yaw_deg: if free_chara { 2.0 } else { 0.0 },
                        floor: 0.01,
                        max_evaluations: 1500,
                        time_bounds,
                    };
                    let r = staged_fit(scene, target, region, start, &steps);
                    (name, start, r.params, r.score, r.evaluations, steps)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("fit thread")).collect()
    });
    let best = results.iter().max_by(|a, b| a.3.partial_cmp(&b.3).unwrap()).ok_or("no starts")?;
    let table = |start: &FitParams, end: &FitParams, st: &FitSteps| -> serde_json::Value {
        let (s0, s1) = (to_vec(start), to_vec(end));
        let steps = [st.camera_pos, st.camera_pos, st.camera_pos, st.angle_deg, st.angle_deg, st.angle_deg, st.fov_deg, st.time, st.chara_pos, st.chara_pos, st.chara_pos, st.chara_yaw_deg];
        (0..12)
            .map(|i| json!({ "name": PARAM_NAMES[i], "start": s0[i], "initialStep": steps[i], "stepFloorFraction": st.floor, "final": s1[i], "fixed": steps[i] == 0.0 }))
            .collect()
    };
    Ok(json!({
        "footage": a.footage,
        "region": [a.region.x, a.region.y, a.region.w, a.region.h],
        "lumaThreshold": threshold,
        "thresholdSource": if a.min_luma.is_some() { "given" } else { "otsu" },
        "footageMaskPixels": target.count(),
        "evalResolution": [w, h],
        "scoreIsPlainIouAtEvalResolution": best.3,
        "bestStart": best.0,
        "bestParams": table(&best.1, &best.2, &best.5),
        "timeBounds": time_bounds,
        "excludedBonePrefixes": a.exclude_bone_prefixes,
        "guesses": [
            "start field of view 30 degrees",
            "start distance is 1.3 x (bbox fit) or half of it; the factors are guesses",
            "start roll in {0, 90, 180, 270} degrees",
            "asset-prior start (if given) uses the table values as metres; the table's units are not established",
            "camera convention (right-handed, Y up, looking down -Z, YXZ euler) is ours, not the game's",
        ],
        "starts": results.iter().map(|r| json!({ "start": r.0, "iou": r.3, "evaluations": r.4 })).collect::<Vec<_>>(),
    }))
}
