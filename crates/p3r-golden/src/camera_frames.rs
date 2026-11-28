//! Camera fit over several frames that share one camera, judged on frames the fit never saw.
use crate::edges::EdgeField;
use crate::makoto::{coverage, downsample2, gradient_image, CamParams, MakotoAssets, MakotoError, RenderOptions};
use crate::{Region, Rgb8Image};
use glam::Vec3;
use p3r_render::{Cull, Renderer};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FovMode {
    /// Horizontal field of view fixed to this many degrees.
    Locked(f32),
    Free,
}

/// Full-size (1280x720) footage frames: (frame number, image).
pub struct FrameSet {
    pub frames: Vec<(u32, Rgb8Image)>,
    pub first_frame: u32,
    pub video_fps: f32,
}

#[derive(Debug, Clone)]
pub struct FramesFit {
    pub best: CamParams,
    pub fov_deg: f32,
    pub t0: f32,
    pub fit_score: f64,
    pub held_out_score: f64,
    pub null_max_held_out: f64,
    pub null_samples: usize,
    pub per_frame: Vec<(u32, Option<f64>)>,
    pub fit_missing: usize,
    pub held_out_per_frame: Vec<(u32, Option<f64>)>,
    pub held_out_missing: usize,
    pub evaluations: usize,
}

/// Clip time of each frame for a given `t0`: `t0 + (frame - first_frame) / video_fps`.
/// Errors if any time leaves `[0, clip_duration]`: a time is never wrapped or clamped silently.
pub fn frame_times(set: &FrameSet, t0: f32, clip_duration: f32) -> Result<Vec<f32>, MakotoError> {
    set.frames
        .iter()
        .map(|(n, _)| {
            let t = t0 + (*n as f32 - set.first_frame as f32) / set.video_fps;
            if (0.0..=clip_duration).contains(&t) {
                Ok(t)
            } else {
                Err(MakotoError::Msg(format!("frame {n} maps to clip time {t:.3}s, outside the clip (0..{clip_duration:.3}s)")))
            }
        })
        .collect()
}

/// Both sets must use the same frame reference and rate, be non-empty, and share no frame number.
pub fn validate_sets(fit: &FrameSet, held_out: &FrameSet) -> Result<(), MakotoError> {
    if fit.frames.is_empty() || held_out.frames.is_empty() {
        return Err(MakotoError::Msg("fit and held-out frame sets must both be non-empty".into()));
    }
    if fit.first_frame != held_out.first_frame || fit.video_fps != held_out.video_fps {
        return Err(MakotoError::Msg("fit and held-out sets must share first_frame and video_fps".into()));
    }
    if let Some((n, _)) = fit.frames.iter().find(|(n, _)| held_out.frames.iter().any(|(m, _)| m == n)) {
        return Err(MakotoError::Msg(format!("frame {n} is in both the fit and the held-out set")));
    }
    Ok(())
}

/// Mean of the per-frame scores with a frame that has no result floored at -1.0 (worst), and the number of
/// such frames. The floor keeps a camera that hides the character in some frames from winning; the count
/// keeps one missing frame from being mistaken for a poor fit.
pub fn summarise(per: &[(u32, Option<f64>)]) -> (f64, usize) {
    let missing = per.iter().filter(|(_, v)| v.is_none()).count();
    let sum: f64 = per.iter().map(|(_, v)| v.unwrap_or(-1.0)).sum();
    (sum / per.len().max(1) as f64, missing)
}

/// Coordinate descent maximising `obj` over the first `n_par` entries. Each round tries every parameter
/// one step each way and keeps the first improvement; steps halve only after a round that improved
/// nothing, so a far optimum is reachable. Stops after `max_rounds` rounds or six halvings.
/// `clamp(i, v)` bounds parameter `i`.
pub fn coordinate_descent<E>(obj: &mut dyn FnMut(&[f32; 8]) -> Result<f64, E>, start: [f32; 8], mut steps: [f32; 8], n_par: usize, max_rounds: usize, clamp: &dyn Fn(usize, f32) -> f32) -> Result<([f32; 8], f64), E> {
    let mut p = start;
    let mut s = obj(&p)?;
    let mut halvings = 0;
    for _ in 0..max_rounds {
        let mut improved = false;
        for i in 0..n_par {
            for dir in [1.0f32, -1.0] {
                let mut q = p;
                q[i] = clamp(i, p[i] + dir * steps[i]);
                if q[i] == p[i] {
                    continue;
                }
                let sq = obj(&q)?;
                if sq > s {
                    p = q;
                    s = sq;
                    improved = true;
                    break;
                }
            }
        }
        if !improved {
            halvings += 1;
            if halvings > 6 {
                break;
            }
            steps.iter_mut().for_each(|x| *x *= 0.5);
        }
    }
    Ok((p, s))
}

