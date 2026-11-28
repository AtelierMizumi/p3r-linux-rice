//! CPU-side construction of the vertex stream and bone texel buffer the game's skinned vertex
//! shader reads. Everything is derived from what the shader declares (`SpirvInfo`) and from the
//! glb; nothing here touches Vulkan.
use p3r_data::{pose::Pose, ScalarKind, SkinnedMesh, SpirvInfo};

/// UE units are centimetres; the pak-derived glb is in metres.
pub const UE_CM_PER_M: f32 = 100.0;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum StreamError {
    #[error("shader input at location {location} ({kind:?} x{components}) has no source in the mesh")]
    NoSource { location: u32, kind: ScalarKind, components: u32 },
    #[error("shader input at location {location} is {kind:?} x{components}, expected {expected}")]
    WrongShape { location: u32, kind: ScalarKind, components: u32, expected: &'static str },
    #[error("vertex {vertex} uses bone {bone} but the pose has {bones} bones")]
    BoneOutOfRange { vertex: usize, bone: u16, bones: usize },
    #[error("mesh attribute '{0}' is empty but the shader reads it")]
    MissingAttribute(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttrFormat {
    F32x2,
    F32x3,
    F32x4,
    U32x4,
}
impl AttrFormat {
    pub fn size(self) -> u32 {
        match self {
            AttrFormat::F32x2 => 8,
            AttrFormat::F32x3 => 12,
            AttrFormat::F32x4 | AttrFormat::U32x4 => 16,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VertexStream {
    pub bytes: Vec<u8>,
    pub stride: u32,
    /// (shader location, format, byte offset)
    pub attrs: Vec<(u32, AttrFormat, u32)>,
    pub vertex_count: usize,
    /// Locations fed with an identity value rather than mesh data, with the reason.
    pub identity_fed: Vec<(u32, &'static str)>,
}

fn expect(location: u32, kind: ScalarKind, components: u32, want_kind: ScalarKind, want_n: u32, expected: &'static str) -> Result<(), StreamError> {
    if kind == want_kind && components == want_n {
        Ok(())
    } else {
        Err(StreamError::WrongShape { location, kind, components, expected })
    }
}

/// Role of each vertex-factory attribute *slot* (the number in the shader's `ATTRIBUTE_n` name,
/// stable across permutations, unlike locations), read off the vertex shader's arithmetic:
/// 0 position, 1 tangent (xyz), 2 shading normal with the basis sign in w (the pixel shader normalises the
/// vector the vertex shader builds from slot 2), 3 and 14 bone ids, 4 and 15 bone weights,
/// 5 uv0, 11 added to the position before skinning, 12 added after, 13 vertex colour.
pub fn build_vertex_stream(mesh: &SkinnedMesh, bones: usize, shader: &SpirvInfo) -> Result<VertexStream, StreamError> {
    let n = mesh.positions.len();
    for (v, j) in mesh.joints.iter().enumerate() {
        for k in 0..4 {
            if mesh.weights[v][k] > 0.0 && j[k] as usize >= bones {
                return Err(StreamError::BoneOutOfRange { vertex: v, bone: j[k], bones });
            }
        }
    }
    let mut attrs = Vec::new();
    let mut roles = Vec::new();
    let mut identity_fed = Vec::new();
    let mut stride = 0u32;
    for i in &shader.inputs {
        let s = i.semantic;
        let (fmt, want_kind, want_n, shape) = match s {
            0 => (AttrFormat::F32x4, ScalarKind::Float, 4, "float x4"),
            1 => (AttrFormat::F32x3, ScalarKind::Float, 3, "float x3"),
            2 | 4 | 15 | 13 => (AttrFormat::F32x4, ScalarKind::Float, 4, "float x4"),
            3 | 14 => (AttrFormat::U32x4, ScalarKind::Uint, 4, "uint x4"),
            5 => (AttrFormat::F32x2, ScalarKind::Float, 2, "float x2"),
            11 | 12 => (AttrFormat::F32x3, ScalarKind::Float, 3, "float x3"),
            _ => return Err(StreamError::NoSource { location: i.location, kind: i.kind, components: i.components }),
        };
        expect(i.location, i.kind, i.components, want_kind, want_n, shape)?;
        match s {
            1 | 2 if mesh.tangents.len() != n => return Err(StreamError::MissingAttribute("TANGENT")),
            2 if mesh.normals.iter().any(|v| v.iter().map(|c| c * c).sum::<f32>() < 1e-12) => return Err(StreamError::MissingAttribute("NORMAL")),
            13 if mesh.colors.len() != n => return Err(StreamError::MissingAttribute("_UE_COLOR_0")),
            14 | 15 => identity_fed.push((i.location, "second influence set: the glb carries 4 influences, so ids and weights are 0")),
            11 | 12 => identity_fed.push((i.location, "additive pre/post-skin offset: 0 is the identity")),
            _ => {}
        }
        attrs.push((i.location, fmt, stride));
        roles.push(s);
        stride += fmt.size();
    }
    let mut bytes = Vec::with_capacity(n * stride as usize);
    let f = |b: &mut Vec<u8>, xs: &[f32]| xs.iter().for_each(|x| b.extend_from_slice(&x.to_le_bytes()));
    let u = |b: &mut Vec<u8>, xs: &[u32]| xs.iter().for_each(|x| b.extend_from_slice(&x.to_le_bytes()));
    for v in 0..n {
        for &s in &roles {
            match s {
                0 => {
                    let p = mesh.positions[v];
                    f(&mut bytes, &[p[0] * UE_CM_PER_M, p[1] * UE_CM_PER_M, p[2] * UE_CM_PER_M, 1.0]);
                }
                1 => f(&mut bytes, &mesh.tangents[v][..3]),
                2 => {
                    let (n, t) = (mesh.normals[v], mesh.tangents[v]);
                    f(&mut bytes, &[n[0], n[1], n[2], t[3]]);
                }
                3 => u(&mut bytes, &mesh.joints[v].map(u32::from)),
                14 => u(&mut bytes, &[0; 4]),
                4 => f(&mut bytes, &mesh.weights[v]),
                15 => f(&mut bytes, &[0.0; 4]),
                5 => f(&mut bytes, &mesh.uv0[v]),
                11 | 12 => f(&mut bytes, &[0.0; 3]),
                13 => f(&mut bytes, &mesh.colors[v]),
                _ => unreachable!("rejected above"),
            }
        }
    }
    Ok(VertexStream { bytes, stride, attrs, vertex_count: n, identity_fed })
}

/// Three vec4 rows per bone, in the order the shader reads them: the shader computes
/// `x' = row0.xyz . p + row0.w`, so each bone is the top three rows of its 4x4 skin matrix with the
/// translation in `.w`, scaled to UE centimetres.
pub fn bone_texels(pose: &Pose) -> Vec<[f32; 4]> {
    let mut out = Vec::with_capacity(pose.skin.len() * 3);
    for m in &pose.skin {
        let c = m.to_cols_array_2d();
        for r in 0..3 {
            out.push([c[0][r], c[1][r], c[2][r], c[3][r] * UE_CM_PER_M]);
        }
    }
    out
}

/// `Mat4` version used by tests and the CPU reference of the vertex shader.
pub fn apply_texel_rows(rows: &[[f32; 4]; 3], p_cm: [f32; 3]) -> [f32; 3] {
    let d = |r: &[f32; 4]| r[0] * p_cm[0] + r[1] * p_cm[1] + r[2] * p_cm[2] + r[3];
    [d(&rows[0]), d(&rows[1]), d(&rows[2])]
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Mat4;
    use p3r_data::{Input, Stage};

    fn mesh(tangents: bool, colors: bool) -> SkinnedMesh {
        SkinnedMesh {
            positions: vec![[0.01, 0.02, 0.03], [1.0, 0.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 2],
            uv0: vec![[0.25, 0.5]; 2],
            tangents: if tangents { vec![[1.0, 0.0, 0.0, 1.0]; 2] } else { vec![] },
            colors: if colors { vec![[1.0, 0.5, 0.0, 1.0]; 2] } else { vec![] },
            joints: vec![[1, 0, 0, 0], [0, 1, 0, 0]],
            weights: vec![[1.0, 0.0, 0.0, 0.0], [0.5, 0.5, 0.0, 0.0]],
            indices: vec![0, 1, 0],
            sections: vec![],
            bones: vec![],
            inverse_bind: vec![],
        }
    }
    fn shader(locs: &[(u32, ScalarKind, u32)]) -> SpirvInfo {
        SpirvInfo {
            stage: Stage::Vertex,
            inputs: locs.iter().map(|&(semantic, kind, components)| Input { location: semantic, semantic, kind, components }).collect(),
            output_locations: vec![],
            descriptors: vec![],
        }
    }
    use ScalarKind::*;

    #[test]
    fn position_is_in_centimetres_with_w_one_and_layout_follows_shader() {
        let s = shader(&[(0, Float, 4), (3, Uint, 4), (4, Float, 4)]);
        let vs = build_vertex_stream(&mesh(true, true), 2, &s).unwrap();
        assert_eq!(vs.stride, 48);
        assert_eq!(vs.attrs, vec![(0, AttrFormat::F32x4, 0), (3, AttrFormat::U32x4, 16), (4, AttrFormat::F32x4, 32)]);
        let f = |o: usize| f32::from_le_bytes(vs.bytes[o..o + 4].try_into().unwrap());
        assert!((f(0) - 1.0).abs() < 1e-5 && (f(4) - 2.0).abs() < 1e-5 && (f(8) - 3.0).abs() < 1e-5 && f(12) == 1.0);
        assert_eq!(u32::from_le_bytes(vs.bytes[16..20].try_into().unwrap()), 1);
    }

    #[test]
    fn fails_when_shader_input_has_no_source() {
        let s = shader(&[(99, Float, 4)]);
        assert_eq!(build_vertex_stream(&mesh(true, true), 2, &s).unwrap_err(), StreamError::NoSource { location: 99, kind: Float, components: 4 });
    }

    #[test]
    fn slot_2_is_the_normal_with_handedness_and_slot_1_the_tangent() {
        // The game's pixel shader normalises TEXCOORD11, which the vertex shader builds from ATTRIBUTE_2:
        // ATTRIBUTE_2 is the shading normal (w = basis sign) and ATTRIBUTE_1 the tangent.
        let mut m = mesh(true, true);
        m.normals = vec![[0.0, 0.0, 1.0]; 2];
        m.tangents = vec![[1.0, 0.0, 0.0, -1.0]; 2];
        let s = shader(&[(1, Float, 3), (2, Float, 4)]);
        let vs = build_vertex_stream(&m, 2, &s).unwrap();
        let f = |o: usize| f32::from_le_bytes(vs.bytes[o..o + 4].try_into().unwrap());
        assert_eq!([f(0), f(4), f(8)], [1.0, 0.0, 0.0]); // slot 1 = tangent xyz
        assert_eq!([f(12), f(16), f(20), f(24)], [0.0, 0.0, 1.0, -1.0]); // slot 2 = normal xyz, tangent.w
    }

    #[test]
    fn zero_length_normals_are_rejected_not_fed_to_the_shader() {
        let mut m = mesh(true, true);
        m.normals[1] = [0.0; 3];
        assert_eq!(build_vertex_stream(&m, 2, &shader(&[(2, Float, 4)])).unwrap_err(), StreamError::MissingAttribute("NORMAL"));
    }

    #[test]
    fn fails_on_shape_mismatch() {
        let s = shader(&[(3, Float, 4)]);
        assert!(matches!(build_vertex_stream(&mesh(true, true), 2, &s), Err(StreamError::WrongShape { location: 3, .. })));
    }

    #[test]
    fn fails_when_tangent_or_color_needed_but_absent() {
        assert_eq!(build_vertex_stream(&mesh(false, true), 2, &shader(&[(2, Float, 4)])).unwrap_err(), StreamError::MissingAttribute("TANGENT"));
        assert_eq!(build_vertex_stream(&mesh(true, false), 2, &shader(&[(13, Float, 4)])).unwrap_err(), StreamError::MissingAttribute("_UE_COLOR_0"));
    }

    #[test]
    fn rejects_bone_beyond_pose() {
        assert_eq!(build_vertex_stream(&mesh(true, true), 1, &shader(&[(0, Float, 4)])).unwrap_err(), StreamError::BoneOutOfRange { vertex: 0, bone: 1, bones: 1 });
    }

    #[test]
    fn second_influence_set_and_offsets_are_zero_and_reported() {
        let s = shader(&[(14, Uint, 4), (15, Float, 4), (11, Float, 3)]);
        let vs = build_vertex_stream(&mesh(true, true), 2, &s).unwrap();
        assert!(vs.bytes.iter().all(|b| *b == 0));
        assert_eq!(vs.identity_fed.iter().map(|x| x.0).collect::<Vec<_>>(), vec![14, 15, 11]);
    }

    #[test]
    fn bone_texels_are_three_rows_with_translation_in_w_in_cm() {
        let m = Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2) * Mat4::from_translation(glam::Vec3::new(0.0, 0.0, 0.0));
        let t = Mat4::from_translation(glam::Vec3::new(0.1, 0.2, 0.3));
        let pose = Pose { skin: vec![t * m], unanimated: vec![] };
        let tx = bone_texels(&pose);
        assert_eq!(tx.len(), 3);
        let rows = [tx[0], tx[1], tx[2]];
        let got = apply_texel_rows(&rows, [100.0, 0.0, 0.0]);
        // CPU reference in metres, then to cm
        let want = (t * m).transform_point3(glam::Vec3::new(1.0, 0.0, 0.0)) * 100.0;
        for k in 0..3 {
            assert!((got[k] - want[k]).abs() < 1e-3, "{k}: {} vs {}", got[k], want[k]);
        }
    }
}

#[cfg(test)]
mod real_assets {
    use super::*;
    use p3r_data::{pose_at, reflect, Pack};

    fn pack() -> Option<Pack> {
        let dir = std::env::var("P3R_PACK_DIR").unwrap_or_else(|_| format!("{}/.local/share/p3r-desktop/pack-dev", std::env::var("HOME").unwrap_or_default()));
        match Pack::open(std::path::Path::new(&dir)) {
            Ok(p) => Some(p),
            Err(e) => {
                assert!(std::env::var("P3R_REQUIRE_ASSETS").as_deref() != Ok("1"), "P3R_REQUIRE_ASSETS=1 but pack unusable: {e}");
                eprintln!("SKIPPED: {e}");
                None
            }
        }
    }

    #[test]
    fn real_makoto_streams_match_the_real_skinned_vertex_shader() {
        let Some(pack) = pack() else { return };
        let vs = reflect(&pack.read("shaders/MB_CH_CaBaOp/Vertex_fd0df1de34f7.spv").unwrap()).unwrap();
        for name in ["C002", "F000", "H000"] {
            let mesh = SkinnedMesh::from_glb(&pack.read(&format!("Xrd777/Characters/Player/PC0051/Models/SK_PC0051_{name}.glb")).unwrap()).unwrap();
            let pose = pose_at(&mesh, None, 0.0);
            let s = build_vertex_stream(&mesh, pose.skin.len(), &vs).unwrap();
            assert_eq!(s.vertex_count, mesh.positions.len());
            assert_eq!(s.stride, 4 * 4 + 12 + 16 + 16 + 16 + 16 + 16 + 8 + 12 + 12 + 16, "{name}");
            assert_eq!(s.bytes.len(), s.vertex_count * s.stride as usize);
            assert_eq!(bone_texels(&pose).len(), mesh.bones.len() * 3);
        }
    }

    #[test]
    fn glb_carries_no_second_influence_set() {
        // The shader supports 8 influences; the glb exporter writes JOINTS_1 when a mesh has them.
        let Some(pack) = pack() else { return };
        for name in ["C002", "F000", "H000"] {
            let b = pack.read(&format!("Xrd777/Characters/Player/PC0051/Models/SK_PC0051_{name}.glb")).unwrap();
            let len = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
            let json = String::from_utf8_lossy(&b[20..20 + len]).to_string();
            assert!(!json.contains("JOINTS_1"), "{name} has a second influence set the stream would drop");
        }
    }
}
