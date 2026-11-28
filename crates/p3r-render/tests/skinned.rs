use glam::{Mat4, Vec3, Vec4};
use p3r_data::{reflect, MaterialBufferSpec, MaterialInstance, Pack, SkinnedMesh, Texture};
use p3r_render::cbuffers::{fill_material, fill_primitive, fill_vertex_factory, fill_view, ViewParams};
use p3r_render::mesh_gpu::{bone_texels, build_vertex_stream};
use p3r_render::{Cull, Policy, RenderError, Renderer, SkinnedDraw};

fn skip(reason: &str) {
    if std::env::var("P3R_REQUIRE_GPU").as_deref() == Ok("1") {
        panic!("P3R_REQUIRE_GPU=1 but test would be skipped: {reason}");
    }
    eprintln!("SKIPPED: {reason}");
}
fn renderer_or_skip() -> Option<Renderer> {
    match Renderer::new(Policy::intel_igpu()) {
        Ok(r) => Some(r),
        Err(e @ (RenderError::NoLoader(_) | RenderError::Select(_))) => {
            skip(&e.to_string());
            None
        }
        Err(e) => panic!("unexpected renderer error: {e}"),
    }
}
fn pack_or_skip() -> Option<Pack> {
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

const BASE: &str = "Xrd777/Characters/Player/PC0051/Models/";

struct Fixture {
    vs: Vec<u8>,
    ps: Vec<u8>,
    mesh: SkinnedMesh,
    texture: Texture,
    material: p3r_render::cbuffers::CBuffer,
}

fn fixture(pack: &Pack, triangle: bool) -> Fixture {
    let vs = pack.read("shaders/MB_CH_CaBaOp/Vertex_fd0df1de34f7.spv").unwrap();
    let ps = pack.read("shaders/MB_CH_CaBaOp/Pixel_6636ae1f0148.spv").unwrap();
    let n = "MI_PC0051_C002_00_CaBaOp";
    let mi = MaterialInstance::from_json(&pack.read(&format!("{BASE}{n}/shadermap.json")).unwrap(), &pack.read(&format!("{BASE}{n}.json")).unwrap()).unwrap();
    let spec = MaterialBufferSpec::from_json(include_str!("../../../data/uniform-layouts/MM_CH_Camp_OpMk_Xrd777.material.json")).unwrap();
    let material = fill_material(&spec.evaluate(&mi).unwrap());
    let texture = Texture { width: 2, height: 2, srgb: true, rgba8: vec![255; 16] };
    let mut mesh = SkinnedMesh::from_glb(&pack.read(&format!("{BASE}SK_PC0051_C002.glb")).unwrap()).unwrap();
    if triangle {
        // A single triangle in metres (stream scales to cm), bound to bone 0 with weight 1.
        mesh.positions = vec![[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.0, 0.5, 0.0]];
        mesh.normals = vec![[0.0, 0.0, 1.0]; 3];
        mesh.uv0 = vec![[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]];
        mesh.tangents = vec![[1.0, 0.0, 0.0, 1.0]; 3];
        mesh.colors = vec![[1.0; 4]; 3];
        mesh.joints = vec![[0, 0, 0, 0]; 3];
        mesh.weights = vec![[1.0, 0.0, 0.0, 0.0]; 3];
        mesh.indices = vec![0, 1, 2];
    }
    Fixture { vs, ps, mesh, texture, material }
}

fn view(w: u32, h: u32) -> ViewParams {
    let cam = Vec3::new(0.0, 0.0, 300.0);
    ViewParams::new(cam, Mat4::IDENTITY, Mat4::perspective_rh(40f32.to_radians(), w as f32 / h as f32, 10.0, 5000.0), (w as f32, h as f32))
}

fn identity_bone() -> Vec<[f32; 4]> {
    vec![[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]]
}

#[test]
fn triangle_coverage_matches_cpu_projection() {
    let Some(r) = renderer_or_skip() else { return };
    let Some(pack) = pack_or_skip() else { return };
    let f = fixture(&pack, true);
    let (w, h) = (128u32, 96u32);
    let v = view(w, h);
    let vs_info = reflect(&f.vs).unwrap();
    let stream = build_vertex_stream(&f.mesh, 1, &vs_info).unwrap();
    let (viewb, prim, vf) = (fill_view(&v), fill_primitive(Mat4::IDENTITY, Vec3::ZERO, Vec3::splat(100.0)), fill_vertex_factory(4));
    let clear = [0.5, 0.25, 0.125, 0.75];
    let bones = identity_bone();
    let img = r
        .draw_skinned(w, h, clear, &[SkinnedDraw { vertex_spv: &f.vs, pixel_spv: &f.ps, stream: &stream, indices: &f.mesh.indices, vertex_factory: &vf, view: &viewb, primitive: &prim, material: &f.material, bones: &bones, texture: &f.texture, srgb_view: true, cull: Cull::None, cache: None }])
        .unwrap();
    // The pixel shader writes alpha 0, the clear alpha is 0.75: covered pixels are those with alpha != clear.
    let covered: Vec<bool> = img.rgba.chunks_exact(4).map(|p| p[3] != clear[3]).collect();
    // CPU reference: project the cm-scaled triangle and test pixel centres with edge functions.
    let pts: Vec<(f32, f32)> = [[-50.0, -50.0, 0.0], [50.0, -50.0, 0.0], [0.0, 50.0, 0.0]]
        .iter()
        .map(|p| {
            let c = v.translated_world_to_clip * (Vec3::from(*p) - v.camera_position).extend(1.0);
            let n = c.truncate() / c.w;
            ((n.x + 1.0) * 0.5 * w as f32, (1.0 - n.y) * 0.5 * h as f32)
        })
        .collect();
    let edge = |a: (f32, f32), b: (f32, f32), p: (f32, f32)| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
    let mut expected = 0usize;
    let mut mismatched = 0usize;
    for y in 0..h {
        for x in 0..w {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            let (e0, e1, e2) = (edge(pts[0], pts[1], p), edge(pts[1], pts[2], p), edge(pts[2], pts[0], p));
            let inside = (e0 >= 0.0 && e1 >= 0.0 && e2 >= 0.0) || (e0 <= 0.0 && e1 <= 0.0 && e2 <= 0.0);
            expected += inside as usize;
            mismatched += (inside != covered[(y * w + x) as usize]) as usize;
        }
    }
    let got = covered.iter().filter(|c| **c).count();
    assert!(expected > 500, "reference triangle too small: {expected}");
    // Only pixels whose centre sits exactly on an edge may differ (top-left rule).
    assert!(mismatched <= 4, "{mismatched} pixels differ (expected {expected}, got {got})");
}

#[test]
fn white_texture_gives_finite_colour_inside_the_triangle() {
    let Some(r) = renderer_or_skip() else { return };
    let Some(pack) = pack_or_skip() else { return };
    let f = fixture(&pack, true);
    let (w, h) = (64u32, 64u32);
    let v = view(w, h);
    let stream = build_vertex_stream(&f.mesh, 1, &reflect(&f.vs).unwrap()).unwrap();
    let (viewb, prim, vf) = (fill_view(&v), fill_primitive(Mat4::IDENTITY, Vec3::ZERO, Vec3::splat(100.0)), fill_vertex_factory(4));
    let bones = identity_bone();
    let img = r
        .draw_skinned(w, h, [0.0, 0.0, 0.0, 0.75], &[SkinnedDraw { vertex_spv: &f.vs, pixel_spv: &f.ps, stream: &stream, indices: &f.mesh.indices, vertex_factory: &vf, view: &viewb, primitive: &prim, material: &f.material, bones: &bones, texture: &f.texture, srgb_view: true, cull: Cull::None, cache: None }])
        .unwrap();
    let inside: Vec<&[f32]> = img.rgba.chunks_exact(4).filter(|p| p[3] == 0.0).collect();
    assert!(!inside.is_empty());
    assert!(inside.iter().all(|p| p.iter().all(|c| c.is_finite() && *c >= 0.0)));
    assert!(inside.iter().any(|p| p[0] > 0.0 || p[1] > 0.0 || p[2] > 0.0), "toon shading produced pure black everywhere");
}

#[test]
fn stream_without_a_shader_input_is_rejected_before_drawing() {
    let Some(r) = renderer_or_skip() else { return };
    let Some(pack) = pack_or_skip() else { return };
    let f = fixture(&pack, true);
    let mut vs_info = reflect(&f.vs).unwrap();
    vs_info.inputs.retain(|i| i.semantic != 13);
    let stream = build_vertex_stream(&f.mesh, 1, &vs_info).unwrap(); // no colour attribute in the stream
    let v = view(32, 32);
    let (viewb, prim, vf) = (fill_view(&v), fill_primitive(Mat4::IDENTITY, Vec3::ZERO, Vec3::ONE), fill_vertex_factory(4));
    let bones = identity_bone();
    let err = r
        .draw_skinned(32, 32, [0.0; 4], &[SkinnedDraw { vertex_spv: &f.vs, pixel_spv: &f.ps, stream: &stream, indices: &f.mesh.indices, vertex_factory: &vf, view: &viewb, primitive: &prim, material: &f.material, bones: &bones, texture: &f.texture, srgb_view: true, cull: Cull::None, cache: None }])
        .unwrap_err();
    assert!(matches!(err, RenderError::ShaderInvalid(ref m) if m.contains("location 10")), "{err:?}");
}

#[test]
fn two_vertex_bone_matrix_moves_the_triangle() {
    // A translation in the bone texels shifts the covered region by the matching number of pixels.
    let Some(r) = renderer_or_skip() else { return };
    let Some(pack) = pack_or_skip() else { return };
    let f = fixture(&pack, true);
    let (w, h) = (128u32, 96u32);
    let v = view(w, h);
    let stream = build_vertex_stream(&f.mesh, 1, &reflect(&f.vs).unwrap()).unwrap();
    let (viewb, prim, vf) = (fill_view(&v), fill_primitive(Mat4::IDENTITY, Vec3::ZERO, Vec3::splat(100.0)), fill_vertex_factory(4));
    let centroid = |bones: Vec<[f32; 4]>| {
        let img = r
            .draw_skinned(w, h, [0.0, 0.0, 0.0, 0.75], &[SkinnedDraw { vertex_spv: &f.vs, pixel_spv: &f.ps, stream: &stream, indices: &f.mesh.indices, vertex_factory: &vf, view: &viewb, primitive: &prim, material: &f.material, bones: &bones, texture: &f.texture, srgb_view: true, cull: Cull::None, cache: None }])
            .unwrap();
        let (mut sx, mut n) = (0.0f64, 0.0f64);
        for (i, p) in img.rgba.chunks_exact(4).enumerate() {
            if p[3] == 0.0 {
                sx += (i as u32 % w) as f64;
                n += 1.0;
            }
        }
        sx / n
    };
    let base = centroid(identity_bone());
    // +0.2 m in x on bone 0 (texel .w is in cm: bone_texels converts, so build it through Pose)
    let pose = p3r_data::Pose { skin: vec![Mat4::from_translation(Vec3::new(0.2, 0.0, 0.0))], unanimated: vec![] };
    let moved = centroid(bone_texels(&pose));
    let expected_px = {
        let c0 = v.translated_world_to_clip * Vec4::new(0.0, 0.0, -300.0, 1.0);
        let c1 = v.translated_world_to_clip * Vec4::new(20.0, 0.0, -300.0, 1.0);
        ((c1.x / c1.w) - (c0.x / c0.w)) * 0.5 * w as f32
    } as f64;
    assert!((moved - base - expected_px).abs() < 1.0, "moved {} expected {}", moved - base, expected_px);
}

#[test]
fn pixel_module_with_two_images_is_rejected_not_given_one_texture_twice() {
    let Some(r) = renderer_or_skip() else { return };
    let Some(pack) = pack_or_skip() else { return };
    let f = fixture(&pack, true);
    let eye_ps = pack.read("shaders/MI_PC0051_F000_00_CaEyOp/res0_shader12_e12_Pixel.spv").unwrap();
    let stream = build_vertex_stream(&f.mesh, 1, &reflect(&f.vs).unwrap()).unwrap();
    let v = view(32, 32);
    let (viewb, prim, vf) = (fill_view(&v), fill_primitive(Mat4::IDENTITY, Vec3::ZERO, Vec3::ONE), fill_vertex_factory(4));
    let bones = identity_bone();
    let err = r
        .draw_skinned(32, 32, [0.0; 4], &[SkinnedDraw { vertex_spv: &f.vs, pixel_spv: &eye_ps, stream: &stream, indices: &f.mesh.indices, vertex_factory: &vf, view: &viewb, primitive: &prim, material: &f.material, bones: &bones, texture: &f.texture, srgb_view: true, cull: Cull::None, cache: None }])
        .unwrap_err();
    assert!(matches!(err, RenderError::ShaderInvalid(ref m) if m.contains("2 images")), "{err:?}");
}
