//! Renders full unclipped 1920x1080 offscreen previews of Root, SYSTEM, LOCK confirm modal,
//! CONFIG main, and CONFIG Audio (with failure banner) via `p3r_render::Renderer`.
//! Usage: cargo run --release --example preview_offscreen -p p3r-daemon -- [OUT_DIR]
use p3r_render::camp_light::ShardOn;
use p3r_actions::camp::{
    AudioSink, BluetoothDevice, CalendarDate, CalendarNote, CalendarSnapshot, ClipboardEntry,
    CommuSnapshot, DiskUsage, EquipSnapshot, ItemSnapshot, NiriWindow, NiriWorkspace,
    PersonaSnapshot, QuestSnapshot, QuestTask, RecentFile, SavedConnection, StatusSnapshot,
    UserService, WifiAp,
};
use p3r_actions::desktop::App;
use p3r_actions::settings::{
    AudioState, DisplayState, PowerState,
};
use p3r_data::{CampParamSkill, Pack, Spr, Texture};
use p3r_daemon::app::{load_root, load_system};
use p3r_daemon::policy::Screen;
use p3r_daemon::screens::{
    backdrop_item, build_camp_items, build_config_items, build_shortcuts_items, build_root_hud, build_root_items,
    build_root_vfx_layers, build_skill_items, build_system_items, fit_viewport, hero_style, load_sheet,
    placeholder_crosshair, placeholder_params, project_evoker_canvas, push_m7_backdrop,
    push_m7_hero, snapshot_texture, stand_aside, water_surface, CampLight, CampStageAssets, RootVfxAssets,
};
use p3r_daemon::snapshot::SnapshotImage;
use p3r_daemon::wipe::{Wipe, WipeKind};
use p3r_render::text::{FontSet, TextSpec};
use p3r_render::{BackdropPass, HeroPass, Policy, RenderedImage, Renderer, UiItem};
use p3r_ui::{
    categories_from, CampScreenKind, CampSnapshot, CampState, ConfigEvent, ConfigState,
    RootAnimClock, RootEntry, RootStatusText, SkillData, SkillEvent, SkillState, SystemEvent,
    SystemParams, SystemState,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const OUT_W: u32 = 1920;
const OUT_H: u32 = 1080;
/// Seconds on the Skill page after which its light streaks have stopped turning.
const STREAKS_AT_REST: f32 = 2.0;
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

#[allow(clippy::too_many_arguments)]
fn render_and_save_sized(
    renderer: &Renderer,
    fonts: &mut FontSet,
    atlas_id: &mut Option<u64>,
    backdrop: &SnapshotImage,
    out_w: u32,
    out_h: u32,
    scene_items: Vec<UiItem>,
    specs: Option<&[TextSpec]>,
    out_path: &Path,
) -> Result<(), String> {
    let mut items = vec![backdrop_item(backdrop, (out_w, out_h))];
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
        .draw_ui(out_w, out_h, [0.0, 0.0, 0.0, 1.0], &items)
        .map_err(|e| e.to_string())?;
    save_rgba_png(out_path, &img)?;
    println!("wrote {}", out_path.display());
    Ok(())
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
    render_and_save_sized(
        renderer,
        fonts,
        atlas_id,
        backdrop,
        OUT_W,
        OUT_H,
        scene_items,
        specs,
        out_path,
    )
}

fn run() -> Result<(), String> {
    let out_dir = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "out".into()));
    std::fs::create_dir_all(&out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;

    let pack_path = default_pack();
    let pack = Pack::open(&pack_path).map_err(|e| format!("{}: {e}", pack_path.display()))?;
    let root_data = load_root(&pack).map_err(|e| e.to_string())?;
    let system_data = load_system(&pack, root_data.plg.clone()).map_err(|e| e.to_string())?;
    let read = |id: &str| pack.read(id).map_err(|e| format!("{id}: {e}"));
    let spr = Spr::from_json(&read(&format!("{CAMP}/Root/Texture/SPR_UI_Camp.json"))?)
        .map_err(|e| e.to_string())?;
    let sheet = load_sheet(&pack, &spr).map_err(|e| e.to_string())?;
    // The pictures of the applications installed here.
    let installed = p3r_actions::desktop::scan(&p3r_actions::desktop::xdg_app_dirs(), &[], &[]);
    let icons = p3r_daemon::icon_sheet::IconSheet::build(&installed, 44, None, &p3r_actions::icons::icon_roots(), (&[], 0, None)).unwrap_or_default();
    let tex12 = Arc::new(
        Texture::from_png_and_meta(
            &read(&format!("{CAMP}/Root/Texture/T_UI_Camp_12_texture.png"))?,
            &read(&format!("{CAMP}/Root/Texture/T_UI_Camp_12_texture.tex.json"))?,
        )
        .map_err(|e| e.to_string())?,
    );
    let font_bytes: Result<Vec<Vec<u8>>, String> =
        ["Amrys-Medium", "FOT-SkipPro-E", "Font_FOT-SkipStd-E"]
            .iter()
            .map(|n| read(&format!("Xrd777/Font/{n}.otf")))
            .collect();
    let mut fonts = FontSet::load(font_bytes?).map_err(|e| e.to_string())?;

    let renderer = Renderer::new(Policy::for_this_machine()).map_err(|e| e.to_string())?;

    let backdrop = synthetic_backdrop();
    let white = Arc::new(Texture {
        width: 1,
        height: 1,
        srgb: false,
        rgba8: vec![255; 4],
    });
    let vp = fit_viewport((OUT_W, OUT_H));
    let root_params = placeholder_params();
    let sys_params = SystemParams { day: Some(23), ..Default::default() };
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

    let param = CampParamSkill::from_json(&read(&format!("{CAMP}/Param/DT_CampParamSkill.json"))?)
        .map_err(|e| e.to_string())?;
    let skill_data = SkillData {
        crosshair: placeholder_crosshair(&param),
        param,
    };
    let sample_apps = vec![
        App { id: "app-kitty.desktop".into(), name: "Kitty Terminal (app)".into(), comment: None, icon: None, categories: vec!["Utility".into()], exec: "/bin/true".into(), try_exec: None, terminal: false, path: None, desktop_file: "/x".into() },
        App { id: "app-firefox.desktop".into(), name: "App Launcher Sample".into(), comment: None, icon: None, categories: vec!["Utility".into()], exec: "/bin/true".into(), try_exec: None, terminal: false, path: None, desktop_file: "/x".into() },
        App { id: "app-vi.desktop".into(), name: "Tiếng Việt & 日本語 App".into(), comment: None, icon: None, categories: vec!["Utility".into()], exec: "/bin/true".into(), try_exec: None, terminal: false, path: None, desktop_file: "/x".into() },
    ];

    // 6. Skill screen with live IME preedit ("Filter: app[あい]")
    let mut sk_ime = SkillState::new(categories_from(&sample_apps, &["app-kitty.desktop".into()]), 8);
    sk_ime.apply(SkillEvent::NextCategory, 0.0);
    sk_ime.apply(SkillEvent::Filter("app".into()), 0.0);
    sk_ime.set_preedit(Some("あい".into()));
    let sk_l = build_skill_items(&sk_ime, &skill_data, &root_data.plg, &sheet, &icons, 0.0, None, &white, vp)
        .map_err(|e| e.to_string())?;
    render_and_save(
        &renderer,
        &mut fonts,
        &mut atlas_id,
        &backdrop,
        sk_l.under.into_iter().chain(sk_l.over).collect(),
        Some(&sk_l.specs),
        &out_dir.join("m6-skill-ime-preedit.png"),
    )?;

    // 7. HiDPI 2x (3840x2160) Root & Skill
    let (w2, h2) = (3840u32, 2160u32);
    let vp2 = fit_viewport((w2, h2));
    let root_2x = build_root_items(
        &root_data,
        &spr,
        &tex12,
        &root_params,
        RootEntry::Skill,
        &white,
        vp2,
    )
    .map_err(|e| e.to_string())?;
    render_and_save_sized(
        &renderer,
        &mut fonts,
        &mut atlas_id,
        &backdrop,
        w2,
        h2,
        root_2x,
        None,
        &out_dir.join("m6-hidpi2x-root.png"),
    )?;

    let mut sk_2x = SkillState::new(categories_from(&sample_apps, &[]), 8);
    sk_2x.apply(SkillEvent::NextCategory, 0.0);
    let sk2_l = build_skill_items(&sk_2x, &skill_data, &root_data.plg, &sheet, &icons, 0.0, None, &white, vp2)
        .map_err(|e| e.to_string())?;
    render_and_save_sized(
        &renderer,
        &mut fonts,
        &mut atlas_id,
        &backdrop,
        w2,
        h2,
        sk2_l.under.into_iter().chain(sk2_l.over).collect(),
        Some(&sk2_l.specs),
        &out_dir.join("m6-hidpi2x-skill.png"),
    )?;

    // 8. M7 full 1920x1080 renders (4x MSAA + BackdropPass + HeroPass + bone-projected crosshair)
    let mut stage = CampStageAssets::load(&pack).map_err(|e| e.to_string())?;
    if let Err(e) = p3r_daemon::soul::Soul::open(&default_pack().with_file_name("soul")).and_then(|s| stage.give_card(&s)) {
        println!("no tarot card: {e}");
    }
    let mut backdrop_pass = BackdropPass::new(&renderer, stage.backdrop_textures())
        .map_err(|e| e.to_string())?;
    let camp_light = CampLight::load(&pack).map_err(|e| e.to_string())?;
    backdrop_pass.set_water_light(&camp_light.water).map_err(|e| e.to_string())?;
    let mut hero_pass = HeroPass::new(&renderer, &stage.hero).map_err(|e| e.to_string())?;
    hero_pass.set_glass(&camp_light.sheet).map_err(|e| e.to_string())?;
    // P3R_PREVIEW_WALLPAPER: a PNG to stand in the water.
    let snap_tex = match std::env::var_os("P3R_PREVIEW_WALLPAPER") {
        Some(p) => Arc::new(p3r_daemon::wallpaper::decode(&std::fs::read(p).map_err(|e| e.to_string())?).ok_or("not a PNG")?),
        None => snapshot_texture(backdrop.clone()),
    };

    // What Stats does to Makoto: the face in his glass, and whether a card stands in his place.
    let stats_look = std::cell::Cell::new((None, false));
    let link_look = std::cell::RefCell::new(None::<(p3r_ui::detail::Detail, [usize; 2])>);
    let mut save_m7 = |screen: Screen,
                       elapsed: f32,
                       bg_time: f32,
                       build: &mut dyn FnMut(
                           &HeroPass<'_>,
                           &p3r_data::Clip,
                           f32,
                           &p3r_render::HeroCamera,
                           &mut Vec<UiItem>,
                           &mut Vec<UiItem>,
                       ) -> Result<Option<Vec<TextSpec>>, String>,
                       file: &str|
     -> Result<(), String> {
        // P3R_PREVIEW_ONLY=m10 draws only the files whose name contains it.
        if std::env::var("P3R_PREVIEW_ONLY").is_ok_and(|w| !file.contains(&w)) {
            return Ok(());
        }
        // P3R_PREVIEW_SECONDS: how long the screen has been open, to look for a pose.
        let elapsed = std::env::var("P3R_PREVIEW_SECONDS").ok().and_then(|v| v.parse().ok()).unwrap_or(elapsed);
        let (clip, clip_t, mut cam, look, mask_id, mask_tex) = stage.pose_for(screen, elapsed);
        let link = link_look.borrow();
        let (clip, clip_t) = match link.as_ref().and_then(|(d, a)| stage.link_pose(d, *a, d.open_for.unwrap_or(3.0))) {
            Some((c, t, card)) => {
                cam.card = card.or(cam.card);
                (c, t)
            }
            None => (clip, clip_t),
        };
        let (face, card) = stats_look.get();
        cam.face = face.unwrap_or_default();
        let mut items = Vec::new();
        push_m7_backdrop(&mut backdrop_pass, Some(9001), &snap_tex, &white, (OUT_W, OUT_H), bg_time, water_surface(screen), false, &mut items)
            .map_err(|e| e.to_string())?;
        items.extend(camp_light.shard_items(screen, ShardOn::Water, 2.0, false, vp));
        hero_pass.set_window(Some(camp_light.window(screen, 2.0, false, vp, (OUT_W, OUT_H))));
        let mut over = Vec::new();
        let specs = build(&hero_pass, clip, clip_t, &cam, &mut items, &mut over)?;
        if !card {
            items.extend(camp_light.shard_items(screen, ShardOn::Shapes, 2.0, false, vp));
            let before = items.len();
            push_m7_hero(
                &backdrop_pass,
                &mut hero_pass,
                &stage,
                &white,
                (OUT_W, OUT_H),
                hero_style(screen),
                clip,
                clip_t,
                &cam,
                look,
                mask_id,
                mask_tex,
                &mut items,
            )
            .map_err(|e| e.to_string())?;
            stand_aside(&mut items[before..], if screen == Screen::Config { CONFIG_OPEN.get() } else { 0.0 }, vp);
            // His shadow goes behind the people of Social Link.
            if link.is_some() {
                let shadow = items.remove(before);
                let at = items.iter().position(|i| i.texture_id.is_some_and(|id| (500..600).contains(&id))).unwrap_or(before);
                items.insert(at, shadow);
            }
        }
        items.extend(over);
        if let Some(specs) = specs {
            let (text_item, _) = fonts.build(&specs).map_err(|e| e.to_string())?;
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
        let p = out_dir.join(file);
        save_rgba_png(&p, &img)?;
        println!("wrote {}", p.display());
        Ok(())
    };

    // m7-root: CampTopLoop (skip Start clip so steady pose is centered on screen).
    save_m7(
        Screen::Root,
        stage.top_start.duration + 0.1,
        1.2,
        &mut |_, _, _, _, _, items| {
            items.extend(
                build_root_items(
                    &root_data,
                    &spr,
                    &tex12,
                    &root_params,
                    RootEntry::Skill,
                    &white,
                    vp,
                )
                .map_err(|e| e.to_string())?,
            );
            let (hud_items, hud_specs) = build_root_hud(RootEntry::Skill, None, &white, vp);
            items.extend(hud_items);
            Ok(Some(hud_specs))
        },
        "m7-root.png",
    )?;

    // The Skill screen as it opens, with a realistic number of applications.
    let many: Vec<App> = [
        ("Android Studio", "Development"), ("Ark", "Utility"), ("Blender", "Graphics"), ("Discord", "Network"), ("Dolphin", "System"), ("Firefox", "Network"), ("GIMP", "Graphics"),
        ("Kitty", "System"), ("Krita", "Graphics"), ("OBS Studio", "Video"), ("Spotify", "Audio"), ("Steam", "Game"), ("Visual Studio Code", "Utility"), ("Wuthering Waves", "Game"),
    ]
    .iter()
    .map(|(n, c)| App { id: n.to_string(), name: n.to_string(), comment: None, icon: None, categories: vec![c.to_string()], exec: "/bin/true".into(), try_exec: None, terminal: false, path: None, desktop_file: "/x".into() })
    .collect();
    let mut sk_many = SkillState::new(categories_from(&many, &["Kitty".into(), "Firefox".into()]), 8);
    sk_many.set_notes([("Blender".to_string(), "3D modeling, animation, rendering and post-production".to_string())].into());
    sk_many.apply(SkillEvent::NextCategory, 0.0);
    sk_many.apply(SkillEvent::Down, 0.0);
    sk_many.apply(SkillEvent::Down, 0.0);

    // m7-skill: CampSkillLoop + bone-projected Evoker crosshair
    let mut m7_skill_data = skill_data;
    save_m7(
        Screen::Skill,
        stage.skill_start.duration + 0.1,
        1.4,
        &mut |hp, clip, t, cam, under, items| {
            if let Some(anchor) = project_evoker_canvas(hp, &stage, clip, t, cam, (OUT_W, OUT_H), vp) {
                m7_skill_data.crosshair.anchor = anchor;
            }
            let l = build_skill_items(&sk_ime, &m7_skill_data, &root_data.plg, &sheet, &icons, STREAKS_AT_REST, None, &white, vp)
                .map_err(|e| e.to_string())?;
            under.extend(l.under);
            items.extend(l.over);
            Ok(Some(l.specs))
        },
        "m7-skill.png",
    )?;
    save_m7(
        Screen::Skill,
        stage.skill_start.duration + 0.1,
        1.4,
        &mut |hp, clip, t, cam, under, items| {
            if let Some(anchor) = project_evoker_canvas(hp, &stage, clip, t, cam, (OUT_W, OUT_H), vp) {
                m7_skill_data.crosshair.anchor = anchor;
            }
            let l = build_skill_items(&sk_many, &m7_skill_data, &root_data.plg, &sheet, &icons, STREAKS_AT_REST, None, &white, vp)
                .map_err(|e| e.to_string())?;
            under.extend(l.under);
            items.extend(l.over);
            Ok(Some(l.specs))
        },
        "m10-skill.png",
    )?;

    // System with the first, a middle and the last word chosen, and the question.
    for (i, ask, file) in [(0, false, "m11-system.png"), (3, false, "m11-system-sleep.png"), (6, false, "m11-system-last.png"), (5, true, "m11-system-ask.png")] {
        save_m7(
            Screen::System,
            stage.steady_elapsed(Screen::System),
            1.6,
            &mut |_, _, _, _, under, items| {
                let mut st = SystemState::new();
                st.apply(SystemEvent::SelectIndex(i));
                if ask {
                    st.apply(SystemEvent::Confirm);
                }
                let l = build_system_items(&st, &system_data, &sys_params, &sheet, &icons, None, &white, vp).map_err(|e| e.to_string())?;
                under.extend(l.under);
                items.extend(l.over);
                Ok(Some(l.specs))
            },
            file,
        )?;
    }

    let classroom = std::env::var_os("P3R_CLASSROOM").map(|p| {
        let img = std::fs::read(&p).map_err(|e| format!("{p:?}: {e}"))?;
        let side = |at: usize| u32::from_be_bytes([img[at], img[at + 1], img[at + 2], img[at + 3]]);
        let meta = format!(r#"{{"width":{},"height":{},"srgb":false}}"#, side(16), side(20));
        p3r_data::Texture::from_png_and_meta(&img, meta.as_bytes()).map(std::sync::Arc::new).map_err(|e| e.to_string())
    });
    let classroom = classroom.transpose()?;
    // Config closed, and every line of every group chosen.
    let mut pages = vec![(None, 0, "m11-config.png".to_string())];
    for g in p3r_ui::ConfigGroup::ALL {
        pages.extend((0..p3r_actions::desk::Desk::default().entries(g).len()).map(|i| (Some(g), i, format!("m11-config-{g:?}-{i:02}.png").to_lowercase())));
    }
    // P3R_CONFIG_AGE: seconds since the line was chosen, to see it move.
    let age = std::env::var("P3R_CONFIG_AGE").ok().and_then(|v| v.parse().ok());
    for (g, line, file) in pages {
        save_m7(
            Screen::Config,
            stage.config_start.duration + 0.1,
            1.8,
            &mut |_, _, _, _, under, items| {
                let mut desk = p3r_actions::desk::Desk::default();
                // P3R_CONFIG_SET=Tap:0,Lock:10 shows other values.
                for (name, v) in std::env::var("P3R_CONFIG_SET").unwrap_or_default().split(',').filter_map(|p| p.split_once(':')) {
                    let id = p3r_ui::ConfigGroup::ALL.iter().flat_map(|g| desk.entries(*g)).map(|e| e.id).find(|i| format!("{i:?}") == name);
                    desk.put(id.ok_or(format!("no line {name}"))?, v.parse().map_err(|_| format!("{name}: {v}"))?);
                }
                let mut st = ConfigState::at_group(desk, g.unwrap_or(p3r_ui::ConfigGroup::Desktop));
                if g.is_some() {
                    st.apply(ConfigEvent::Confirm);
                    st.apply(ConfigEvent::SelectRow(line));
                }
                match g {
                    Some(p3r_ui::ConfigGroup::Sound) => st.live.heard = std::array::from_fn(|i| 0.85 - 0.028 * i as f32 + 0.16 * (i as f32 * 1.7).sin()),
                    Some(p3r_ui::ConfigGroup::Keyboard) if line > 1 => st.live.type_in("eeeeeeee"),
                    _ => {}
                }
                // P3R_CONFIG_WARMED=4500: as on a screen that is warmed to this.
                st.live.warmed = std::env::var("P3R_CONFIG_WARMED").ok().and_then(|v| v.parse().ok());
                // P3R_CONFIG_LIST=1: with the list of values open.
                if std::env::var_os("P3R_CONFIG_LIST").is_some() && matches!(st.chosen().map(|e| p3r_ui::config::control(&e)), Some(p3r_ui::config::Control::List)) {
                    st.apply(ConfigEvent::Confirm);
                }
                if let Some(age) = age {
                    st.age = age;
                }
                // P3R_CONFIG_SLIDE: seconds since Enter was pressed on the front.
                if let Some(t) = std::env::var("P3R_CONFIG_SLIDE").ok().and_then(|v| v.parse().ok()) {
                    let inside = st.in_detail();
                    st.apply(ConfigEvent::Back);
                    st.slide(0.0);
                    if inside {
                        st.apply(ConfigEvent::Confirm);
                    }
                    st.slide(t);
                }
                CONFIG_OPEN.set(st.openness());
                let l = build_config_items(&st, &root_data.plg, classroom.as_ref(), &sheet, &icons, None, &white, vp).map_err(|e| e.to_string())?;
                under.extend(l.under);
                items.extend(l.over);
                Ok(Some(l.specs))
            },
            &file,
        )?;
    }
    save_m7(
        Screen::Shortcuts,
        0.0,
        1.8,
        &mut |_, _, _, _, under, items| {
            let mut keys = p3r_ui::KeysState::default();
            keys.set_rows(p3r_daemon::screens::key_rows(std::path::Path::new("/nonexistent/settings.json")));
            let l = build_shortcuts_items(&keys, &root_data.plg, &sheet, &icons, None, &white, vp).map_err(|e| e.to_string())?;
            under.extend(l.under);
            items.extend(l.over);
            Ok(Some(l.specs))
        },
        "m11-shortcuts.png",
    )?;

    // 9. M10 full 1920x1080 renders for all 7 remaining Root screens
    let sample_status = StatusSnapshot {
        cpu_model: "12th Gen Intel Core i5-12450H".into(),
        load_avg: [0.85, 0.72, 0.64],
        cpu_pct: 18,
        mem_used_mib: 6240,
        mem_total_mib: 16048,
        mem_pct: 39,
        disks: vec![DiskUsage { mount: "/".into(), used_gib: 112.4, total_gib: 450.0, pct: 25 }],
        battery_pct: Some(88),
        battery_status: "Charging (AC)".into(),
        temp_c: Some(48.5),
        uptime: "3h 42m".into(),
        kernel: "6.12.1-cachyos".into(),
        os_name: "Arch Linux".into(),
        power: Ok(PowerState {
            profile: Some("balanced".into()),
            choices: vec!["low-power".into(), "balanced".into(), "performance".into()],
            battery_summary: Some("88% (Charging)".into()),
        }),
        swap_used_mib: 812, swap_total_mib: 8192, net_bytes: Some((9_400_000_000, 1_100_000_000)), gpu_mhz: Some((650, 1300)), machine: Default::default(),
    };
    let m10_samples = [
        (
            CampScreenKind::Item,
            CampSnapshot::Item(ItemSnapshot {
                clipboard: vec![
                    ClipboardEntry { id: "101".into(), preview: "P3R_NO_AUDIO=1 cargo test --release --workspace".into() },
                    ClipboardEntry { id: "102".into(), preview: "https://github.com/ateliermizumi/p3r-desktop-fresh".into() },
                    ClipboardEntry { id: "103".into(), preview: "cliphist decode 42 | wl-copy".into() },
                    ClipboardEntry { id: "104".into(), preview: "Tối nay họp nhóm lúc 20:30, nhớ mang theo bản in của phần kiểm thử và gửi link repo cho mọi người trước đó".into() },
                    ClipboardEntry { id: "105".into(), preview: "ペルソナ３リロード メインメニュー".into() },
                    ClipboardEntry { id: "106".into(), preview: "#2df0ff".into() },
                    ClipboardEntry { id: "107".into(), preview: "git switch feat/mizu-l2d".into() },
                    ClipboardEntry { id: "108".into(), preview: "SELECT id, name FROM trips WHERE owner = 7 ORDER BY id".into() },
                    ClipboardEntry { id: "109".into(), preview: "192.168.1.24".into() },
                    ClipboardEntry { id: "110".into(), preview: "Memento mori".into() },
                    ClipboardEntry { id: "111".into(), preview: "ffmpeg -i in.mkv -c copy out.mp4".into() },
                ],
                recent_files: vec![
                    RecentFile { name: "README.md".into(), path: "/home/u/README.md".into(), folder: "p3r-desktop-fresh".into(), size: None },
                ],
        folders: Default::default(),
            }),
            "m10-item.png",
        ),
        (
            CampScreenKind::Equip,
            CampSnapshot::Equip(EquipSnapshot {
                audio: Ok(AudioState { volume_pct: 60, muted: false, sink_name: "Tiger Lake Smart Sound".into() }),
                sinks: vec![
                    AudioSink { id: 48, name: "Built-in Speakers (Tiger Lake)".into(), volume_pct: Some(60), muted: false, is_default: true, more: Default::default() },
                    AudioSink { id: 61, name: "Sony WH-1000XM5 Bluetooth".into(), volume_pct: Some(75), muted: false, is_default: false, more: Default::default() },
                ],
                mics: vec![AudioSink { id: 79, name: "Laptop microphone".into(), volume_pct: Some(74), muted: false, is_default: true, more: Default::default() }],
                display: Ok(DisplayState { brightness_pct: Some(75), outputs: vec!["eDP-1 (1920x1080)".into()], ..Default::default() }),
                bluetooth: vec![BluetoothDevice { mac: "AA:BB:CC:11:22:33".into(), name: "Sony WH-1000XM5".into(), connected: true, paired: true, battery: None, sort: String::new() }],
            }),
            "m10-equip.png",
        ),
        (
            CampScreenKind::Persona,
            CampSnapshot::Persona(PersonaSnapshot {
                windows: vec![
                    NiriWindow { id: 101, title: "p3r-desktop-fresh — Antigravity".into(), app_id: "kitty".into(), workspace_id: Some(1), is_focused: true, place: Some((1, 1)), size: (952, 1008), pid: None },
                    NiriWindow { id: 102, title: "ArchWiki — Niri & Wayland IPC".into(), app_id: "firefox".into(), workspace_id: Some(1), is_focused: false, place: Some((2, 1)), size: (952, 1008), pid: None },
                    NiriWindow { id: 103, title: "btop — Intel Iris Xe iGPU Monitor".into(), app_id: "kitty".into(), workspace_id: Some(2), is_focused: false, place: Some((3, 1)), size: (952, 1008), pid: None },
                    NiriWindow { id: 104, title: "Persona 3 Reload Original Soundtrack".into(), app_id: "spotify".into(), workspace_id: Some(3), is_focused: false, place: Some((4, 1)), size: (952, 1008), pid: None },
                    NiriWindow { id: 105, title: "camp_art.rs - p3r-desktop-fresh - Visual Studio Code".into(), app_id: "code".into(), workspace_id: Some(1), is_focused: false, place: Some((5, 1)), size: (952, 1008), pid: None },
                    NiriWindow { id: 106, title: "Documents".into(), app_id: "org.kde.dolphin".into(), workspace_id: Some(2), is_focused: false, place: Some((6, 1)), size: (952, 1008), pid: None },
                ],
                workspaces: vec![
                    NiriWorkspace { id: 1, idx: 1, name: Some("Code".into()), output: Some("eDP-1".into()), is_active: true, is_focused: true, window_count: 2, front: None },
                    NiriWorkspace { id: 2, idx: 2, name: Some("Telemetry".into()), output: Some("eDP-1".into()), is_active: false, is_focused: false, window_count: 1, front: None },
                ],
            }),
            "m10-persona.png",
        ),
        (
            CampScreenKind::Status,
            CampSnapshot::Status(sample_status.clone()),
            "m10-status.png",
        ),
        (
            CampScreenKind::Quest,
            CampSnapshot::Quest(QuestSnapshot {
                tasks: vec![
                    QuestTask { id: "q1".into(), title: "Verify Intel iGPU active & NVIDIA idle".into(), detail: "0 NVIDIA FDs".into(), done: true },
                    QuestTask { id: "q2".into(), title: "Inspect all 7 M10 Camp screen renders".into(), detail: "1920x1080 PNG proof".into(), done: false },
                    QuestTask { id: "q3".into(), title: "Check Arch Linux package updates".into(), detail: "pacman -Qq telemetry".into(), done: false },
                ],
                services: vec![
                    UserService { unit: "pipewire.service".into(), state: "active".into(), sub_state: "running".into(), description: "PipeWire".into() },
                ],
                package_count: Some(1124),
                last_upgrade: Some("2026-12-07 21:30".into()),
                upgraded: vec![],
            }),
            "m10-quest.png",
        ),
        (
            CampScreenKind::Commu,
            CampSnapshot::Commu(CommuSnapshot {
                wifi_enabled: Some(true),
                connections: vec![
                    SavedConnection { name: "Atelier-5G".into(), conn_type: "802-11-wireless".into(), device: "wlan0".into(), active: true, uuid: "Atelier-5G".into() },
                    SavedConnection { name: "Office-VPN".into(), conn_type: "wireguard".into(), device: "".into(), active: false, uuid: "Office-VPN".into() },
                ],
                wifi_aps: vec![
                    WifiAp { in_use: true, ssid: "Atelier-5G".into(), signal: 92, security: "WPA2".into(), saved: Some("Atelier-5G".into()), freq_mhz: 5280 },
                    WifiAp { in_use: false, ssid: "Cafe-Guest".into(), signal: 54, security: "WPA2".into(), ..Default::default() },
                ],
        bluetooth: vec![BluetoothDevice { mac: "AA:BB:CC:11:22:33".into(), name: "Sony WH-1000XM5".into(), connected: false, paired: true, battery: None, sort: String::new() }],
                address: Some("192.168.1.5".into()),
                warp: Some(p3r_actions::camp::Warp { state: p3r_actions::camp::WarpState::On, reason: String::new() }),
                ..Default::default()
            }),
            "m10-commu.png",
        ),
        (
            CampScreenKind::Calendar,
            CampSnapshot::Calendar(CalendarSnapshot {
                today: CalendarDate { year: 2026, month: 12, day: 8 },
                notes: vec![
                    CalendarNote { date: "2026-12-08".into(), title: "Complete Milestone 10 Screens".into(), category: "Release".into(), ..Default::default() },
                    CalendarNote { date: "2026-12-12".into(), title: "System Upgrade & Backup".into(), category: "Ops".into(), ..Default::default() },
                ], synced: None,
            }),
            "m10-calendar.png",
        ),
    ];

    // Social Link once more for each thing it can say.
    let windows = m10_samples.iter().find(|(k, ..)| *k == CampScreenKind::Persona).map(|(_, s, _)| s.clone()).ok_or("no Persona sample")?;
    let links = m10_samples.iter().find(|(k, ..)| *k == CampScreenKind::Commu).map(|(_, s, _)| s.clone()).ok_or("no Social Link sample")?;
    let says = ["m10-commu-saved.png", "m10-commu-connecting.png", "m10-commu-failed.png", "m10-commu-password.png"];
    let samples = m10_samples.into_iter().chain(says.map(|f| (CampScreenKind::Commu, links.clone(), f)));

    for (i, (kind, snap, filename)) in samples.enumerate() {
        let mut st = CampState::new(kind, snap);
        if kind == CampScreenKind::Commu && filename != says[0] {
            let _ = st.apply(p3r_ui::CampEvent::NextTab);
        }
        if says[1..].contains(&filename) {
            let _ = st.apply(p3r_ui::CampEvent::Down);
            let _ = st.apply(p3r_ui::CampEvent::Confirm);
            st.type_text("not a real one");
        }
        if filename == says[1] || filename == says[2] {
            if let p3r_ui::CampOutcome::Run(cmd) = st.apply(p3r_ui::CampEvent::Confirm) {
                if filename == says[1] {
                    st.set_busy(Some(cmd));
                } else {
                    st.finish(&cmd, &Err(p3r_actions::camp::WRONG_PASSWORD.into()));
                }
            }
        }
        if std::env::var_os("P3R_PREVIEW_SECOND").is_some() {
            // The other page of each screen, and a month of six weeks.
            let _ = st.apply(p3r_ui::CampEvent::NextTab);
            let _ = st.apply(p3r_ui::CampEvent::Down);
            if kind == CampScreenKind::Calendar {
                for _ in 0..4 {
                    let _ = st.apply(p3r_ui::CampEvent::PrevTab);
                }
                let _ = st.apply(p3r_ui::CampEvent::PrevTab);
            }
        }
        let elapsed = stage.steady_elapsed(Screen::Camp(kind));
        save_m7(
            Screen::Camp(kind),
            elapsed,
            1.1 + i as f32 * 0.25,
            &mut |_, _, _, _, under, items| {
                let l = build_camp_items(&st, &root_data.plg, &sheet, &icons, None, None, None, &white, vp).map_err(|e| e.to_string())?;
                under.extend(l.under);
                items.extend(l.over);
                Ok(Some(l.specs))
            },
            filename,
        )?;
    }

thread_local!(static CONFIG_OPEN: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) });

    // The second layer of Persona and of Social Link, and with P3R_DETAIL_FRAMES each of its movements at 30 frames a second.
    {
        use p3r_actions::program::ProgramUse;
        use p3r_ui::detail::AT_REST;
        use p3r_ui::CampEvent::{Back, Down, NextTab, Right, SelectRow};
        let mut party = p3r_daemon::party::Party::new(&default_pack());
        party.load_now(&(100..121).collect::<Vec<_>>());
        let look = |st: &mut CampState| {
            let _ = st.apply(p3r_ui::CampEvent::Mute);
            st.detail_mut().arcana = Some(1);
            if st.kind() == CampScreenKind::Persona {
                st.detail_mut().read(Some(ProgramUse { processes: 14, memory_mib: 1830, memory_total_mib: 15_700, swap_mib: 210, swap_total_mib: 8192, cpu_pct: Some(23.0), files: Some((412, 1024)), age_s: 8100, machine_s: 20_000 }));
            }
        };
        let rest = |st: &mut CampState| {
            let d = st.detail_mut();
            (d.age, d.read_age, d.open_for) = (AT_REST, AT_REST, Some(3.0));
        };
        let mut shoot = |st: &CampState, file: &str| {
            *link_look.borrow_mut() = (st.kind() == CampScreenKind::Commu).then(|| (st.detail().clone(), p3r_daemon::screens::link_fronts(st)));
            let screen = Screen::Camp(st.kind());
            save_m7(
                screen,
                stage.steady_elapsed(screen),
                2.35,
                &mut |_, _, _, _, under, items| {
                    let l = build_camp_items(st, &root_data.plg, &sheet, &icons, None, Some(&party), None, &white, vp).map_err(|e| e.to_string())?;
                    under.extend(l.under);
                    items.extend(l.over);
                    Ok(Some(l.specs))
                },
                file,
            )
        };
        for (name, snap) in [("window", &windows), ("link", &links)] {
            let new = || CampState::new(match name { "window" => CampScreenKind::Persona, _ => CampScreenKind::Commu }, snap.clone());
            let rows = new().row_count();
            for i in 0..rows {
                let mut st = new();
                let _ = st.apply(SelectRow(i));
                look(&mut st);
                rest(&mut st);
                if name == "window" && i == 1 {
                    let _ = st.apply(Down);
                }
                if name == "window" && i == 2 {
                    (0..7).for_each(|_| drop(st.apply(Down)));
                    let _ = st.apply(p3r_ui::CampEvent::Confirm);
                }
                shoot(&st, &format!("detail-{name}-{i}.png"))?;
            }
            if name == "link" {
                for i in 0..2 {
                    let mut st = new();
                    let _ = st.apply(NextTab);
                    let _ = st.apply(SelectRow(i));
                    look(&mut st);
                    if i == 1 {
                        let _ = st.apply(p3r_ui::CampEvent::Confirm);
                        st.type_text("not a real one");
                    }
                    rest(&mut st);
                    shoot(&st, &format!("detail-link-near-{i}.png"))?;
                }
            }
            if std::env::var_os("P3R_DETAIL_FRAMES").is_some() {
                for (what, keys) in [("open", vec![]), ("change", vec![Right]), ("close", vec![Back])] {
                    let mut st = new();
                    look(&mut st);
                    rest(&mut st);
                    keys.into_iter().for_each(|k| drop(st.apply(k)));
                    for f in 0..=(st.detail().moved().seconds() * 30.0) as usize + 1 {
                        let t = f as f32 / 30.0;
                        let d = st.detail_mut();
                        (d.age, d.read_age, d.open_for) = (t, t, d.is_open().then_some(if what == "open" { t } else { 3.0 + t }));
                        shoot(&st, &format!("detail-frames-{name}-{what}-{f:02}.png"))?;
                    }
                }
            }
        }
        // Equip and Item, with made-up devices and a picture that is only colours.
        use p3r_actions::displays::{Mode as ScreenMode, Screen as Monitor};
        use p3r_actions::peek::Look;
        use p3r_ui::CampEvent::{Info, SelectTab};
        *link_look.borrow_mut() = None;
        let sound = |id, name: &str, pct, on, via, state, worn| AudioSink { id, name: name.into(), volume_pct: Some(pct), muted: false, is_default: on, more: p3r_actions::camp::SoundMore { via, channels: 2, hertz: 48_000, state, worn } };
        let bt = |mac: &str, name: &str, on: bool, paired, sort: &str| BluetoothDevice { mac: mac.into(), name: name.into(), connected: on, paired, battery: on.then_some(80), sort: sort.into() };
        let mode = |w, h, mhz| ScreenMode { width: w, height: h, mhz };
        let monitor = |name: &str, label: &str, m: ScreenMode, level| Monitor { name: name.into(), label: label.into(), id: name.into(), modes: vec![m], mode: Some(m), scale: 125, pos: (0, 0), width: m.width, level, vrr: None };
        let gear = CampSnapshot::Equip(EquipSnapshot {
            audio: Ok(AudioState { volume_pct: 60, muted: false, sink_name: "Laptop speakers".into() }),
            sinks: vec![
                sound(1, "Laptop speakers", 60, true, "Built in", "Playing", false), sound(2, "Headphones", 75, false, "Bluetooth", "Asleep", true),
                sound(3, "USB DAC", 40, false, "USB", "Asleep", false), sound(4, "TV in the lounge", 100, false, "HDMI", "Asleep", false), sound(5, "Night equalizer", 50, false, "Software", "Quiet", false),
            ],
            mics: vec![sound(9, "Laptop microphone", 74, true, "Built in", "Listening", false)],
            display: Ok(DisplayState { brightness_pct: Some(70), screens: vec![monitor("eDP-1", "Laptop screen", mode(1920, 1200, 165_000), Some(70_000)), monitor("HDMI-A-1", "Desk monitor", mode(2560, 1440, 75_000), None)], ..Default::default() }),
            bluetooth: vec![bt("1", "Headphones", true, true, "audio-headset"), bt("2", "Keyboard", false, true, "input-keyboard"), bt("3", "Gamepad", false, true, "input-gaming"), bt("4", "Phone", false, true, "phone")],
        });
        let file = |n: &str, kb: u64| RecentFile { name: n.into(), path: format!("/home/u/Downloads/{n}"), folder: "Downloads".into(), size: Some(kb * 1000) };
        let clip = |id: &str, t: &str| ClipboardEntry { id: id.into(), preview: t.into() };
        let things = CampSnapshot::Item(ItemSnapshot {
            clipboard: vec![clip("1", "https://persona.atlus.com/p3r/"), clip("2", "#2df0ff"), clip("3", "fn main() {"), clip("4", "[[ binary data 212 KiB png 1600x900 ]]"), clip("5", "Memento mori")],
            recent_files: ["Gekkoukan.png", "Timetable.pdf", "notes.md", "theme.flac", "dorm.mkv", "backup.tar.zst", "main.rs", "arch.iso", "setup.AppImage"].iter().enumerate().map(|(i, n)| file(n, 340 * (i as u64 + 1))).collect(),
            ..Default::default()
        });
        let sky = Arc::new(Texture { width: 716, height: 403, srgb: false, rgba8: (0..403u32).flat_map(|y| (0..716u32).flat_map(move |x| [(x / 4) as u8, (y / 2) as u8 + 40, 220, 255])).collect() });
        let code = "fn main() {\n    let moon = Moon::full();\n    for night in moon.nights() {\n        println!(\"{night} until the next trial\");\n    }\n}";
        let mut shoot = |st: &CampState, file: &str| {
            let screen = Screen::Camp(st.kind());
            save_m7(
                screen,
                stage.steady_elapsed(screen),
                2.35,
                &mut |_, _, _, _, under, items| {
                    let l = build_camp_items(st, &root_data.plg, &sheet, &icons, None, None, Some((&sky, 9001)), &white, vp).map_err(|e| e.to_string())?;
                    under.extend(l.under);
                    items.extend(l.over);
                    Ok(Some(l.specs))
                },
                file,
            )
        };
        let looked = |st: &mut CampState, row: usize| {
            let d = st.detail_mut();
            d.look = Some(Look { size: Some(212_000), changed: "3 hours ago".into(), ..Default::default() });
            match row {
                0 | 3 => d.picture = Some([716.0, 403.0]),
                _ => d.look.as_mut().unwrap().lines = code.lines().map(String::from).collect(),
            }
        };
        let open = |kind, tab, row, rested: bool| {
            let mut st = CampState::new(kind, if kind == CampScreenKind::Equip { gear.clone() } else { things.clone() });
            [SelectTab(tab), SelectRow(row), Info].into_iter().for_each(|k| drop(st.apply(k)));
            if rested {
                looked(&mut st, if kind == CampScreenKind::Item && tab == 0 && row == 0 { 9 } else { row });
                rest(&mut st);
            }
            st
        };
        for (kind, tab, row) in [(CampScreenKind::Equip, 0, 1), (CampScreenKind::Equip, 0, 2), (CampScreenKind::Equip, 1, 0), (CampScreenKind::Equip, 2, 0), (CampScreenKind::Item, 0, 0), (CampScreenKind::Item, 0, 1), (CampScreenKind::Item, 1, 0), (CampScreenKind::Item, 1, 6)] {
            shoot(&open(kind, tab, row, true), &format!("thing-{}-{tab}-{row}.png", kind.camera_key().to_lowercase()))?;
        }
        for tab in 0..3 {
            let mut st = CampState::new(CampScreenKind::Equip, gear.clone());
            let _ = st.apply(SelectTab(tab));
            shoot(&st, &format!("thing-list-equip-{tab}.png"))?;
        }
        // Many devices, with the cursor on the last.
        let CampSnapshot::Equip(mut busy) = gear.clone() else { unreachable!() };
        busy.bluetooth.extend((5..15).map(|i| bt(&i.to_string(), if i == 14 { "Tai nghe chống ồn của phòng khách tầng hai" } else { "Speaker in the next room" }, false, true, "audio-card")));
        let mut st = CampState::new(CampScreenKind::Equip, CampSnapshot::Equip(busy));
        [SelectTab(2), SelectRow(1), Info].into_iter().for_each(|k| drop(st.apply(k)));
        let last = st.beside().0.len() - 1;
        let _ = st.apply(p3r_ui::CampEvent::Choose(last));
        rest(&mut st);
        shoot(&st, "thing-many.png")?;
        let mut st = CampState::new(CampScreenKind::Item, things.clone());
        let _ = st.apply(SelectTab(1));
        shoot(&st, "thing-list-item-1.png")?;
        if std::env::var_os("P3R_DETAIL_FRAMES").is_some() {
            for (kind, row) in [(CampScreenKind::Equip, 1), (CampScreenKind::Item, 0)] {
                for (what, key) in [("open", None), ("change", Some(Down)), ("close", Some(Back)), ("flash", None)] {
                    if what == "flash" && kind == CampScreenKind::Item {
                        continue;
                    }
                    let key = key.map(|k| if kind == CampScreenKind::Item && k == Down { Right } else { k });
                    let mut st = open(kind, (kind == CampScreenKind::Item) as usize, row, what != "open");
                    key.into_iter().for_each(|k| drop(st.apply(k)));
                    for f in 0..=28 {
                        let t = f as f32 / 30.0;
                        if what == "flash" {
                            st.equipped_age = t;
                        } else {
                            st.detail_mut().age = t;
                        }
                        shoot(&st, &format!("thing-frames-{}-{what}-{f:02}.png", kind.camera_key().to_lowercase()))?;
                    }
                }
            }
        }
    }

    // Quest: its lists and pages, and with P3R_DETAIL_FRAMES each movement at 30 frames a second.
    {
        use p3r_actions::camp::Upgrade;
        use p3r_actions::service::ServiceFacts;
        use p3r_ui::detail::AT_REST;
        use p3r_ui::CampEvent::{Back, Delete, Info, Right, SelectRow, SelectTab};
        let task = |id: &str, title: &str, detail: &str, done| QuestTask { id: id.into(), title: title.into(), detail: detail.into(), done };
        let unit = |unit: &str, state: &str, sub: &str, what: &str| UserService { unit: format!("{unit}.service"), state: state.into(), sub_state: sub.into(), description: what.into() };
        let up = |name: &str, from: &str, to: &str| Upgrade { name: name.into(), from: from.into(), to: to.into() };
        let snap = |ticked: bool| CampSnapshot::Quest(QuestSnapshot {
            tasks: vec![
                task("1", "Return the library books", "Three of them, before the desk closes at five. The blue one belongs to Yukari.", false),
                task("2", "Back up the photos", "Plug in the drive, then run the backup from the menu.", ticked),
                task("3", "Water the plants on the roof and tell everybody in the dorm that it is their turn next week", "", false),
                task("4", "Practise for the concert", "Twenty minutes.", true),
                task("5", "Buy strings", "", true),
            ],
            services: vec![unit("backup", "failed", "failed", "Nightly backup of the home folder"), unit("pipewire", "active", "running", "PipeWire Multimedia Service"), unit("niri", "active", "running", "A scrollable-tiling Wayland compositor"), unit("mpris-proxy", "inactive", "dead", "Bluetooth media keys")],
            package_count: Some(1412),
            last_upgrade: Some("2026-12-30 21:14".into()),
            upgraded: vec![up("linux", "7.3.9.arch1-1", "7.4.0.arch1-1"), up("mesa", "1:26.2.1-1", "1:26.2.2-1"), up("firefox", "148.0-1", "148.0.1-1"), up("python", "3.14.2-1", "3.14.3-1"), up("niri", "26.08-1", "26.11-1"), up("noto-fonts", "1:2026.11.01-1", "1:2026.12.01-1")],
        });
        let runs = ServiceFacts { active: true, state: "running".into(), since_s: Some(11_520), pid: Some(4069), memory: Some(96_825_344), cpu_s: Some(698), tasks: Some(2), starts: "disabled".into(), result: "success".into(), ..Default::default() };
        let broke = ServiceFacts { failed: true, state: "failed".into(), restarts: 5, starts: "enabled".into(), result: "exit-code".into(), ..Default::default() };
        let at = |tab, row, large: bool| {
            let mut st = CampState::new(CampScreenKind::Quest, snap(false));
            [SelectTab(tab), SelectRow(row)].into_iter().for_each(|k| drop(st.apply(k)));
            if large {
                let _ = st.apply(Info);
                if tab == 1 {
                    st.detail_mut().heard(Some(match row { 0 => broke.clone(), 3 => ServiceFacts { starts: "static".into(), ..Default::default() }, _ => runs.clone() }));
                }
            }
            (st.detail_mut().age, st.detail_mut().read_age) = (AT_REST, AT_REST);
            st
        };
        let mut shoot = |st: &CampState, file: &str| {
            let screen = Screen::Camp(CampScreenKind::Quest);
            save_m7(screen, stage.steady_elapsed(screen), 2.35, &mut |_, _, _, _, under, items| {
                let l = build_camp_items(st, &root_data.plg, &sheet, &icons, None, None, None, &white, vp).map_err(|e| e.to_string())?;
                under.extend(l.under);
                items.extend(l.over);
                Ok(Some(l.specs))
            }, file)
        };
        for tab in 0..3 {
            shoot(&at(tab, tab, false), &format!("quest-list-{tab}.png"))?;
        }
        for (tab, row) in [(0, 0), (0, 2), (0, 3), (1, 0), (1, 1), (1, 2), (1, 3)] {
            shoot(&at(tab, row, true), &format!("quest-page-{tab}-{row}.png"))?;
        }
        let mut st = at(0, 1, true);
        let _ = st.apply(Delete);
        shoot(&st, "quest-page-ask.png")?;
        if std::env::var_os("P3R_DETAIL_FRAMES").is_some() {
            for (what, tab, key) in [("open", 0, None), ("turn", 0, Some(Right)), ("done", 0, None), ("close", 0, Some(Back)), ("service", 1, None)] {
                let mut st = at(tab, 1, true);
                key.into_iter().for_each(|k| drop(st.apply(k)));
                if what == "done" {
                    st.update_snapshot(snap(true));
                }
                for f in 0..=28 {
                    let t = f as f32 / 30.0;
                    if what != "done" {
                        st.detail_mut().age = t;
                    }
                    st.detail_mut().read_age = if what == "service" { (t - 0.1).max(0.0) } else { t };
                    shoot(&st, &format!("quest-frames-{what}-{f:02}.png"))?;
                }
            }
        }
    }

    // Stats: the list, every card, a machine that says little and one in trouble, and with P3R_STATS_FRAMES each of its
    // movements at 30 frames a second.
    {
        use p3r_actions::vitals::{Battery, Machine, Net};
        use p3r_ui::stats::{AT_REST, VITALS};
        use p3r_ui::CampEvent::{Back, Confirm, Down, Right, SelectRow};
        let mut party = p3r_daemon::party::Party::new(&default_pack());
        party.load_now(&(0..VITALS).collect::<Vec<_>>());
        let well = StatusSnapshot {
            machine: Machine {
                cpu_pct: Some(18), cores: 12, clock_mhz: Some((2100, 4400)), busiest: Some(("firefox".into(), 41.0)), tasks: 1284, cached_mib: 5120, available_mib: 9800,
                shared_mib: 940, biggest: Some(("firefox".into(), 2310)), package_c: Some(48.0), crit_c: Some(100.0), hottest: Some(("Processor".into(), 48.0)), fans: vec![2400, 2300],
                gpu_awake_pct: Some(23), gpu_driver: Some("i915".into()), disk_device: Some("nvme0n1p2".into()), disk_fs: Some("btrfs".into()), disk_rate: Some((3_400_000, 820_000)),
                net: Some(Net { device: "wlan0".into(), down: 2_600_000, up: 140_000, received: 9_400_000_000, sent: 1_100_000_000 }),
                battery: Some(Battery { now_wh: 46.0, full_wh: 52.0, design_wh: 57.0, watts: Some(28.4), cycles: Some(212), minutes: Some(74) }),
                swap_device: Some("zram0".into()), swap_rate: Some((0, 20_000)),
            },
            battery_status: "Charging".into(),
            ..sample_status.clone()
        };
        let silent = StatusSnapshot {
            battery_pct: None, battery_status: String::new(), temp_c: None, swap_used_mib: 0, swap_total_mib: 0, gpu_mhz: None, net_bytes: None,
            power: Err("powerprofilesctl is missing".into()), machine: Machine::default(), ..well.clone()
        };
        let mut bad = well.clone();
        (bad.cpu_pct, bad.mem_pct, bad.battery_pct, bad.battery_status) = (100, 97, Some(6), "Discharging".into());
        bad.cpu_model = "AMD Ryzen Threadripper PRO 7995WX 96-Cores Processor with Radeon Graphics".into();
        bad.disks[0].pct = 96;
        (bad.machine.package_c, bad.machine.cores, bad.load_avg[0]) = (Some(97.0), 192, 214.8);
        bad.machine.busiest = Some(("org.gnome.SomethingVeryLong".into(), 1240.0));
        bad.machine.disk_rate = Some((5_123_000_000, 4_900_000_000));
        bad.machine.net = Some(Net { device: "enp0s20f0u1u4i3".into(), down: 987_000_000, up: 999_000_000, received: 9_400_000_000_000, sent: 1_100_000_000_000 });

        let mut shoot = |st: &CampState, file: &str| {
            let face = p3r_daemon::screens::glass_face(st);
            stats_look.set((Some(face), st.stats().shows_card()));
            let r = save_m7(
                Screen::Camp(CampScreenKind::Status),
                stage.steady_elapsed(Screen::Camp(CampScreenKind::Status)),
                2.35,
                &mut |_, _, _, _, under, items| {
                    let l = build_camp_items(st, &root_data.plg, &sheet, &icons, None, Some(&party), None, &white, vp).map_err(|e| e.to_string())?;
                    under.extend(l.under);
                    items.extend(l.over);
                    Ok(Some(l.specs))
                },
                file,
            );
            stats_look.set((None, false));
            r
        };
        for (name, snap) in [("well", &well), ("silent", &silent), ("bad", &bad)] {
            for i in 0..=VITALS {
                let mut st = CampState::new(CampScreenKind::Status, CampSnapshot::Status(snap.clone()));
                let _ = st.apply(SelectRow(i));
                st.stats_mut().age = AT_REST;
                if [0, 4, 6, VITALS].contains(&i) {
                    shoot(&st, &format!("stats-{name}-list-{i}.png"))?;
                }
                if i < VITALS {
                    let _ = st.apply(Confirm);
                    st.stats_mut().age = AT_REST;
                    shoot(&st, &format!("stats-{name}-card-{i}.png"))?;
                }
            }
        }
        if std::env::var_os("P3R_STATS_FRAMES").is_some() {
            for (name, keys) in [("enter", vec![]), ("face", vec![Down]), ("open", vec![Confirm]), ("change", vec![Confirm, Right]), ("close", vec![Confirm, Back])] {
                let mut st = CampState::new(CampScreenKind::Status, CampSnapshot::Status(well.clone()));
                keys.into_iter().for_each(|k| drop(st.apply(k)));
                for f in 0..=(st.stats().moved().seconds() * 30.0) as usize + 1 {
                    st.stats_mut().age = f as f32 / 30.0;
                    shoot(&st, &format!("stats-frames-{name}-{f:02}.png"))?;
                }
            }
        }
    }

    // 10. M8 full 1920x1080 Root VFX renders (crisp T_UI_Camp_00 sprites, stencil cutout, Makoto depth sandwich, badge, suiteki)
    let root_vfx = RootVfxAssets::load(&pack).map_err(|e| e.to_string())?;
    let wipe_art = p3r_daemon::wipe::WipeArt::load(&root_data.plg, &spr, &root_vfx).map_err(|e| e.to_string())?;
    let m8_status = RootStatusText {
        primary: "THU 12/03  05:25".into(),
        secondary: "BAT 100% (AC) · VOL 50%".into(),
    };
    let mut save_m8_root = |sel: RootEntry,
                            hero_elapsed: f32,
                            bg_time: f32,
                            clock: RootAnimClock,
                            file: &str|
     -> Result<(), String> {
        if std::env::var("P3R_PREVIEW_ONLY").is_ok_and(|w| !file.contains(&w)) {
            return Ok(());
        }
        let (clip, clip_t, cam, look, mask_id, mask_tex) = stage.pose_for(Screen::Root, hero_elapsed);
        let mut items = Vec::new();
        push_m7_backdrop(&mut backdrop_pass, Some(9001), &snap_tex, &white, (OUT_W, OUT_H), bg_time, water_surface(Screen::Root), false, &mut items)
            .map_err(|e| e.to_string())?;
        items.extend(camp_light.shard_items(Screen::Root, ShardOn::Water, bg_time, false, vp));
        hero_pass.set_window(Some(camp_light.window(Screen::Root, bg_time, false, vp, (OUT_W, OUT_H))));
        let (pre_hero, post_hero, specs) = build_root_vfx_layers(
            &root_data,
            &spr,
            &root_vfx,
            sel,
            &clock,
            &m8_status,
            None,
            &white,
            vp,
        )
        .map_err(|e| e.to_string())?;
        items.extend(pre_hero);
        items.extend(camp_light.shard_items(Screen::Root, ShardOn::Shapes, bg_time, false, vp));
        push_m7_hero(
            &backdrop_pass,
            &mut hero_pass,
            &stage,
            &white,
            (OUT_W, OUT_H),
            hero_style(Screen::Root),
            clip,
            clip_t,
            &cam,
            look,
            mask_id,
            mask_tex,
            &mut items,
        )
        .map_err(|e| e.to_string())?;
        items.extend(post_hero);
        let (text_item, _) = fonts.build(&specs).map_err(|e| e.to_string())?;
        items.extend(text_item);
        if let Some(old) = atlas_id.replace(fonts.atlas_texture_id()) {
            if old != fonts.atlas_texture_id() {
                renderer.forget_ui_texture(old);
            }
        }
        // The opening as it is seen, with the water that opens it.
        if file.starts_with("m8-open") {
            let t0 = std::time::Instant::now();
            let at = t0 + std::time::Duration::from_secs_f32(clock.elapsed_enter_sec);
            let wipe = Wipe::new(WipeKind::Open, t0);
            if at < wipe.end() {
                items.extend(wipe.items(at, (OUT_W, OUT_H), &wipe_art, &white, None));
            }
        }
        let img = renderer
            .draw_ui(OUT_W, OUT_H, [0.0, 0.0, 0.0, 1.0], &items)
            .map_err(|e| e.to_string())?;
        let p = out_dir.join(file);
        save_rgba_png(&p, &img)?;
        println!("wrote {}", p.display());
        Ok(())
    };

    for frame in (1..=33).step_by(2) {
        let t = frame as f32 / 60.0;
        let clock = RootAnimClock { is_initial_enter: true, elapsed_enter_sec: t, elapsed_select_sec: t };
        save_m8_root(RootEntry::Skill, t, t, clock, &format!("m8-open-{frame:02}.png"))?;
    }
    save_m8_root(
        RootEntry::Skill,
        stage.top_start.duration + 0.1,
        1.2,
        RootAnimClock::steady(),
        "m8-root-skill.png",
    )?;
    save_m8_root(
        RootEntry::System,
        stage.top_start.duration + 0.1,
        1.4,
        RootAnimClock::steady(),
        "m8-root-system.png",
    )?;
    save_m8_root(
        RootEntry::Skill,
        0.16,
        0.16,
        RootAnimClock {
            is_initial_enter: true,
            elapsed_enter_sec: 0.16,
            elapsed_select_sec: 0.16,
        },
        "m8-root-enter.png",
    )?;

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("preview_offscreen: {e}");
        std::process::exit(1);
    }
}
