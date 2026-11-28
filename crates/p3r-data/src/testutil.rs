//! Test helpers: a tiny glb builder and access to the real dev pack.
use glam::Vec3;

pub struct BoneSpec {
    pub name: &'static str,
    pub parent: Option<usize>,
    pub translation: [f32; 3],
}

pub struct SkinSpec {
    pub bones: Vec<BoneSpec>,
    pub positions: Vec<[f32; 3]>,
    pub joints: Vec<[u8; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub with_skin: bool,
}

pub fn glb(json: &str, bin: &[u8]) -> Vec<u8> {
    let mut j = json.as_bytes().to_vec();
    while j.len() % 4 != 0 {
        j.push(b' ');
    }
    let mut b = bin.to_vec();
    while b.len() % 4 != 0 {
        b.push(0);
    }
    let total = 12 + 8 + j.len() + 8 + b.len();
    let mut out = Vec::new();
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(j.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&j);
    out.extend_from_slice(&(b.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&b);
    out
}

/// One skinned triangle (or any vertex list, indices 0..n) with the given bones. Bind pose = node transforms.
pub fn skinned_glb(spec: &SkinSpec) -> Vec<u8> {
    let n = spec.positions.len();
    let mut bin = Vec::new();
    let mut views = Vec::new();
    let mut add = |bytes: &[u8], bin: &mut Vec<u8>| {
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        let off = bin.len();
        bin.extend_from_slice(bytes);
        views.push((off, bytes.len()));
        views.len() - 1
    };
    let pos: Vec<u8> = spec.positions.iter().flatten().flat_map(|f| f.to_le_bytes()).collect();
    let jnt: Vec<u8> = spec.joints.iter().flatten().copied().collect();
    let wgt: Vec<u8> = spec.weights.iter().flatten().flat_map(|f| f.to_le_bytes()).collect();
    let idx: Vec<u8> = (0..n as u16).flat_map(|i| i.to_le_bytes()).collect();
    // world translation of each bone (translation-only chains) -> inverse bind
    let mut world = vec![Vec3::ZERO; spec.bones.len()];
    for (i, b) in spec.bones.iter().enumerate() {
        let local = Vec3::from(b.translation);
        world[i] = local + b.parent.map(|p| world[p]).unwrap_or(Vec3::ZERO);
    }
    let ibm: Vec<u8> = world
        .iter()
        .flat_map(|w| {
            let m = glam::Mat4::from_translation(-*w);
            m.to_cols_array().into_iter().flat_map(|f| f.to_le_bytes()).collect::<Vec<u8>>()
        })
        .collect();
    let (vp, vj, vw, vi, vm) = (add(&pos, &mut bin), add(&jnt, &mut bin), add(&wgt, &mut bin), add(&idx, &mut bin), add(&ibm, &mut bin));
    let bv: Vec<String> = views.iter().map(|(o, l)| format!(r#"{{"buffer":0,"byteOffset":{o},"byteLength":{l}}}"#)).collect();
    let nb = spec.bones.len();
    let mut nodes = Vec::new();
    for (i, b) in spec.bones.iter().enumerate() {
        let kids: Vec<String> = spec.bones.iter().enumerate().filter(|(_, c)| c.parent == Some(i)).map(|(k, _)| k.to_string()).collect();
        let ch = if kids.is_empty() { String::new() } else { format!(r#","children":[{}]"#, kids.join(",")) };
        nodes.push(format!(r#"{{"name":"{}","translation":[{},{},{}]{ch}}}"#, b.name, b.translation[0], b.translation[1], b.translation[2]));
    }
    let skin = if spec.with_skin { r#","skin":0"# } else { "" };
    nodes.push(format!(r#"{{"name":"mesh","mesh":0{skin}}}"#));
    let joints: Vec<String> = (0..nb).map(|i| i.to_string()).collect();
    let skins = if spec.with_skin {
        format!(r#","skins":[{{"inverseBindMatrices":4,"joints":[{}],"skeleton":0}}]"#, joints.join(","))
    } else {
        String::new()
    };
    let attrs = if spec.with_skin { r#","JOINTS_0":2,"WEIGHTS_0":3"# } else { "" };
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0,{nb}]}}],"nodes":[{nodes}],
"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0{attrs}}},"indices":1,"material":0}}]}}],
"materials":[{{"name":"M_Test"}}]{skins},
"accessors":[
{{"bufferView":{vp},"componentType":5126,"count":{n},"type":"VEC3","min":[-10,-10,-10],"max":[10,10,10]}},
{{"bufferView":{vi},"componentType":5123,"count":{n},"type":"SCALAR"}},
{{"bufferView":{vj},"componentType":5121,"count":{n},"type":"VEC4"}},
{{"bufferView":{vw},"componentType":5126,"count":{n},"type":"VEC4"}},
{{"bufferView":{vm},"componentType":5126,"count":{nb},"type":"MAT4"}}],
"bufferViews":[{bv}],"buffers":[{{"byteLength":{len}}}]}}"#,
        nodes = nodes.join(","),
        bv = bv.join(","),
        len = bin.len()
    );
    glb(&json, &bin)
}

/// The dev pack built from the owner's game files, or None (with a printed reason) when absent.
/// `P3R_REQUIRE_ASSETS=1` turns the skip into a failure.
pub fn real_pack() -> Option<crate::Pack> {
    let dir = std::env::var("P3R_PACK_DIR").unwrap_or_else(|_| format!("{}/.local/share/p3r-desktop/pack-dev", std::env::var("HOME").unwrap_or_default()));
    match crate::Pack::open(std::path::Path::new(&dir)) {
        Ok(p) => Some(p),
        Err(e) => {
            if std::env::var("P3R_REQUIRE_ASSETS").as_deref() == Ok("1") {
                panic!("P3R_REQUIRE_ASSETS=1 but pack {dir} unusable: {e}");
            }
            eprintln!("SKIPPED: dev pack not available at {dir}: {e}");
            None
        }
    }
}

pub struct TrackSpec {
    pub bone: usize,
    pub path: &'static str, // translation | rotation | scale
    pub times: Vec<f32>,
    pub values: Vec<Vec<f32>>,
}

/// A glb with named nodes and one animation (linear samplers).
pub fn clip_glb(bones: &[&str], tracks: &[TrackSpec]) -> Vec<u8> {
    let mut bin: Vec<u8> = Vec::new();
    let mut views = Vec::new();
    let mut accessors = Vec::new();
    let mut samplers = Vec::new();
    let mut channels = Vec::new();
    for (ti, t) in tracks.iter().enumerate() {
        let mut push = |bytes: Vec<u8>, ty: &str, count: usize, extra: &str| -> usize {
            let off = bin.len();
            bin.extend_from_slice(&bytes);
            views.push(format!(r#"{{"buffer":0,"byteOffset":{off},"byteLength":{}}}"#, bytes.len()));
            accessors.push(format!(r#"{{"bufferView":{},"componentType":5126,"count":{count},"type":"{ty}"{extra}}}"#, views.len() - 1));
            accessors.len() - 1
        };
        let tb: Vec<u8> = t.times.iter().flat_map(|f| f.to_le_bytes()).collect();
        let (lo, hi) = (t.times.iter().cloned().fold(f32::MAX, f32::min), t.times.iter().cloned().fold(f32::MIN, f32::max));
        let input = push(tb, "SCALAR", t.times.len(), &format!(r#","min":[{lo}],"max":[{hi}]"#));
        let vb: Vec<u8> = t.values.iter().flatten().flat_map(|f| f.to_le_bytes()).collect();
        let ty = if t.path == "rotation" { "VEC4" } else { "VEC3" };
        let output = push(vb, ty, t.values.len(), "");
        samplers.push(format!(r#"{{"input":{input},"output":{output},"interpolation":"LINEAR"}}"#));
        channels.push(format!(r#"{{"sampler":{ti},"target":{{"node":{},"path":"{}"}}}}"#, t.bone, t.path));
    }
    let nodes: Vec<String> = bones.iter().map(|n| format!(r#"{{"name":"{n}"}}"#)).collect();
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{}],
"animations":[{{"samplers":[{}],"channels":[{}]}}],"accessors":[{}],"bufferViews":[{}],"buffers":[{{"byteLength":{}}}]}}"#,
        nodes.join(","),
        samplers.join(","),
        channels.join(","),
        accessors.join(","),
        views.join(","),
        bin.len()
    );
    glb(&json, &bin)
}

/// Rewrites the JSON chunk of a glb with `f`, keeping the binary chunk.
pub fn mutate_json(glb_bytes: &[u8], f: impl Fn(&str) -> String) -> Vec<u8> {
    let jl = u32::from_le_bytes(glb_bytes[12..16].try_into().unwrap()) as usize;
    let json = std::str::from_utf8(&glb_bytes[20..20 + jl]).unwrap().trim_end().to_string();
    let bin_start = 20 + jl + 8;
    glb(&f(&json), &glb_bytes[bin_start..])
}

/// Replaces the first occurrence of `from` in the whole glb with `to` (same length).
pub fn patch_bytes(glb_bytes: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let pos = glb_bytes.windows(from.len()).position(|w| w == from).expect("pattern present");
    let mut out = glb_bytes.to_vec();
    out[pos..pos + from.len()].copy_from_slice(to);
    out
}
