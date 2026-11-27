use p3r_baker::p3rbin::{read_p3rbin_slice, CharacterBundle};
use std::collections::HashMap;
use std::env;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AssetLoadError {
    #[error("I/O error loading {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("p3rbin parse error: {0}")]
    P3rBin(#[from] p3r_baker::p3rbin::P3rBinError),
    #[error("KTX2 parse error in {name}: {msg}")]
    Ktx2 { name: String, msg: String },
}

pub struct DecodedKtx2 {
    pub width: u32,
    pub height: u32,
    pub format: wgpu::TextureFormat,
    pub level0: Vec<u8>,
}

pub struct BakedAssets {
    pub bundle: CharacterBundle,
    pub textures: HashMap<String, DecodedKtx2>,
}

#[derive(Debug, Clone)]
pub struct ShellThemeColors {
    pub deep_bg: [f32; 3],
    pub grad_a: [f32; 3],
    pub grad_b: [f32; 3],
    pub env_fill: [f32; 3],
}

impl Default for ShellThemeColors {
    fn default() -> Self {
        Self {
            deep_bg: srgb_hex_to_linear("#051633"),
            grad_a: [0.278431, 0.372549, 0.741176],
            grad_b: [0.443137, 0.247059, 0.552941],
            env_fill: [0.332167, 0.543334, 0.807292],
        }
    }
}

pub fn default_baked_dir() -> PathBuf {
    if let Ok(val) = env::var("P3R_BAKED_DIR") {
        if !val.is_empty() {
            return PathBuf::from(val);
        }
    }
    let cache = env::var("XDG_CACHE_HOME").unwrap_or_else(|_| {
        let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        format!("{home}/.cache")
    });
    PathBuf::from(cache).join("p3r-rice/baked")
}

pub fn srgb_hex_to_linear(hex: &str) -> [f32; 3] {
    let clean = hex.trim_start_matches('#');
    if clean.len() != 6 {
        return [0.02, 0.08, 0.2];
    }
    let parse_chan = |s: &str| -> f32 {
        let v = u8::from_str_radix(s, 16).unwrap_or(0) as f32 / 255.0;
        v.powf(2.2)
    };
    [
        parse_chan(&clean[0..2]),
        parse_chan(&clean[2..4]),
        parse_chan(&clean[4..6]),
    ]
}

pub fn load_baked_assets(baked_dir: &Path, character: &str) -> Result<BakedAssets, AssetLoadError> {
    let p3rbin_path = baked_dir.join(format!("{character}.p3rbin"));
    let p3rbin_bytes = std::fs::read(&p3rbin_path).map_err(|source| AssetLoadError::Io {
        path: p3rbin_path.clone(),
        source,
    })?;
    let bundle = read_p3rbin_slice(&p3rbin_bytes)?;

    let tex_dir = baked_dir.join("textures");
    let mut textures = HashMap::new();

    let required = [
        "CA_UI_CampColorCurve.ktx2",
        "T_UI_Camp_Caustics_00.ktx2",
        "T_UI_Field_Day_Wave_Warp_00.ktx2",
        "T_UI_Field_Day_Wave_Warp_01.ktx2",
    ];
    let mut names: Vec<String> = required.iter().map(|s| (*s).to_string()).collect();
    for mat in &bundle.materials {
        if !mat.color_tex_name.is_empty() && !names.contains(&mat.color_tex_name) {
            names.push(mat.color_tex_name.clone());
        }
    }

    for name in names {
        let path = tex_dir.join(&name);
        let bytes = std::fs::read(&path).map_err(|source| AssetLoadError::Io {
            path: path.clone(),
            source,
        })?;
        let ktx = ktx2::Reader::new(&bytes).map_err(|e| AssetLoadError::Ktx2 {
            name: name.clone(),
            msg: format!("{e:?}"),
        })?;
        let hdr = ktx.header();
        let format = match hdr.format {
            Some(ktx2::Format::BC7_SRGB_BLOCK) => wgpu::TextureFormat::Bc7RgbaUnormSrgb,
            Some(ktx2::Format::BC7_UNORM_BLOCK) => wgpu::TextureFormat::Bc7RgbaUnorm,
            other => {
                return Err(AssetLoadError::Ktx2 {
                    name,
                    msg: format!("unsupported KTX2 format {other:?}"),
                });
            }
        };
        let level0 = ktx
            .levels()
            .next()
            .ok_or_else(|| AssetLoadError::Ktx2 {
                name: name.clone(),
                msg: "missing mip level 0".to_string(),
            })?
            .data
            .to_vec();
        textures.insert(
            name,
            DecodedKtx2 {
                width: hdr.pixel_width,
                height: hdr.pixel_height,
                format,
                level0,
            },
        );
    }

    Ok(BakedAssets { bundle, textures })
}

pub fn load_theme_colors(theme_path: Option<&Path>) -> ShellThemeColors {
    let mut colors = ShellThemeColors::default();
    let Some(path) = theme_path else {
        return colors;
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return colors;
    };
    let Ok(parsed) = toml::from_str::<toml::Value>(&text) else {
        return colors;
    };
    if let Some(shell) = parsed
        .get("characters")
        .and_then(|c| c.get("makoto"))
        .and_then(|m| m.get("shell"))
    {
        if let Some(bg) = shell.get("deep_bg").and_then(|v| v.as_str()) {
            colors.deep_bg = srgb_hex_to_linear(bg);
        }
        if let Some(ga) = shell.get("grad_a").and_then(|v| v.as_str()) {
            colors.grad_a = srgb_hex_to_linear(ga);
        }
        if let Some(gb) = shell.get("grad_b").and_then(|v| v.as_str()) {
            colors.grad_b = srgb_hex_to_linear(gb);
        }
    }
    colors
}
