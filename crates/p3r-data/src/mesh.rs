use glam::Mat4;

#[derive(Debug, Clone, PartialEq)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub bind_local: Mat4,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub material: String,
    pub first_index: u32,
    pub index_count: u32,
}

#[derive(Debug, Clone)]
pub struct SkinnedMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uv0: Vec<[f32; 2]>,
    /// xyz + handedness; empty when the glb has no TANGENT attribute.
    pub tangents: Vec<[f32; 4]>,
    /// `_UE_COLOR_0` as unit floats; empty when the glb has none.
    pub colors: Vec<[f32; 4]>,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
    pub sections: Vec<Section>,
    pub bones: Vec<Bone>,
    pub inverse_bind: Vec<Mat4>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MeshError {
    #[error("glb parse: {0}")]
    Parse(String),
    #[error("no skinned mesh in the file")]
    NoSkin,
    #[error("primitive has no positions")]
    NoPositions,
    #[error("primitive {primitive}: joint index {joint} is outside the skin")]
    JointOutOfRange { primitive: usize, joint: u16 },
    #[error("vertex {vertex} has zero skin weights")]
    ZeroWeights { vertex: usize },
    #[error("vertex {vertex} has a negative or non-finite skin weight")]
    BadWeights { vertex: usize },
    #[error("primitive {primitive}: triangle index {index} is outside its {vertices} vertices")]
    IndexOutOfRange { primitive: usize, index: u32, vertices: usize },
}

/// Checks every cross-reference of the glTF JSON before anything reads through it: the gltf crate's
/// validation and readers index into arrays and panic on a bad index.
fn precheck(root: &gltf::json::Root) -> Result<(), String> {
    let (na, nbv, nbuf, nn, nm, nsk, nmat) =
        (root.accessors.len(), root.buffer_views.len(), root.buffers.len(), root.nodes.len(), root.meshes.len(), root.skins.len(), root.materials.len());
    let chk = |what: &str, idx: usize, limit: usize| if idx < limit { Ok(()) } else { Err(format!("{what} index {idx} is outside 0..{limit}")) };
    for a in &root.accessors {
        if let Some(v) = &a.buffer_view {
            chk("accessor.bufferView", v.value(), nbv)?;
        }
    }
    for v in &root.buffer_views {
        chk("bufferView.buffer", v.buffer.value(), nbuf)?;
    }
    for mesh in &root.meshes {
        for p in &mesh.primitives {
            for acc in p.attributes.values() {
                chk("primitive attribute accessor", acc.value(), na)?;
            }
            if let Some(i) = &p.indices {
                chk("primitive.indices", i.value(), na)?;
            }
            if let Some(mt) = &p.material {
                chk("primitive.material", mt.value(), nmat)?;
            }
        }
    }
    for s in &root.skins {
        for j in &s.joints {
            chk("skin.joint", j.value(), nn)?;
        }
        if let Some(i) = &s.inverse_bind_matrices {
            chk("skin.inverseBindMatrices", i.value(), na)?;
        }
    }
    for n in &root.nodes {
        if let Some(m) = &n.mesh {
            chk("node.mesh", m.value(), nm)?;
        }
        if let Some(s) = &n.skin {
            chk("node.skin", s.value(), nsk)?;
        }
        for c in n.children.iter().flatten() {
            chk("node.child", c.value(), nn)?;
        }
    }
    for an in &root.animations {
        for s in &an.samplers {
            chk("sampler.input", s.input.value(), na)?;
            chk("sampler.output", s.output.value(), na)?;
        }
        for c in &an.channels {
            chk("channel.sampler", c.sampler.value(), an.samplers.len())?;
            chk("channel.target.node", c.target.node.value(), nn)?;
        }
    }
    Ok(())
}

