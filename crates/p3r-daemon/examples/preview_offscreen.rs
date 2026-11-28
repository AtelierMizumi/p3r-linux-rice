//! Renders full unclipped 1920x1080 offscreen previews of Root, SYSTEM, LOCK confirm modal,
//! CONFIG main, and CONFIG Audio (with failure banner) via `p3r_render::Renderer`.
//! Usage: cargo run --release --example preview_offscreen -p p3r-daemon -- [OUT_DIR]
use p3r_actions::settings::{
    AudioState, DisplayState, InputState, NetworkState, PowerState, SettingsSnapshot,
};
use p3r_data::{Pack, Spr, Texture};
use p3r_daemon::app::{load_config, load_root, load_system};
use p3r_daemon::screens::{
    backdrop_item, build_config_items, build_root_items, build_system_items, fit_viewport,
    placeholder_params,
};
use p3r_daemon::snapshot::SnapshotImage;
use p3r_render::text::{FontSet, TextSpec};
use p3r_render::{Policy, RenderedImage, Renderer, UiItem};
use p3r_ui::{ConfigEvent, ConfigState, RootEntry, SystemEvent, SystemParams, SystemState};
use std::path::{Path, PathBuf};

const OUT_W: u32 = 1920;
const OUT_H: u32 = 1080;
const CAMP: &str = "Xrd777/UI/Camp";

