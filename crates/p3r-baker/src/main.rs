use p3r_baker::glb::bake_pc0051_bundle_with_clips;
use p3r_baker::ktx2_writer::{encode_rgba8_to_bc7_ktx2, Bc7Mode};
use p3r_baker::p3rbin::write_p3rbin;
use serde::Serialize;
use std::env;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Serialize)]
struct BakeManifest {
    character: String,
    p3rbin: String,
    bone_count: usize,
    vertex_count: usize,
    index_count: usize,
    submesh_count: usize,
    material_count: usize,
    textures: Vec<String>,
}

fn default_extract_dir() -> PathBuf {
    if let Ok(v) = env::var("P3R_EXTRACT_DIR") {
        if !v.is_empty() {
            return PathBuf::from(v);
        }
    }
    let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(".local/state/agent-artifacts/p3r-re/2026-11/r2")
}

fn default_out_dir() -> PathBuf {
    if let Ok(v) = env::var("P3R_BAKED_DIR") {
        if !v.is_empty() {
            return PathBuf::from(v);
        }
    }
    let cache = env::var("XDG_CACHE_HOME").unwrap_or_else(|_| {
        let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        format!("{home}/.cache")
    });
    PathBuf::from(cache).join("p3r-rice/baked")
}

fn encode_png_to_ktx2(png_path: &Path, ktx2_path: &Path, mode: Bc7Mode) -> Result<(), String> {
    let img = image::open(png_path)
        .map_err(|e| format!("failed to open {}: {e}", png_path.display()))?
        .to_rgba8();
    let (width, height) = img.dimensions();
    let bytes = encode_rgba8_to_bc7_ktx2(width, height, img.as_raw(), mode)
        .map_err(|e| format!("failed to BC7-encode {}: {e}", png_path.display()))?;
    fs::write(ktx2_path, bytes)
        .map_err(|e| format!("failed to write {}: {e}", ktx2_path.display()))?;
    Ok(())
}

