//! Constant buffers for the game's camp-character shaders. Only slots whose role is established
//! (from the shader arithmetic or from the material's expression set) are written, each with its
//! role and confidence; `CBuffer::missing` lists slots a shader reads that nothing filled.
use glam::{Mat4, Vec3, Vec4};
use p3r_data::{MaterialBuffer, UniformReads};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confidence {
    /// The slot's content follows from a decoded expression set.
    Asset,
    /// The role follows from how the shader uses the slot, no table names it.
    Arithmetic,
    /// A neutral value for a slot whose meaning is only partly clear (listed in unknown.json).
    Neutral,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CBuffer {
    pub words: Vec<[f32; 4]>,
    pub filled: BTreeMap<u32, (&'static str, Confidence)>,
}

impl CBuffer {
    pub fn new(vec4s: usize) -> Self {
        CBuffer { words: vec![[0.0; 4]; vec4s], filled: BTreeMap::new() }
    }
    fn set(&mut self, slot: u32, v: [f32; 4], role: &'static str, c: Confidence) {
        self.words[slot as usize] = v;
        self.filled.insert(slot, (role, c));
    }
    /// Slots the shader reads (constant index) that no fill wrote. A dynamically indexed block is
    /// reported as `None` entries by the caller; this only covers constant reads.
    pub fn missing(&self, reads: &UniformReads) -> Vec<u32> {
        reads.slots.iter().copied().filter(|s| !self.filled.contains_key(s)).collect()
    }
    pub fn bytes(&self) -> Vec<u8> {
        self.words.iter().flatten().flat_map(|f| f.to_le_bytes()).collect()
    }
}

/// Camera state in *our* world: right-handed, Y up, camera looks down its own -Z.
#[derive(Debug, Clone, Copy)]
pub struct ViewParams {
    pub translated_world_to_clip: Mat4,
    pub camera_position: Vec3,
    /// Camera right, up and forward axes in world space.
    pub axes: [Vec3; 3],
    pub viewport: (f32, f32),
}

impl ViewParams {
    /// `view_rot` is the world-to-view rotation (no translation); `proj` maps view space to clip
    /// space with depth 0..1 (glam `perspective_rh`).
    pub fn new(camera_position: Vec3, view_rot: Mat4, proj: Mat4, viewport: (f32, f32)) -> Self {
        let inv = view_rot.inverse();
        ViewParams {
            translated_world_to_clip: proj * view_rot,
            camera_position,
            axes: [inv.x_axis.truncate(), inv.y_axis.truncate(), -inv.z_axis.truncate()],
            viewport,
        }
    }
}

pub const VIEW_VEC4S: usize = 327;
pub const PRIMITIVE_VEC4S: usize = 37;

pub fn fill_view(v: &ViewParams) -> CBuffer {
    let mut b = CBuffer::new(VIEW_VEC4S);
    for k in 0..4 {
        b.set(k as u32, v.translated_world_to_clip.col(k).to_array(), "TranslatedWorldToClip column", Confidence::Arithmetic);
    }
    for (k, a) in v.axes.iter().enumerate() {
        b.set(24 + k as u32, a.extend(0.0).to_array(), "camera axis (right, up, forward) in world", Confidence::Arithmetic);
    }
    // SV_Position (px, py, z, 1) -> translated world, as a matrix whose columns are slots 44..47.
    let (w, h) = v.viewport;
    let sv_to_clip = Mat4::from_cols(Vec4::new(2.0 / w, 0.0, 0.0, 0.0), Vec4::new(0.0, -2.0 / h, 0.0, 0.0), Vec4::new(0.0, 0.0, 1.0, 0.0), Vec4::new(-1.0, 1.0, 0.0, 1.0));
    let m = v.translated_world_to_clip.inverse() * sv_to_clip;
    for k in 0..4 {
        b.set(44 + k as u32, m.col(k).to_array(), "SvPositionToTranslatedWorld column", Confidence::Arithmetic);
    }
    b.set(70, (-v.camera_position).extend(0.0).to_array(), "PreViewTranslation (= -camera position)", Confidence::Arithmetic);
    b.set(129, [0.0; 4], "view rect minimum in pixels (xy)", Confidence::Arithmetic);
    b.set(130, [w, h, 1.0 / w, 1.0 / h], "view size and inverse size (zw read as 1/w, 1/h)", Confidence::Arithmetic);
    b.set(127, [0.0; 4], "clip plane; zero never rejects", Confidence::Neutral);
    b.set(135, [0.0, 1.0, 0.0, 0.0], "output exposure scale (identity)", Confidence::Neutral);
    b.set(140, [0.0; 4], "debug-pattern switch off", Confidence::Neutral);
    b.set(143, [0.0; 4], "texture mip bias 0", Confidence::Neutral);
    b
}

/// `local_to_world` in UE centimetres; `object_position` is the world-space centre of the mesh bounds and
/// `bounds_extent` their half-extent (world axes), in the same unit.
pub fn fill_primitive(local_to_world: Mat4, object_position: Vec3, bounds_extent: Vec3) -> CBuffer {
    let mut b = CBuffer::new(PRIMITIVE_VEC4S);
    for k in 0..3 {
        b.set(k as u32, local_to_world.col(k).truncate().extend(0.0).to_array(), "LocalToWorld column", Confidence::Arithmetic);
    }
    let t = local_to_world.col(3).truncate();
    b.set(3, t.extend(0.0).to_array(), "LocalToWorld translation", Confidence::Arithmetic);
    let s = Vec3::new(local_to_world.x_axis.truncate().length(), local_to_world.y_axis.truncate().length(), local_to_world.z_axis.truncate().length());
    let det_sign = if local_to_world.determinant() < 0.0 { -1.0 } else { 1.0 };
    b.set(4, [1.0 / s.x, 1.0 / s.y, 1.0 / s.z, det_sign], "inverse non-uniform scale, determinant sign", Confidence::Arithmetic);
    // The pixel shader measures `abs(world - [5])` against `[19] + 1`, so [5] is the centre of the box whose half-extent is [19].
    b.set(5, object_position.extend(0.0).to_array(), "object bounds centre in world space", Confidence::Arithmetic);
    b.set(19, bounds_extent.extend(0.0).to_array(), "object bounds extent", Confidence::Arithmetic);
    b
}

/// The two-vec4 block the skinned vertex shader reads at `[1].y` (as raw bits) to choose between
/// four and eight bone influences.
pub fn fill_vertex_factory(max_influences: u32) -> CBuffer {
    let mut b = CBuffer::new(2);
    b.set(1, [0.0, f32::from_bits(max_influences), 0.0, 0.0], "bone influence count (raw u32 bits in .y)", Confidence::Arithmetic);
    b
}

pub fn fill_material(m: &MaterialBuffer) -> CBuffer {
    let mut b = CBuffer::new(m.words.len());
    for (i, w) in m.words.iter().enumerate() {
        b.set(i as u32, *w, "material expression set", Confidence::Asset);
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> ViewParams {
        let cam = Vec3::new(10.0, 20.0, 300.0);
        let rot = Mat4::from_rotation_y(0.3) * Mat4::from_rotation_x(-0.1);
        ViewParams::new(cam, rot, Mat4::perspective_rh(0.6, 16.0 / 9.0, 10.0, 5000.0), (1280.0, 720.0))
    }

    #[test]
    fn view_matrix_columns_project_like_the_cpu_matrix() {
        let v = view();
        let b = fill_view(&v);
        let world = Vec3::new(5.0, 40.0, 0.0);
        let t = world - v.camera_position;
        let by_slots = b.words[0].map(|x| x * t.x).iter().zip(b.words[1]).zip(b.words[2]).zip(b.words[3]).map(|(((a, b1), c), d)| a + b1 * t.y + c * t.z + d * 0.0).collect::<Vec<_>>();
        let by_cpu = v.translated_world_to_clip * t.extend(1.0);
        assert!((by_slots[0] - by_cpu.x).abs() < 1e-3 && (by_slots[3] - by_cpu.w).abs() < 1e-3);
        assert_eq!(b.words[70], [-10.0, -20.0, -300.0, 0.0]);
    }

    #[test]
    fn sv_position_matrix_recovers_translated_world() {
        let v = view();
        let b = fill_view(&v);
        let world = Vec3::new(5.0, 40.0, 0.0);
        let t = world - v.camera_position;
        let clip = v.translated_world_to_clip * t.extend(1.0);
        let ndc = clip.truncate() / clip.w;
        let (px, py, z) = ((ndc.x + 1.0) * 0.5 * 1280.0, (1.0 - ndc.y) * 0.5 * 720.0, ndc.z);
        let col = |k: usize| Vec4::from_array(b.words[44 + k]);
        let h = col(0) * px + col(1) * py + col(2) * z + col(3);
        let got = h.truncate() / h.w;
        assert!((got - t).length() < 1e-2, "{got} vs {t}");
    }

    #[test]
    fn view_rect_slots_hold_zero_origin_and_inverse_size() {
        let b = fill_view(&view());
        assert_eq!(b.words[129], [0.0; 4]);
        assert_eq!(b.words[130], [1280.0, 720.0, 1.0 / 1280.0, 1.0 / 720.0]);
    }

    #[test]
    fn camera_axes_follow_the_view_rotation() {
        let v = view();
        let b = fill_view(&v);
        let fwd = Vec3::from_slice(&b.words[26]);
        // forward is where the camera looks: a point straight ahead has view-space z < 0
        let ahead = v.camera_position + fwd * 100.0;
        let rot = Mat4::from_rotation_y(0.3) * Mat4::from_rotation_x(-0.1);
        let p = rot.transform_point3(ahead - v.camera_position);
        assert!(p.z < 0.0 && p.x.abs() < 1e-3 && p.y.abs() < 1e-3);
    }

    #[test]
    fn primitive_slots_follow_local_to_world() {
        let m = Mat4::from_translation(Vec3::new(1.0, 2.0, 3.0)) * Mat4::from_scale(Vec3::new(2.0, 2.0, 2.0));
        let b = fill_primitive(m, Vec3::new(7.0, 8.0, 9.0), Vec3::new(10.0, 20.0, 30.0));
        assert_eq!(b.words[3], [1.0, 2.0, 3.0, 0.0]);
        assert_eq!(b.words[4], [0.5, 0.5, 0.5, 1.0]);
        assert_eq!(b.words[5], [7.0, 8.0, 9.0, 0.0]); // bounds centre, not the translation
        assert_eq!(b.words[19], [10.0, 20.0, 30.0, 0.0]);
        let mirrored = fill_primitive(Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)), Vec3::ZERO, Vec3::ONE);
        assert_eq!(mirrored.words[4][3], -1.0);
    }

    #[test]
    fn unprovided_slot_is_reported_not_defaulted() {
        let b = fill_view(&view());
        let reads = UniformReads { slots: [24, 70, 99].into_iter().collect(), dynamic: false };
        assert_eq!(b.missing(&reads), vec![99]);
    }

    #[test]
    fn vertex_factory_stores_influence_bits() {
        let b = fill_vertex_factory(4);
        assert_eq!(b.words[1][1].to_bits(), 4);
    }

    #[test]
    fn real_shaders_read_only_slots_we_fill_except_those_reported() {
        use p3r_data::{reflect, uniform_reads, Pack};
        let dir = format!("{}/.local/share/p3r-desktop/pack-dev", std::env::var("HOME").unwrap_or_default());
        let Ok(pack) = Pack::open(std::path::Path::new(&dir)) else {
            assert!(std::env::var("P3R_REQUIRE_ASSETS").as_deref() != Ok("1"), "pack missing");
            return;
        };
        let vs = pack.read("shaders/MB_CH_CaBaOp/Vertex_fd0df1de34f7.spv").unwrap();
        let ps = pack.read("shaders/MB_CH_CaBaOp/Pixel_6636ae1f0148.spv").unwrap();
        let _ = reflect(&vs).unwrap();
        let view = fill_view(&view());
        let prim = fill_primitive(Mat4::IDENTITY, Vec3::ZERO, Vec3::ONE);
        let vf = fill_vertex_factory(4);
        let mut unfilled = Vec::new();
        for (bytes, label) in [(&vs, "VS"), (&ps, "PS")] {
            for ((_, binding), reads) in uniform_reads(bytes).unwrap() {
                let buf = match (label, binding, reads.slots.iter().max().copied().unwrap_or(0)) {
                    ("VS", 0, _) => &vf,
                    (_, 1, _) if label == "VS" => &view,
                    ("VS", 2, _) => &prim,
                    ("PS", 0, _) => &view,
                    ("PS", 1, _) => &prim,
                    _ => continue, // the PS material buffer (binding 2) is filled from the expression set
                };
                for m in buf.missing(&reads) {
                    unfilled.push((label, binding, m));
                }
                assert!(!reads.dynamic, "{label} binding {binding} is dynamically indexed");
            }
        }
        assert!(unfilled.is_empty(), "shader reads slots nothing fills: {unfilled:?}");
    }
}