/// Position tolerance and angle tolerance for two fits to count as the same camera. Chosen constants.
pub const AGREE_DISTANCE_FRACTION: f64 = 0.05;
pub const AGREE_ANGLE_DEG: f64 = 2.0;

/// Applies the pre-set criterion to three `fit-camera-frames` reports (all frames, first half, second
/// half): each run's held-out score must beat its best null with no held-out frame missing, and the
/// first-half and second-half cameras must agree. `Ok` is the record to write under `data/measured/`;
/// `Err` lists every failed condition (nothing is to be written then).
pub fn camera_criterion(all: &serde_json::Value, first: &serde_json::Value, second: &serde_json::Value) -> Result<serde_json::Value, Vec<String>> {
    let mut why = Vec::new();
    for (name, r) in [("all", all), ("first", first), ("second", second)] {
        let (held, null, missing) = (r["heldOutScore"].as_f64(), r["nullMaxHeldOut"].as_f64(), r["heldOutMissing"].as_u64());
        match (held, null, missing) {
            (Some(h), Some(n), Some(m)) => {
                if m > 0 {
                    why.push(format!("{name}: {m} held-out frame(s) have no result"));
                }
                if h <= n {
                    why.push(format!("{name}: held-out {h:.4} does not beat the best null {n:.4}"));
                }
            }
            _ => why.push(format!("{name}: report lacks heldOutScore, nullMaxHeldOut or heldOutMissing")),
        }
    }
    let dist = |r: &serde_json::Value| -> Option<f64> {
        let c = &r["camera"];
        let o = r["centreCm"].as_array()?;
        let d = |k: &str, i: usize| Some(c[k].as_f64()? - o.get(i)?.as_f64()?);
        Some((d("x", 0)?.powi(2) + d("y", 1)?.powi(2) + d("z", 2)?.powi(2)).sqrt())
    };
    match (dist(first), dist(second)) {
        (Some(a), Some(b)) => {
            if (a - b).abs() > AGREE_DISTANCE_FRACTION * a.max(b) {
                why.push(format!("halves disagree in distance: {a:.0} against {b:.0} cm (tolerance {:.0} %)", AGREE_DISTANCE_FRACTION * 100.0));
            }
        }
        _ => why.push("halves: camera or centreCm missing".into()),
    }
    for k in ["yaw", "pitch", "roll"] {
        match (first["camera"][k].as_f64(), second["camera"][k].as_f64()) {
            (Some(a), Some(b)) => {
                let d = (a - b).abs() % 360.0;
                let d = d.min(360.0 - d);
                if d > AGREE_ANGLE_DEG {
                    why.push(format!("halves disagree in {k}: {a:.1} against {b:.1} degrees (tolerance {AGREE_ANGLE_DEG})"));
                }
            }
            _ => why.push(format!("halves: {k} missing")),
        }
    }
    if why.is_empty() {
        Ok(serde_json::json!({"label": "measured from footage by chamfer edge score (fit-camera-frames)", "all": all, "first": first, "second": second}))
    } else {
        Err(why)
    }
}

#[derive(Clone, Copy)]
struct P {
    cam: CamParams,
    t0: f32,
    fov: f32,
}

struct Scorer<'a> {
    assets: &'a MakotoAssets,
    r: &'a Renderer,
    evals: usize,
}

impl Scorer<'_> {
    /// Mean chamfer score (`edges::edge_chamfer`) over the frames of `set` (their gradient images already at 640x360), plus the
    /// per-frame values. A frame the render does not reach in the region counts as -1.0 (worst), and a
    /// `t0` that sends any frame outside the clip is rejected with -1.0 as well.
    fn score(&mut self, p: &P, set: &FrameSet, fields: &[Option<EdgeField>]) -> Result<(f64, Vec<(u32, Option<f64>)>), MakotoError> {
        self.evals += 1;
        let Ok(times) = frame_times(set, p.t0, self.assets.clip.duration) else {
            return Ok((-1.0, set.frames.iter().map(|(n, _)| (*n, None)).collect()));
        };
        let opts = RenderOptions { srgb_view: true, cull: Cull::None };
        let mut per = Vec::with_capacity(times.len());
        for (((n, _), t), field) in set.frames.iter().zip(times).zip(fields) {
            let (img, _) = self.assets.render_with_fov(self.r, t, &p.cam.camera(), 640, 360, opts, p.fov)?;
            per.push((*n, field.as_ref().and_then(|f| f.score(&coverage(&img)))));
        }
        Ok((summarise(&per).0, per))
    }
}