fn default_pack() -> PathBuf {
    if let Some(p) = std::env::var_os("P3R_PACK") {
        return PathBuf::from(p);
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join(".local/share/p3r-desktop/pack-dev")
}

fn synthetic_backdrop() -> SnapshotImage {
    let (w, h) = (64u32, 36u32);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 / (w - 1) as f32;
            let fy = y as f32 / (h - 1) as f32;
            let t = 0.5 * fx + 0.5 * fy;
            let r = (14.0 + 18.0 * t) as u8;
            let g = (22.0 + 26.0 * t) as u8;
            let b = (42.0 + 38.0 * t) as u8;
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    SnapshotImage { width: w, height: h, rgba }
}

fn synthetic_settings() -> SettingsSnapshot {
    SettingsSnapshot {
        audio: Ok(AudioState {
            volume_pct: 50,
            muted: false,
            sink_name: "Stub Audio Sink".into(),
        }),
        display: Ok(DisplayState {
            brightness_pct: Some(50),
            outputs: vec!["eDP-1 (1920x1080)".into()],
        }),
        network: Ok(NetworkState {
            wifi_enabled: Some(true),
            active_connections: vec!["StubWiFi (802-11-wireless: wlan0)".into()],
        }),
        power: Ok(PowerState {
            profile: Some("balanced".into()),
            choices: vec![
                "low-power".into(),
                "balanced".into(),
                "performance".into(),
            ],
            battery_summary: Some("100% (AC)".into()),
        }),
        input: Ok(InputState {
            ime_status: "active".into(),
            keyboard_layout: "English (US)".into(),
        }),
    }
}

fn save_rgba_png(path: &Path, img: &RenderedImage) -> Result<(), String> {
    let mut bytes = Vec::with_capacity((img.width * img.height * 4) as usize);
    for p in img.rgba.chunks_exact(4) {
        for &c in p {
            bytes.push((c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        }
    }
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), img.width, img.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .and_then(|mut w| w.write_image_data(&bytes))
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn render_and_save(
    renderer: &Renderer,
    fonts: &mut FontSet,
    atlas_id: &mut Option<u64>,
    backdrop: &SnapshotImage,
    scene_items: Vec<UiItem>,
    specs: Option<&[TextSpec]>,
    out_path: &Path,
) -> Result<(), String> {
    let mut items = vec![backdrop_item(backdrop, (OUT_W, OUT_H))];
    items.extend(scene_items);
    if let Some(specs) = specs {
        let (text_item, _) = fonts.build(specs).map_err(|e| e.to_string())?;
        items.extend(text_item);
        if let Some(old) = atlas_id.replace(fonts.atlas_texture_id()) {
            if old != fonts.atlas_texture_id() {
                renderer.forget_ui_texture(old);
            }
        }
    }
    let img = renderer
        .draw_ui(OUT_W, OUT_H, [0.0, 0.0, 0.0, 1.0], &items)
        .map_err(|e| e.to_string())?;
    save_rgba_png(out_path, &img)?;
    println!("wrote {}", out_path.display());
    Ok(())
}

fn run() -> Result<(), String> {
    let out_dir = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "out".into()));
    std::fs::create_dir_all(&out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;

    let pack_path = default_pack();
    let pack = Pack::open(&pack_path).map_err(|e| format!("{}: {e}", pack_path.display()))?;
    let root_data = load_root(&pack).map_err(|e| e.to_string())?;
    let system_data = load_system(&pack, root_data.plg.clone()).map_err(|e| e.to_string())?;
    let config_data = load_config(&pack, root_data.plg.clone()).map_err(|e| e.to_string())?;
    let read = |id: &str| pack.read(id).map_err(|e| format!("{id}: {e}"));
    let spr = Spr::from_json(&read(&format!("{CAMP}/Root/Texture/SPR_UI_Camp.json"))?)
        .map_err(|e| e.to_string())?;
    let tex12 = Texture::from_png_and_meta(
        &read(&format!("{CAMP}/Root/Texture/T_UI_Camp_12_texture.png"))?,
        &read(&format!("{CAMP}/Root/Texture/T_UI_Camp_12_texture.tex.json"))?,
    )
    .map_err(|e| e.to_string())?;
    let font_bytes: Result<Vec<Vec<u8>>, String> =
        ["Amrys-Medium", "FOT-SkipPro-E", "Font_FOT-SkipStd-E"]
            .iter()
            .map(|n| read(&format!("Xrd777/Font/{n}.otf")))
            .collect();
    let mut fonts = FontSet::load(font_bytes?).map_err(|e| e.to_string())?;

    let renderer = Renderer::new(Policy::intel_igpu()).map_err(|e| e.to_string())?;

    let backdrop = synthetic_backdrop();
    let white = Texture {
        width: 1,
        height: 1,
        srgb: false,
        rgba8: vec![255; 4],
    };
    let vp = fit_viewport((OUT_W, OUT_H));
    let root_params = placeholder_params();
    let sys_params = SystemParams::default();
    let mut atlas_id: Option<u64> = None;

    // 1. Root
    let root_items = build_root_items(
        &root_data,
        &spr,
        &tex12,
        &root_params,
        RootEntry::Skill,
        &white,
        vp,
    )
    .map_err(|e| e.to_string())?;
    render_and_save(
        &renderer,
        &mut fonts,
        &mut atlas_id,
        &backdrop,
        root_items,
        None,
        &out_dir.join("m5-full-root.png"),
    )?;

    // 2. SYSTEM steady
    let mut sys = SystemState::new();
    let (sys_items, sys_specs) =
        build_system_items(&sys, &system_data, &sys_params, None, &white, vp)
            .map_err(|e| e.to_string())?;
    render_and_save(
        &renderer,
        &mut fonts,
        &mut atlas_id,
        &backdrop,
        sys_items,
        Some(&sys_specs),
        &out_dir.join("m5-full-system.png"),
    )?;

    // 3. SYSTEM LOCK confirm modal
    for _ in 0..3 {
        sys.apply(SystemEvent::Down);
    }
    sys.apply(SystemEvent::Confirm);
    let (confirm_items, confirm_specs) =
        build_system_items(&sys, &system_data, &sys_params, None, &white, vp)
            .map_err(|e| e.to_string())?;
    render_and_save(
        &renderer,
        &mut fonts,
        &mut atlas_id,
        &backdrop,
        confirm_items,
        Some(&confirm_specs),
        &out_dir.join("m5-full-system-confirm.png"),
    )?;

    // 4. CONFIG main
    let mut cfg = ConfigState::new(synthetic_settings());
    let (cfg_items, cfg_specs) =
        build_config_items(&cfg, &config_data, None, &white, vp).map_err(|e| e.to_string())?;
    render_and_save(
        &renderer,
        &mut fonts,
        &mut atlas_id,
        &backdrop,
        cfg_items,
        Some(&cfg_specs),
        &out_dir.join("m5-full-config.png"),
    )?;

    // 5. CONFIG Audio detail with failure banner
    cfg.apply(ConfigEvent::Confirm);
    let (audio_items, audio_specs) = build_config_items(
        &cfg,
        &config_data,
        Some("Audio action failed: stub wpctl permission denied"),
        &white,
        vp,
    )
    .map_err(|e| e.to_string())?;
    render_and_save(
        &renderer,
        &mut fonts,
        &mut atlas_id,
        &backdrop,
        audio_items,
        Some(&audio_specs),
        &out_dir.join("m5-full-config-audio.png"),
    )?;

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("preview_offscreen: {e}");
        std::process::exit(1);
    }
}
