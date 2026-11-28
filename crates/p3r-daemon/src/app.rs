//! The resident process: connects the compositor, the command socket, the renderer and the UI scenes.
use crate::input::intent_from;
use crate::ipc::{socket_path, IpcError, Listener};
use crate::policy::{Action, Controller, Screen};
pub use crate::screens::{
    backdrop_item, build_config_items, build_root_items, build_shortcuts_items, build_skill_items,
    build_system_items, fit_viewport, identified_bindings, placeholder_crosshair, placeholder_params,
    text_specs, to_output, CANVAS,
};
use crate::snapshot::SnapshotImage;
use crate::surface::{Surface, SurfaceError, Wl};
use p3r_actions::desktop::{scan, xdg_app_dirs, App};
use p3r_actions::recents::Recents;
use p3r_actions::runner::{ActionError, CmdRunner, OsRunner};
use p3r_actions::settings::{
    read_all_settings, set_brightness, set_power_profile, set_volume, set_wifi, toggle_mute,
};
use p3r_actions::system::run_power_action;
use p3r_data::{
    CampParamSkill, CampParamSystem, Pack, Plg, Spr, Texture, TriangularCursor, UiLayout, Uim,
};
use p3r_render::present::{PresentError, PresentTarget};
use p3r_render::text::FontSet;
use p3r_render::{Policy, Renderer};
use p3r_ui::{
    categories_from, ConfigCommand, ConfigData, ConfirmChoice, RootData, SkillData, SkillState,
    SystemData, SystemParams,
};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const CAMP: &str = "Xrd777/UI/Camp";

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error(transparent)]
    Surface(#[from] SurfaceError),
    #[error(transparent)]
    Ipc(#[from] IpcError),
    #[error("render: {0}")]
    Render(String),
    #[error("asset pack: {0}")]
    Pack(String),
}

pub struct Config {
    pub pack: PathBuf,
    pub stats_file: Option<PathBuf>,
    /// Directories holding `.desktop` files; `None` uses the XDG ones (`P3R_APPS_DIR` overrides, for tests).
    pub apps_dirs: Option<Vec<PathBuf>>,
    pub recents_file: Option<PathBuf>,
}

pub fn load_root(pack: &Pack) -> Result<RootData, AppError> {
    let read = |id: String| pack.read(&id).map_err(|e| AppError::Pack(format!("{id}: {e}")));
    Ok(RootData {
        plg: Plg::from_json(&read(format!("{CAMP}/Root/Plg/PLG_UI_Camp.json"))?)
            .map_err(|e| AppError::Pack(e.to_string()))?,
        layout: UiLayout::from_json(&read(format!("{CAMP}/Layout/DT_UILayout_CampRoot.json"))?)
            .map_err(|e| AppError::Pack(e.to_string()))?,
        cursors: TriangularCursor::from_json(&read(format!(
            "{CAMP}/Layout/DT_UITriangularCursor_CampRoot.json"
        ))?)
        .map_err(|e| AppError::Pack(e.to_string()))?,
    })
}

pub fn load_system(pack: &Pack, plg: Plg) -> Result<SystemData, AppError> {
    let read = |id: String| pack.read(&id).map_err(|e| AppError::Pack(format!("{id}: {e}")));
    Ok(SystemData {
        plg,
        layout: UiLayout::from_json(&read(format!("{CAMP}/Layout/DT_UILayout_CampSystem.json"))?)
            .map_err(|e| AppError::Pack(e.to_string()))?,
        cursors: TriangularCursor::from_json(&read(format!(
            "{CAMP}/Layout/DT_UITriangularCursor_CampSystem.json"
        ))?)
        .map_err(|e| AppError::Pack(e.to_string()))?,
        param: CampParamSystem::from_json(&read(format!("{CAMP}/Param/DT_CampParamSystem.json"))?)
            .map_err(|e| AppError::Pack(e.to_string()))?,
    })
}

pub fn load_config(pack: &Pack, plg: Plg) -> Result<ConfigData, AppError> {
    let read = |id: String| pack.read(&id).map_err(|e| AppError::Pack(format!("{id}: {e}")));
    Ok(ConfigData {
        plg,
        layout: UiLayout::from_json(&read(format!("{CAMP}/Layout/DT_UILayout_CampConfig.json"))?)
            .map_err(|e| AppError::Pack(e.to_string()))?,
    })
}

fn run_config_command(
    cmd: &ConfigCommand,
    runner: &dyn CmdRunner,
    sysfs_root: &Path,
) -> Result<(), ActionError> {
    match cmd {
        ConfigCommand::SetVolume(pct) => set_volume(*pct, runner),
        ConfigCommand::ToggleMute => toggle_mute(runner),
        ConfigCommand::SetBrightness(pct) => set_brightness(*pct, runner),
        ConfigCommand::SetWifi(on) => set_wifi(*on, runner),
        ConfigCommand::SetPowerProfile(profile) => set_power_profile(sysfs_root, profile),
        ConfigCommand::Refresh => Ok(()),
    }
}

fn write_stats(
    path: &Option<PathBuf>,
    device: &str,
    frames: u64,
    ctl: &Controller,
    focus: bool,
    fallback: &str,
) {
    if let Some(p) = path {
        let screen = match ctl.screen {
            Screen::Root => "root",
            Screen::Skill => "skill",
            Screen::System => "system",
            Screen::Config => "config",
            Screen::Shortcuts => "shortcuts",
        };
        let selected = ctl
            .skill
            .as_ref()
            .and_then(|s| s.selected().map(|i| s.visible()[i].id.clone()));
        let system_selected = ctl.system.as_ref().map(|s| s.selected_entry().label);
        let system_confirm = ctl.system.as_ref().and_then(|s| s.pending_confirm()).map(|c| {
            match c.choice {
                ConfirmChoice::Cancel => "Cancel",
                ConfirmChoice::Confirm => "Confirm",
            }
        });
        let config_group = ctl.config.as_ref().map(|c| c.selected_group().label());
        let config_detail = ctl.config.as_ref().is_some_and(|c| c.in_detail());
        let v = serde_json::json!({
            "device": device,
            "frames_presented": frames,
            "visible": ctl.is_visible(),
            "focus": focus,
            "fallback_chars": fallback,
            "banner": ctl.banner(Instant::now()),
            "screen": screen,
            "root_selection": ctl.selection.name(),
            "skill_category": ctl.skill.as_ref().map(|s| s.category_name().to_string()),
            "skill_filter": ctl.skill.as_ref().map(|s| s.filter().to_string()),
            "skill_selected": selected,
            "system_selected": system_selected,
            "system_confirm": system_confirm,
            "config_group": config_group,
            "config_detail": config_detail,
        });
        // Written whole and renamed so a reader never sees half a file.
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, v.to_string()).is_ok() {
            let _ = std::fs::rename(&tmp, p);
        }
    }
}