fn run_bake(character: &str, extract_dir: &Path, out_dir: &Path) -> Result<(), String> {
    if character != "PC0051" {
        return Err(format!(
            "unsupported character '{character}' in Phase 1 Spike (expected PC0051)"
        ));
    }

    let t0 = Instant::now();
    fs::create_dir_all(out_dir.join("textures"))
        .map_err(|e| format!("failed to create {}: {e}", out_dir.display()))?;

    let models_dir = extract_dir.join("raw/meshes/Xrd777/Characters/Player/PC0051/Models");
    let mat_json_dir = extract_dir.join("raw/json/Xrd777/Characters/Player/PC0051/Models");
    let anim_dir = extract_dir.join("raw/anims/Xrd777/Characters/Player/PC0051/AnmUI");
    let anim_glb = anim_dir.join("A_PC0051_UIA0002_BASE_CampTopLoop.glb");
    let skill_glb = anim_dir.join("A_PC0051_UIA0004_BASE_CampSkillLoop.glb");
    let item_glb = anim_dir.join("A_PC0051_UIA0006_BASE_CampItemLoop.glb");
    let equip_glb = anim_dir.join("A_PC0051_UIA0008_BASE_CampequipLoop.glb");
    let status_glb = anim_dir.join("A_PC0051_UIA0010_BASE_CampSTATUSLoop.glb");
    let system_glb = anim_dir.join("A_PC0051_UIA0012_BASE_CampQUESTLoop.glb");

    let extra_clips = [
        ("skill", skill_glb.as_path()),
        ("item", item_glb.as_path()),
        ("equip", equip_glb.as_path()),
        ("status", status_glb.as_path()),
        ("system", system_glb.as_path()),
    ];

    let bundle =
        bake_pc0051_bundle_with_clips(&models_dir, &mat_json_dir, &anim_glb, &extra_clips)
            .map_err(|e| format!("failed to bake PC0051 bundle: {e}"))?;

    let p3rbin_path = out_dir.join("PC0051.p3rbin");
    {
        let file = File::create(&p3rbin_path)
            .map_err(|e| format!("failed to create {}: {e}", p3rbin_path.display()))?;
        let mut writer = BufWriter::new(file);
        write_p3rbin(&mut writer, &bundle)
            .map_err(|e| format!("failed to write {}: {e}", p3rbin_path.display()))?;
    }

    let tex_specs = [
        (
            "raw/textures/Xrd777/Characters/Player/PC0051/Models/T_PC0051_C002_00_Col.png",
            "T_PC0051_C002_00_Col.ktx2",
            Bc7Mode::SrgbOpaque,
        ),
        (
            "raw/textures/Xrd777/Characters/Player/PC0051/Models/T_PC0051_F000_00_Col.png",
            "T_PC0051_F000_00_Col.ktx2",
            Bc7Mode::SrgbOpaque,
        ),
        (
            "raw/textures/Xrd777/Characters/Player/PC0051/Models/T_PC0051_E000_00_Col.png",
            "T_PC0051_E000_00_Col.ktx2",
            Bc7Mode::SrgbOpaque,
        ),
        (
            "raw/textures/Xrd777/UI/Camp/Material/CA_UI_CampColorCurve.png",
            "CA_UI_CampColorCurve.ktx2",
            Bc7Mode::UnormAlpha,
        ),
        (
            "raw/textures/Xrd777/UI/Camp/Root/Texture/T_UI_Camp_Caustics_00.png",
            "T_UI_Camp_Caustics_00.ktx2",
            Bc7Mode::UnormAlpha,
        ),
        (
            "raw/textures/Xrd777/UI/Facility/DAY_WAVE/Texture/Wave/T_UI_Field_Day_Wave_Warp_00.png",
            "T_UI_Field_Day_Wave_Warp_00.ktx2",
            Bc7Mode::UnormAlpha,
        ),
        (
            "raw/textures/Xrd777/UI/Facility/DAY_WAVE/Texture/Wave/T_UI_Field_Day_Wave_Warp_01.png",
            "T_UI_Field_Day_Wave_Warp_01.ktx2",
            Bc7Mode::UnormAlpha,
        ),
    ];

    let mut baked_textures = Vec::with_capacity(tex_specs.len());
    for (rel_png, out_name, mode) in tex_specs {
        let png_path = extract_dir.join(rel_png);
        let ktx2_path = out_dir.join("textures").join(out_name);
        encode_png_to_ktx2(&png_path, &ktx2_path, mode)?;
        baked_textures.push(out_name.to_string());
    }

    let manifest = BakeManifest {
        character: character.to_string(),
        p3rbin: "PC0051.p3rbin".to_string(),
        bone_count: bundle.bones.len(),
        vertex_count: bundle.vertices.len(),
        index_count: bundle.indices.len(),
        submesh_count: bundle.submeshes.len(),
        material_count: bundle.materials.len(),
        textures: baked_textures,
    };
    let manifest_json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("failed to serialize manifest: {e}"))?;
    fs::write(out_dir.join("manifest.json"), manifest_json)
        .map_err(|e| format!("failed to write manifest.json: {e}"))?;

    println!(
        "p3r-baker: baked {} ({} bones, {} verts, {} tris, {} clips, {} materials, {} KTX2/BC7 textures) into {} in {:.2}s",
        character,
        bundle.bones.len(),
        bundle.vertices.len(),
        bundle.indices.len() / 3,
        bundle.clips.len(),
        bundle.materials.len(),
        manifest.textures.len(),
        out_dir.display(),
        t0.elapsed().as_secs_f32()
    );
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 || args[1] != "bake" {
        eprintln!("usage: p3r-baker bake [--character PC0051] [--extract-dir DIR] [--out-dir DIR]");
        std::process::exit(64);
    }

    let mut character = "PC0051".to_string();
    let mut extract_dir = default_extract_dir();
    let mut out_dir = default_out_dir();

    let mut idx = 2;
    while idx < args.len() {
        match args[idx].as_str() {
            "--character" if idx + 1 < args.len() => {
                character = args[idx + 1].clone();
                idx += 2;
            }
            "--extract-dir" if idx + 1 < args.len() => {
                extract_dir = PathBuf::from(&args[idx + 1]);
                idx += 2;
            }
            "--out-dir" if idx + 1 < args.len() => {
                out_dir = PathBuf::from(&args[idx + 1]);
                idx += 2;
            }
            other => {
                eprintln!("p3r-baker: unknown or incomplete option '{other}'");
                std::process::exit(64);
            }
        }
    }

    if let Err(err) = run_bake(&character, &extract_dir, &out_dir) {
        eprintln!("p3r-baker: {err}");
        std::process::exit(1);
    }
}
