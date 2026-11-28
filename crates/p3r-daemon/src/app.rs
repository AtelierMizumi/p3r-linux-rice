//! The resident process: connects the compositor, the command socket, the renderer and the Root scene.
use crate::input::intent_from;
use crate::ipc::{socket_path, IpcError, Listener};
use crate::policy::{Action, Controller, Screen};
use crate::snapshot::SnapshotImage;
use crate::surface::{Surface, SurfaceError, Wl};
use p3r_actions::desktop::{scan, xdg_app_dirs, App};
use p3r_actions::recents::Recents;
use p3r_data::{CampParamSkill, Pack, Plg, Texture, TriangularCursor, UiLayout, Uim};
use p3r_render::present::{PresentError, PresentTarget};
use p3r_render::text::{FontSet, TextSpec};
use p3r_render::{Blend, Policy, Renderer, UiItem, UiVertex};
use p3r_ui::{categories_from, skill_scene, ColourOrder, CrosshairParams, RootBindings, RootData, RootEntry, RootParams, SkillData, SkillScene, SkillState};
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// UI canvas the layout tables are written for.
pub const CANVAS: [f32; 2] = [1920.0, 1080.0];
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

/// Crosshair placement: placeholders (`skill.crosshair_anchor`): x and mean y measured from the footage's long
/// streaks (699, 170 of 1280x720) scaled to the 1920x1080 canvas; the scale is `GunRefOffset` (150) over the Loop
/// tick's radius (about 25.35 units), an interpretation of the parameter's name, not a measurement.
pub fn placeholder_crosshair(param: &CampParamSkill) -> CrosshairParams {
    CrosshairParams { anchor: [699.0 * 1.5, 170.0 * 1.5], scale: param.gun_offset / 25.35 }
}

/// Placeholders, not measurements: every number is listed in data/unknown.json
/// (`ui.plg_unit_scale`, `ui.root_anchor`, `ui.root_colours`, `render.chosen_constants.m3`).
pub fn placeholder_params() -> RootParams {
    RootParams {
        anchor: [910.0, 420.0],
        plg_unit_scale: 0.35,
        colour_order: ColourOrder::Rgba,
        label_tint: [127, 233, 255, 255],
        label_tint_selected: [255, 255, 255, 255],
        wedge_white: [255, 255, 255, 255],
        wedge_red: [232, 23, 44, 255],
    }
}

/// Labels identified by a spike render only (`ui.root_label_sources`); the other entries are not drawn.
pub fn identified_bindings() -> RootBindings {
    RootBindings::from_pairs(&[(RootEntry::Skill, "Skill"), (RootEntry::Item, "Item"), (RootEntry::Equip, "Equip"), (RootEntry::Persona, "Persona"), (RootEntry::Quest, "QUEST")])
}

pub fn load_root(pack: &Pack) -> Result<RootData, AppError> {
    let read = |id: String| pack.read(&id).map_err(|e| AppError::Pack(format!("{id}: {e}")));
    Ok(RootData {
        plg: Plg::from_json(&read(format!("{CAMP}/Root/Plg/PLG_UI_Camp.json"))?).map_err(|e| AppError::Pack(e.to_string()))?,
        layout: UiLayout::from_json(&read(format!("{CAMP}/Layout/DT_UILayout_CampRoot.json"))?).map_err(|e| AppError::Pack(e.to_string()))?,
        cursors: TriangularCursor::from_json(&read(format!("{CAMP}/Layout/DT_UITriangularCursor_CampRoot.json"))?).map_err(|e| AppError::Pack(e.to_string()))?,
    })
}

/// Canvas to output mapping: the whole canvas fits inside the output, centred (`daemon.output_fit`, chosen).
/// Returns the viewport `[x, y, w, h]` in output pixels.
pub fn fit_viewport(out: (u32, u32)) -> [f32; 4] {
    let s = (out.0 as f32 / CANVAS[0]).min(out.1 as f32 / CANVAS[1]);
    let (w, h) = (CANVAS[0] * s, CANVAS[1] * s);
    [(out.0 as f32 - w) / 2.0, (out.1 as f32 - h) / 2.0, w, h]
}

/// A quad textured with the desktop snapshot that covers the whole output, in output pixels.
pub fn backdrop_item(snap: &SnapshotImage, out: (u32, u32)) -> UiItem {
    let (w, h) = (out.0 as f32, out.1 as f32);
    let v = |x, y, u, t| UiVertex { pos: [x, y], uv: [u, t], rgba: [255; 4] };
    UiItem {
        vertices: vec![v(0.0, 0.0, 0.0, 0.0), v(w, 0.0, 1.0, 0.0), v(w, h, 1.0, 1.0), v(0.0, h, 0.0, 1.0)],
        indices: vec![0, 1, 2, 0, 2, 3],
        texture: Texture { width: snap.width, height: snap.height, srgb: false, rgba8: snap.rgba.clone() },
        texture_id: None,
        blend: Blend::Alpha,
    }
}