fn langs() -> Vec<String> {
    let l = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LC_MESSAGES"))
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default();
    let base = l.split('.').next().unwrap_or("").to_string();
    let short = base.split('_').next().unwrap_or("").to_string();
    [base, short]
        .into_iter()
        .filter(|s| !s.is_empty() && s != "C" && s != "POSIX")
        .collect()
}

fn recents_path(cfg: &Config) -> PathBuf {
    cfg.recents_file.clone().unwrap_or_else(|| {
        let base = std::env::var_os("XDG_STATE_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
            .unwrap_or_default();
        base.join("p3r-desktop/recents")
    })
}

fn load_apps(cfg: &Config) -> Vec<App> {
    let dirs = cfg.apps_dirs.clone().unwrap_or_else(xdg_app_dirs);
    // XDG_CURRENT_DESKTOP is a colon-separated list; OnlyShowIn and NotShowIn match against all of its names.
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let names: Vec<&str> = desktop.split(':').filter(|d| !d.is_empty()).collect();
    scan(&dirs, &names, &langs())
}

pub fn run(cfg: Config) -> Result<(), AppError> {
    let sock = socket_path()?;
    if sock.exists() && std::os::unix::net::UnixStream::connect(&sock).is_ok() {
        return Err(IpcError::AlreadyRunning.into());
    }
    let pack = Pack::open(&cfg.pack).map_err(|e| AppError::Pack(format!("{}: {e}", cfg.pack.display())))?;
    let data = load_root(&pack)?;
    let system_data = load_system(&pack, data.plg.clone())?;
    let config_data = load_config(&pack, data.plg.clone())?;
    let read = |id: &str| pack.read(id).map_err(|e| AppError::Pack(format!("{id}: {e}")));
    let spr = Spr::from_json(&read(&format!("{CAMP}/Root/Texture/SPR_UI_Camp.json"))?)
        .map_err(|e| AppError::Pack(e.to_string()))?;
    let tex12 = Texture::from_png_and_meta(
        &read(&format!("{CAMP}/Root/Texture/T_UI_Camp_12_texture.png"))?,
        &read(&format!("{CAMP}/Root/Texture/T_UI_Camp_12_texture.tex.json"))?,
    )
    .map_err(|e| AppError::Pack(e.to_string()))?;
    let param = CampParamSkill::from_json(&read(&format!("{CAMP}/Param/DT_CampParamSkill.json"))?)
        .map_err(|e| AppError::Pack(e.to_string()))?;
    let gun_loop = Uim::from_json(&read(&format!("{CAMP}/Skill/Uim/UIM_UI_Camp_Skill_Gun_Loop.json"))?)
        .map_err(|e| AppError::Pack(e.to_string()))?;
    let skill_data = SkillData { crosshair: placeholder_crosshair(&param), param, gun_loop };
    let font_bytes: Result<Vec<Vec<u8>>, AppError> = ["Amrys-Medium", "FOT-SkipPro-E", "Font_FOT-SkipStd-E"]
        .iter()
        .map(|n| read(&format!("Xrd777/Font/{n}.otf")))
        .collect();
    let mut fonts = FontSet::load(font_bytes?).map_err(|e| AppError::Render(e.to_string()))?;
    let params = placeholder_params();
    let sys_params = SystemParams::default();
    let white = Texture { width: 1, height: 1, srgb: false, rgba8: vec![255; 4] };
    let rec_path = recents_path(&cfg);

    let mut wl = Wl::connect()?;
    // SAFETY: the display pointer belongs to `wl`, which outlives the renderer (declared later, dropped first).
    let renderer = unsafe { Renderer::new_for_present(Policy::intel_igpu(), wl.display_ptr()) }
        .map_err(|e| AppError::Render(e.to_string()))?;
    let device = renderer.device_info().name.clone();
    eprintln!(
        "p3r-daemon: device {device}; placeholder Root/Skill/System/Config parameters in use (see data/unknown.json)"
    );

    let mut apps: Vec<App> = Vec::new();
    let mut ctl = Controller::default();
    let mut present: Option<PresentTarget> = None;
    let mut snapshot: Option<SnapshotImage> = None;
    let mut frames_total = 0u64;
    let mut atlas_id: Option<u64> = None;
    let mut last_focus = false;
    // Characters no game font has, drawn from a system font: each is reported once (skill.fonts).
    let mut fallback_chars = String::new();
    // Bind only after assets, fonts, Wayland, and Vulkan are ready so clients waiting on the socket can show immediately.
    let listener = Listener::bind(&sock)?;
    write_stats(&cfg.stats_file, &device, 0, &ctl, false, &fallback_chars);

    loop {
        // Commands.
        let mut actions: Vec<Action> = Vec::new();
        loop {
            match listener.accept_command() {
                Ok(Some(c)) => actions.push(ctl.command(c)),
                Ok(None) => break,
                Err(IpcError::BadCommand(t)) => eprintln!("p3r-daemon: ignoring unknown command {t:?}"),
                Err(e) => return Err(e.into()),
            }
        }
        // Compositor events.
        if wl.take_closed() {
            // Release the Vulkan surface before the wl_surface it sits on goes away.
            present = None;
            wl.hide();
            ctl.surface_closed();
        }
        let now = Instant::now();
        for k in wl.take_keys() {
            actions.push(ctl.key_at(intent_from(&k), now));
        }
        if wl.take_resized() {
            if let (Some(t), Some((w, h))) = (present.as_mut(), wl.size()) {
                t.resize(w, h).map_err(|e| AppError::Render(e.to_string()))?;
                ctl.policy.mark_dirty();
            }
        }

        // Any command or key may have changed menu state: publish it now, not at the next (possibly slow) present.
        let had_actions = !actions.is_empty();
        for action in actions {
            match action {
                Action::Quit => return Ok(()),
                Action::Show => match show(&mut wl, &renderer) {
                    Ok((snap, target)) => {
                        snapshot = Some(snap);
                        present = Some(target);
                        ctl.shown();
                    }
                    Err(e) => eprintln!("p3r-daemon: cannot show: {e}"),
                },
                Action::Hide => {
                    present = None;
                    wl.hide();
                    ctl.hidden();
                }
                Action::OpenSkill => {
                    apps = load_apps(&cfg);
                    let recents = Recents::load(&rec_path).top(10);
                    let mut st = SkillState::new(categories_from(&apps, &recents), 8);
                    st.set_rotation_seconds(skill_data.param.gun_next_frame as f32 / 60.0);
                    ctl.open_skill(st, Instant::now());
                }
                Action::Launch(id) => {
                    let result = match apps.iter().find(|a| a.id == id) {
                        Some(a) => p3r_actions::launch::launch(a)
                            .map_err(|e| format!("Could not start {}: {e}", a.name)),
                        None => Err(format!("{id} is no longer installed")),
                    };
                    if result.is_ok() {
                        let mut r = Recents::load(&rec_path);
                        r.record(
                            &id,
                            std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_secs())
                                .unwrap_or(0),
                        );
                        if let Err(e) = r.save() {
                            eprintln!("p3r-daemon: cannot save recents: {e}");
                        }
                    }
                    if ctl.finish_launch(result, Instant::now()) == Action::Hide {
                        present = None;
                        wl.hide();
                        ctl.hidden();
                    }
                }
                Action::OpenSystem => {
                    ctl.open_system(Instant::now());
                }
                Action::OpenConfig(group) => {
                    let snap = read_all_settings(&OsRunner, Path::new("/sys"));
                    ctl.open_config(group, snap, Instant::now());
                }
                Action::OpenShortcuts => {
                    ctl.open_shortcuts();
                }
                Action::ExecutePower(power) => {
                    let res = run_power_action(power, &OsRunner).map_err(|e| e.to_string());
                    if ctl.finish_action(res, true, Instant::now()) == Action::Hide {
                        present = None;
                        wl.hide();
                        ctl.hidden();
                    }
                }
                Action::RunConfig(cmd) => {
                    let res =
                        run_config_command(&cmd, &OsRunner, Path::new("/sys")).map_err(|e| e.to_string());
                    let snap = read_all_settings(&OsRunner, Path::new("/sys"));
                    if let Some(cfg_state) = ctl.config.as_mut() {
                        cfg_state.update_snapshot(snap);
                    }
                    let _ = ctl.finish_action(res, false, Instant::now());
                }
                Action::None => {}
            }
        }

        let focus = wl.has_keyboard_focus();
        if had_actions || focus != last_focus {
            last_focus = focus;
            write_stats(
                &cfg.stats_file,
                &device,
                frames_total,
                &ctl,
                wl.has_keyboard_focus(),
                &fallback_chars,
            );
        }

        // Draw only when the policy says so.
        let now = Instant::now();
        ctl.expire(now);
        if ctl.policy.due(now) {
            if let (Some(t), Some(snap)) = (present.as_mut(), snapshot.as_ref()) {
                let mut attempt = 0;
                let mut scrolling = false;
                let result = loop {
                    let out = t.extent();
                    let vp = fit_viewport(out);
                    let mut items = vec![backdrop_item(snap, out)];
                    let banner = ctl.banner(now);
                    let specs = match ctl.screen {
                        Screen::Root => {
                            items.extend(build_root_items(
                                &data,
                                &spr,
                                &tex12,
                                &params,
                                ctl.selection,
                                &white,
                                vp,
                            )?);
                            None
                        }
                        Screen::Skill => {
                            let Some(sk) = ctl.skill.as_ref() else {
                                break Err(PresentError::Other("skill screen without state".into()));
                            };
                            let (clock, loop_t) = ctl.skill_time(now);
                            let (built, specs) =
                                build_skill_items(sk, &skill_data, clock, loop_t, banner, &white, vp)?;
                            items.extend(built);
                            Some(specs)
                        }
                        Screen::System => {
                            let Some(sys) = ctl.system.as_ref() else {
                                break Err(PresentError::Other("system screen without state".into()));
                            };
                            let (built, specs) =
                                build_system_items(sys, &system_data, &sys_params, banner, &white, vp)?;
                            items.extend(built);
                            Some(specs)
                        }
                        Screen::Config => {
                            let Some(cfg_state) = ctl.config.as_ref() else {
                                break Err(PresentError::Other("config screen without state".into()));
                            };
                            let (built, specs) =
                                build_config_items(cfg_state, &config_data, banner, &white, vp)?;
                            items.extend(built);
                            Some(specs)
                        }
                        Screen::Shortcuts => {
                            let (built, specs) =
                                build_shortcuts_items(&config_data, banner, &white, vp)?;
                            items.extend(built);
                            Some(specs)
                        }
                    };
                    if let Some(specs) = specs {
                        let (text_item, report) =
                            fonts.build(&specs).map_err(|e| AppError::Render(e.to_string()))?;
                        items.extend(text_item);
                        scrolling = report.scrolling > 0;
                        for c in report.fallback_chars {
                            if !fallback_chars.contains(c) {
                                fallback_chars.push(c);
                                eprintln!(
                                    "p3r-daemon: no game font has {c:?} (U+{:04X}); drawn from a system font",
                                    c as u32
                                );
                            }
                        }
                        if let Some(old) = atlas_id.replace(fonts.atlas_texture_id()) {
                            if old != fonts.atlas_texture_id() {
                                renderer.forget_ui_texture(old);
                            }
                        }
                    }
                    let r = t.draw_and_present(
                        [out.0 as f32, out.1 as f32],
                        [0.0, 0.0, out.0 as f32, out.1 as f32],
                        [0.0, 0.0, 0.0, 1.0],
                        &items,
                    );
                    if matches!(r, Err(PresentError::OutOfDate)) && attempt < 2 {
                        attempt += 1;
                        let (w, h) = wl.size().unwrap_or(out);
                        t.resize(w, h).map_err(|e| AppError::Render(e.to_string()))?;
                        continue;
                    }
                    break r;
                };
                match result {
                    Ok(()) => {
                        frames_total += 1;
                        let done = Instant::now();
                        // The deadline test uses the time the scene was built: a banner whose deadline passed while
                        // this frame was being drawn still needs the frame that erases it.
                        ctl.policy.after_present(now);
                        if scrolling {
                            // Measured from the end of the frame: a slow present must not let the deadline lapse.
                            ctl.policy.animate_until(done + Duration::from_millis(100));
                        }
                        write_stats(
                            &cfg.stats_file,
                            &device,
                            frames_total,
                            &ctl,
                            wl.has_keyboard_focus(),
                            &fallback_chars,
                        );
                    }
                    Err(PresentError::Lost) => {
                        present = None;
                        wl.hide();
                        ctl.surface_closed();
                    }
                    Err(PresentError::OutOfDate) => ctl.policy.mark_dirty(),
                    // Nothing free yet: the frame stays wanted and is retried after the events below are served.
                    Err(PresentError::NotReady) => {}
                    Err(e) => return Err(AppError::Render(e.to_string())),
                }
            } else {
                // Wanted a frame but cannot draw one: leave no invisible overlay holding the keyboard.
                present = None;
                wl.hide();
                ctl.surface_closed();
            }
        }

        let timeout = ctl.policy.next_wake(Instant::now());
        wl.wait(Some(listener.as_raw_fd()), timeout)?;
    }
}