/// Per-frame distance-to-edge fields (640x360, `region` at that scale); `None` for a frame whose region has no edge.
fn edge_fields(set: &FrameSet, region: Region) -> Result<Vec<Option<EdgeField>>, MakotoError> {
    set.frames
        .iter()
        .map(|(n, f)| {
            if (f.width, f.height) != (1280, 720) {
                return Err(MakotoError::Msg(format!("frame {n} must be 1280x720, got {}x{}", f.width, f.height)));
            }
            Ok(EdgeField::new(&gradient_image(&downsample2(f)), region))
        })
        .collect()
}

/// Runs `work(scorer, i)` for `i in 0..n` on `threads` workers (each with its own `Renderer`; with one
/// thread the given renderer is used) and returns the results in index order with the number of
/// evaluations spent. Results do not depend on `threads`: every task is independent and deterministic.
fn run_parallel<T: Send>(threads: usize, n: usize, assets: &MakotoAssets, r0: &Renderer, work: &(dyn Fn(&mut Scorer, usize) -> Result<T, MakotoError> + Sync)) -> Result<(Vec<T>, usize), MakotoError> {
    if threads <= 1 || n <= 1 {
        let mut sc = Scorer { assets, r: r0, evals: 0 };
        let out = (0..n).map(|i| work(&mut sc, i)).collect::<Result<Vec<T>, _>>()?;
        return Ok((out, sc.evals));
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let slots: std::sync::Mutex<Vec<Option<T>>> = std::sync::Mutex::new((0..n).map(|_| None).collect());
    let evals = std::sync::atomic::AtomicUsize::new(0);
    let first_err: std::sync::Mutex<Option<MakotoError>> = std::sync::Mutex::new(None);
    std::thread::scope(|scope| {
        for _ in 0..threads.min(n) {
            scope.spawn(|| {
                let rend = match Renderer::new(p3r_render::Policy::intel_igpu()) {
                    Ok(r) => r,
                    Err(e) => {
                        first_err.lock().unwrap().get_or_insert(MakotoError::Msg(e.to_string()));
                        return;
                    }
                };
                let mut sc = Scorer { assets, r: &rend, evals: 0 };
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    if i >= n || first_err.lock().unwrap().is_some() {
                        break;
                    }
                    match work(&mut sc, i) {
                        Ok(v) => slots.lock().unwrap()[i] = Some(v),
                        Err(e) => {
                            first_err.lock().unwrap().get_or_insert(e);
                            break;
                        }
                    }
                }
                evals.fetch_add(sc.evals, std::sync::atomic::Ordering::SeqCst);
            });
        }
    });
    if let Some(e) = first_err.into_inner().unwrap() {
        return Err(e);
    }
    let out = slots.into_inner().unwrap().into_iter().map(|v| v.expect("every index ran")).collect();
    Ok((out, evals.into_inner()))
}