/// glTF import that tolerates only unknown vertex-attribute *names* (Unreal writes `_UE_COLOR_0`):
/// a validation error that is `Invalid` and sits on an attribute key. Every other error is an error.
pub(crate) fn import_lenient(bytes: &[u8]) -> Result<(gltf::Document, Vec<gltf::buffer::Data>), String> {
    use gltf::json::validation::{Error, Validate};
    let g = gltf::Gltf::from_slice_without_validation(bytes).map_err(|e| e.to_string())?;
    let root = g.document.clone().into_json();
    precheck(&root)?;
    let mut errors = Vec::new();
    root.validate(&root, gltf::json::Path::new, &mut |path, err| {
        let p = path().to_string();
        if !(p.contains("attributes[") && matches!(err, Error::Invalid)) {
            errors.push(format!("{p}: {err}"));
        }
    });
    if !errors.is_empty() {
        return Err(format!("invalid glTF: {}", errors.join("; ")));
    }
    let buffers = gltf::import_buffers(&g.document, None, g.blob).map_err(|e| e.to_string())?;
    Ok((g.document, buffers))
}

/// Accessor index of `_UE_COLOR_0` for one primitive. The gltf crate drops attribute names it does
/// not know, so the name is read from the glb's JSON chunk directly.
fn ue_color_accessor(glb: &[u8], mesh: usize, prim: usize) -> Option<usize> {
    let len = u32::from_le_bytes(glb.get(12..16)?.try_into().ok()?) as usize;
    let json: serde_json::Value = serde_json::from_slice(glb.get(20..20 + len)?).ok()?;
    json.pointer(&format!("/meshes/{mesh}/primitives/{prim}/attributes/_UE_COLOR_0"))?.as_u64().map(|a| a as usize)
}

