//! Renders posed Makoto with the game's own shaders, textures and material parameters, section by
//! section, and reports what could not be drawn and which constant-buffer slots had no source.
use crate::camera::Camera;
use glam::{Mat4, Vec3};
use p3r_data::{pose_at, CaptureSettings, reflect, uniform_reads, Clip, MaterialBufferSpec, MaterialInstance, Pack, SkinnedMesh, Texture};
use p3r_render::cbuffers::{fill_material, fill_primitive, fill_vertex_factory, fill_view, CBuffer, ViewParams};
use p3r_render::mesh_gpu::{bone_texels, build_vertex_stream};
use p3r_render::{Cull, RenderedImage, Renderer, SkinnedDraw};
use std::collections::BTreeMap;
use std::path::Path;

pub const MODELS: &str = "Xrd777/Characters/Player/PC0051/Models";
/// glTF space (Y up, as in the glb) to the world the game's shaders assume (Z up): a rotation of +90 degrees
/// about X, (x, y, z) -> (x, -z, y). The game's pixel shader applies "downward" and height offsets along
/// world Z, so the up axis must be Z; the horizontal handedness (Unreal is left-handed) stays open in
/// `render.handedness_and_winding`.
pub fn shader_world_from_gltf() -> Mat4 {
    Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2)
}

pub const EXCLUDED_BONES: &str = "Jnt_C_AttachRoot";

#[derive(Debug, thiserror::Error)]
pub enum MakotoError {
    #[error("{0}")]
    Msg(String),
}
fn err<E: std::fmt::Display>(e: E) -> MakotoError {
    MakotoError::Msg(e.to_string())
}

#[derive(Debug, Clone, serde::Deserialize)]
struct TableEntry {
    status: String,
    layout: Option<String>,
    vertex: Option<String>,
    pixel: Option<String>,
    #[serde(rename = "colorTexture")]
    color_texture: Option<String>,
}

pub struct Material {
    pub name: String,
    pub instance: MaterialInstance,
    pub spec: MaterialBufferSpec,
    pub vertex: Vec<u8>,
    pub pixel: Vec<u8>,
    pub texture: Texture,
    /// Names this material's texture for the renderer's GPU cache (unique per loaded material).
    pub texture_id: u64,
    /// Sampled images the pixel module declares (the CaFiOp modules sample none; CaEyOp declares two).
    pub images: usize,
}

impl Material {
    fn texture_name_hint(&self) -> String {
        format!("{}x{} texture", self.texture.width, self.texture.height)
    }
}

pub struct MakotoAssets {
    pub meshes: Vec<(String, SkinnedMesh)>,
    pub clip: Clip,
    /// Camp scene-capture settings from the game's blueprint (horizontal FOV, target size).
    pub capture: CaptureSettings,
    pub materials: BTreeMap<String, Material>,
    /// Vertex streams by (mesh index, section index): they depend only on the mesh and the section's vertex
    /// shader, never on the camera or the clip time, so a fit that renders hundreds of times builds each once.
    stream_cache: std::sync::Mutex<std::collections::HashMap<(usize, usize), std::sync::Arc<SectionData>>>,
}

/// What a section needs that depends only on the mesh and the section's vertex shader (not on the camera or
/// the clip time), so a fit that renders hundreds of times builds it once. `geometry_id` names it for the
/// renderer's GPU cache.
pub struct SectionData {
    stream: p3r_render::mesh_gpu::VertexStream,
    indices: Vec<u32>,
    dropped_triangles: usize,
    geometry_id: u64,
}

