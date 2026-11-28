use crate::camera::Camera;
use glam::Vec3;

/// Everything the silhouette fit may move. Which of these is a measurement and which a guess is
/// recorded by the caller, not decided here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FitParams {
    pub camera: Camera,
    pub clip_time: f32,
    pub chara_pos: Vec3,
    pub chara_yaw_deg: f32,
}

/// Initial step per parameter; steps halve when no parameter improves.
#[derive(Debug, Clone, Copy)]
pub struct FitSteps {
    pub camera_pos: f32,
    pub angle_deg: f32,
    pub fov_deg: f32,
    pub time: f32,
    pub chara_pos: f32,
    pub chara_yaw_deg: f32,
    /// Stop once the step scale falls below this fraction of the initial step.
    pub floor: f32,
    pub max_evaluations: u32,
    /// Candidate clip times outside this range are never tried (and the start is clamped into it).
    pub time_bounds: Option<(f32, f32)>,
}

#[derive(Debug, Clone, Copy)]
pub struct FitResult {
    pub params: FitParams,
    pub score: f64,
    pub evaluations: u32,
}

pub const PARAM_NAMES: [&str; 13] = [
    "camera.x", "camera.y", "camera.z", "camera.yaw_deg", "camera.pitch_deg", "camera.roll_deg", "camera.fov_y_deg",
    "clip_time", "chara.x", "chara.y", "chara.z", "chara.yaw_deg", "unused",
];

pub fn to_vec(p: &FitParams) -> [f32; 13] {
    let c = &p.camera;
    [c.position.x, c.position.y, c.position.z, c.yaw_deg, c.pitch_deg, c.roll_deg, c.fov_y_deg, p.clip_time, p.chara_pos.x, p.chara_pos.y, p.chara_pos.z, p.chara_yaw_deg, 0.0]
}

pub fn from_vec(v: &[f32; 13]) -> FitParams {
    FitParams {
        camera: Camera { position: Vec3::new(v[0], v[1], v[2]), yaw_deg: v[3], pitch_deg: v[4], roll_deg: v[5], fov_y_deg: v[6] },
        clip_time: v[7],
        chara_pos: Vec3::new(v[8], v[9], v[10]),
        chara_yaw_deg: v[11],
    }
}

