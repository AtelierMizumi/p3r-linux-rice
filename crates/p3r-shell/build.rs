use std::env;
use std::fs;
use std::path::Path;

fn main() {
    let out_dir = env::var("OUT_DIR").expect("OUT_DIR missing");
    let out_path = Path::new(&out_dir);

    let shaders = [
        "camp_monochrome",
        "camp_wave",
        "blit_backdrop",
        "chara_camp",
        "chara_olop",
        "water_light",
    ];

    let mut validator = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    );
    let spv_opts = naga::back::spv::Options {
        lang_version: (1, 3),
        flags: naga::back::spv::WriterFlags::LABEL_VARYINGS
            | naga::back::spv::WriterFlags::FORCE_POINT_SIZE,
        bounds_check_policies: naga::proc::BoundsCheckPolicies {
            index: naga::proc::BoundsCheckPolicy::Unchecked,
            buffer: naga::proc::BoundsCheckPolicy::Unchecked,
            image_load: naga::proc::BoundsCheckPolicy::Unchecked,
            binding_array: naga::proc::BoundsCheckPolicy::Unchecked,
        },
        ..Default::default()
    };

    for name in shaders {
        let rel = format!("shaders/{name}.wgsl");
        println!("cargo:rerun-if-changed={rel}");
        let src = fs::read_to_string(&rel)
            .unwrap_or_else(|e| panic!("failed to read {rel}: {e}"));
        let module = naga::front::wgsl::parse_str(&src)
            .unwrap_or_else(|e| panic!("WGSL parse error in {rel}: {e:?}"));
        let info = validator
            .validate(&module)
            .unwrap_or_else(|e| panic!("WGSL validation error in {rel}: {e:?}"));
        let words = naga::back::spv::write_vec(&module, &info, &spv_opts, None)
            .unwrap_or_else(|e| panic!("SPIR-V emit error in {rel}: {e:?}"));

        let mut bytes = Vec::with_capacity(words.len() * 4);
        for w in words {
            bytes.extend_from_slice(&w.to_le_bytes());
        }
        let spv_out = out_path.join(format!("{name}.spv"));
        fs::write(&spv_out, bytes)
            .unwrap_or_else(|e| panic!("failed to write {}: {e}", spv_out.display()));
    }
}