static NEXT_RESOURCE_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
fn next_resource_id() -> u64 {
    NEXT_RESOURCE_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// What a render did and did not do.
#[derive(Debug, Default, Clone)]
pub struct RenderReport {
    pub drawn: Vec<String>,
    pub skipped: Vec<(String, String)>,
    /// (material, stage, binding, slot) read by a shader but filled by nothing.
    pub unfilled_reads: Vec<(String, &'static str, u32, u32)>,
    pub inferred_material_slots: Vec<(String, usize, usize)>,
    pub identity_fed: Vec<String>,
    pub dropped_triangles: usize,
    /// Sections drawn with a texture chosen by the master's default slot, not by a material parameter.
    pub assumed_textures: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct RenderOptions {
    pub srgb_view: bool,
    pub cull: Cull,
}

fn find_texture(pack: &Pack, name: &str) -> Result<(Vec<u8>, Vec<u8>), MakotoError> {
    for dir in [MODELS, "Xrd777/Characters/Common/Textures"] {
        let id = format!("{dir}/{name}.png");
        if pack.entry(&id).is_some() {
            return Ok((pack.read(&id).map_err(err)?, pack.read(&format!("{dir}/{name}.tex.json")).map_err(err)?));
        }
    }
    Err(MakotoError::Msg(format!("texture {name} is not in the pack")))
}

impl MakotoAssets {
    pub fn load(pack: &Pack, data_dir: &Path, mesh_names: &[&str], clip_id: &str) -> Result<MakotoAssets, MakotoError> {
        let table: BTreeMap<String, TableEntry> = {
            let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(data_dir.join("makoto-materials.json")).map_err(err)?).map_err(err)?;
            serde_json::from_value(v["materials"].clone()).map_err(err)?
        };
        let mut meshes = Vec::new();
        for n in mesh_names {
            meshes.push((n.to_string(), SkinnedMesh::from_glb(&pack.read(&format!("{MODELS}/SK_PC0051_{n}.glb")).map_err(err)?).map_err(err)?));
        }
        let clip = Clip::from_glb(&pack.read(clip_id).map_err(err)?).map_err(err)?;
        let mut materials = BTreeMap::new();
        for (name, e) in table.iter().filter(|(_, e)| e.status == "ok") {
            let (layout, vertex, pixel, tex) = (e.layout.as_ref(), e.vertex.as_ref(), e.pixel.as_ref(), e.color_texture.as_ref());
            let (Some(layout), Some(vertex), Some(pixel), Some(tex)) = (layout, vertex, pixel, tex) else { continue };
            let instance = MaterialInstance::from_json(&pack.read(&format!("{MODELS}/{name}/shadermap.json")).map_err(err)?, &pack.read(&format!("{MODELS}/{name}.json")).map_err(err)?).map_err(err)?;
            let spec = MaterialBufferSpec::from_json(&std::fs::read_to_string(data_dir.join("uniform-layouts").join(layout)).map_err(err)?).map_err(err)?;
            let (png, meta) = find_texture(pack, tex)?;
            let texture = Texture::from_png_and_meta(&png, &meta).map_err(err)?;
            let pixel = pack.read(pixel).map_err(err)?;
            let images = p3r_data::reflect(&pixel).map_err(err)?.descriptors.iter().filter(|d| d.kind == p3r_data::DescKind::SampledImage2D).count();
            materials.insert(name.clone(), Material { name: name.clone(), instance, spec, vertex: pack.read(vertex).map_err(err)?, pixel, texture, texture_id: next_resource_id(), images });
        }
        let capture = CaptureSettings::from_json(&pack.read("Xrd777/UI/Camp/BP_Camp_Scene_Capture.json").map_err(err)?, &pack.read("Xrd777/UI/Camp/Textures/RT_UI_CampSceneCapture2D.json").map_err(err)?).map_err(err)?;
        Ok(MakotoAssets { meshes, clip, capture, materials, stream_cache: Default::default() })
    }

    /// Triangles of `mesh` that do not touch an excluded (parked prop) bone, as a flat index list per section.
    fn visible_indices(mesh: &SkinnedMesh, first: u32, count: u32, dropped: &mut usize) -> Vec<u32> {
        let bad_bone: Vec<bool> = mesh.bones.iter().map(|b| b.name.starts_with(EXCLUDED_BONES)).collect();
        let heavy = |v: u32| (0..4).any(|k| mesh.weights[v as usize][k] >= 0.5 && bad_bone[mesh.joints[v as usize][k] as usize]);
        let idx = &mesh.indices[first as usize..(first + count) as usize];
        let mut out = Vec::with_capacity(idx.len());
        for tri in idx.chunks_exact(3) {
            if tri.iter().any(|&v| heavy(v)) {
                *dropped += 1;
            } else {
                out.extend_from_slice(tri);
            }
        }
        out
    }

    /// Centre (cm) of the posed bounds of the non-prop vertices at clip time `t`.
    pub fn centre(&self, t: f32) -> Vec3 {
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for (_, mesh) in &self.meshes {
            let pose = pose_at(mesh, Some(&self.clip), t);
            let bad: Vec<bool> = mesh.bones.iter().map(|b| b.name.starts_with(EXCLUDED_BONES)).collect();
            for (v, p) in p3r_data::skin_positions(mesh, &pose).into_iter().enumerate() {
                if (0..4).any(|k| mesh.weights[v][k] >= 0.5 && bad[mesh.joints[v][k] as usize]) {
                    continue;
                }
                lo = lo.min(Vec3::from(p));
                hi = hi.max(Vec3::from(p));
            }
        }
        (lo + hi) * 0.5 * 100.0
    }

    pub fn render(&self, r: &Renderer, t: f32, cam: &Camera, width: u32, height: u32, opts: RenderOptions) -> Result<(RenderedImage, RenderReport), MakotoError> {
        self.render_with_fov(r, t, cam, width, height, opts, self.capture.fov_deg)
    }

    /// As `render`, with the horizontal field of view given instead of read from the capture blueprint
    /// (used to test whether the blueprint's value fits the footage).
    #[allow(clippy::too_many_arguments)]
    pub fn render_with_fov(&self, r: &Renderer, t: f32, cam: &Camera, width: u32, height: u32, opts: RenderOptions, fov_h_deg: f32) -> Result<(RenderedImage, RenderReport), MakotoError> {
        let mut report = RenderReport::default();
        let aspect = width as f32 / height as f32;
        let fov_y = 2.0 * ((fov_h_deg.to_radians() * 0.5).tan() / aspect).atan();
        // The camera is given in glTF space; the shaders see the Z-up world.
        let w = shader_world_from_gltf();
        let view_rot = Mat4::from_quat(cam.orientation().inverse()) * w.inverse();
        let view = ViewParams::new(w.transform_point3(cam.position), view_rot, Mat4::perspective_rh(fov_y, aspect, 10.0, 20000.0), (width as f32, height as f32));
        let view_buf = fill_view(&view);
        let vf = fill_vertex_factory(4);

        struct Owned {
            section: std::sync::Arc<SectionData>,
            prim: CBuffer,
            material: CBuffer,
            bones: Vec<[f32; 4]>,
            mat: String,
        }
        let mut owned = Vec::new();
        for (mi, (mname, mesh)) in self.meshes.iter().enumerate() {
            let pose = pose_at(mesh, Some(&self.clip), t);
            let bones = bone_texels(&pose);
            // Bounds of the bind-pose mesh in the shader's world (Z up, cm), as centre and half-extent.
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for p in &mesh.positions {
                let q = w.transform_point3(Vec3::from(*p) * 100.0);
                lo = lo.min(q);
                hi = hi.max(q);
            }
            let prim = fill_primitive(w, (lo + hi) * 0.5, (hi - lo) * 0.5);
            for (si, sec) in mesh.sections.iter().enumerate() {
                let label = format!("{mname}/{}", sec.material);
                let Some(m) = self.materials.get(&sec.material) else {
                    report.skipped.push((label, "no shader table entry (outline or untranslated)".into()));
                    continue;
                };
                if m.images > 1 {
                    report.skipped.push((label, format!("pixel module samples {} images; the identity of the extra textures is unknown (material.extra_textures)", m.images)));
                    continue;
                }
                if m.images == 1 && m.instance.textures.get("ColorTex").is_none() {
                    report.assumed_textures.push(format!("{label}: {} (first referenced texture of the master; the module may sample a screen-space target instead)", m.texture_name_hint()));
                }
                let cached = self.stream_cache.lock().map_err(|_| MakotoError::Msg("section cache poisoned".into()))?.get(&(mi, si)).cloned();
                let section = match cached {
                    Some(s) => s,
                    None => {
                        let vs_info = reflect(&m.vertex).map_err(err)?;
                        let stream = build_vertex_stream(mesh, pose.skin.len(), &vs_info).map_err(err)?;
                        let mut dropped_triangles = 0;
                        let indices = Self::visible_indices(mesh, sec.first_index, sec.index_count, &mut dropped_triangles);
                        let built = std::sync::Arc::new(SectionData { stream, indices, dropped_triangles, geometry_id: next_resource_id() });
                        self.stream_cache.lock().map_err(|_| MakotoError::Msg("section cache poisoned".into()))?.insert((mi, si), built.clone());
                        built
                    }
                };
                report.identity_fed.extend(section.stream.identity_fed.iter().map(|(l, why)| format!("{label} loc {l}: {why}")));
                let eval = m.spec.evaluate(&m.instance).map_err(err)?;
                for (slot, comp) in &eval.inferred {
                    report.inferred_material_slots.push((m.name.clone(), *slot, *comp));
                }
                let material = fill_material(&eval);
                // Every constant slot the shaders read must have a source.
                for (stage, bytes) in [("vertex", &m.vertex), ("pixel", &m.pixel)] {
                    for ((_, binding), reads) in uniform_reads(bytes).map_err(err)? {
                        let info = reflect(bytes).map_err(err)?;
                        let vec4s = info.descriptors.iter().find_map(|d| match d.kind { p3r_data::DescKind::UniformBuffer { vec4s } if d.binding == binding => Some(vec4s), _ => None });
                        let buf = match vec4s {
                            Some(2) => &vf,
                            Some(327) => &view_buf,
                            Some(37) => &prim,
                            _ => &material,
                        };
                        if reads.dynamic {
                            return Err(MakotoError::Msg(format!("{} {stage} binding {binding} is dynamically indexed; slot coverage cannot be checked", m.name)));
                        }
                        for s in buf.missing(&reads) {
                            report.unfilled_reads.push((m.name.clone(), stage, binding, s));
                        }
                    }
                }
                report.dropped_triangles += section.dropped_triangles;
                if section.indices.is_empty() {
                    report.skipped.push((label, "no visible triangles".into()));
                    continue;
                }
                report.drawn.push(label);
                owned.push(Owned { section, prim: prim.clone(), material, bones: bones.clone(), mat: m.name.clone() });
            }
        }
        let draws: Vec<SkinnedDraw> = owned
            .iter()
            .map(|o| {
                let m = &self.materials[&o.mat];
                SkinnedDraw {
                    vertex_spv: &m.vertex,
                    pixel_spv: &m.pixel,
                    stream: &o.section.stream,
                    indices: &o.section.indices,
                    vertex_factory: &vf,
                    view: &view_buf,
                    primitive: &o.prim,
                    material: &o.material,
                    bones: &o.bones,
                    texture: &m.texture,
                    srgb_view: opts.srgb_view && m.texture.srgb,
                    cull: opts.cull,
                    cache: Some(p3r_render::skinned::DrawIds { texture: m.texture_id, geometry: o.section.geometry_id }),
                }
            })
            .collect();
        // Alpha -1 marks background: the game's pixel shaders write alpha from 0 up.
        let img = r.draw_skinned(width, height, [0.0, 0.0, 0.0, -1.0], &draws).map_err(err)?;
        Ok((img, report))
    }
}

/// Pixels the render covered (alpha is not the -1 background marker); the same mask `to_rgb8` returns,
/// without converting any colour.
pub fn coverage(img: &RenderedImage) -> Vec<bool> {
    img.rgba.chunks_exact(4).map(|p| p[3] != -1.0).collect()
}

/// Linear float image to 8-bit RGB: optional sRGB encode, background (alpha -1) as black.
pub fn to_rgb8(img: &RenderedImage, srgb_encode: bool) -> (crate::Rgb8Image, Vec<bool>) {
    let enc = |c: f32| {
        let c = c.clamp(0.0, 1.0);
        let v = if srgb_encode { if c <= 0.003_130_8 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 } } else { c };
        (v * 255.0 + 0.5) as u8
    };
    let mut data = Vec::with_capacity((img.width * img.height * 3) as usize);
    let mut mask = Vec::with_capacity((img.width * img.height) as usize);
    for p in img.rgba.chunks_exact(4) {
        let covered = p[3] != -1.0;
        mask.push(covered);
        for c in &p[..3] {
            data.push(if covered { enc(*c) } else { 0 });
        }
    }
    (crate::Rgb8Image { width: img.width, height: img.height, data }, mask)
}

#[cfg(test)]
mod unit_tests {
    use super::*;
    use crate::{Region, Rgb8Image};

    fn img(w: u32, h: u32, f: impl Fn(u32, u32) -> u8) -> Rgb8Image {
        let mut data = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let v = f(x, y);
                data.extend_from_slice(&[v, v, v]);
            }
        }
        Rgb8Image { width: w, height: h, data }
    }

    #[test]
    fn zncc_is_one_for_identical_minus_one_for_inverted_and_none_for_flat() {
        let a = img(20, 20, |x, y| (x * 7 + y * 3) as u8);
        let inv = img(20, 20, |x, y| 255 - (x * 7 + y * 3) as u8);
        let flat = img(20, 20, |_, _| 9);
        let r = Region { x: 0, y: 0, w: 20, h: 20 };
        assert!((zncc(&a, &a, r, None).unwrap() - 1.0).abs() < 1e-9);
        assert!((zncc(&a, &inv, r, None).unwrap() + 1.0).abs() < 1e-3);
        assert_eq!(zncc(&a, &flat, r, None), None);
    }

    #[test]
    fn zncc_respects_the_mask_and_needs_enough_pixels() {
        let a = img(20, 20, |x, _| x as u8 * 10);
        let r = Region { x: 0, y: 0, w: 20, h: 20 };
        let mask: Vec<bool> = (0..400).map(|i| i % 20 < 3).collect();
        assert!((zncc(&a, &a, r, Some(&mask)).unwrap() - 1.0).abs() < 1e-9);
        let tiny: Vec<bool> = (0..400).map(|i| i < 5).collect();
        assert_eq!(zncc(&a, &a, r, Some(&tiny)), None);
    }

    #[test]
    fn gradient_of_a_step_edge_is_polarity_free() {
        let up = img(16, 16, |x, _| if x < 8 { 0 } else { 200 });
        let down = img(16, 16, |x, _| if x < 8 { 200 } else { 0 });
        let (gu, gd) = (gradient_image(&up), gradient_image(&down));
        assert_eq!(gu, gd);
        assert!(gu.data[(8 * 16 + 8) * 3] > 100 && gu.data[(8 * 16 + 2) * 3] == 0);
    }

    #[test]
    fn background_pixels_render_black_and_covered_ones_encode() {
        let r = RenderedImage { width: 2, height: 1, rgba: vec![0.5, 0.5, 0.5, 0.0, 1.0, 1.0, 1.0, -1.0] };
        let (lin, m) = to_rgb8(&r, false);
        assert_eq!(m, vec![true, false]);
        assert_eq!(lin.data, vec![128, 128, 128, 0, 0, 0]);
        let (srgb, _) = to_rgb8(&r, true);
        assert_eq!(srgb.data[0], 188); // sRGB(0.5) = 0.7354
    }

    #[test]
    fn shader_world_has_z_up_and_is_a_pure_rotation() {
        let w = shader_world_from_gltf();
        let up = w.transform_vector3(Vec3::Y);
        assert!((up - Vec3::Z).length() < 1e-6, "{up}");
        assert!((w.determinant() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn regions_outside_the_frame_or_too_small_are_rejected() {
        let ok = Region { x: 10, y: 10, w: 100, h: 50 };
        assert!(validate_region("a", &ok, 200, 100).is_ok());
        for bad in [Region { x: 150, y: 0, w: 100, h: 50 }, Region { x: 0, y: 80, w: 20, h: 30 }, Region { x: 0, y: 0, w: 10, h: 50 }, Region { x: u32::MAX, y: 0, w: 20, h: 20 }] {
            assert!(validate_region("b", &bad, 200, 100).is_err(), "{bad:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3r_render::Policy;

    fn setup() -> Option<(Pack, Renderer)> {
        let dir = format!("{}/.local/share/p3r-desktop/pack-dev", std::env::var("HOME").unwrap_or_default());
        let pack = match Pack::open(Path::new(&dir)) {
            Ok(p) => p,
            Err(e) => {
                assert!(std::env::var("P3R_REQUIRE_ASSETS").as_deref() != Ok("1"), "pack missing: {e}");
                return None;
            }
        };
        match Renderer::new(Policy::intel_igpu()) {
            Ok(r) => Some((pack, r)),
            Err(e) => {
                assert!(std::env::var("P3R_REQUIRE_GPU").as_deref() != Ok("1"), "no gpu: {e}");
                None
            }
        }
    }
    fn data_dir() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
    }

    #[test]
    fn full_makoto_renders_with_every_read_slot_sourced() {
        let Some((pack, r)) = setup() else { return };
        let a = MakotoAssets::load(&pack, &data_dir(), &["C002", "F000", "H000"], "Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0005_BASE_CampItemStart.glb").unwrap();
        // Camera 5 m in front of the origin, looking down -Z at the character's mid height (cm).
        let cam = Camera { position: Vec3::new(0.0, 100.0, 500.0), yaw_deg: 0.0, pitch_deg: 0.0, roll_deg: 0.0, fov_y_deg: 0.0 };
        let (img, rep) = a.render(&r, 0.5, &cam, 640, 360, RenderOptions { srgb_view: true, cull: Cull::None }).unwrap();
        assert!(!rep.drawn.is_empty(), "{rep:?}");
        assert!(rep.unfilled_reads.is_empty(), "slots read but unfilled: {:?}", rep.unfilled_reads);
        assert!(rep.skipped.iter().any(|(l, why)| l.ends_with("CaEyOp") && why.contains("2 images")), "{:?}", rep.skipped);
        assert!(rep.assumed_textures.iter().any(|x| x.contains("CaRtOp")), "{:?}", rep.assumed_textures);
        let covered = img.rgba.chunks_exact(4).filter(|p| p[3] != -1.0).count();
        assert!(covered > 1000, "only {covered} covered pixels; report {rep:?}");
        assert!(img.rgba.iter().all(|v| !v.is_nan()));
    }

    #[test]
    fn coverage_is_the_mask_to_rgb8_returns() {
        let img = RenderedImage { width: 2, height: 2, rgba: vec![0.1, 0.2, 0.3, 0.0, 0.0, 0.0, 0.0, -1.0, 0.5, 0.5, 0.5, 1.0, 0.0, 0.0, 0.0, -1.0] };
        assert_eq!(coverage(&img), to_rgb8(&img, true).1);
        assert_eq!(coverage(&img), vec![true, false, true, false]);
    }

    #[test]
    fn a_render_that_reuses_cached_vertex_streams_is_identical_to_the_first() {
        let Some((pack, r)) = setup() else { return };
        let a = MakotoAssets::load(&pack, &data_dir(), &["C002", "F000", "H000"], "Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0005_BASE_CampItemStart.glb").unwrap();
        let cam = Camera { position: Vec3::new(0.0, 100.0, 500.0), yaw_deg: 0.0, pitch_deg: 0.0, roll_deg: 0.0, fov_y_deg: 0.0 };
        let opts = RenderOptions { srgb_view: true, cull: Cull::None };
        let (first, rep1) = a.render(&r, 0.5, &cam, 320, 180, opts).unwrap();
        let (second, rep2) = a.render(&r, 0.5, &cam, 320, 180, opts).unwrap();
        assert_eq!(first.rgba, second.rgba);
        assert_eq!((rep1.drawn.clone(), rep1.identity_fed.clone(), rep1.dropped_triangles), (rep2.drawn, rep2.identity_fed, rep2.dropped_triangles));
        // A renderer that has cached nothing (fresh textures and buffers) draws the same pixels.
        let fresh = Renderer::new(Policy::intel_igpu()).unwrap();
        let (third, rep3) = a.render(&fresh, 0.5, &cam, 320, 180, opts).unwrap();
        assert_eq!(first.rgba, third.rgba);
        assert_eq!(rep1.dropped_triangles, rep3.dropped_triangles);
    }

    #[test]
    fn synthetic_footage_camera_is_recovered_and_beats_the_null() {
        let Some((pack, r)) = setup() else { return };
        let a = MakotoAssets::load(&pack, &data_dir(), &["C002", "F000", "H000"], "Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0005_BASE_CampItemStart.glb").unwrap();
        let t = 0.5;
        let c = a.centre(t);
        let truth = CamParams { x: c.x + 20.0, y: c.y + 15.0, z: c.z + 450.0, yaw: 3.0, pitch: -2.0, roll: 90.0 };
        let (img, _) = a.render(&r, t, &truth.camera(), 1280, 720, RenderOptions { srgb_view: true, cull: Cull::None }).unwrap();
        let (footage, _) = to_rgb8(&img, true);
        // The region must cover where the render has content, so use the posed character's projected extent.
        let region = crate::Region { x: 0, y: 0, w: 1280, h: 720 };
        let fit = fit_camera(&a, &r, &footage, t, region, true, c, 8).unwrap();
        assert!(fit.held_out_score > fit.null_max_held_out + 0.1, "held-out {} vs null {}", fit.held_out_score, fit.null_max_held_out);
        // Reprojection of the character centre agrees within a few pixels (parameters themselves are not identifiable).
        let project = |p: &CamParams| {
            let cam = p.camera();
            let fov_y = 2.0 * ((a.capture.fov_deg.to_radians() * 0.5).tan() / (640.0 / 360.0)).atan();
            let pc = cam.orientation().inverse() * (c - cam.position);
            let f = 1.0 / (fov_y * 0.5).tan();
            [(f / (640.0 / 360.0) * pc.x / -pc.z * 0.5 + 0.5) * 640.0, (0.5 - f * pc.y / -pc.z * 0.5) * 360.0]
        };
        let (pt, pb) = (project(&truth), project(&fit.best));
        assert!(((pt[0] - pb[0]).powi(2) + (pt[1] - pb[1]).powi(2)).sqrt() < 12.0, "truth {pt:?} fit {pb:?}");
    }
}

/// BT.601 luma of an 8-bit RGB pixel.
fn luma(p: &[u8]) -> f64 {
    0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64
}

/// Zero-normalised cross-correlation of luma over `region`, restricted to pixels where `mask` is
/// true (mask indexed like the images). `None` when fewer than 16 pixels qualify or either side is flat.
pub fn zncc(a: &crate::Rgb8Image, b: &crate::Rgb8Image, region: crate::Region, mask: Option<&[bool]>) -> Option<f64> {
    let (mut xs, mut ys) = (Vec::new(), Vec::new());
    for y in region.y..(region.y + region.h).min(a.height) {
        for x in region.x..(region.x + region.w).min(a.width) {
            let i = (y * a.width + x) as usize;
            if mask.is_some_and(|m| !m[i]) {
                continue;
            }
            xs.push(luma(&a.data[i * 3..i * 3 + 3]));
            ys.push(luma(&b.data[i * 3..i * 3 + 3]));
        }
    }
    if xs.len() < 16 {
        return None;
    }
    let n = xs.len() as f64;
    let (mx, my) = (xs.iter().sum::<f64>() / n, ys.iter().sum::<f64>() / n);
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for (x, y) in xs.iter().zip(&ys) {
        sxy += (x - mx) * (y - my);
        sxx += (x - mx).powi(2);
        syy += (y - my).powi(2);
    }
    if sxx < 1e-9 || syy < 1e-9 {
        return None;
    }
    Some(sxy / (sxx * syy).sqrt())
}

pub struct CompareArgs {
    pub pack: String,
    pub data: String,
    pub footage: String,
    pub clip: String,
    pub meshes: Vec<String>,
    pub time: f32,
    pub camera: Camera,
    pub size: (u32, u32),
    pub srgb_view: bool,
    pub srgb_encode: bool,
    pub regions: Vec<(String, crate::Region)>,
    pub out_dir: Option<String>,
}

/// A region must lie wholly inside a `w` x `h` frame and be at least the 11x11 SSIM window.
pub fn validate_region(name: &str, r: &crate::Region, w: u32, h: u32) -> Result<(), MakotoError> {
    let ok = r.w >= 11 && r.h >= 11 && r.x.checked_add(r.w).is_some_and(|e| e <= w) && r.y.checked_add(r.h).is_some_and(|e| e <= h);
    if ok { Ok(()) } else { Err(MakotoError::Msg(format!("region '{name}' {},{},{},{} does not fit a {w}x{h} frame (minimum 11x11)", r.x, r.y, r.w, r.h))) }
}

pub fn run_render_compare(a: &CompareArgs) -> Result<serde_json::Value, MakotoError> {
    let pack = Pack::open(Path::new(&a.pack)).map_err(err)?;
    let meshes: Vec<&str> = a.meshes.iter().map(String::as_str).collect();
    let assets = MakotoAssets::load(&pack, Path::new(&a.data), &meshes, &a.clip)?;
    for (name, reg) in &a.regions {
        validate_region(name, reg, a.size.0, a.size.1)?;
    }
    let r = Renderer::new(p3r_render::Policy::intel_igpu()).map_err(err)?;
    let (img, rep) = assets.render(&r, a.time, &a.camera, a.size.0, a.size.1, RenderOptions { srgb_view: a.srgb_view, cull: Cull::None })?;
    let (rgb, mask) = to_rgb8(&img, a.srgb_encode);
    let footage = crate::Rgb8Image::from_png(&std::fs::read(&a.footage).map_err(err)?).map_err(err)?;
    if (footage.width, footage.height) != (rgb.width, rgb.height) {
        return Err(MakotoError::Msg(format!("footage is {}x{} but the render is {}x{}", footage.width, footage.height, rgb.width, rgb.height)));
    }
    let mut regions = serde_json::Map::new();
    for (name, reg) in &a.regions {
        let covered = (reg.y..reg.y + reg.h).flat_map(|y| (reg.x..reg.x + reg.w).map(move |x| (x, y))).filter(|&(x, y)| mask[(y * rgb.width + x) as usize]).count();
        regions.insert(
            name.clone(),
            serde_json::json!({
                "region": [reg.x, reg.y, reg.w, reg.h],
                "coveredFraction": covered as f64 / (reg.w * reg.h) as f64,
                "ssim": crate::ssim(&rgb, &footage, Some(*reg)).ok(),
                "znccAll": zncc(&rgb, &footage, *reg, None),
                "znccCovered": zncc(&rgb, &footage, *reg, Some(&mask)),
            }),
        );
    }
    if let Some(dir) = &a.out_dir {
        std::fs::create_dir_all(dir).map_err(err)?;
        std::fs::write(Path::new(dir).join("render.png"), rgb.to_png()).map_err(err)?;
    }
    Ok(serde_json::json!({
        "drawn": rep.drawn,
        "skipped": rep.skipped,
        "unfilledReads": rep.unfilled_reads,
        "inferredMaterialSlots": rep.inferred_material_slots.len(),
        "identityFed": rep.identity_fed.len(),
        "droppedPropTriangles": rep.dropped_triangles,
        "assumedTextures": rep.assumed_textures,
        "regions": regions,
    }))
}

// ---- camera measurement by render-versus-footage comparison -------------------------------------

pub(crate) fn downsample2(i: &crate::Rgb8Image) -> crate::Rgb8Image {
    let (w, h) = (i.width / 2, i.height / 2);
    let mut data = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            for c in 0..3 {
                let s: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(dx, dy)| i.data[(((y * 2 + dy) * i.width + x * 2 + dx) * 3 + c) as usize] as u32).sum();
                data.push(((s + 2) / 4) as u8);
            }
        }
    }
    crate::Rgb8Image { width: w, height: h, data }
}

/// Sobel gradient magnitude of BT.601 luma, as an 8-bit grey RGB image (polarity-free structure).
pub fn gradient_image(i: &crate::Rgb8Image) -> crate::Rgb8Image {
    let (w, h) = (i.width as i64, i.height as i64);
    let l = |x: i64, y: i64| luma(&i.data[(((y.clamp(0, h - 1)) * w + x.clamp(0, w - 1)) * 3) as usize..][..3]);
    let mut data = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let gx = -l(x - 1, y - 1) - 2.0 * l(x - 1, y) - l(x - 1, y + 1) + l(x + 1, y - 1) + 2.0 * l(x + 1, y) + l(x + 1, y + 1);
            let gy = -l(x - 1, y - 1) - 2.0 * l(x, y - 1) - l(x + 1, y - 1) + l(x - 1, y + 1) + 2.0 * l(x, y + 1) + l(x + 1, y + 1);
            let g = ((gx * gx + gy * gy).sqrt() / 4.0).min(255.0) as u8;
            data.extend_from_slice(&[g, g, g]);
        }
    }
    crate::Rgb8Image { width: i.width, height: i.height, data }
}