/// Deterministic coordinate descent maximising `objective`.
pub fn fit(objective: &dyn Fn(&FitParams) -> f64, start: FitParams, steps: &FitSteps) -> FitResult {
    let step = [
        steps.camera_pos, steps.camera_pos, steps.camera_pos, steps.angle_deg, steps.angle_deg, steps.angle_deg,
        steps.fov_deg, steps.time, steps.chara_pos, steps.chara_pos, steps.chara_pos, steps.chara_yaw_deg, 0.0,
    ];
    let mut v = to_vec(&start);
    if let Some((lo, hi)) = steps.time_bounds {
        v[7] = v[7].clamp(lo, hi);
    }
    let mut score = objective(&from_vec(&v));
    let mut evals = 1u32;
    let mut scale = 1.0f32;
    while scale >= steps.floor && evals < steps.max_evaluations {
        let mut improved = false;
        for i in 0..13 {
            if step[i] == 0.0 {
                continue;
            }
            for dir in [1.0f32, -1.0] {
                if evals >= steps.max_evaluations {
                    break;
                }
                let mut cand = v;
                cand[i] += dir * step[i] * scale;
                if i == 7 {
                    if let Some((lo, hi)) = steps.time_bounds {
                        if cand[7] < lo || cand[7] > hi {
                            continue;
                        }
                    }
                }
                let s = objective(&from_vec(&cand));
                evals += 1;
                if s > score {
                    score = s;
                    v = cand;
                    improved = true;
                    break;
                }
            }
        }
        if !improved {
            scale *= 0.5;
        }
    }
    FitResult { params: from_vec(&v), score, evaluations: evals }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster::{iou, rasterize};
    use std::cell::Cell;

    /// An asymmetric shape with depth: a few triangles at different distances.
    fn shape() -> Vec<[Vec3; 3]> {
        let v = Vec3::new;
        vec![
            [v(-1.0, -1.0, 0.0), v(1.0, -1.0, 0.5), v(0.0, 1.0, 0.2)],
            [v(0.0, 1.0, 0.2), v(1.0, -1.0, 0.5), v(1.6, 0.6, -0.8)],
            [v(-1.0, -1.0, 0.0), v(0.0, 1.0, 0.2), v(-1.8, 0.4, 0.9)],
            [v(-0.5, -1.0, 0.3), v(0.5, -1.0, 0.3), v(0.0, -2.0, -0.6)],
        ]
    }
    const W: u32 = 160;
    const H: u32 = 90;

    fn render(p: &FitParams) -> crate::raster::Mask {
        let tris: Vec<[[f32; 2]; 3]> = shape()
            .iter()
            .filter_map(|t| {
                let pts: Vec<[f32; 2]> = t.iter().filter_map(|x| p.camera.project(*x, W, H)).collect();
                (pts.len() == 3).then(|| [pts[0], pts[1], pts[2]])
            })
            .collect();
        rasterize(&tris, W, H)
    }
    fn truth() -> FitParams {
        FitParams {
            camera: Camera { position: Vec3::new(0.3, 0.2, 6.0), yaw_deg: 4.0, pitch_deg: -3.0, roll_deg: 0.0, fov_y_deg: 40.0 },
            clip_time: 0.0,
            chara_pos: Vec3::ZERO,
            chara_yaw_deg: 0.0,
        }
    }
    fn steps() -> FitSteps {
        FitSteps { camera_pos: 0.5, angle_deg: 4.0, fov_deg: 6.0, time: 0.0, chara_pos: 0.0, chara_yaw_deg: 0.0, floor: 0.01, max_evaluations: 20000, time_bounds: None }
    }

    #[test]
    fn recovers_synthetic_camera() {
        let target = render(&truth());
        let objective = |p: &FitParams| iou(&render(p), &target).unwrap();
        let mut start = truth();
        start.camera.position += Vec3::new(0.5, -0.4, 0.8);
        start.camera.yaw_deg += 4.0;
        start.camera.fov_y_deg += 6.0;
        let r = fit(&objective, start, &steps());
        assert!(r.score > 0.98, "score {}", r.score);
        // A silhouette cannot tell camera translation from a small yaw (and distance from fov), so the
        // parameters themselves are not unique. What is identifiable is where the shape lands on screen.
        let verts: Vec<Vec3> = shape().iter().flatten().copied().collect();
        let err: f32 = verts
            .iter()
            .map(|v| {
                let (a, b) = (r.params.camera.project(*v, W, H).unwrap(), truth().camera.project(*v, W, H).unwrap());
                ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
            })
            .sum::<f32>()
            / verts.len() as f32;
        assert!(err < 1.5, "mean vertex reprojection error {err}px, camera {:?}", r.params.camera);
    }
    #[test]
    fn fit_is_deterministic() {
        let target = render(&truth());
        let objective = |p: &FitParams| iou(&render(p), &target).unwrap();
        let mut start = truth();
        start.camera.position += Vec3::new(0.4, 0.3, -0.5);
        let a = fit(&objective, start, &steps());
        let b = fit(&objective, start, &steps());
        assert_eq!(a.params, b.params);
        assert_eq!(a.evaluations, b.evaluations);
    }
    #[test]
    fn objective_is_called_within_budget() {
        let calls = Cell::new(0u32);
        let objective = |p: &FitParams| {
            calls.set(calls.get() + 1);
            -(p.camera.position.x as f64).abs()
        };
        let mut s = steps();
        s.max_evaluations = 50;
        let r = fit(&objective, truth(), &s);
        assert!(calls.get() <= 50, "{}", calls.get());
        assert_eq!(r.evaluations, calls.get());
    }
    #[test]
    fn time_bounds_are_respected() {
        let objective = |p: &FitParams| p.clip_time as f64; // always wants more time
        let mut s = steps();
        s.time = 1.0;
        s.time_bounds = Some((0.0, 2.0));
        s.max_evaluations = 500;
        let mut start = truth();
        start.clip_time = 5.0; // outside the bounds: must be clamped before the first evaluation
        let r = fit(&objective, start, &s);
        assert!(r.params.clip_time <= 2.0 + 1e-6 && r.params.clip_time >= 0.0, "{}", r.params.clip_time);
        assert!((r.params.clip_time - 2.0).abs() < 0.05, "should climb to the bound, got {}", r.params.clip_time);
    }
    #[test]
    fn parameter_vector_roundtrips() {
        let p = truth();
        assert_eq!(from_vec(&to_vec(&p)), p);
    }
}
