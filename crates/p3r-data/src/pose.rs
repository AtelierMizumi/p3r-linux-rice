use crate::anim::Clip;
use crate::mesh::SkinnedMesh;
use glam::{Mat4, Vec3};

#[derive(Debug, Clone)]
pub struct Pose {
    /// `world[i] * inverse_bind[i]` for every bone.
    pub skin: Vec<Mat4>,
    /// Bones that had no animation track and kept their bind transform.
    pub unanimated: Vec<String>,
}

/// World transforms (before `inverse_bind`) for every bone at clip time `t`, plus unanimated bone names.
fn eval_worlds(mesh: &SkinnedMesh, clip: Option<&Clip>, t: f32) -> (Vec<Mat4>, Vec<String>) {
    let n = mesh.bones.len();
    let mut unanimated = Vec::new();
    let local: Vec<Mat4> = mesh
        .bones
        .iter()
        .map(|b| match clip.and_then(|c| c.sample(&b.name, t)) {
            Some(tr) => Mat4::from_scale_rotation_translation(tr.scale, tr.rotation, tr.translation),
            None => {
                unanimated.push(b.name.clone());
                b.bind_local
            }
        })
        .collect();
    // World transforms with memoisation, so bone order does not matter; a parent cycle is cut at the repeat.
    fn world(i: usize, mesh: &SkinnedMesh, local: &[Mat4], memo: &mut [Option<Mat4>], visiting: &mut [bool]) -> Mat4 {
        if let Some(m) = memo[i] {
            return m;
        }
        visiting[i] = true;
        let parent = match mesh.bones[i].parent {
            Some(p) if p < mesh.bones.len() && !visiting[p] => world(p, mesh, local, memo, visiting),
            _ => Mat4::IDENTITY,
        };
        visiting[i] = false;
        let m = parent * local[i];
        memo[i] = Some(m);
        m
    }
    let (mut memo, mut visiting) = (vec![None; n], vec![false; n]);
    let worlds = (0..n).map(|i| world(i, mesh, &local, &mut memo, &mut visiting)).collect();
    (worlds, unanimated)
}

/// Evaluates world-space transforms (without `inverse_bind`) for every bone at clip time `t`.
pub fn bone_worlds(mesh: &SkinnedMesh, clip: Option<&Clip>, t: f32) -> Vec<Mat4> {
    eval_worlds(mesh, clip, t).0
}

/// Evaluates the skeleton at clip time `t` (clamped by the clip). With `clip = None`, or for bones the
/// clip does not animate, the bone keeps its bind-local transform (and is listed in `unanimated`).
pub fn pose_at(mesh: &SkinnedMesh, clip: Option<&Clip>, t: f32) -> Pose {
    let (worlds, unanimated) = eval_worlds(mesh, clip, t);
    let skin = worlds
        .into_iter()
        .enumerate()
        .map(|(i, w)| w * mesh.inverse_bind.get(i).copied().unwrap_or(Mat4::IDENTITY))
        .collect();
    Pose { skin, unanimated }
}