fn show<'r>(wl: &mut Wl, renderer: &'r Renderer) -> Result<(SnapshotImage, PresentTarget<'r>), AppError> {
    let snap = wl.snapshot()?;
    let (w, h) = wl.show()?;
    let surface = wl.surface_ptr().ok_or(SurfaceError::Closed)?;
    // SAFETY: both pointers are live as long as `wl` keeps the surface, and the caller drops the target
    // before hiding it.
    let target = unsafe { renderer.present_target(wl.display_ptr(), surface, w, h) }.map_err(|e| AppError::Render(e.to_string()));
    match target {
        Ok(t) => Ok((snap, t)),
        Err(e) => {
            wl.hide();
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_fits_inside_and_is_centred() {
        assert_eq!(fit_viewport((1920, 1080)), [0.0, 0.0, 1920.0, 1080.0]);
        let wide = fit_viewport((2560, 1080));
        assert_eq!(wide, [320.0, 0.0, 1920.0, 1080.0]);
        let tall = fit_viewport((1920, 1200));
        assert!(
            (tall[0] - (-106.666_664)).abs() < 1e-2
                && tall[1] == 0.0
                && (tall[2] - 2133.333_3).abs() < 1e-2
                && tall[3] == 1200.0,
            "{tall:?}"
        );
        let small = fit_viewport((942, 1010));
        assert!(
            (small[0] - (-426.777_77)).abs() < 1e-2
                && small[1] == 0.0
                && (small[2] - 1795.555_5).abs() < 1e-2
                && small[3] == 1010.0,
            "{small:?}"
        );
    }

    #[test]
    fn backdrop_covers_the_output_and_scene_points_land_inside_the_viewport() {
        let snap = SnapshotImage { width: 2, height: 2, rgba: vec![0; 16] };
        for out in [(1920u32, 1080u32), (2560, 1080), (1920, 1200), (942, 1010)] {
            let item = backdrop_item(&snap, out);
            assert_eq!(item.vertices[0].pos, [0.0, 0.0]);
            assert_eq!(item.vertices[2].pos, [out.0 as f32, out.1 as f32]);
            let vp = fit_viewport(out);
            let (a, b) = (to_output([0.0, 0.0], vp), to_output(CANVAS, vp));
            assert!((a[0] - vp[0]).abs() < 1e-3 && (a[1] - vp[1]).abs() < 1e-3);
            assert!(
                (b[0] - (vp[0] + vp[2])).abs() < 1e-2 && (b[1] - (vp[1] + vp[3])).abs() < 1e-2,
                "{out:?}: {b:?} vs {vp:?}"
            );
            assert!(
                (vp[3] - out.1 as f32).abs() < 1e-3
                    && ((vp[0] + vp[2] / 2.0) - out.0 as f32 / 2.0).abs() < 1e-2
            );
        }
    }
}
