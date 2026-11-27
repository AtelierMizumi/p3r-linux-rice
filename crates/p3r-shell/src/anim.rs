use glam::{Mat4, Quat, Vec3};
use p3r_baker::p3rbin::{AnimClip, BoneData, TrackProperty};

pub struct SkeletonAnimator {
    local_t: Vec<Vec3>,
    local_r: Vec<Quat>,
    local_s: Vec<Vec3>,
    world_mats: Vec<Mat4>,
    pub skin_matrices: Vec<[f32; 16]>,
}

impl SkeletonAnimator {
    pub fn new(bone_count: usize) -> Self {
        Self {
            local_t: vec![Vec3::ZERO; bone_count],
            local_r: vec![Quat::IDENTITY; bone_count],
            local_s: vec![Vec3::ONE; bone_count],
            world_mats: vec![Mat4::IDENTITY; bone_count],
            skin_matrices: vec![Mat4::IDENTITY.to_cols_array(); bone_count],
        }
    }

    pub fn evaluate(&mut self, bones: &[BoneData], clip: Option<&AnimClip>, time_sec: f32) {
        for (i, bone) in bones.iter().enumerate() {
            self.local_t[i] = Vec3::from_array(bone.rest_translation);
            self.local_r[i] = Quat::from_array(bone.rest_rotation).normalize();
            self.local_s[i] = Vec3::from_array(bone.rest_scale);
        }

        if let Some(clip) = clip {
            let t = if clip.duration_sec > 1e-5 {
                time_sec.rem_euclid(clip.duration_sec)
            } else {
                0.0
            };
            for track in &clip.tracks {
                let b_idx = track.bone_index as usize;
                if b_idx >= bones.len() || track.times.is_empty() {
                    continue;
                }
                match track.property {
                    TrackProperty::Translation => {
                        self.local_t[b_idx] = sample_vec3(&track.times, &track.values, t);
                    }
                    TrackProperty::Rotation => {
                        self.local_r[b_idx] = sample_quat(&track.times, &track.values, t);
                    }
                    TrackProperty::Scale => {
                        self.local_s[b_idx] = sample_vec3(&track.times, &track.values, t);
                    }
                }
            }
        }

        // Bones are stored in topological order (parent_index < i).
        for (i, bone) in bones.iter().enumerate() {
            let local = Mat4::from_scale_rotation_translation(
                self.local_s[i],
                self.local_r[i],
                self.local_t[i],
            );
            let world = if bone.parent_index >= 0 {
                let p = bone.parent_index as usize;
                self.world_mats[p] * local
            } else {
                local
            };
            self.world_mats[i] = world;
            let ibm = Mat4::from_cols_array(&bone.inverse_bind_matrix);
            self.skin_matrices[i] = (world * ibm).to_cols_array();
        }
    }
}

fn find_keyframe_span(times: &[f32], t: f32) -> (usize, usize, f32) {
    if times.len() <= 1 || t <= times[0] {
        return (0, 0, 0.0);
    }
    let last = times.len() - 1;
    if t >= times[last] {
        return (last, last, 0.0);
    }
    let hi = times.partition_point(|&k| k <= t).clamp(1, last);
    let lo = hi - 1;
    let span = (times[hi] - times[lo]).max(1e-6);
    let alpha = ((t - times[lo]) / span).clamp(0.0, 1.0);
    (lo, hi, alpha)
}

fn sample_vec3(times: &[f32], values: &[f32], t: f32) -> Vec3 {
    let (lo, hi, alpha) = find_keyframe_span(times, t);
    let a = Vec3::from_slice(&values[lo * 3..lo * 3 + 3]);
    if lo == hi {
        return a;
    }
    let b = Vec3::from_slice(&values[hi * 3..hi * 3 + 3]);
    a.lerp(b, alpha)
}

fn sample_quat(times: &[f32], values: &[f32], t: f32) -> Quat {
    let (lo, hi, alpha) = find_keyframe_span(times, t);
    let a = Quat::from_slice(&values[lo * 4..lo * 4 + 4]).normalize();
    if lo == hi {
        return a;
    }
    let b = Quat::from_slice(&values[hi * 4..hi * 4 + 4]).normalize();
    a.slerp(b, alpha)
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3r_baker::p3rbin::AnimTrack;

    #[test]
    fn interpolates_bone_hierarchy_linearly() {
        let bones = vec![
            BoneData {
                name: "Root".to_string(),
                parent_index: -1,
                rest_translation: [0.0, 0.0, 0.0],
                rest_rotation: [0.0, 0.0, 0.0, 1.0],
                rest_scale: [1.0, 1.0, 1.0],
                inverse_bind_matrix: Mat4::IDENTITY.to_cols_array(),
            },
            BoneData {
                name: "Child".to_string(),
                parent_index: 0,
                rest_translation: [0.0, 1.0, 0.0],
                rest_rotation: [0.0, 0.0, 0.0, 1.0],
                rest_scale: [1.0, 1.0, 1.0],
                inverse_bind_matrix: Mat4::from_translation(Vec3::new(0.0, -1.0, 0.0))
                    .to_cols_array(),
            },
        ];
        let clip = AnimClip {
            name: "Test".to_string(),
            duration_sec: 2.0,
            tracks: vec![AnimTrack {
                bone_index: 0,
                property: TrackProperty::Translation,
                times: vec![0.0, 2.0],
                values: vec![0.0, 0.0, 0.0, 2.0, 0.0, 0.0],
            }],
        };

        let mut anim = SkeletonAnimator::new(bones.len());
        anim.evaluate(&bones, Some(&clip), 1.0);
        let child_mat = Mat4::from_cols_array(&anim.skin_matrices[1]);
        let transformed = child_mat.transform_point3(Vec3::new(0.0, 1.0, 0.0));
        assert!((transformed.x - 1.0).abs() < 1e-5);
        assert!((transformed.y - 1.0).abs() < 1e-5);
    }
}