/// Canvas position to output pixel, for the viewport from `fit_viewport`.
pub fn to_output(pos: [f32; 2], viewport: [f32; 4]) -> [f32; 2] {
    let s = viewport[2] / CANVAS[0];
    [pos[0] * s + viewport[0], pos[1] * s + viewport[1]]
}

fn scene_items(data: &RootData, params: &RootParams, sel: RootEntry, white: &Texture, viewport: [f32; 4]) -> Result<Vec<UiItem>, AppError> {
    let scene = p3r_ui::root_scene(data, params, &identified_bindings(), sel).map_err(|e| AppError::Render(e.to_string()))?;
    Ok(scene
        .items
        .iter()
        .map(|i| UiItem {
            vertices: i.vertices.iter().map(|v| UiVertex { pos: to_output(v.pos, viewport), uv: v.uv, rgba: v.rgba }).collect(),
            indices: i.indices.clone(),
            texture: white.clone(),
            texture_id: Some(1),
            blend: Blend::Alpha,
        })
        .collect())
}

fn skill_shape_items(scene: &SkillScene, white: &Texture, viewport: [f32; 4]) -> Vec<UiItem> {
    scene
        .shapes
        .iter()
        .map(|i| UiItem {
            vertices: i.vertices.iter().map(|v| UiVertex { pos: to_output(v.pos, viewport), uv: v.uv, rgba: v.rgba }).collect(),
            indices: i.indices.clone(),
            texture: white.clone(),
            texture_id: Some(1),
            blend: Blend::Alpha,
        })
        .collect()
}

/// Text runs of a scene as specs in output pixels: centred vertically in their box, the selected row scrolling when
/// it is too long, the others cut with an ellipsis.
fn text_specs(scene: &SkillScene, viewport: [f32; 4], clock: f32, banner: Option<&str>) -> Vec<TextSpec> {
    let s = viewport[2] / CANVAS[0];
    let mut v: Vec<TextSpec> = scene
        .texts
        .iter()
        .map(|t| {
            let [x, y] = to_output([t.x, t.y + (t.h - t.px * 1.25) / 2.0], viewport);
            TextSpec { text: t.text.clone(), x, y, max_width: t.max_width * s, px: t.px * s, color: t.color, marquee_t: (t.role == "row" && t.selected).then_some(clock) }
        })
        .collect();
    if let Some(m) = banner {
        let [x, y] = to_output([60.0, 960.0], viewport);
        v.push(TextSpec { text: m.to_string(), x, y, max_width: 1800.0 * s, px: 30.0 * s, color: [255, 214, 122, 255], marquee_t: None });
    }
    v
}

fn write_stats(path: &Option<PathBuf>, device: &str, frames: u64, ctl: &Controller, focus: bool, fallback: &str) {
    if let Some(p) = path {
        let screen = match ctl.screen {
            Screen::Root => "root",
            Screen::Skill => "skill",
        };
        let selected = ctl.skill.as_ref().and_then(|s| s.selected().map(|i| s.visible()[i].id.clone()));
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
        });
        // Written whole and renamed so a reader never sees half a file.
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, v.to_string()).is_ok() {
            let _ = std::fs::rename(&tmp, p);
        }
    }
}

fn langs() -> Vec<String> {
    let l = std::env::var("LC_ALL").or_else(|_| std::env::var("LC_MESSAGES")).or_else(|_| std::env::var("LANG")).unwrap_or_default();
    let base = l.split('.').next().unwrap_or("").to_string();
    let short = base.split('_').next().unwrap_or("").to_string();
    [base, short].into_iter().filter(|s| !s.is_empty() && s != "C" && s != "POSIX").collect()
}