/// Linear-blend skinning: sum of `weight * skin[joint] * position`.
pub fn skin_positions(mesh: &SkinnedMesh, pose: &Pose) -> Vec<[f32; 3]> {
    (0..mesh.positions.len())
        .map(|v| {
            let p = Vec3::from(mesh.positions[v]);
            let mut acc = Vec3::ZERO;
            for k in 0..4 {
                let w = mesh.weights[v][k];
                if w > 0.0 {
                    if let Some(m) = pose.skin.get(mesh.joints[v][k] as usize) {
                        acc += w * m.transform_point3(p);
                    }
                }
            }
            acc.to_array()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;
    use glam::Quat;

    fn spec() -> SkinSpec {
        SkinSpec {
            bones: vec![
                BoneSpec { name: "Root", parent: None, translation: [0.0, 0.0, 0.0] },
                BoneSpec { name: "Arm", parent: Some(0), translation: [0.0, 1.0, 0.0] },
            ],
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.5, 0.0]],
            joints: vec![[0, 0, 0, 0], [0, 1, 0, 0], [1, 0, 0, 0]],
            weights: vec![[1.0, 0.0, 0.0, 0.0], [0.5, 0.5, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]],
            with_skin: true,
        }
    }
    fn mesh() -> SkinnedMesh {
        SkinnedMesh::from_glb(&skinned_glb(&spec())).unwrap()
    }
    fn rot_clip(track_bone: usize, path: &'static str, v: Vec<f32>) -> Clip {
        let t = TrackSpec { bone: track_bone, path, times: vec![0.0], values: vec![v] };
        Clip::from_glb(&clip_glb(&["Root", "Arm"], &[t])).unwrap()
    }
    fn near(a: [f32; 3], b: Vec3) -> bool {
        (Vec3::from(a) - b).length() < 1e-4
    }

    #[test]
    fn bind_pose_reproduces_positions() {
        let m = mesh();
        let p = pose_at(&m, None, 0.0);
        let out = skin_positions(&m, &p);
        for (o, i) in out.iter().zip(&m.positions) {
            assert!(near(*o, Vec3::from(*i)), "{o:?} vs {i:?}");
        }
        assert_eq!(p.unanimated, vec!["Root", "Arm"]);
    }
    #[test]
    fn root_rotation_rotates_everything() {
        let m = mesh();
        let q = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let clip = rot_clip(0, "rotation", q.to_array().to_vec());
        let p = pose_at(&m, Some(&clip), 0.0);
        for (o, i) in skin_positions(&m, &p).iter().zip(&m.positions) {
            assert!(near(*o, q * Vec3::from(*i)), "{o:?}");
        }
    }
    #[test]
    fn missing_track_is_reported_not_hidden() {
        let m = mesh();
        let clip = rot_clip(0, "rotation", vec![0.0, 0.0, 0.0, 1.0]);
        let p = pose_at(&m, Some(&clip), 0.0);
        assert_eq!(p.unanimated, vec!["Arm"]);
    }
    #[test]
    fn zero_scale_bone_stays_finite() {
        let m = mesh();
        let clip = rot_clip(1, "scale", vec![0.0, 0.0, 0.0]);
        let p = pose_at(&m, Some(&clip), 0.0);
        assert!(skin_positions(&m, &p).iter().all(|v| v.iter().all(|c| c.is_finite())));
    }

    const C002: &str = "Xrd777/Characters/Player/PC0051/Models/SK_PC0051_C002.glb";
    const LOOP: &str = "Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0006_BASE_CampItemLoop.glb";

    #[test]
    fn real_bind_pose_reproduces_positions() {
        let Some(pk) = real_pack() else { return };
        let m = SkinnedMesh::from_glb(&pk.read(C002).unwrap()).unwrap();
        let out = skin_positions(&m, &pose_at(&m, None, 0.0));
        let worst = out.iter().zip(&m.positions).map(|(a, b)| (Vec3::from(*a) - Vec3::from(*b)).length()).fold(0.0f32, f32::max);
        assert!(worst < 1e-2, "worst bind-pose error {worst}");
    }
    /// Bounds from SK_PC0051_C002.mesh.json (asset data): min -77.918144,-28.740574,-45.053043 / max 77.918144,28.509083,160.71509.
    #[test]
    fn real_bind_pose_extents_match_mesh_json() {
        let Some(pk) = real_pack() else { return };
        let m = SkinnedMesh::from_glb(&pk.read(C002).unwrap()).unwrap();
        let out = skin_positions(&m, &pose_at(&m, None, 0.0));
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for p in &out {
            lo = lo.min(Vec3::from(*p));
            hi = hi.max(Vec3::from(*p));
        }
        let mut got = (hi - lo).to_array();
        got.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mut want = [155.836288f32, 57.249657, 205.76819];
        want.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let scale = got[2] / want[2];
        eprintln!("glb-to-UE unit scale: {scale}");
        for k in 0..3 {
            assert!((got[k] / scale - want[k]).abs() / want[k] < 0.01, "{got:?} vs {want:?}");
        }
    }
    #[test]
    fn real_item_loop_moves_the_head() {
        let (Some(pk), true) = (real_pack(), true) else { return };
        let m = SkinnedMesh::from_glb(&pk.read(C002).unwrap()).unwrap();
        let clip = Clip::from_glb(&pk.read(LOOP).unwrap()).unwrap();
        let head = m.bones.iter().position(|b| b.name == "Jnt_C_Head_00").unwrap() as u16;
        let v = (0..m.positions.len()).find(|&v| (0..4).any(|k| m.joints[v][k] == head && m.weights[v][k] > 0.9)).expect("a head-weighted vertex");
        let (p0, p1) = (pose_at(&m, Some(&clip), 0.0), pose_at(&m, Some(&clip), 2.0));
        let (a, b) = (skin_positions(&m, &p0)[v], skin_positions(&m, &p1)[v]);
        assert!((Vec3::from(a) - Vec3::from(b)).length() > 1e-4, "{a:?} {b:?}");
        eprintln!("unanimated bones for C002 with ItemLoop: {} of {}", p0.unanimated.len(), m.bones.len());
    }
}
