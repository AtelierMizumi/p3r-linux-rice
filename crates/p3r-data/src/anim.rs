use glam::{Quat, Vec3};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

#[derive(Debug, Clone, Default)]
pub struct Track {
    pub translation: Vec<(f32, Vec3)>,
    pub rotation: Vec<(f32, Quat)>,
    pub scale: Vec<(f32, Vec3)>,
}

#[derive(Debug, Clone)]
pub struct Clip {
    pub duration: f32,
    pub fps: f32,
    pub tracks: HashMap<String, Track>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AnimError {
    #[error("glb parse: {0}")]
    Parse(String),
    #[error("no animation in the file")]
    NoAnimation,
}

/// Keeps a single key of a channel that never changes, which samples the same at every time.
fn hold_once<T: Copy + PartialEq>(keys: &mut Vec<(f32, T)>) {
    if keys.len() > 1 && keys.iter().all(|k| k.1 == keys[0].1) {
        keys.truncate(1);
    }
    keys.shrink_to_fit();
}

impl Clip {
    pub fn from_glb(bytes: &[u8]) -> Result<Clip, AnimError> {
        use gltf::animation::util::ReadOutputs;
        let (doc, buffers) = crate::mesh::import_lenient(bytes).map_err(AnimError::Parse)?;
        let anim = doc.animations().next().ok_or(AnimError::NoAnimation)?;
        let mut tracks: HashMap<String, Track> = HashMap::new();
        for ch in anim.channels() {
            if ch.sampler().interpolation() != gltf::animation::Interpolation::Linear {
                return Err(AnimError::Parse("only LINEAR interpolation is supported".into()));
            }
            let name = ch.target().node().name().unwrap_or("").to_string();
            let r = ch.reader(|b| Some(&buffers[b.index()]));
            let times: Vec<f32> = r.read_inputs().ok_or_else(|| AnimError::Parse("sampler without input".into()))?.collect();
            let t = tracks.entry(name).or_default();
            match r.read_outputs().ok_or_else(|| AnimError::Parse("sampler without output".into()))? {
                ReadOutputs::Translations(v) => t.translation = times.iter().copied().zip(v.map(Vec3::from)).collect(),
                ReadOutputs::Scales(v) => t.scale = times.iter().copied().zip(v.map(Vec3::from)).collect(),
                ReadOutputs::Rotations(v) => {
                    t.rotation = times
                        .iter()
                        .copied()
                        .zip(v.into_f32().map(|q| {
                            let q = Quat::from_array(q);
                            if q.length_squared() > 0.0 && q.is_finite() { q.normalize() } else { Quat::IDENTITY }
                        }))
                        .collect()
                }
                ReadOutputs::MorphTargetWeights(_) => {}
            }
        }
        let mut duration = 0f32;
        let mut max_keys = 0usize;
        for t in tracks.values() {
            for last in [t.translation.last().map(|k| k.0), t.rotation.last().map(|k| k.0), t.scale.last().map(|k| k.0)].into_iter().flatten() {
                duration = duration.max(last);
            }
            max_keys = max_keys.max(t.translation.len()).max(t.rotation.len()).max(t.scale.len());
        }
        // Most channels of the game's clips hold one value in every frame. One key says the same.
        for t in tracks.values_mut() {
            hold_once(&mut t.translation);
            hold_once(&mut t.rotation);
            hold_once(&mut t.scale);
        }
        let fps = if duration > 0.0 && max_keys > 1 { (max_keys - 1) as f32 / duration } else { 0.0 };
        Ok(Clip { duration, fps, tracks })
    }
    /// Transform of `bone` at time `t`, clamped to `[0, duration]`. Channels the track does not key are
    /// identity (zero translation, identity rotation, unit scale). `None` when the bone has no track.
    pub fn sample(&self, bone: &str, t: f32) -> Option<Transform> {
        let track = self.tracks.get(bone)?;
        let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, self.duration) };
        // Index of the key pair bracketing `t` and the blend factor between them.
        fn bracket<T: Copy>(keys: &[(f32, T)], t: f32) -> Option<(T, T, f32)> {
            match keys.len() {
                0 => None,
                1 => Some((keys[0].1, keys[0].1, 0.0)),
                n => {
                    let hi = keys.partition_point(|k| k.0 <= t).min(n - 1).max(1);
                    let (a, b) = (keys[hi - 1], keys[hi]);
                    let span = b.0 - a.0;
                    let f = if span > 0.0 { ((t - a.0) / span).clamp(0.0, 1.0) } else { 0.0 };
                    Some((a.1, b.1, f))
                }
            }
        }
        let translation = bracket(&track.translation, t).map(|(a, b, f)| a.lerp(b, f)).unwrap_or(Vec3::ZERO);
        let rotation = bracket(&track.rotation, t).map(|(a, b, f)| a.slerp(b, f).normalize()).unwrap_or(Quat::IDENTITY);
        let scale = bracket(&track.scale, t).map(|(a, b, f)| a.lerp(b, f)).unwrap_or(Vec3::ONE);
        Some(Transform { translation, rotation, scale })
    }
    /// Wraps `t` into `[0, duration)`.
    pub fn looped(&self, t: f32) -> f32 {
        if self.duration > 0.0 {
            t.rem_euclid(self.duration)
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    fn clip(tracks: Vec<TrackSpec>) -> Clip {
        Clip::from_glb(&clip_glb(&["Root", "Arm"], &tracks)).unwrap()
    }
    fn tr(bone: usize, times: &[f32], vals: &[[f32; 3]]) -> TrackSpec {
        TrackSpec { bone, path: "translation", times: times.to_vec(), values: vals.iter().map(|v| v.to_vec()).collect() }
    }
    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-5
    }

    #[test]
    fn linear_translation_midpoint() {
        let c = clip(vec![tr(0, &[0.0, 1.0], &[[0.0; 3], [2.0, 0.0, 0.0]])]);
        assert!(close(c.sample("Root", 0.5).unwrap().translation, Vec3::new(1.0, 0.0, 0.0)));
        assert_eq!(c.duration, 1.0);
    }
    #[test]
    fn slerp_halfway_rotation() {
        let q1 = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let t = TrackSpec { bone: 0, path: "rotation", times: vec![0.0, 1.0], values: vec![vec![0.0, 0.0, 0.0, 1.0], q1.to_array().to_vec()] };
        let got = clip(vec![t]).sample("Root", 0.5).unwrap().rotation;
        assert!(got.angle_between(Quat::from_rotation_y(std::f32::consts::FRAC_PI_4)) < 1e-5);
    }
    #[test]
    fn time_is_clamped_not_wrapped() {
        let c = clip(vec![tr(0, &[0.0, 1.0], &[[0.0; 3], [2.0, 0.0, 0.0]])]);
        assert!(close(c.sample("Root", -5.0).unwrap().translation, Vec3::ZERO));
        assert!(close(c.sample("Root", 9.0).unwrap().translation, Vec3::new(2.0, 0.0, 0.0)));
    }
    #[test]
    fn looped_wraps() {
        let c = clip(vec![tr(0, &[0.0, 2.0], &[[0.0; 3], [1.0, 0.0, 0.0]])]);
        assert!((c.looped(2.5) - 0.5).abs() < 1e-6);
        assert!((c.looped(-0.5) - 1.5).abs() < 1e-6);
        assert!((c.looped(1.0) - 1.0).abs() < 1e-6);
    }
    #[test]
    fn missing_bone_is_none() {
        let c = clip(vec![tr(0, &[0.0, 1.0], &[[0.0; 3], [1.0, 0.0, 0.0]])]);
        assert!(c.sample("Arm", 0.0).is_none());
        assert!(c.sample("Nope", 0.0).is_none());
    }
    #[test]
    fn track_with_single_key_is_constant() {
        let c = clip(vec![tr(0, &[0.0], &[[3.0, 4.0, 5.0]]), tr(1, &[0.0, 1.0], &[[0.0; 3], [1.0, 0.0, 0.0]])]);
        assert!(close(c.sample("Root", 7.0).unwrap().translation, Vec3::new(3.0, 4.0, 5.0)));
        let t = c.sample("Root", 0.2).unwrap();
        assert_eq!((t.rotation, t.scale), (Quat::IDENTITY, Vec3::ONE));
    }
    #[test]
    fn a_channel_that_never_changes_keeps_one_key_and_the_clip_its_length() {
        let c = clip(vec![tr(0, &[0.0, 1.0, 2.0], &[[3.0, 4.0, 5.0]; 3]), tr(1, &[0.0, 1.0, 2.0], &[[0.0; 3], [1.0, 0.0, 0.0], [0.0; 3]])]);
        assert_eq!((c.tracks["Root"].translation.len(), c.tracks["Arm"].translation.len()), (1, 3));
        assert_eq!((c.duration, c.fps), (2.0, 1.0));
        for t in [0.0, 0.7, 2.0] {
            assert_eq!(c.sample("Root", t).unwrap().translation, Vec3::new(3.0, 4.0, 5.0));
        }
    }
    #[test]
    fn hostile_animation_indices_are_errors_not_panics() {
        let t = tr(0, &[0.0, 1.0], &[[0.0; 3], [1.0, 0.0, 0.0]]);
        let good = clip_glb(&["Root", "Arm"], &[t]);
        for (from, to) in [(r#""node":0"#, r#""node":99"#), (r#""input":0"#, r#""input":99"#), (r#""sampler":0"#, r#""sampler":9"#)] {
            let g = mutate_json(&good, |j| j.replace(from, to));
            assert!(matches!(Clip::from_glb(&g), Err(AnimError::Parse(_))), "{from} -> {to}");
        }
    }
    #[test]
    fn zero_quaternion_does_not_poison_the_pose() {
        let t = TrackSpec { bone: 0, path: "rotation", times: vec![0.0, 1.0], values: vec![vec![0.0; 4], vec![0.0, 0.0, 0.0, 1.0]] };
        let r = clip(vec![t]).sample("Root", 0.5).unwrap().rotation;
        assert!(r.is_finite() && r.is_normalized());
    }
    #[test]
    fn no_animation_is_an_error() {
        let g = crate::testutil::skinned_glb(&SkinSpec {
            bones: vec![BoneSpec { name: "Root", parent: None, translation: [0.0; 3] }],
            positions: vec![[0.0; 3]],
            joints: vec![[0; 4]],
            weights: vec![[1.0, 0.0, 0.0, 0.0]],
            with_skin: true,
        });
        assert_eq!(Clip::from_glb(&g).unwrap_err(), AnimError::NoAnimation);
    }

    const BASE: &str = "Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA";
    #[test]
    fn item_loop_has_201_frames_at_30fps() {
        let Some(p) = real_pack() else { return };
        let c = Clip::from_glb(&p.read(&format!("{BASE}0006_BASE_CampItemLoop.glb")).unwrap()).unwrap();
        assert!((c.duration - 6.6666665).abs() < 1e-3, "{}", c.duration);
        assert!((c.fps - 30.0).abs() < 0.2, "{}", c.fps);
        assert!(c.sample("Root", 1.0).is_some() && c.sample("Jnt_C_Head_00", 1.0).is_some());
        assert_eq!(c.tracks.len(), 475);
    }
    #[test]
    fn item_start_duration_is_101_frames() {
        let Some(p) = real_pack() else { return };
        let c = Clip::from_glb(&p.read(&format!("{BASE}0005_BASE_CampItemStart.glb")).unwrap()).unwrap();
        assert!((c.duration - 100.0 / 30.0).abs() < 1e-3, "{}", c.duration);
    }
}
