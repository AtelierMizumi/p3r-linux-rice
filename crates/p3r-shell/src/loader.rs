#![allow(dead_code)]

use crate::power::{GpuPolicy, HardwareConfig, PowerPolicy, QualityTierSetting};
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

#[derive(Debug, Clone)]
pub struct OutputsConfig {
    pub primary_preference: Vec<String>,
    pub overlay_follows_focus: bool,
    pub secondary_background_mode: String,
}

impl Default for OutputsConfig {
    fn default() -> Self {
        Self {
            primary_preference: vec!["HDMI-A-1".to_string(), "eDP-1".to_string()],
            overlay_follows_focus: true,
            secondary_background_mode: "solid".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct CharacterTheme {
    pub key: String,
    pub id: String,
    pub label: String,
    pub f_camp_mode: bool,
    pub colors: ShellThemeColors,
    pub primary: [f32; 3],
    pub highlight: [f32; 3],
    pub secondary_solid: [f32; 3],
    pub water_light_a: [f32; 3],
    pub water_light_b: [f32; 3],
    pub outline_ink: [f32; 3],
    pub cursor_fill: [f32; 3],
    pub cursor_text: [f32; 3],
    pub text_primary: [f32; 3],
    pub text_muted: [f32; 3],
}

impl Default for CharacterTheme {
    fn default() -> Self {
        Self {
            key: "makoto".to_string(),
            id: "PC0051".to_string(),
            label: "Makoto Blue".to_string(),
            f_camp_mode: false,
            colors: ShellThemeColors::default(),
            primary: srgb_hex_to_linear("#008CFF"),
            highlight: srgb_hex_to_linear("#00E5FF"),
            secondary_solid: srgb_hex_to_linear("#071C3D"),
            water_light_a: srgb_hex_to_linear("#29B6FF"),
            water_light_b: srgb_hex_to_linear("#0E5CE6"),
            outline_ink: srgb_hex_to_linear("#040A16"),
            cursor_fill: srgb_hex_to_linear("#00E5FF"),
            cursor_text: srgb_hex_to_linear("#031024"),
            text_primary: srgb_hex_to_linear("#F4F8FF"),
            text_muted: srgb_hex_to_linear("#9BC2EB"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ShellConfig {
    pub default_character: String,
    pub outputs: OutputsConfig,
    pub power: PowerPolicy,
    pub hardware: HardwareConfig,
    pub characters: HashMap<String, CharacterTheme>,
}

impl Default for ShellConfig {
    fn default() -> Self {
        let mut characters = HashMap::new();
        characters.insert("makoto".to_string(), CharacterTheme::default());
        Self {
            default_character: "makoto".to_string(),
            outputs: OutputsConfig::default(),
            power: PowerPolicy::default(),
            hardware: HardwareConfig::default(),
            characters,
        }
    }
}

impl ShellConfig {
    pub fn active_character(&self) -> CharacterTheme {
        self.characters
            .get(&self.default_character)
            .cloned()
            .or_else(|| self.characters.values().next().cloned())
            .unwrap_or_default()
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

pub fn load_shell_config(theme_path: Option<&Path>) -> ShellConfig {
    let mut cfg = ShellConfig::default();
    let Some(path) = theme_path else {
        return cfg;
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return cfg;
    };
    let Ok(parsed) = toml::from_str::<toml::Value>(&text) else {
        return cfg;
    };

    if let Some(default_char) = parsed
        .get("meta")
        .and_then(|m| m.get("default_character"))
        .and_then(|v| v.as_str())
    {
        cfg.default_character = default_char.to_string();
    }

    if let Some(outputs) = parsed.get("outputs") {
        if let Some(arr) = outputs.get("primary_preference").and_then(|v| v.as_array()) {
            let prefs: Vec<String> = arr
                .iter()
                .filter_map(|v| v.as_str().map(ToString::to_string))
                .collect();
            if !prefs.is_empty() {
                cfg.outputs.primary_preference = prefs;
            }
        }
        if let Some(follow) = outputs.get("overlay_follows_focus").and_then(|v| v.as_bool()) {
            cfg.outputs.overlay_follows_focus = follow;
        }
        if let Some(mode) = outputs
            .get("secondary_background_mode")
            .and_then(|v| v.as_str())
        {
            cfg.outputs.secondary_background_mode = mode.to_string();
        }
    }

    if let Some(power) = parsed.get("power") {
        if let Some(v) = power.get("ac_fps").and_then(|v| v.as_integer()) {
            cfg.power.ac_fps = v.max(0) as u32;
        }
        if let Some(v) = power.get("battery_fps").and_then(|v| v.as_integer()) {
            cfg.power.battery_fps = v.max(0) as u32;
        }
        if let Some(v) = power
            .get("battery_static_background")
            .and_then(|v| v.as_bool())
        {
            cfg.power.battery_static_background = v;
        }
        if let Some(v) = power.get("idle_pause_seconds").and_then(|v| v.as_integer()) {
            cfg.power.idle_pause_seconds = v.max(1) as u64;
        }
        if let Some(v) = power.get("fullscreen_fps").and_then(|v| v.as_integer()) {
            cfg.power.fullscreen_fps = v.max(0) as u32;
        }
        if let Some(v) = power.get("hidden_overlay_fps").and_then(|v| v.as_integer()) {
            cfg.power.hidden_overlay_fps = v.max(0) as u32;
        }
    }

    if let Some(chars_table) = parsed.get("characters").and_then(|c| c.as_table()) {
        for (key, entry) in chars_table {
            let mut ch = if key == "makoto" {
                CharacterTheme::default()
            } else {
                CharacterTheme {
                    key: key.clone(),
                    ..CharacterTheme::default()
                }
            };
            ch.key = key.clone();
            if let Some(id) = entry.get("id").and_then(|v| v.as_str()) {
                ch.id = id.to_string();
            }
            if let Some(label) = entry.get("label").and_then(|v| v.as_str()) {
                ch.label = label.to_string();
            }
            if let Some(fc) = entry.get("f_camp_mode").and_then(|v| v.as_bool()) {
                ch.f_camp_mode = fc;
            }
            if let Some(shell) = entry.get("shell") {
                read_hex(shell, "deep_bg", &mut ch.colors.deep_bg);
                read_hex(shell, "grad_a", &mut ch.colors.grad_a);
                read_hex(shell, "grad_b", &mut ch.colors.grad_b);
                read_hex(shell, "primary", &mut ch.primary);
                read_hex(shell, "highlight", &mut ch.highlight);
                read_hex(shell, "secondary_solid", &mut ch.secondary_solid);
                read_hex(shell, "water_light_a", &mut ch.water_light_a);
                read_hex(shell, "water_light_b", &mut ch.water_light_b);
                read_hex(shell, "outline_ink", &mut ch.outline_ink);
                read_hex(shell, "cursor_fill", &mut ch.cursor_fill);
                read_hex(shell, "cursor_text", &mut ch.cursor_text);
                read_hex(shell, "text_primary", &mut ch.text_primary);
                read_hex(shell, "text_muted", &mut ch.text_muted);
            }
            if let Some(mats) = entry.get("materials") {
                read_hex(mats, "gradation_a", &mut ch.colors.grad_a);
                read_hex(mats, "gradation_b", &mut ch.colors.grad_b);
            }
            cfg.characters.insert(key.clone(), ch);
        }
    }

    if let Some(hw) = parsed.get("hardware") {
        if let Some(v) = hw.get("gpu_policy").and_then(|v| v.as_str()) {
            cfg.hardware.gpu_policy = GpuPolicy::parse_str(v);
        }
        if let Some(v) = hw.get("quality_tier").and_then(|v| v.as_str()) {
            cfg.hardware.quality_tier = QualityTierSetting::parse_str(v);
        }
    }

    if let Ok(raw) = env::var("P3R_GPU_POLICY") {
        if !raw.is_empty() {
            cfg.hardware.gpu_policy = GpuPolicy::parse_str(&raw);
        }
    }
    if let Ok(raw) = env::var("P3R_QUALITY_TIER") {
        if !raw.is_empty() {
            cfg.hardware.quality_tier = QualityTierSetting::parse_str(&raw);
        }
    }

    cfg
}

fn read_hex(table: &toml::Value, key: &str, out: &mut [f32; 3]) {
    if let Some(hex) = table.get(key).and_then(|v| v.as_str()) {
        *out = srgb_hex_to_linear(hex);
    }
}

pub fn load_theme_colors(theme_path: Option<&Path>) -> ShellThemeColors {
    load_shell_config(theme_path).active_character().colors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_repo_p3r_theme_toml_characters_outputs_and_power() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let theme_path = manifest_dir.join("../../themes/p3r-theme.toml");
        let cfg = load_shell_config(Some(&theme_path));

        assert_eq!(cfg.default_character, "makoto");
        assert_eq!(
            cfg.outputs.primary_preference,
            vec!["HDMI-A-1".to_string(), "eDP-1".to_string()]
        );
        assert!(cfg.outputs.overlay_follows_focus);
        assert_eq!(cfg.power.ac_fps, 60);
        assert_eq!(cfg.power.battery_fps, 30);
        assert_eq!(cfg.power.idle_pause_seconds, 60);
        assert_eq!(cfg.hardware.gpu_policy, GpuPolicy::Auto);
        assert_eq!(cfg.hardware.quality_tier, QualityTierSetting::Auto);

        let makoto = cfg.characters.get("makoto").expect("makoto missing");
        assert_eq!(makoto.id, "PC0051");
        assert!(!makoto.f_camp_mode);

        let kirijo = cfg.characters.get("kirijo").expect("kirijo missing");
        assert_eq!(kirijo.id, "PC0005");
        assert!(kirijo.f_camp_mode);
    }
}