impl SkinnedMesh {
    /// Merges the primitives of the first skinned mesh node. Weights are normalised to sum to 1;
    /// a vertex whose weights sum to zero is an error.
    pub fn from_glb(bytes: &[u8]) -> Result<SkinnedMesh, MeshError> {
        let (doc, buffers) = import_lenient(bytes).map_err(MeshError::Parse)?;
        let node = doc.nodes().find(|n| n.mesh().is_some() && n.skin().is_some()).ok_or(MeshError::NoSkin)?;
        let (mesh, skin) = (node.mesh().unwrap(), node.skin().unwrap());

        // Parent of every node, to turn the skin's joint nodes into a bone list with joint-index parents.
        let mut parent_of = std::collections::HashMap::new();
        for n in doc.nodes() {
            for c in n.children() {
                parent_of.insert(c.index(), n.index());
            }
        }
        let joint_nodes: Vec<gltf::Node> = skin.joints().collect();
        let joint_index: std::collections::HashMap<usize, usize> = joint_nodes.iter().enumerate().map(|(i, n)| (n.index(), i)).collect();
        let bones: Vec<Bone> = joint_nodes
            .iter()
            .map(|n| Bone {
                name: n.name().unwrap_or("").to_string(),
                parent: parent_of.get(&n.index()).and_then(|p| joint_index.get(p)).copied(),
                bind_local: Mat4::from_cols_array_2d(&n.transform().matrix()),
            })
            .collect();
        let inverse_bind: Vec<Mat4> = match skin.reader(|b| Some(&buffers[b.index()])).read_inverse_bind_matrices() {
            Some(it) => it.map(|m| Mat4::from_cols_array_2d(&m)).collect(),
            None => vec![Mat4::IDENTITY; bones.len()],
        };

        let mut out = SkinnedMesh {
            positions: vec![],
            normals: vec![],
            uv0: vec![],
            tangents: vec![],
            colors: vec![],
            joints: vec![],
            weights: vec![],
            indices: vec![],
            sections: vec![],
            bones,
            inverse_bind,
        };
        for (pi, prim) in mesh.primitives().enumerate() {
            let r = prim.reader(|b| Some(&buffers[b.index()]));
            let pos: Vec<[f32; 3]> = r.read_positions().ok_or(MeshError::NoPositions)?.collect();
            let n = pos.len();
            let base = out.positions.len() as u32;
            let joints: Vec<[u16; 4]> = r.read_joints(0).map(|j| j.into_u16().collect()).ok_or(MeshError::NoSkin)?;
            let weights: Vec<[f32; 4]> = r.read_weights(0).map(|w| w.into_f32().collect()).ok_or(MeshError::NoSkin)?;
            if joints.len() != n || weights.len() != n {
                return Err(MeshError::Parse(format!("primitive {pi}: {n} positions but {} joints and {} weights", joints.len(), weights.len())));
            }
            for v in 0..n {
                if weights[v].iter().any(|w| !w.is_finite() || *w < 0.0) {
                    return Err(MeshError::BadWeights { vertex: out.positions.len() + v });
                }
                let sum: f32 = weights[v].iter().sum();
                if !(sum > 0.0) {
                    return Err(MeshError::ZeroWeights { vertex: out.positions.len() + v });
                }
                for k in 0..4 {
                    if weights[v][k] > 0.0 && joints[v][k] as usize >= out.bones.len() {
                        return Err(MeshError::JointOutOfRange { primitive: pi, joint: joints[v][k] });
                    }
                }
                let w = weights[v];
                out.weights.push([w[0] / sum, w[1] / sum, w[2] / sum, w[3] / sum]);
            }
            out.joints.extend(joints);
            let normals = r.read_normals().map(|i| i.collect::<Vec<_>>()).unwrap_or_else(|| vec![[0.0; 3]; n]);
            let uvs = r.read_tex_coords(0).map(|t| t.into_f32().collect::<Vec<_>>()).unwrap_or_else(|| vec![[0.0; 2]; n]);
            if normals.len() != n || uvs.len() != n {
                return Err(MeshError::Parse(format!("primitive {pi}: {n} positions but {} normals and {} uvs", normals.len(), uvs.len())));
            }
            out.normals.extend(normals);
            out.uv0.extend(uvs);
            // Optional attributes must be present on every primitive or on none, so the vectors stay vertex-aligned.
            let tangents: Option<Vec<[f32; 4]>> = r.read_tangents().map(|t| t.collect());
            let colors: Option<Vec<[f32; 4]>> = match ue_color_accessor(bytes, mesh.index(), pi).and_then(|a| doc.accessors().nth(a)) {
                Some(acc) => {
                    use gltf::accessor::{DataType, Dimensions, Iter};
                    let get = |b: gltf::Buffer| Some(&buffers[b.index()][..]);
                    let bad = || MeshError::Parse(format!("primitive {pi}: unreadable _UE_COLOR_0"));
                    if acc.dimensions() != Dimensions::Vec4 {
                        return Err(bad());
                    }
                    Some(match (acc.data_type(), acc.normalized()) {
                        (DataType::U8, true) => Iter::<[u8; 4]>::new(acc, get).ok_or_else(bad)?.map(|c| c.map(|x| x as f32 / 255.0)).collect(),
                        (DataType::F32, _) => Iter::<[f32; 4]>::new(acc, get).ok_or_else(bad)?.collect(),
                        _ => return Err(bad()),
                    })
                }
                None => None,
            };
            for (name, got, have) in [("TANGENT", tangents.as_ref().map(Vec::len), &out.tangents), ("_UE_COLOR_0", colors.as_ref().map(Vec::len), &out.colors)] {
                match got {
                    Some(l) if l != n => return Err(MeshError::Parse(format!("primitive {pi}: {n} positions but {l} {name}"))),
                    Some(_) if have.len() != out.positions.len() => return Err(MeshError::Parse(format!("primitive {pi}: {name} present only on later primitives"))),
                    None if !have.is_empty() => return Err(MeshError::Parse(format!("primitive {pi}: {name} missing but present on earlier primitives"))),
                    _ => {}
                }
            }
            out.tangents.extend(tangents.unwrap_or_default());
            out.colors.extend(colors.unwrap_or_default());
            let raw: Vec<u32> = match r.read_indices() {
                Some(i) => i.into_u32().collect(),
                None => (0..n as u32).collect(),
            };
            if let Some(&bad) = raw.iter().find(|&&x| x as usize >= n) {
                return Err(MeshError::IndexOutOfRange { primitive: pi, index: bad, vertices: n });
            }
            let idx: Vec<u32> = raw.into_iter().map(|x| x + base).collect();
            out.sections.push(Section {
                material: prim.material().name().unwrap_or("").to_string(),
                first_index: out.indices.len() as u32,
                index_count: idx.len() as u32,
            });
            out.indices.extend(idx);
            out.positions.extend(pos);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    fn two_bones() -> Vec<BoneSpec> {
        vec![
            BoneSpec { name: "Root", parent: None, translation: [0.0, 0.0, 0.0] },
            BoneSpec { name: "Arm", parent: Some(0), translation: [0.0, 1.0, 0.0] },
        ]
    }
    fn spec() -> SkinSpec {
        SkinSpec {
            bones: two_bones(),
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            joints: vec![[0, 0, 0, 0], [0, 1, 0, 0], [1, 0, 0, 0]],
            weights: vec![[1.0, 0.0, 0.0, 0.0], [0.5, 0.5, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]],
            with_skin: true,
        }
    }

    #[test]
    fn one_triangle_skinned_mesh_roundtrips() {
        let m = SkinnedMesh::from_glb(&skinned_glb(&spec())).unwrap();
        assert_eq!(m.positions.len(), 3);
        assert_eq!(m.indices, vec![0, 1, 2]);
        assert_eq!(m.bones.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Root", "Arm"]);
        assert_eq!(m.bones[1].parent, Some(0));
        assert_eq!(m.inverse_bind.len(), 2);
        assert_eq!(m.sections, vec![Section { material: "M_Test".into(), first_index: 0, index_count: 3 }]);
        assert_eq!(m.joints[1], [0, 1, 0, 0]);
    }
    #[test]
    fn rejects_mesh_without_skin() {
        let mut s = spec();
        s.with_skin = false;
        assert_eq!(SkinnedMesh::from_glb(&skinned_glb(&s)).unwrap_err(), MeshError::NoSkin);
    }
    #[test]
    fn rejects_joint_index_out_of_range() {
        let mut s = spec();
        s.joints[2] = [7, 0, 0, 0];
        assert_eq!(
            SkinnedMesh::from_glb(&skinned_glb(&s)).unwrap_err(),
            MeshError::JointOutOfRange { primitive: 0, joint: 7 }
        );
    }
    #[test]
    fn weights_are_normalised_and_zero_weights_rejected() {
        let mut s = spec();
        s.weights[1] = [1.0, 1.0, 0.0, 0.0];
        let m = SkinnedMesh::from_glb(&skinned_glb(&s)).unwrap();
        assert_eq!(m.weights[1], [0.5, 0.5, 0.0, 0.0]);
        let mut z = spec();
        z.weights[2] = [0.0; 4];
        assert_eq!(SkinnedMesh::from_glb(&skinned_glb(&z)).unwrap_err(), MeshError::ZeroWeights { vertex: 2 });
    }
    fn glb_ok() -> Vec<u8> {
        skinned_glb(&spec())
    }
    #[test]
    fn hostile_accessor_indices_are_errors_not_panics() {
        for (from, to) in [(r#""JOINTS_0":2"#, r#""JOINTS_0":99"#), (r#""POSITION":0"#, r#""POSITION":99"#), (r#""indices":1"#, r#""indices":99"#)] {
            let g = mutate_json(&glb_ok(), |j| j.replace(from, to));
            assert!(matches!(SkinnedMesh::from_glb(&g), Err(MeshError::Parse(_))), "{from} -> {to}");
        }
    }
    #[test]
    fn mismatched_attribute_counts_are_errors_not_panics() {
        let weights_short = mutate_json(&glb_ok(), |j| j.replace(r#""componentType":5126,"count":3,"type":"VEC4""#, r#""componentType":5126,"count":2,"type":"VEC4""#));
        assert!(matches!(SkinnedMesh::from_glb(&weights_short), Err(MeshError::Parse(_))));
        let joints_short = mutate_json(&glb_ok(), |j| j.replace(r#""componentType":5121,"count":3,"type":"VEC4""#, r#""componentType":5121,"count":2,"type":"VEC4""#));
        assert!(matches!(SkinnedMesh::from_glb(&joints_short), Err(MeshError::Parse(_))));
    }
    #[test]
    fn triangle_index_beyond_vertices_is_an_error() {
        // indices u16 [0, 1, 2] -> [0, 1, 500]
        let g = patch_bytes(&glb_ok(), &[0, 0, 1, 0, 2, 0], &[0, 0, 1, 0, 0xF4, 0x01]);
        assert_eq!(
            SkinnedMesh::from_glb(&g).unwrap_err(),
            MeshError::IndexOutOfRange { primitive: 0, index: 500, vertices: 3 }
        );
    }
    #[test]
    fn non_finite_or_negative_weights_are_errors() {
        for bad in [f32::INFINITY, f32::NAN, -0.5] {
            let mut s = spec();
            s.weights[1] = [bad, 0.0, 0.0, 0.0];
            assert_eq!(SkinnedMesh::from_glb(&skinned_glb(&s)).unwrap_err(), MeshError::BadWeights { vertex: 1 }, "{bad}");
        }
    }
    #[test]
    fn garbage_is_a_parse_error() {
        assert!(matches!(SkinnedMesh::from_glb(b"nope"), Err(MeshError::Parse(_))));
    }

    #[test]
    fn makoto_body_matches_mesh_json() {
        let Some(p) = real_pack() else { return };
        let m = SkinnedMesh::from_glb(&p.read("Xrd777/Characters/Player/PC0051/Models/SK_PC0051_C002.glb").unwrap()).unwrap();
        assert_eq!(m.bones.len(), 166);
        // mesh.json LOD0: 19762 vertices, 25746 triangles
        assert_eq!(m.indices.len(), 25746 * 3);
        // The glb has fewer vertices than UE (19551 observed): the exporter merges duplicates. Triangles are exact.
        assert!((19000..=19762).contains(&m.positions.len()), "{}", m.positions.len());
        let names: Vec<&str> = m.sections.iter().map(|s| s.material.as_str()).collect();
        for want in ["MI_PC0051_C002_00_CaRtOp", "MI_PC0051_C002_00_CaBaOp", "MI_PC0051_OlOpCamp"] {
            assert!(names.contains(&want), "{want} not in {names:?}");
        }
    }
}

#[cfg(test)]
mod attr_tests {
    use super::*;

    #[test]
    fn synthetic_mesh_without_optional_attributes_has_empty_vectors() {
        use crate::testutil::*;
        let s = SkinSpec {
            bones: vec![BoneSpec { name: "Root", parent: None, translation: [0.0; 3] }],
            positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            joints: vec![[0; 4]; 3],
            weights: vec![[1.0, 0.0, 0.0, 0.0]; 3],
            with_skin: true,
        };
        let m = SkinnedMesh::from_glb(&skinned_glb(&s)).unwrap();
        assert!(m.tangents.is_empty() && m.colors.is_empty());
    }

    #[test]
    fn real_makoto_mesh_has_aligned_tangents_and_colors() {
        let Some(pack) = crate::testutil::real_pack() else { return };
        let m = SkinnedMesh::from_glb(&pack.read("Xrd777/Characters/Player/PC0051/Models/SK_PC0051_C002.glb").unwrap()).unwrap();
        assert_eq!(m.tangents.len(), m.positions.len());
        assert_eq!(m.colors.len(), m.positions.len());
        assert!(m.colors.iter().flatten().all(|c| (0.0..=1.0).contains(c)));
        let len: f32 = m.tangents[0][..3].iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((len - 1.0).abs() < 1e-2, "tangent length {len}");
    }
}
