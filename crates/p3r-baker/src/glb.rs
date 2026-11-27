use crate::materials::{parse_material_json, MaterialParseError};
use crate::p3rbin::{
    AnimClip, AnimTrack, BoneData, CharacterBundle, MaterialData, SkinnedVertex, SubmeshData,
    TrackProperty,
};
use glam::{Mat4, Quat};
use gltf::animation::util::ReadOutputs;
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum GlbBakeError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("glTF load error: {0}")]
    Gltf(#[from] gltf::Error),
    #[error("material parse error: {0}")]
    Material(#[from] MaterialParseError),
    #[error("missing skeleton Root node in {0}")]
    MissingRoot(String),
    #[error("missing animation clip in {0}")]
    MissingAnimation(String),
}

fn load_glb(path: &Path) -> Result<(gltf::Document, Vec<Vec<u8>>), GlbBakeError> {
    let bytes = std::fs::read(path)?;
    let parsed = gltf::Gltf::from_slice_without_validation(&bytes)?;
    let buffers = vec![parsed.blob.unwrap_or_default()];
    Ok((parsed.document, buffers))
}

pub fn bake_pc0051_bundle(
    models_dir: &Path,
    material_json_dir: &Path,
    anim_glb_path: &Path,
) -> Result<CharacterBundle, GlbBakeError> {
    bake_pc0051_bundle_with_clips(models_dir, material_json_dir, anim_glb_path, &[])
}

pub fn bake_pc0051_bundle_with_clips(
    models_dir: &Path,
    material_json_dir: &Path,
    primary_anim_glb: &Path,
    extra_named_clips: &[(&str, &Path)],
) -> Result<CharacterBundle, GlbBakeError> {
    let base_path = models_dir.join("SK_PC0051_BaseSkelton.glb");
    let (base_doc, base_buffers) = load_glb(&base_path)?;

    let mut children_map: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut node_list: Vec<(String, [f32; 3], [f32; 4], [f32; 3])> = Vec::new();
    let mut root_node_idx: Option<usize> = None;

    for node in base_doc.nodes() {
        let name = node.name().unwrap_or("").to_string();
        if name == "Root" {
            root_node_idx = Some(node.index());
        }
        let (t, r, s) = node.transform().decomposed();
        node_list.push((name, t, r, s));
        let children: Vec<usize> = node.children().map(|c| c.index()).collect();
        children_map.insert(node.index(), children);
    }

    let root_idx = root_node_idx
        .ok_or_else(|| GlbBakeError::MissingRoot(base_path.display().to_string()))?;

    // Build topological bone order starting at Root so parent_index < child_index always holds.
    let mut bones: Vec<BoneData> = Vec::new();
    let mut node_to_bone: HashMap<usize, usize> = HashMap::new();
    let mut bone_name_to_idx: HashMap<String, usize> = HashMap::new();
    let mut queue = VecDeque::new();
    queue.push_back((root_idx, -1i32));

    while let Some((node_idx, parent_bone_idx)) = queue.pop_front() {
        let (name, rest_translation, rest_rotation, rest_scale) = &node_list[node_idx];
        let bone_idx = bones.len();
        node_to_bone.insert(node_idx, bone_idx);
        if !name.is_empty() {
            bone_name_to_idx.insert(name.clone(), bone_idx);
        }
        bones.push(BoneData {
            name: name.clone(),
            parent_index: parent_bone_idx,
            rest_translation: *rest_translation,
            rest_rotation: *rest_rotation,
            rest_scale: *rest_scale,
            inverse_bind_matrix: Mat4::IDENTITY.to_cols_array(),
        });
        if let Some(children) = children_map.get(&node_idx) {
            for &child in children {
                queue.push_back((child, bone_idx as i32));
            }
        }
    }

    // Seed inverse bind matrices from BaseSkelton skin when present.
    if let Some(skin) = base_doc.skins().next() {
        let reader = skin.reader(|b| Some(&base_buffers[b.index()]));
        if let Some(ibms) = reader.read_inverse_bind_matrices() {
            for (joint_node, ibm) in skin.joints().zip(ibms) {
                if let Some(&bone_idx) = node_to_bone.get(&joint_node.index()) {
                    bones[bone_idx].inverse_bind_matrix = Mat4::from_cols_array_2d(&ibm).to_cols_array();
                }
            }
        }
    }

    let mut vertices: Vec<SkinnedVertex> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut submeshes: Vec<SubmeshData> = Vec::new();
    let mut materials: Vec<MaterialData> = Vec::new();
    let mut material_index_by_name: HashMap<String, u32> = HashMap::new();

    for part_name in [
        "SK_PC0051_C002.glb",
        "SK_PC0051_F000.glb",
        "SK_PC0051_H000.glb",
    ] {
        let part_path = models_dir.join(part_name);
        let (doc, buffers) = load_glb(&part_path)?;

        let mut local_joint_to_unified: Vec<u16> = Vec::new();
        if let Some(skin) = doc.skins().next() {
            let reader = skin.reader(|b| Some(&buffers[b.index()]));
            let ibms: Vec<[[f32; 4]; 4]> = reader
                .read_inverse_bind_matrices()
                .map(|it| it.collect())
                .unwrap_or_default();

            for (local_idx, joint_node) in skin.joints().enumerate() {
                let jname = joint_node.name().unwrap_or("");
                let unified_idx = bone_name_to_idx.get(jname).copied().unwrap_or(0);
                if let Some(ibm) = ibms.get(local_idx) {
                    bones[unified_idx].inverse_bind_matrix =
                        Mat4::from_cols_array_2d(ibm).to_cols_array();
                }
                local_joint_to_unified.push(unified_idx as u16);
            }
        }

        for mesh in doc.meshes() {
            for prim in mesh.primitives() {
                let mat_name = prim
                    .material()
                    .name()
                    .unwrap_or("MI_PC0051_C002_00_CaBaOp")
                    .to_string();
                let mat_idx = if let Some(&existing) = material_index_by_name.get(&mat_name) {
                    existing
                } else {
                    let json_path = material_json_dir.join(format!("{mat_name}.json"));
                    let Some(mat_data) = parse_material_json(&mat_name, Some(&json_path))? else {
                        continue;
                    };
                    let idx = materials.len() as u32;
                    materials.push(mat_data);
                    material_index_by_name.insert(mat_name, idx);
                    idx
                };

                let reader = prim.reader(|b| Some(&buffers[b.index()]));
                let Some(positions) = reader.read_positions() else {
                    continue;
                };
                let pos_vec: Vec<[f32; 3]> = positions.collect();
                let norm_vec: Vec<[f32; 3]> = reader
                    .read_normals()
                    .map(|it| it.collect())
                    .unwrap_or_else(|| vec![[0.0, 0.0, 1.0]; pos_vec.len()]);
                let uv_vec: Vec<[f32; 2]> = reader
                    .read_tex_coords(0)
                    .map(|tc| tc.into_f32().collect())
                    .unwrap_or_else(|| vec![[0.0, 0.0]; pos_vec.len()]);
                let joints_vec: Vec<[u16; 4]> = reader
                    .read_joints(0)
                    .map(|j| j.into_u16().collect())
                    .unwrap_or_else(|| vec![[0, 0, 0, 0]; pos_vec.len()]);
                let weights_vec: Vec<[f32; 4]> = reader
                    .read_weights(0)
                    .map(|w| w.into_f32().collect())
                    .unwrap_or_else(|| vec![[1.0, 0.0, 0.0, 0.0]; pos_vec.len()]);

                let base_vertex = vertices.len() as u32;
                for i in 0..pos_vec.len() {
                    let raw_j = joints_vec[i];
                    let raw_w = weights_vec[i];
                    let mapped_j = [
                        local_joint_to_unified
                            .get(raw_j[0] as usize)
                            .copied()
                            .unwrap_or(0),
                        local_joint_to_unified
                            .get(raw_j[1] as usize)
                            .copied()
                            .unwrap_or(0),
                        local_joint_to_unified
                            .get(raw_j[2] as usize)
                            .copied()
                            .unwrap_or(0),
                        local_joint_to_unified
                            .get(raw_j[3] as usize)
                            .copied()
                            .unwrap_or(0),
                    ];
                    let w_sum = raw_w[0] + raw_w[1] + raw_w[2] + raw_w[3];
                    let norm_w = if w_sum > 1e-6 {
                        [
                            raw_w[0] / w_sum,
                            raw_w[1] / w_sum,
                            raw_w[2] / w_sum,
                            raw_w[3] / w_sum,
                        ]
                    } else {
                        [1.0, 0.0, 0.0, 0.0]
                    };

                    vertices.push(SkinnedVertex {
                        position: pos_vec[i],
                        normal: norm_vec[i],
                        uv: uv_vec[i],
                        joints: mapped_j,
                        weights: norm_w,
                    });
                }

                let first_index = indices.len() as u32;
                if let Some(prim_indices) = reader.read_indices() {
                    for idx in prim_indices.into_u32() {
                        indices.push(base_vertex + idx);
                    }
                } else {
                    for i in 0..pos_vec.len() as u32 {
                        indices.push(base_vertex + i);
                    }
                }
                let index_count = (indices.len() as u32) - first_index;
                if index_count > 0 {
                    submeshes.push(SubmeshData {
                        material_index: mat_idx,
                        first_index,
                        index_count,
                    });
                }
            }
        }
    }

    let mut primary_clip = load_anim_clip(primary_anim_glb, &bone_name_to_idx)?;
    if primary_clip.name.is_empty() {
        primary_clip.name = "top".to_string();
    } else {
        primary_clip.name = "top".to_string();
    }
    let mut clips = vec![primary_clip];
    for &(clip_name, clip_path) in extra_named_clips {
        if clip_path.is_file() {
            if let Ok(mut clip) = load_anim_clip(clip_path, &bone_name_to_idx) {
                clip.name = clip_name.to_string();
                clips.push(clip);
            }
        }
    }

    Ok(CharacterBundle {
        bones,
        vertices,
        indices,
        submeshes,
        materials,
        clips,
    })
}

fn load_anim_clip(
    anim_glb_path: &Path,
    bone_name_to_idx: &HashMap<String, usize>,
) -> Result<AnimClip, GlbBakeError> {
    let (doc, buffers) = load_glb(anim_glb_path)?;
    let anim = doc
        .animations()
        .next()
        .ok_or_else(|| GlbBakeError::MissingAnimation(anim_glb_path.display().to_string()))?;

    let mut tracks = Vec::new();
    let mut duration_sec = 0.0f32;

    for channel in anim.channels() {
        let target = channel.target();
        let node = target.node();
        let Some(node_name) = node.name() else {
            continue;
        };
        let Some(&bone_idx) = bone_name_to_idx.get(node_name) else {
            continue;
        };
        let reader = channel.reader(|b| Some(&buffers[b.index()]));
        let Some(inputs) = reader.read_inputs() else {
            continue;
        };
        let times: Vec<f32> = inputs.collect();
        if let Some(&last_t) = times.last() {
            duration_sec = duration_sec.max(last_t);
        }
        let Some(outputs) = reader.read_outputs() else {
            continue;
        };

        match outputs {
            ReadOutputs::Translations(iter) => {
                let mut values = Vec::with_capacity(times.len() * 3);
                for v in iter {
                    values.extend_from_slice(&v);
                }
                tracks.push(AnimTrack {
                    bone_index: bone_idx as u32,
                    property: TrackProperty::Translation,
                    times,
                    values,
                });
            }
            ReadOutputs::Rotations(iter) => {
                let mut values = Vec::with_capacity(times.len() * 4);
                for r in iter.into_f32() {
                    let q = Quat::from_array(r).normalize();
                    values.extend_from_slice(&q.to_array());
                }
                tracks.push(AnimTrack {
                    bone_index: bone_idx as u32,
                    property: TrackProperty::Rotation,
                    times,
                    values,
                });
            }
            ReadOutputs::Scales(iter) => {
                let mut values = Vec::with_capacity(times.len() * 3);
                for s in iter {
                    values.extend_from_slice(&s);
                }
                tracks.push(AnimTrack {
                    bone_index: bone_idx as u32,
                    property: TrackProperty::Scale,
                    times,
                    values,
                });
            }
            ReadOutputs::MorphTargetWeights(_) => {}
        }
    }

    Ok(AnimClip {
        name: anim.name().unwrap_or("CampTopLoop").to_string(),
        duration_sec,
        tracks,
    })
}