#[derive(Debug, Clone, Copy)]
pub struct CamParams {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
}
impl CamParams {
    pub fn camera(&self) -> Camera {
        Camera { position: Vec3::new(self.x, self.y, self.z), yaw_deg: self.yaw, pitch_deg: self.pitch, roll_deg: self.roll, fov_y_deg: 0.0 }
    }
    pub(crate) fn get(&self, i: usize) -> f32 {
        [self.x, self.y, self.z, self.yaw, self.pitch, self.roll][i]
    }
    pub(crate) fn set(&mut self, i: usize, v: f32) {
        match i {
            0 => self.x = v,
            1 => self.y = v,
            2 => self.z = v,
            3 => self.yaw = v,
            4 => self.pitch = v,
            _ => self.roll = v,
        }
    }
}

pub struct CameraFit {
    pub best: CamParams,
    pub fit_score: f64,
    pub held_out_score: f64,
    pub null_max_held_out: f64,
    pub null_samples: usize,
    pub evaluations: usize,
    pub starts: Vec<(CamParams, f64)>,
}

/// Fits the camera on the upper half of `region` and judges it on the lower half, against the best
/// score of `null_samples` random cameras. Score = ZNCC of Sobel gradient magnitude between the render
/// and the footage over all pixels of the sub-region (no mask, so a render that misses the person scores low).
pub fn fit_camera(assets: &MakotoAssets, r: &Renderer, footage_full: &crate::Rgb8Image, t: f32, region: crate::Region, srgb: bool, centre: Vec3, null_samples: usize) -> Result<CameraFit, MakotoError> {
    if (footage_full.width, footage_full.height) != (1280, 720) {
        return Err(MakotoError::Msg(format!("footage must be 1280x720 for the 640x360 fit, got {}x{}", footage_full.width, footage_full.height)));
    }
    validate_region("fit", &region, 1280, 720)?;
    if null_samples == 0 {
        return Err(MakotoError::Msg("at least one null camera is required: without it the held-out criterion is vacuous".into()));
    }
    let foot = gradient_image(&downsample2(footage_full));
    let half = crate::Region { x: region.x / 2, y: region.y / 2, w: region.w / 2, h: region.h / 2 };
    let (top, bottom) = (crate::Region { h: half.h / 2, ..half }, crate::Region { y: half.y + half.h / 2, h: half.h - half.h / 2, ..half });
    let opts = RenderOptions { srgb_view: srgb, cull: Cull::None };
    let mut evals = 0usize;
    let mut score = |p: &CamParams, reg: crate::Region| -> Result<f64, MakotoError> {
        evals += 1;
        let (img, _) = assets.render(r, t, &p.camera(), 640, 360, opts)?;
        let (rgb, _) = to_rgb8(&img, srgb);
        Ok(zncc(&gradient_image(&rgb), &foot, reg, None).unwrap_or(-1.0))
    };
    // Deterministic xorshift for the null cameras.
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    let mut rnd = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut null_max = f64::MIN;
    for _ in 0..null_samples {
        let p = CamParams {
            x: centre.x + (rnd() as f32 - 0.5) * 400.0,
            y: centre.y + (rnd() as f32 - 0.5) * 400.0,
            z: centre.z + 150.0 + rnd() as f32 * 700.0,
            yaw: (rnd() as f32 - 0.5) * 60.0,
            pitch: (rnd() as f32 - 0.5) * 60.0,
            roll: rnd() as f32 * 360.0,
        };
        null_max = null_max.max(score(&p, bottom)?);
    }
    let mut starts = Vec::new();
    let mut best: Option<(CamParams, f64)> = None;
    for roll in [90.0f32, 270.0] {
        for dist in [300.0f32, 500.0, 800.0] {
            let mut p = CamParams { x: centre.x, y: centre.y, z: centre.z + dist, yaw: 0.0, pitch: 0.0, roll };
            let mut s = score(&p, top)?;
            let mut steps = [dist * 0.15, dist * 0.15, dist * 0.15, 4.0, 4.0, 8.0];
            for _round in 0..6 {
                for i in 0..6 {
                    for dir in [1.0f32, -1.0] {
                        let mut q = p;
                        q.set(i, p.get(i) + dir * steps[i]);
                        let sq = score(&q, top)?;
                        if sq > s {
                            p = q;
                            s = sq;
                            break;
                        }
                    }
                }
                steps.iter_mut().for_each(|x| *x *= 0.5);
            }
            starts.push((p, s));
            if best.as_ref().is_none_or(|b| s > b.1) {
                best = Some((p, s));
            }
        }
    }
    let (bp, bs) = best.unwrap();
    let held = score(&bp, bottom)?;
    Ok(CameraFit { best: bp, fit_score: bs, held_out_score: held, null_max_held_out: null_max, null_samples, evaluations: evals, starts })
}