fn recents_path(cfg: &Config) -> PathBuf {
    cfg.recents_file.clone().unwrap_or_else(|| {
        let base = std::env::var_os("XDG_STATE_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state"))).unwrap_or_default();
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
    let listener = Listener::bind(&socket_path()?)?;
    let pack = Pack::open(&cfg.pack).map_err(|e| AppError::Pack(format!("{}: {e}", cfg.pack.display())))?;
    let data = load_root(&pack)?;
    let read = |id: &str| pack.read(id).map_err(|e| AppError::Pack(format!("{id}: {e}")));
    let param = CampParamSkill::from_json(&read(&format!("{CAMP}/Param/DT_CampParamSkill.json"))?).map_err(|e| AppError::Pack(e.to_string()))?;
    let gun_loop = Uim::from_json(&read(&format!("{CAMP}/Skill/Uim/UIM_UI_Camp_Skill_Gun_Loop.json"))?).map_err(|e| AppError::Pack(e.to_string()))?;
    let skill_data = SkillData { crosshair: placeholder_crosshair(&param), param, gun_loop };
    let font_bytes: Result<Vec<Vec<u8>>, AppError> = ["Amrys-Medium", "FOT-SkipPro-E", "Font_FOT-SkipStd-E"].iter().map(|n| read(&format!("Xrd777/Font/{n}.otf"))).collect();
    let mut fonts = FontSet::load(font_bytes?).map_err(|e| AppError::Render(e.to_string()))?;
    let params = placeholder_params();
    let white = Texture { width: 1, height: 1, srgb: false, rgba8: vec![255; 4] };
    let rec_path = recents_path(&cfg);

    let mut wl = Wl::connect()?;
    // SAFETY: the display pointer belongs to `wl`, which outlives the renderer (declared later, dropped first).
    let renderer = unsafe { Renderer::new_for_present(Policy::intel_igpu(), wl.display_ptr()) }.map_err(|e| AppError::Render(e.to_string()))?;
    let device = renderer.device_info().name.clone();
    eprintln!("p3r-daemon: device {device}; placeholder Root and Skill parameters in use (see data/unknown.json: ui.plg_unit_scale, ui.root_anchor, skill.crosshair_anchor, render.chosen_constants.m4)");

    let mut apps: Vec<App> = Vec::new();
    let mut ctl = Controller::default();
    let mut present: Option<PresentTarget> = None;
    let mut snapshot: Option<SnapshotImage> = None;
    let mut frames_total = 0u64;
    let mut atlas_id: Option<u64> = None;
    let mut last_focus = false;
    // Characters no game font has, drawn from a system font: each is reported once (skill.fonts).
    let mut fallback_chars = String::new();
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
                        Some(a) => p3r_actions::launch::launch(a).map_err(|e| format!("Could not start {}: {e}", a.name)),
                        None => Err(format!("{id} is no longer installed")),
                    };
                    if result.is_ok() {
                        let mut r = Recents::load(&rec_path);
                        r.record(&id, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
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
                Action::None => {}
            }
        }

        let focus = wl.has_keyboard_focus();
        if had_actions || focus != last_focus {
            last_focus = focus;
            write_stats(&cfg.stats_file, &device, frames_total, &ctl, wl.has_keyboard_focus(), &fallback_chars);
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
                    match ctl.screen {
                        Screen::Root => items.extend(scene_items(&data, &params, ctl.selection, &white, vp)?),
                        Screen::Skill => {
                            let Some(sk) = ctl.skill.as_ref() else { break Err(PresentError::Other("skill screen without state".into())) };
                            let (clock, loop_t) = ctl.skill_time(now);
                            let scene = skill_scene(sk, &skill_data, clock, loop_t).map_err(|e| AppError::Render(e.to_string()))?;
                            items.extend(skill_shape_items(&scene, &white, vp));
                            let specs = text_specs(&scene, vp, clock, ctl.banner(now));
                            let (text_item, report) = fonts.build(&specs).map_err(|e| AppError::Render(e.to_string()))?;
                            items.extend(text_item);
                            scrolling = report.scrolling > 0;
                            for c in report.fallback_chars {
                                if !fallback_chars.contains(c) {
                                    fallback_chars.push(c);
                                    eprintln!("p3r-daemon: no game font has {c:?} (U+{:04X}); drawn from a system font", c as u32);
                                }
                            }
                            if let Some(old) = atlas_id.replace(fonts.atlas_texture_id()) {
                                if old != fonts.atlas_texture_id() {
                                    renderer.forget_ui_texture(old);
                                }
                            }
                        }
                    }
                    let r = t.draw_and_present([out.0 as f32, out.1 as f32], [0.0, 0.0, out.0 as f32, out.1 as f32], [0.0, 0.0, 0.0, 1.0], &items);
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
                        write_stats(&cfg.stats_file, &device, frames_total, &ctl, wl.has_keyboard_focus(), &fallback_chars);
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
        assert_eq!(tall, [0.0, 60.0, 1920.0, 1080.0]);
        let small = fit_viewport((942, 1010));
        assert!(small[2] <= 942.0 && small[3] <= 1010.0 && (small[2] / small[3] - 16.0 / 9.0).abs() < 1e-3);
    }

    #[test]
    fn backdrop_covers_the_output_and_scene_points_land_inside_the_viewport() {
        let snap = SnapshotImage { width: 2, height: 2, rgba: vec![0; 16] };
        for out in [(1920u32, 1080u32), (2560, 1080), (942, 1010)] {
            let item = backdrop_item(&snap, out);
            assert_eq!(item.vertices[0].pos, [0.0, 0.0]);
            assert_eq!(item.vertices[2].pos, [out.0 as f32, out.1 as f32]);
            let vp = fit_viewport(out);
            let (a, b) = (to_output([0.0, 0.0], vp), to_output(CANVAS, vp));
            assert!((a[0] - vp[0]).abs() < 1e-3 && (a[1] - vp[1]).abs() < 1e-3);
            assert!((b[0] - (vp[0] + vp[2])).abs() < 1e-2 && (b[1] - (vp[1] + vp[3])).abs() < 1e-2, "{out:?}: {b:?} vs {vp:?}");
            assert!(b[0] <= out.0 as f32 + 0.01 && b[1] <= out.1 as f32 + 0.01);
        }
    }
}