/// Fits one camera (six parameters), the clip-time offset `t0` and, in `FovMode::Free`, the horizontal
/// field of view to `fit` by chamfer score, then scores it on `held_out` frames against `null_samples`
/// random cameras scored the same way.
#[allow(clippy::too_many_arguments)]
pub fn fit_camera_frames(assets: &MakotoAssets, r: &Renderer, fit: &FrameSet, held_out: &FrameSet, region: Region, fov: FovMode, centre: Vec3, null_samples: usize, threads: usize) -> Result<FramesFit, MakotoError> {
    validate_sets(fit, held_out)?;
    crate::makoto::validate_region("fit", &region, 1280, 720)?;
    if null_samples == 0 {
        return Err(MakotoError::Msg("at least one null camera is required: without it the held-out criterion is vacuous".into()));
    }
    let half = Region { x: region.x / 2, y: region.y / 2, w: region.w / 2, h: region.h / 2 };
    let (fit_g, held_g) = (edge_fields(fit, half)?, edge_fields(held_out, half)?);
    let dur = assets.clip.duration;
    // Range of t0 that keeps every frame of both sets inside the clip.
    let all = fit.frames.iter().chain(held_out.frames.iter()).map(|(n, _)| (*n as f32 - fit.first_frame as f32) / fit.video_fps);
    let (lo, hi) = all.fold((f32::MIN, f32::MAX), |(lo, hi), off| (lo.max(-off), hi.min(dur - off)));
    if lo > hi {
        return Err(MakotoError::Msg(format!("the frames span more than the clip ({dur:.3}s): no t0 keeps them all inside")));
    }
    let free = matches!(fov, FovMode::Free);
    let fov0 = match fov {
        FovMode::Locked(f) => f,
        FovMode::Free => assets.capture.fov_deg,
    };
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    let mut rnd = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    let t0_mid = (lo + hi) * 0.5;
    let null_cams: Vec<CamParams> = (0..null_samples)
        .map(|_| CamParams {
            x: centre.x + (rnd() as f32 - 0.5) * 400.0,
            y: centre.y + (rnd() as f32 - 0.5) * 400.0,
            z: centre.z + 150.0 + rnd() as f32 * 700.0,
            yaw: (rnd() as f32 - 0.5) * 60.0,
            pitch: (rnd() as f32 - 0.5) * 60.0,
            roll: rnd() as f32 * 360.0,
        })
        .collect();
    let (null_scores, null_evals) = run_parallel(threads, null_samples, assets, r, &|sc, i| Ok(sc.score(&P { cam: null_cams[i], t0: t0_mid, fov: fov0 }, held_out, &held_g)?.0))?;
    let null_max = null_scores.into_iter().fold(f64::MIN, f64::max);
    let n_par = if free { 8 } else { 7 };
    let to_p = |v: &[f32; 8], fov_fixed: f32| P { cam: CamParams { x: v[0], y: v[1], z: v[2], yaw: v[3], pitch: v[4], roll: v[5] }, t0: v[6], fov: if free { v[7] } else { fov_fixed } };
    // The search stays inside the box the null cameras are drawn from: without it a tiny, far silhouette that
    // happens to sit on some edge outscores the right camera (seen on synthetic frames).
    let clamp = |i: usize, v: f32| match i {
        0 => v.clamp(centre.x - 200.0, centre.x + 200.0),
        1 => v.clamp(centre.y - 200.0, centre.y + 200.0),
        2 => v.clamp(centre.z + 150.0, centre.z + 850.0),
        3 | 4 => v.clamp(-30.0, 30.0),
        6 => v.clamp(lo, hi),
        7 => v.clamp(15.0, 70.0),
        _ => v,
    };
    let seeds: Vec<(f32, f32)> = [90.0f32, 270.0].iter().flat_map(|roll| [300.0f32, 500.0, 800.0].map(|dist| (*roll, dist))).collect();
    let (starts, seed_evals) = run_parallel(threads, seeds.len(), assets, r, &|sc, i| {
        let (roll, dist) = seeds[i];
        let start = [centre.x, centre.y, centre.z + dist, 0.0, 0.0, roll, t0_mid, fov0];
        let steps = [dist * 0.15, dist * 0.15, dist * 0.15, 4.0, 4.0, 8.0, 0.1, 3.0];
        let mut obj = |v: &[f32; 8]| -> Result<f64, MakotoError> { Ok(sc.score(&to_p(v, fov0), fit, &fit_g)?.0) };
        coordinate_descent(&mut obj, start, steps, n_par, 40, &clamp)
    })?;
    let mut best: Option<(P, f64, Vec<(u32, Option<f64>)>)> = None;
    for (v, s) in starts {
        if best.as_ref().is_none_or(|b| s > b.1) {
            best = Some((to_p(&v, fov0), s, Vec::new()));
        }
    }
    let mut sc = Scorer { assets, r, evals: 0 };
    let (bp, bs, _) = best.unwrap();
    let (_, per_frame) = sc.score(&bp, fit, &fit_g)?;
    let (held, held_per) = sc.score(&bp, held_out, &held_g)?;
    let (fit_missing, held_missing) = (summarise(&per_frame).1, summarise(&held_per).1);
    Ok(FramesFit { best: bp.cam, fov_deg: bp.fov, t0: bp.t0, fit_score: bs, held_out_score: held, null_max_held_out: null_max, null_samples, per_frame, fit_missing, held_out_per_frame: held_per, held_out_missing: held_missing, evaluations: sc.evals + null_evals + seed_evals })
}

