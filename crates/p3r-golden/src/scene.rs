use crate::fit::FitParams;
use glam::{Quat, Vec3};
use p3r_data::{pose_at, skin_positions, Clip, SkinnedMesh};

/// Meshes posed by one clip, projected through a candidate camera.
pub struct Scene<'a> {
    pub meshes: Vec<&'a SkinnedMesh>,
    pub clip: Option<&'a Clip>,
    /// Wrap `clip_time` into the clip (Loop clips) instead of clamping it (Start clips).
    pub looped: bool,
    /// Bones whose name starts with any of these prefixes are props the clip may park far away (for
    /// example `Jnt_C_AttachRoot`). Vertices influenced by them, and triangles using such vertices, are left out.
    pub exclude_bone_prefixes: Vec<String>,
}

impl Scene<'_> {
    fn excluded_vertices(&self, mesh: &SkinnedMesh) -> Vec<bool> {
        let bad: Vec<bool> = mesh.bones.iter().map(|b| self.exclude_bone_prefixes.iter().any(|p| b.name.starts_with(p.as_str()))).collect();
        (0..mesh.positions.len())
            .map(|v| (0..4).any(|k| mesh.weights[v][k] > 0.0 && bad.get(mesh.joints[v][k] as usize).copied().unwrap_or(false)))
            .collect()
    }

    /// World-space bounds (before any camera) of the posed, non-excluded vertices at clip time `t`.
    pub fn visible_bounds(&self, t: f32) -> Option<(Vec3, Vec3)> {
        let t = match self.clip {
            Some(c) if self.looped => c.looped(t),
            _ => t,
        };
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        let mut any = false;
        for mesh in &self.meshes {
            let skip = self.excluded_vertices(mesh);
            for (v, p) in skin_positions(mesh, &pose_at(mesh, self.clip, t)).into_iter().enumerate() {
                if !skip[v] {
                    lo = lo.min(Vec3::from(p));
                    hi = hi.max(Vec3::from(p));
                    any = true;
                }
            }
        }
        any.then_some((lo, hi))
    }

    /// Triangles in pixel coordinates for a `width` x `height` target. The character transform is a yaw
    /// about +Y followed by `chara_pos`; triangles with any vertex at or behind the camera are dropped.
    pub fn project_triangles(&self, p: &FitParams, width: u32, height: u32) -> Vec<[[f32; 2]; 3]> {
        let t = match self.clip {
            Some(c) if self.looped => c.looped(p.clip_time),
            _ => p.clip_time,
        };
        let yaw = Quat::from_rotation_y(p.chara_yaw_deg.to_radians());
        let mut out = Vec::new();
        for mesh in &self.meshes {
            let pose = pose_at(mesh, self.clip, t);
            let skip = self.excluded_vertices(mesh);
            let pts: Vec<Option<[f32; 2]>> = skin_positions(mesh, &pose)
                .iter()
                .enumerate()
                .map(|(i, v)| if skip[i] { None } else { p.camera.project(yaw * Vec3::from(*v) + p.chara_pos, width, height) })
                .collect();
            for tri in mesh.indices.chunks_exact(3) {
                if let (Some(a), Some(b), Some(c)) = (pts[tri[0] as usize], pts[tri[1] as usize], pts[tri[2] as usize]) {
                    out.push([a, b, c]);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;
    use crate::fit::FitSteps;
    use crate::image::Region;
    use crate::raster::rasterize;
    use p3r_data::Pack;

    fn real_pack() -> Option<Pack> {
        let dir = std::env::var("P3R_PACK_DIR").unwrap_or_else(|_| format!("{}/.local/share/p3r-desktop/pack-dev", std::env::var("HOME").unwrap_or_default()));
        match Pack::open(std::path::Path::new(&dir)) {
            Ok(p) => Some(p),
            Err(e) => {
                if std::env::var("P3R_REQUIRE_ASSETS").as_deref() == Ok("1") {
                    panic!("P3R_REQUIRE_ASSETS=1 but pack unusable: {e}");
                }
                eprintln!("SKIPPED: dev pack not available at {dir}: {e}");
                None
            }
        }
    }
    const C002: &str = "Xrd777/Characters/Player/PC0051/Models/SK_PC0051_C002.glb";
    const LOOP: &str = "Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0006_BASE_CampItemLoop.glb";

    #[test]
    fn behind_camera_triangles_are_dropped() {
        let Some(pk) = real_pack() else { return };
        let m = SkinnedMesh::from_glb(&pk.read(C002).unwrap()).unwrap();
        let scene = Scene { meshes: vec![&m], clip: None, looped: false, exclude_bone_prefixes: vec![] };
        let behind = FitParams {
            camera: Camera { position: Vec3::new(0.0, 1.0, -50.0), yaw_deg: 0.0, pitch_deg: 0.0, roll_deg: 0.0, fov_y_deg: 30.0 },
            clip_time: 0.0,
            chara_pos: Vec3::ZERO,
            chara_yaw_deg: 0.0,
        };
        assert!(scene.project_triangles(&behind, 320, 180).is_empty());
    }

    #[test]
    fn fit_recovers_a_known_camera_on_the_real_mesh() {
        let Some(pk) = real_pack() else { return };
        let m = SkinnedMesh::from_glb(&pk.read(C002).unwrap()).unwrap();
        let clip = Clip::from_glb(&pk.read(LOOP).unwrap()).unwrap();
        let scene = Scene { meshes: vec![&m], clip: Some(&clip), looped: true, exclude_bone_prefixes: vec![] };
        let truth = FitParams {
            camera: Camera { position: Vec3::new(-0.45, -2.05, 12.0), yaw_deg: 0.0, pitch_deg: 0.0, roll_deg: 0.0, fov_y_deg: 30.0 },
            // At t = 2 s all vertices of C002 under ItemLoop span y -4.49..0.39 m, but that includes prop bones
            // (Jnt_C_AttachRoot*) the clip moves ~2.8 m away; the camera here is only a test camera that sees that box.
            clip_time: 2.0,
            chara_pos: Vec3::ZERO,
            chara_yaw_deg: 0.0,
        };
        let (w, h) = (640u32, 360u32);
        let target = rasterize(&scene.project_triangles(&truth, w, h), w, h);
        assert!(target.count() > 1000, "the posed mesh should cover a good part of the frame, got {}", target.count());
        let mut start = truth;
        start.camera.position += Vec3::new(0.6, 0.4, 1.0);
        start.camera.fov_y_deg += 5.0;
        start.clip_time = 1.8;
        // The same staged fit the CLI runs, with the CLI's step rules (camera step 3% of the distance).
        let steps = FitSteps {
            camera_pos: 12.0 * 0.03,
            angle_deg: 2.0,
            fov_deg: 3.0,
            time: 0.1,
            chara_pos: 0.0,
            chara_yaw_deg: 0.0,
            floor: 0.01,
            max_evaluations: 1500,
            time_bounds: Some((0.0, 4.0)),
        };
        let r = crate::fitpose::staged_fit(&scene, &target, Region { x: 0, y: 0, w, h }, start, &steps);
        assert!(r.score > 0.9, "score {} after {} evaluations, params {:?}", r.score, r.evaluations, r.params);
    }

    #[test]
    fn parked_props_are_excluded_from_the_silhouette() {
        let Some(pk) = real_pack() else { return };
        let m = SkinnedMesh::from_glb(&pk.read(C002).unwrap()).unwrap();
        let clip = Clip::from_glb(&pk.read(LOOP).unwrap()).unwrap();
        let all = Scene { meshes: vec![&m], clip: Some(&clip), looped: true, exclude_bone_prefixes: vec![] };
        let body = Scene { exclude_bone_prefixes: vec!["Jnt_C_AttachRoot".into()], ..Scene { meshes: vec![&m], clip: Some(&clip), looped: true, exclude_bone_prefixes: vec![] } };
        let (alo, ahi) = all.visible_bounds(2.0).unwrap();
        let (blo, bhi) = body.visible_bounds(2.0).unwrap();
        // The Item loop moves the attachment bones about 2.8 m away, stretching the bounds over several metres;
        // the body itself spans under one metre in height.
        assert!((ahi.y - alo.y) > 4.0, "all vertices: {alo:?} {ahi:?}");
        assert!((bhi.y - blo.y) < 1.0, "body only: {blo:?} {bhi:?}");
    }
}