pub struct CliArgs {
    pub pack: String,
    pub data: String,
    pub clip: String,
    pub meshes: Vec<String>,
    /// Directory of footage frames named `NNNNNN.png`.
    pub frames_dir: String,
    pub first: u32,
    pub last: u32,
    pub step: u32,
    pub held_out_offset: u32,
    /// "all", "first" or "second": which half of the fit frames to use (agreement check).
    pub subset: String,
    pub region: Region,
    pub fov: FovMode,
    pub null_samples: usize,
    pub centre_time: f32,
    pub video_fps: f32,
    /// Worker threads (each with its own renderer); results do not depend on this.
    pub threads: usize,
}

/// Loads the frames, runs `fit_camera_frames` and returns a JSON report.
pub fn run(a: &CliArgs) -> Result<serde_json::Value, MakotoError> {
    let err = |e: &dyn std::fmt::Display| MakotoError::Msg(e.to_string());
    if a.step == 0 || a.last < a.first {
        return Err(MakotoError::Msg("need step >= 1 and last >= first".into()));
    }
    let pack = p3r_data::Pack::open(std::path::Path::new(&a.pack)).map_err(|e| err(&e))?;
    let names: Vec<&str> = a.meshes.iter().map(String::as_str).collect();
    let assets = MakotoAssets::load(&pack, std::path::Path::new(&a.data), &names, &a.clip)?;
    let rend = Renderer::new(p3r_render::Policy::intel_igpu()).map_err(|e| err(&e))?;
    let load = |n: u32| -> Result<(u32, Rgb8Image), MakotoError> {
        let path = format!("{}/{:06}.png", a.frames_dir, n);
        let bytes = std::fs::read(&path).map_err(|e| MakotoError::Msg(format!("{path}: {e}")))?;
        Ok((n, Rgb8Image::from_png(&bytes).map_err(|e| err(&e))?))
    };
    let fit_numbers: Vec<u32> = (a.first..=a.last).step_by(a.step as usize).collect();
    let fit_numbers: Vec<u32> = match a.subset.as_str() {
        "all" => fit_numbers,
        "first" => fit_numbers[..fit_numbers.len() / 2].to_vec(),
        "second" => fit_numbers[fit_numbers.len() / 2..].to_vec(),
        other => return Err(MakotoError::Msg(format!("--subset must be all, first or second, got {other}"))),
    };
    let held_numbers: Vec<u32> = (a.first + a.held_out_offset..=a.last).step_by(a.step as usize).collect();
    let fit = FrameSet { frames: fit_numbers.iter().map(|n| load(*n)).collect::<Result<_, _>>()?, first_frame: a.first, video_fps: a.video_fps };
    let held = FrameSet { frames: held_numbers.iter().map(|n| load(*n)).collect::<Result<_, _>>()?, first_frame: a.first, video_fps: a.video_fps };
    let centre = assets.centre(a.centre_time);
    let f = fit_camera_frames(&assets, &rend, &fit, &held, a.region, a.fov, centre, a.null_samples, a.threads)?;
    Ok(serde_json::json!({
        "fovMode": match a.fov { FovMode::Locked(v) => format!("locked {v}"), FovMode::Free => "free".into() },
        "fitFrames": fit_numbers, "heldOutFrames": held_numbers, "region": [a.region.x, a.region.y, a.region.w, a.region.h],
        "camera": {"x": f.best.x, "y": f.best.y, "z": f.best.z, "yaw": f.best.yaw, "pitch": f.best.pitch, "roll": f.best.roll},
        "horizontalFovDeg": f.fov_deg, "t0": f.t0, "centreCm": [centre.x, centre.y, centre.z],
        "fitScore": f.fit_score, "heldOutScore": f.held_out_score, "nullMaxHeldOut": f.null_max_held_out, "nullSamples": f.null_samples,
        "perFrame": f.per_frame, "fitMissing": f.fit_missing, "heldOutPerFrame": f.held_out_per_frame, "heldOutMissing": f.held_out_missing,
        "evaluations": f.evaluations,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::makoto::to_rgb8;

    fn set(frames: &[u32], first: u32) -> FrameSet {
        FrameSet { frames: frames.iter().map(|n| (*n, Rgb8Image { width: 1, height: 1, data: vec![0; 3] })).collect(), first_frame: first, video_fps: 60.0 }
    }

    #[test]
    fn summarise_counts_missing_frames_and_floors_them() {
        let (mean, missing) = summarise(&[(1, Some(0.9)), (2, None), (3, Some(0.9)), (4, Some(0.9))]);
        assert_eq!(missing, 1);
        assert!((mean - (0.9 * 3.0 - 1.0) / 4.0).abs() < 1e-12, "{mean}");
        assert_eq!(summarise(&[(1, Some(0.5))]), (0.5, 0));
    }

    #[test]
    fn descent_reaches_an_optimum_many_steps_away() {
        // Optimum at 10 with a first step of 1: a schedule that halves the step every round cannot get there.
        let mut obj = |p: &[f32; 8]| -> Result<f64, ()> { Ok(-((p[0] - 10.0) as f64).powi(2)) };
        let (p, s) = coordinate_descent(&mut obj, [0.0; 8], [1.0; 8], 1, 60, &|_, v| v).unwrap();
        assert!((p[0] - 10.0).abs() < 0.2 && s > -0.05, "{p:?} {s}");
    }
    #[test]
    fn descent_respects_the_clamp() {
        let mut obj = |p: &[f32; 8]| -> Result<f64, ()> { Ok(-((p[1] - 5.0) as f64).powi(2)) };
        let clamp = |i: usize, v: f32| if i == 1 { v.clamp(0.0, 2.0) } else { v };
        let (p, _) = coordinate_descent(&mut obj, [0.0; 8], [1.0; 8], 2, 60, &clamp).unwrap();
        assert!((p[1] - 2.0).abs() < 1e-6, "{p:?}");
    }

    fn run_json(dist: f64, roll: f64, held: f64, null_max: f64, missing: u64) -> serde_json::Value {
        serde_json::json!({"camera": {"x": dist, "y": 0.0, "z": 0.0, "yaw": 0.0, "pitch": 0.0, "roll": roll}, "centreCm": [0.0, 0.0, 0.0],
            "heldOutScore": held, "nullMaxHeldOut": null_max, "heldOutMissing": missing, "fovMode": "locked 37.35"})
    }
    #[test]
    fn criterion_passes_only_when_all_three_runs_agree_and_beat_the_null() {
        let ok = |a, b, c| camera_criterion(&a, &b, &c);
        assert!(ok(run_json(500.0, 90.0, 0.9, 0.5, 0), run_json(500.0, 90.0, 0.9, 0.5, 0), run_json(510.0, 91.0, 0.9, 0.5, 0)).is_ok());
        // halves disagree in distance by 34 % and in roll by 188 degrees
        let e = ok(run_json(500.0, 90.0, 0.9, 0.5, 0), run_json(589.0, 82.0, 0.9, 0.5, 0), run_json(388.0, 270.0, 0.9, 0.5, 0)).unwrap_err();
        assert!(e.iter().any(|m| m.contains("distance")) && e.iter().any(|m| m.contains("roll")), "{e:?}");
        // a held-out score below the null of any run fails
        assert!(ok(run_json(500.0, 90.0, 0.9, 0.5, 0), run_json(500.0, 90.0, 0.4, 0.5, 0), run_json(500.0, 90.0, 0.9, 0.5, 0)).is_err());
        // a held-out frame without a result fails even with a high mean
        assert!(ok(run_json(500.0, 90.0, 0.9, 0.5, 1), run_json(500.0, 90.0, 0.9, 0.5, 0), run_json(500.0, 90.0, 0.9, 0.5, 0)).is_err());
    }

    #[test]
    fn frame_times_follow_the_frame_rate() {
        let t = frame_times(&set(&[100, 130, 160], 100), 0.5, 3.33).unwrap();
        assert!((t[0] - 0.5).abs() < 1e-6 && (t[1] - 1.0).abs() < 1e-6 && (t[2] - 1.5).abs() < 1e-6, "{t:?}");
    }
    #[test]
    fn times_outside_the_clip_are_refused_not_wrapped() {
        assert!(frame_times(&set(&[100, 400], 100), 0.0, 3.33).is_err());
        assert!(frame_times(&set(&[100, 200], 100), -0.1, 3.33).is_err());
    }
    #[test]
    fn overlapping_or_mismatched_sets_are_refused() {
        assert!(validate_sets(&set(&[100, 110], 100), &set(&[110, 120], 100)).is_err());
        assert!(validate_sets(&set(&[100], 100), &set(&[105], 90)).is_err());
        assert!(validate_sets(&set(&[], 100), &set(&[105], 100)).is_err());
        assert!(validate_sets(&set(&[100, 110], 100), &set(&[105, 115], 100)).is_ok());
    }

    use p3r_data::Pack;
    use p3r_render::Policy;
    use std::path::Path;

    const CLIP: &str = "Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0005_BASE_CampItemStart.glb";

    fn gpu_setup() -> Option<(MakotoAssets, Renderer)> {
        let dir = format!("{}/.local/share/p3r-desktop/pack-dev", std::env::var("HOME").unwrap_or_default());
        let pack = match Pack::open(Path::new(&dir)) {
            Ok(p) => p,
            Err(e) => {
                assert!(std::env::var("P3R_REQUIRE_ASSETS").as_deref() != Ok("1"), "pack missing: {e}");
                return None;
            }
        };
        let r = match Renderer::new(Policy::intel_igpu()) {
            Ok(r) => r,
            Err(e) => {
                assert!(std::env::var("P3R_REQUIRE_GPU").as_deref() != Ok("1"), "no gpu: {e}");
                return None;
            }
        };
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        Some((MakotoAssets::load(&pack, &data, &["C002", "F000", "H000"], CLIP).unwrap(), r))
    }

    fn synth(a: &MakotoAssets, r: &Renderer, cam: &CamParams, fov: f32, t0: f32, frames: &[u32], first: u32) -> FrameSet {
        let probe = FrameSet { frames: frames.iter().map(|n| (*n, Rgb8Image { width: 1, height: 1, data: vec![0; 3] })).collect(), first_frame: first, video_fps: 60.0 };
        let times = frame_times(&probe, t0, a.clip.duration).unwrap();
        let frames = frames
            .iter()
            .zip(times)
            .map(|(n, t)| {
                let (img, _) = a.render_with_fov(r, t, &cam.camera(), 1280, 720, RenderOptions { srgb_view: true, cull: Cull::None }, fov).unwrap();
                (*n, to_rgb8(&img, true).0)
            })
            .collect();
        FrameSet { frames, first_frame: first, video_fps: 60.0 }
    }

    #[test]
    fn synthetic_frames_recover_the_camera_and_beat_the_null_on_held_out_frames() {
        let Some((a, r)) = gpu_setup() else { return };
        let fov = a.capture.fov_deg;
        let c = a.centre(0.5);
        let truth = CamParams { x: c.x + 20.0, y: c.y + 15.0, z: c.z + 450.0, yaw: 3.0, pitch: -2.0, roll: 90.0 };
        let fit_set = synth(&a, &r, &truth, fov, 0.3, &[100, 112, 124, 136], 100);
        let held = synth(&a, &r, &truth, fov, 0.3, &[106, 118, 130], 100);
        let region = Region { x: 0, y: 0, w: 1280, h: 720 };
        let f = fit_camera_frames(&a, &r, &fit_set, &held, region, FovMode::Locked(fov), c, 8, 1).unwrap();
        assert!(f.null_max_held_out > -1.0, "every null camera missed the region, so the comparison is vacuous");
        assert_eq!((f.fit_missing, f.held_out_missing), (0, 0), "frames without a result: {:?} {:?}", f.per_frame, f.held_out_per_frame);
        assert!(f.held_out_score > f.null_max_held_out, "held-out {} null {}", f.held_out_score, f.null_max_held_out);
        let project = |p: &CamParams| {
            let cam = p.camera();
            let fov_y = 2.0 * ((fov.to_radians() * 0.5).tan() / (640.0 / 360.0)).atan();
            let pc = cam.orientation().inverse() * (c - cam.position);
            let fl = 1.0 / (fov_y * 0.5).tan();
            [(fl / (640.0 / 360.0) * pc.x / -pc.z * 0.5 + 0.5) * 640.0, (0.5 - fl * pc.y / -pc.z * 0.5) * 360.0]
        };
        let (pt, pb) = (project(&truth), project(&f.best));
        assert!(((pt[0] - pb[0]).powi(2) + (pt[1] - pb[1]).powi(2)).sqrt() < 12.0, "truth {pt:?} fit {pb:?} t0 {} fit_score {} held {} null {} best {:?}", f.t0, f.fit_score, f.held_out_score, f.null_max_held_out, f.best);
    }
}
