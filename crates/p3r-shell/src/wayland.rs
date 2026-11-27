use crate::anim::SkeletonAnimator;
use crate::camp_ui::{
    play_cue, sample_system_metrics, scan_desktop_apps, CampTab, CampUiRenderer, CampUiState,
    DesktopAppEntry, SystemMetrics, ROOT_MENU_ITEMS,
};
use crate::capture::{handle_screencopy_frame_event, trigger_screencopy, ScreencopyHelper};
use crate::gpu::{BackgroundGpuSurface, GpuRenderer, PrebuiltGpu, StartupTimings};
use crate::hud::{current_moon_phase, local_clock_now, HudRenderer, HudState};
use crate::loader::{BakedAssets, ShellConfig};
use crate::mpris::{send_mpris_command, spawn_mpris_watcher, MprisCommand, MprisState};
use crate::niri::{
    focus_workspace, is_output_fullscreen_occluded, query_niri_snapshot, quit_niri,
    reload_niri_config, select_primary_output, spawn_command, NiriSnapshot,
};
use crate::power::{
    effective_power_policy, read_sysfs_power_status, FramePacing, GovernorState, PowerGovernor,
    PowerSource, QualityTier,
};
use crate::telemetry::{
    count_nvidia_nodes_opened, percentile_95, read_self_rss_mb, write_telemetry_json, PerfTelemetry,
};
use smithay_client_toolkit::compositor::{
    CompositorHandler, CompositorState, FrameCallbackData, Region,
};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::keyboard::{
    KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers,
};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
    LayerSurfaceConfigure,
};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shm::{raw::RawPool, Shm, ShmHandler};
use smithay_client_toolkit::{delegate_registry, registry_handlers};
use std::env;
use std::fs;
use std::io::Read;
use std::os::fd::AsFd;
use std::os::unix::io::AsRawFd;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::{wl_buffer, wl_keyboard, wl_output, wl_seat, wl_shm, wl_surface};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1, zwlr_screencopy_manager_v1,
};

const HUD_WIDTH: u32 = 360;
const HUD_HEIGHT: u32 = 136;

#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

const POLLIN: i16 = 0x0001;

unsafe extern "C" {
    fn poll(fds: *mut PollFd, nfds: u64, timeout: i32) -> i32;
}

pub fn socket_path() -> PathBuf {
    let runtime = env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(runtime).join("p3r-shell.sock")
}

struct BackgroundLayerState {
    is_primary: bool,
    width: u32,
    height: u32,
    gpu_surface: Option<BackgroundGpuSurface>,
    shm_pool: Option<RawPool>,
    shm_buf: Option<wl_buffer::WlBuffer>,
    frame_pending: bool,
    static_rendered: bool,
    last_frame_at: Instant,
    layer_surface: LayerSurface,
}

struct HudLayerState {
    width: u32,
    height: u32,
    configured: bool,
    shm_pool: Option<RawPool>,
    shm_buf: Option<wl_buffer::WlBuffer>,
    last_state: Option<HudState>,
    layer_surface: LayerSurface,
}

type BgProbeRx = Arc<Mutex<(Option<Vec<DesktopAppEntry>>, Option<SystemMetrics>)>>;

struct ShellApp {
    registry_state: RegistryState,
    compositor: CompositorState,
    layer_shell: LayerShell,
    seat_state: SeatState,
    output_state: OutputState,
    shm: Shm,
    screencopy_mgr: Option<zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1>,
    screencopy: ScreencopyHelper,
    keyboard: Option<wl_keyboard::WlKeyboard>,

    // Declare GPU holders before LayerSurfaces so Vulkan surfaces drop before wl_surface handles.
    pending_gpu: Option<JoinHandle<Result<PrebuiltGpu, String>>>,
    bg_layers: Vec<BackgroundLayerState>,
    gpu: Option<GpuRenderer>,
    hud_layer: Option<HudLayerState>,
    layer_surface: LayerSurface,

    assets: Option<BakedAssets>,
    startup_timings: Option<StartupTimings>,
    startup_error: Option<String>,
    animator: Option<SkeletonAnimator>,
    config: ShellConfig,
    power_gov: PowerGovernor,
    gov_state: GovernorState,
    battery_pct: Option<u8>,
    niri_snapshot: Option<NiriSnapshot>,
    primary_output_name: Option<String>,
    hud_renderer: Option<HudRenderer>,
    camp_ui: Option<CampUiState>,
    camp_renderer: Option<CampUiRenderer>,
    pending_camp_renderer: Option<JoinHandle<CampUiRenderer>>,
    bg_probe_rx: Option<BgProbeRx>,
    last_ui_version: u64,
    last_ui_upload_at: Instant,
    spike_bench: bool,
    mpris_rx: Option<Arc<Mutex<Option<MprisState>>>>,

    width: u32,
    height: u32,
    configured: bool,
    visible: bool,
    exit_requested: bool,
    frame_pending: bool,
    hidden_frame_callbacks: u64,
    active_frame_samples_ms: Vec<f64>,
    last_capture_ms: f64,
    anim_start: Instant,
    bg_anim_start: Instant,
}

impl ShellApp {
    fn bg_frame_interval(&self) -> Option<Duration> {
        let mut st = self.gov_state.clone();
        if let (Some(snap), Some(primary)) = (&self.niri_snapshot, &self.primary_output_name) {
            st.fullscreen_occluded = is_output_fullscreen_occluded(snap, primary);
        }
        match self.power_gov.background_pacing(&st) {
            FramePacing::Paused => None,
            FramePacing::Fps(fps) => Some(Duration::from_secs_f64(1.0 / (fps.max(1) as f64))),
        }
    }

    fn render_primary_background(&mut self, qh: &QueueHandle<Self>, bg_idx: usize) {
        let interval_opt = self.bg_frame_interval();
        let active_char = self.config.active_character();
        let time_sec = self.bg_anim_start.elapsed().as_secs_f32();
        let (Some(gpu), Some(bg)) = (self.gpu.as_mut(), self.bg_layers.get_mut(bg_idx)) else {
            return;
        };
        if !bg.is_primary {
            return;
        }
        if interval_opt.is_none() && bg.static_rendered {
            return;
        }
        let Some(gpu_surf) = bg.gpu_surface.as_mut() else {
            return;
        };

        let wl_surf = bg.layer_surface.wl_surface().clone();
        let schedule_next = interval_opt.is_some();
        let mut scheduled = false;
        let res = gpu.render_background_frame(
            gpu_surf,
            time_sec,
            active_char.water_light_a,
            active_char.water_light_b,
            || {
                if schedule_next {
                    wl_surf.frame(qh, FrameCallbackData(wl_surf.clone()));
                    scheduled = true;
                }
            },
        );
        if let Err(ref e) = res {
            eprintln!("p3r-shell render_frame error: {e}");
        }
        if res.is_ok() {
            bg.frame_pending = scheduled;
            bg.static_rendered = true;
            bg.last_frame_at = Instant::now();
        }
    }

    fn commit_secondary_solid_background(&mut self, qh: &QueueHandle<Self>, bg_idx: usize) {
        let active_char = self.config.active_character();
        let lin = active_char.secondary_solid;
        let r = (lin[0].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8;
        let g = (lin[1].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8;
        let b = (lin[2].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8;

        let Some(bg) = self.bg_layers.get_mut(bg_idx) else {
            return;
        };
        let w = bg.width.max(1);
        let h = bg.height.max(1);
        let mut pixels = vec![0u8; (w as usize) * (h as usize) * 4];
        for px in pixels.chunks_exact_mut(4) {
            px[0] = b;
            px[1] = g;
            px[2] = r;
            px[3] = 255;
        }
        commit_shm_buffer(
            &self.shm,
            qh,
            bg.layer_surface.wl_surface(),
            &mut bg.shm_pool,
            &mut bg.shm_buf,
            w,
            h,
            &pixels,
        );
    }

    fn build_hud_state(&self) -> HudState {
        let ws_label = self
            .niri_snapshot
            .as_ref()
            .and_then(|s| s.workspaces.iter().find(|w| w.is_focused))
            .map(|w| match &w.name {
                Some(name) if !name.is_empty() => format!("WS {} {}", w.idx, name),
                _ => format!("WS {}", w.idx),
            })
            .unwrap_or_else(|| "WS 1".to_string());
        let mpris = self
            .mpris_rx
            .as_ref()
            .and_then(|arc| arc.lock().ok().and_then(|g| g.clone()));
        HudState {
            clock: local_clock_now(),
            moon: current_moon_phase(),
            workspace_label: ws_label,
            mpris,
            battery_pct: self.battery_pct,
            on_ac: self.gov_state.power_source == PowerSource::Ac,
        }
    }

    fn update_hud(&mut self, qh: &QueueHandle<Self>, force: bool) {
        let Some(hud) = self.hud_layer.as_ref() else {
            return;
        };
        if !hud.configured {
            return;
        }
        let next_state = self.build_hud_state();
        if !force && hud.last_state.as_ref() == Some(&next_state) {
            return;
        }
        let active_char = self.config.active_character();
        let (Some(renderer), Some(hud)) = (self.hud_renderer.as_mut(), self.hud_layer.as_mut()) else {
            return;
        };
        let w = hud.width.max(1);
        let h = hud.height.max(1);
        let pixels = renderer.render_argb8888(&next_state, &active_char, w, h);
        commit_shm_buffer(
            &self.shm,
            qh,
            hud.layer_surface.wl_surface(),
            &mut hud.shm_pool,
            &mut hud.shm_buf,
            w,
            h,
            &pixels,
        );
        hud.last_state = Some(next_state);
    }

    fn init_desktop_layers(&mut self, conn: &Connection, qh: &QueueHandle<Self>) {
        self.hud_renderer = Some(HudRenderer::new());
        self.mpris_rx = Some(spawn_mpris_watcher());
        if !self.spike_bench && self.pending_camp_renderer.is_none() && self.camp_renderer.is_none() {
            self.pending_camp_renderer = Some(std::thread::spawn(CampUiRenderer::new));
        }
        if !self.spike_bench && self.bg_probe_rx.is_none() {
            let shared = Arc::new(Mutex::new((None, None)));
            let bg = Arc::clone(&shared);
            std::thread::spawn(move || {
                let apps = scan_desktop_apps();
                let slow = sample_system_metrics();
                if let Ok(mut g) = bg.lock() {
                    *g = (Some(apps), Some(slow));
                }
            });
            self.bg_probe_rx = Some(shared);
        }
        self.niri_snapshot = query_niri_snapshot().ok();
        let (pwr, cap) = read_sysfs_power_status(Path::new("/sys/class/power_supply"));
        self.gov_state.power_source = pwr;
        self.battery_pct = cap;

        self.primary_output_name = self.niri_snapshot.as_ref().and_then(|snap| {
            select_primary_output(&snap.outputs, &self.config.outputs.primary_preference)
                .map(ToString::to_string)
        });

        let wl_outputs: Vec<wl_output::WlOutput> = self.output_state.outputs().collect();
        let mut assigned_primary = false;
        let mut primary_wl_out: Option<wl_output::WlOutput> = None;

        for out in wl_outputs {
            let out_name = self.output_state.info(&out).and_then(|i| i.name);
            let is_primary = match (&self.primary_output_name, &out_name) {
                (Some(pref), Some(name)) => pref == name,
                _ => !assigned_primary,
            };
            if is_primary {
                assigned_primary = true;
                primary_wl_out = Some(out.clone());
            }

            let surf = self.compositor.create_surface(qh);
            let layer = self.layer_shell.create_layer_surface(
                qh,
                surf,
                Layer::Background,
                Some("p3r-shell-background"),
                Some(&out),
            );
            layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
            layer.set_exclusive_zone(-1);
            layer.set_keyboard_interactivity(KeyboardInteractivity::None);
            layer.commit();

            self.bg_layers.push(BackgroundLayerState {
                is_primary,
                width: 1280,
                height: 720,
                gpu_surface: None,
                shm_pool: None,
                shm_buf: None,
                frame_pending: false,
                static_rendered: false,
                last_frame_at: Instant::now() - Duration::from_secs(1),
                layer_surface: layer,
            });
        }

        let hud_surf = self.compositor.create_surface(qh);
        if let Ok(empty_region) = Region::new(&self.compositor) {
            hud_surf.set_input_region(Some(empty_region.wl_region()));
        }
        let hud_layer = self.layer_shell.create_layer_surface(
            qh,
            hud_surf,
            Layer::Top,
            Some("p3r-shell-hud"),
            primary_wl_out.as_ref(),
        );
        hud_layer.set_anchor(Anchor::TOP | Anchor::RIGHT);
        hud_layer.set_size(HUD_WIDTH, HUD_HEIGHT);
        hud_layer.set_margin(16, 20, 0, 0);
        hud_layer.set_exclusive_zone(0);
        hud_layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        hud_layer.commit();

        self.hud_layer = Some(HudLayerState {
            width: HUD_WIDTH,
            height: HUD_HEIGHT,
            configured: false,
            shm_pool: None,
            shm_buf: None,
            last_state: None,
            layer_surface: hud_layer,
        });

        let _ = conn.flush();
    }

    fn refresh_system_telemetry(&mut self, qh: &QueueHandle<Self>) {
        self.niri_snapshot = query_niri_snapshot().ok();
        let (pwr, cap) = read_sysfs_power_status(Path::new("/sys/class/power_supply"));
        self.gov_state.power_source = pwr;
        self.battery_pct = cap;
        self.update_hud(qh, false);

        if let Some(interval) = self.bg_frame_interval() {
            for idx in 0..self.bg_layers.len() {
                let bg = &self.bg_layers[idx];
                if bg.is_primary
                    && bg.gpu_surface.is_some()
                    && !bg.frame_pending
                    && bg.last_frame_at.elapsed() >= interval
                {
                    self.render_primary_background(qh, idx);
                }
            }
        }
    }

    fn render_one_frame(&mut self, qh: &QueueHandle<Self>, request_next_frame: bool) {
        if !self.visible {
            return;
        }
        let (Some(gpu), Some(assets), Some(animator)) = (
            self.gpu.as_mut(),
            self.assets.as_ref(),
            self.animator.as_mut(),
        ) else {
            return;
        };
        let t0 = Instant::now();
        let elapsed_sec = self.anim_start.elapsed().as_secs_f32();
        let active_clip_key = self
            .camp_ui
            .as_ref()
            .map(|u| u.tab.clip_key())
            .unwrap_or("top");
        let clip = assets
            .bundle
            .clips
            .iter()
            .find(|c| c.name == active_clip_key)
            .or_else(|| assets.bundle.clips.first());
        animator.evaluate(&assets.bundle.bones, clip, elapsed_sec);

        if !self.spike_bench {
            if let (Some(ui_state), Some(ui_renderer)) =
                (self.camp_ui.as_mut(), self.camp_renderer.as_mut())
            {
                let needs_anim_tick = ui_state.tab == CampTab::Skill
                    && self.last_ui_upload_at.elapsed() >= Duration::from_millis(66);
                if ui_state.version != self.last_ui_version || needs_anim_tick {
                    let active_char = self.config.active_character();
                    let rgba = ui_renderer.render_rgba8(
                        ui_state,
                        &active_char,
                        self.width,
                        self.height,
                        elapsed_sec,
                    );
                    gpu.upload_ui_overlay(self.width, self.height, &rgba);
                    self.last_ui_version = ui_state.version;
                    self.last_ui_upload_at = Instant::now();
                }
            }
        }

        let wl_surf = self.layer_surface.wl_surface().clone();
        let mut scheduled = false;
        let res = gpu.render_frame(animator, elapsed_sec, || {
            if request_next_frame {
                wl_surf.frame(qh, FrameCallbackData(wl_surf.clone()));
                scheduled = true;
            }
        });
        if let Err(ref e) = res {
            eprintln!("p3r-shell render_frame error: {e}");
        }
        if res.is_ok() {
            self.frame_pending = scheduled;
            self.active_frame_samples_ms
                .push(t0.elapsed().as_secs_f64() * 1000.0);
        }
    }

    fn capture_backdrop(
        &mut self,
        conn: &Connection,
        qh: &QueueHandle<Self>,
        eq: &mut EventQueue<Self>,
    ) {
        let target_out = self.output_state.outputs().next();
        if let (Some(mgr), Some(out)) = (self.screencopy_mgr.as_ref(), target_out.as_ref()) {
            let output_transform = self
                .output_state
                .info(out)
                .map(|i| i.transform)
                .unwrap_or(wl_output::Transform::Normal);
            trigger_screencopy(mgr, out, output_transform, qh, conn, &mut self.screencopy);
            let deadline = Instant::now() + Duration::from_millis(500);
            while !self.screencopy.finished && Instant::now() < deadline {
                if eq.blocking_dispatch(self).is_err() {
                    break;
                }
            }
        }

        let cap = self
            .screencopy
            .result
            .take()
            .unwrap_or_else(|| self.screencopy.fallback_result(self.width, self.height));
        if cap.used_fallback {
            eprintln!("p3r-shell: screencopy fallback used");
        }
        self.last_capture_ms = cap.capture_ms;
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.upload_freeze_capture(cap.width, cap.height, &cap.rgba);
        }
    }

    fn show(&mut self, conn: &Connection, qh: &QueueHandle<Self>, eq: &mut EventQueue<Self>) {
        if self.visible {
            return;
        }
        self.capture_backdrop(conn, qh, eq);
        if !self.spike_bench {
            if self.camp_renderer.is_none() {
                if let Some(handle) = self.pending_camp_renderer.take() {
                    if let Ok(r) = handle.join() {
                        self.camp_renderer = Some(r);
                    }
                }
                if self.camp_renderer.is_none() {
                    self.camp_renderer = Some(CampUiRenderer::new());
                }
            }
            let bg_probe = self.bg_probe_rx.as_ref().and_then(|arc| {
                arc.lock().ok().and_then(|g| g.1.clone().map(|m| (g.0.clone(), m)))
            });
            if let Some(ui) = self.camp_ui.as_mut() {
                ui.niri = self.niri_snapshot.clone();
                ui.mpris = self
                    .mpris_rx
                    .as_ref()
                    .and_then(|arc| arc.lock().ok().and_then(|g| g.clone()));
                ui.battery_pct = self.battery_pct;
                ui.power_source = self.gov_state.power_source;
                if let Some((apps, slow)) = bg_probe {
                    ui.merge_background_probe(apps, slow);
                } else {
                    if ui.apps.is_empty() {
                        ui.apps = scan_desktop_apps();
                    }
                    ui.refresh_dynamic();
                }
                play_cue(ui.sfx_enabled, "0003_camp_open.wav");
            }
        }
        self.visible = true;
        self.anim_start = Instant::now();
        self.layer_surface
            .set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        self.layer_surface.commit();
        self.render_one_frame(qh, true);
    }

    fn hide(&mut self, conn: &Connection) {
        if !self.visible {
            return;
        }
        if let Some(ui) = self.camp_ui.as_ref() {
            if !self.spike_bench {
                play_cue(ui.sfx_enabled, "0004_camp_close.wav");
            }
        }
        self.visible = false;
        self.frame_pending = false;
        self.layer_surface
            .set_keyboard_interactivity(KeyboardInteractivity::None);
        let wl_surf = self.layer_surface.wl_surface();
        wl_surf.attach(None, 0, 0);
        wl_surf.commit();
        let _ = conn.flush();
    }

    fn set_camp_tab(
        &mut self,
        tab: CampTab,
        conn: &Connection,
        qh: &QueueHandle<Self>,
        eq: &mut EventQueue<Self>,
    ) {
        if let Some(ui) = self.camp_ui.as_mut() {
            ui.set_tab(tab);
        }
        if !self.visible {
            self.show(conn, qh, eq);
        } else {
            self.render_one_frame(qh, false);
        }
    }

    fn execute_selected_action(&mut self, conn: &Connection) {
        let Some(ui) = self.camp_ui.as_mut() else {
            return;
        };
        let sfx = ui.sfx_enabled;
        match ui.tab {
            CampTab::Root => {
                if let Some((next_tab, _, _)) = ROOT_MENU_ITEMS.get(ui.root_cursor).copied() {
                    play_cue(sfx, "0001_ok_1.wav");
                    ui.set_tab(next_tab);
                }
            }
            CampTab::Skill => {
                let apps = ui.filtered_apps();
                if let Some(app) = apps.get(ui.list_cursor) {
                    let argv = app.exec_argv.clone();
                    play_cue(sfx, "0001_ok_1.wav");
                    let _ = spawn_command(argv);
                    self.hide(conn);
                }
            }
            CampTab::Item => {
                let idx = ui.list_cursor;
                match idx {
                    0 => {
                        let _ = send_mpris_command(MprisCommand::Previous);
                        play_cue(sfx, "0001_ok_1.wav");
                    }
                    1 => {
                        let _ = send_mpris_command(MprisCommand::PlayPause);
                        play_cue(sfx, "0001_ok_1.wav");
                    }
                    2 => {
                        let _ = send_mpris_command(MprisCommand::Next);
                        play_cue(sfx, "0001_ok_1.wav");
                    }
                    n => {
                        if let Some(text) = ui.metrics.clipboard_items.get(n - 3).cloned() {
                            let _ = std::process::Command::new("wl-copy").arg(text).spawn();
                            play_cue(sfx, "0001_ok_1.wav");
                            self.hide(conn);
                        }
                    }
                }
            }
            CampTab::Equip => {
                if ui.list_cursor == 1 {
                    let _ = std::process::Command::new("wpctl")
                        .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
                        .status();
                    ui.refresh_dynamic();
                    play_cue(sfx, "0001_ok_1.wav");
                }
            }
            CampTab::Persona => {}
            CampTab::Status => {
                if let Some(snap) = &ui.niri {
                    if let Some(ws) = snap.workspaces.get(ui.list_cursor) {
                        let _ = focus_workspace(ws.idx);
                        play_cue(sfx, "0001_ok_1.wav");
                        self.hide(conn);
                    }
                }
            }
            CampTab::System => match ui.list_cursor {
                0 => {
                    let next_tier = match ui.quality_tier {
                        QualityTier::Full => QualityTier::Balanced,
                        QualityTier::Balanced => QualityTier::Lite,
                        QualityTier::Lite => QualityTier::Full,
                    };
                    ui.quality_tier = next_tier;
                    if let Some(gpu) = self.gpu.as_mut() {
                        gpu.set_quality_tier(next_tier);
                    }
                    ui.version = ui.version.wrapping_add(1);
                    play_cue(sfx, "0001_ok_1.wav");
                }
                1 => {
                    let _ = reload_niri_config();
                    play_cue(sfx, "0001_ok_1.wav");
                }
                2 => {
                    ui.sfx_enabled = !ui.sfx_enabled;
                    ui.version = ui.version.wrapping_add(1);
                    play_cue(ui.sfx_enabled, "0001_ok_1.wav");
                }
                3 => {
                    if ui.status_confirm_quit {
                        let _ = quit_niri();
                    } else {
                        ui.status_confirm_quit = true;
                        ui.version = ui.version.wrapping_add(1);
                        play_cue(sfx, "0000_Sys_Cursor.wav");
                    }
                }
                _ => {}
            },
        }
    }

    fn toggle(&mut self, conn: &Connection, qh: &QueueHandle<Self>, eq: &mut EventQueue<Self>) {
        if self.visible {
            self.hide(conn);
        } else {
            self.show(conn, qh, eq);
        }
    }
}

pub fn run_shell(
    boot_start: Instant,
    gpu_thread: JoinHandle<Result<PrebuiltGpu, String>>,
    config: ShellConfig,
    spike_bench: bool,
    telemetry_out: Option<PathBuf>,
) -> Result<(), String> {
    let conn =
        Connection::connect_to_env().map_err(|e| format!("Wayland connection failed: {e}"))?;
    let (globals, mut event_queue) =
        registry_queue_init::<ShellApp>(&conn).map_err(|e| format!("registry init failed: {e}"))?;
    let qh = event_queue.handle();

    let compositor =
        CompositorState::bind(&globals, &qh).map_err(|e| format!("wl_compositor missing: {e}"))?;
    let layer_shell =
        LayerShell::bind(&globals, &qh).map_err(|e| format!("zwlr_layer_shell_v1 missing: {e}"))?;
    let shm = Shm::bind(&globals, &qh).map_err(|e| format!("wl_shm missing: {e}"))?;
    let screencopy_mgr: Option<zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1> =
        globals.bind(&qh, 1..=3, ()).ok();

    let wl_surface = compositor.create_surface(&qh);
    let layer_surface = layer_shell.create_layer_surface(
        &qh,
        wl_surface,
        Layer::Overlay,
        Some("p3r-shell-overlay"),
        None,
    );
    layer_surface.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
    layer_surface.set_exclusive_zone(-1);
    layer_surface.set_keyboard_interactivity(KeyboardInteractivity::None);
    layer_surface.commit();
    let _ = conn.flush();

    let power_gov = PowerGovernor::new(config.power.clone());
    let mut app = ShellApp {
        registry_state: RegistryState::new(&globals),
        compositor,
        layer_shell,
        seat_state: SeatState::new(&globals, &qh),
        output_state: OutputState::new(&globals, &qh),
        shm,
        screencopy_mgr,
        screencopy: ScreencopyHelper::new(),
        keyboard: None,
        pending_gpu: Some(gpu_thread),
        bg_layers: Vec::new(),
        gpu: None,
        hud_layer: None,
        layer_surface,
        assets: None,
        startup_timings: None,
        startup_error: None,
        animator: None,
        config,
        power_gov,
        gov_state: GovernorState::default(),
        battery_pct: None,
        niri_snapshot: None,
        primary_output_name: None,
        hud_renderer: None,
        camp_ui: None,
        camp_renderer: None,
        pending_camp_renderer: None,
        bg_probe_rx: None,
        last_ui_version: 0,
        last_ui_upload_at: Instant::now() - Duration::from_secs(1),
        spike_bench,
        mpris_rx: None,
        width: 1280,
        height: 720,
        configured: false,
        visible: false,
        exit_requested: false,
        frame_pending: false,
        hidden_frame_callbacks: 0,
        active_frame_samples_ms: Vec::new(),
        last_capture_ms: 0.0,
        anim_start: Instant::now(),
        bg_anim_start: Instant::now(),
    };

    let deadline = Instant::now() + Duration::from_secs(5);
    while !app.configured && Instant::now() < deadline {
        event_queue
            .blocking_dispatch(&mut app)
            .map_err(|e| format!("Wayland dispatch error during startup: {e}"))?;
        if let Some(err) = app.startup_error.take() {
            return Err(err);
        }
    }
    if !app.configured {
        return Err("layer surface did not receive initial configure within 5s".to_string());
    }

    let cold_start_ms = boot_start.elapsed().as_secs_f64() * 1000.0;
    if let Some(st) = &app.startup_timings {
        eprintln!(
            "[startup-ms] vulkan={:.2} assets_join={:.2} pipelines={:.2} attach={:.2} total={:.2}",
            st.vulkan_init_ms, st.assets_join_ms, st.pipelines_ms, st.surface_attach_ms, cold_start_ms
        );
    }

    if spike_bench {
        return run_spike_bench(&conn, &qh, &mut event_queue, &mut app, cold_start_ms, telemetry_out);
    }

    run_interactive(&conn, &qh, &mut event_queue, &mut app)
}

fn run_spike_bench(
    conn: &Connection,
    qh: &QueueHandle<ShellApp>,
    eq: &mut EventQueue<ShellApp>,
    app: &mut ShellApp,
    cold_start_ms: f64,
    telemetry_out: Option<PathBuf>,
) -> Result<(), String> {
    app.hidden_frame_callbacks = 0;
    let hidden_start = Instant::now();
    while hidden_start.elapsed() < Duration::from_millis(1500) {
        let _ = eq.dispatch_pending(app);
        let _ = conn.flush();
        std::thread::sleep(Duration::from_millis(25));
    }
    let hidden_elapsed = hidden_start.elapsed().as_secs_f64().max(0.001);
    let hidden_callbacks_per_sec = (app.hidden_frame_callbacks as f64) / hidden_elapsed;

    app.active_frame_samples_ms.clear();
    app.show(conn, qh, eq);
    let active_deadline = Instant::now() + Duration::from_secs(5);
    while app.active_frame_samples_ms.len() < 120 && Instant::now() < active_deadline {
        if let Some(guard) = eq.prepare_read() {
            let _ = guard.read();
        }
        let _ = eq.dispatch_pending(app);
        if !app.frame_pending {
            app.render_one_frame(qh, true);
        }
    }

    let rss_active_mb = read_self_rss_mb();
    let vram_mb = app.gpu.as_ref().map(GpuRenderer::vram_mb).unwrap_or(0.0);
    let gpu_vendor = app
        .gpu
        .as_ref()
        .map(|g| g.gpu_vendor_hex.clone())
        .unwrap_or_else(|| "0x0000".to_string());
    let active_frame_p95_ms = percentile_95(&app.active_frame_samples_ms);
    let capture_ms = app.last_capture_ms;

    let orig_w = app.width;
    let orig_h = app.height;
    let rss_before_recovery = read_self_rss_mb();
    let mut recovery_ok = true;
    if let Some(gpu) = app.gpu.as_mut() {
        gpu.resize_and_recover(orig_w.saturating_sub(64).max(320), orig_h.saturating_sub(64).max(240));
    }
    app.render_one_frame(qh, false);
    if let Some(gpu) = app.gpu.as_mut() {
        gpu.resize_and_recover(orig_w, orig_h);
    }
    for _ in 0..5 {
        app.render_one_frame(qh, false);
    }
    if app.gpu.is_none() {
        recovery_ok = false;
    }
    let rss_after_recovery = read_self_rss_mb();
    let recovery_rss_delta_mb = (rss_after_recovery - rss_before_recovery).max(0.0);
    let nvidia_nodes_opened = count_nvidia_nodes_opened();

    // Optional offscreen visual frame dump AFTER all timed gates have been measured.
    if let Ok(dump_path) = env::var("P3R_DUMP_FRAME_PPM") {
        if !dump_path.is_empty() {
            if let (Some(gpu), Some(assets), Some(animator)) = (
                app.gpu.as_mut(),
                app.assets.as_ref(),
                app.animator.as_mut(),
            ) {
                let clip = assets.bundle.clips.first();
                animator.evaluate(&assets.bundle.bones, clip, 0.5);
                if let Err(err) = gpu.render_to_ppm(animator, 0.5, Path::new(&dump_path)) {
                    eprintln!("p3r-shell: P3R_DUMP_FRAME_PPM failed: {err}");
                }
            }
        }
    }

    let telemetry = PerfTelemetry {
        cold_start_ms,
        hidden_frame_callbacks_per_sec: hidden_callbacks_per_sec,
        rss_mb: rss_active_mb,
        vram_mb,
        active_frame_p95_ms,
        capture_ms,
        gpu_vendor,
        nvidia_nodes_opened,
        surface_recovery_ok: recovery_ok,
        recovery_rss_delta_mb,
    };

    if let Some(path) = telemetry_out {
        write_telemetry_json(&path, &telemetry)
            .map_err(|e| format!("failed to write telemetry JSON: {e}"))?;
    } else {
        println!(
            "{}",
            serde_json::to_string_pretty(&telemetry).unwrap_or_default()
        );
    }
    Ok(())
}

fn run_interactive(
    conn: &Connection,
    qh: &QueueHandle<ShellApp>,
    eq: &mut EventQueue<ShellApp>,
    app: &mut ShellApp,
) -> Result<(), String> {
    let toggle_flag = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGUSR1, Arc::clone(&toggle_flag))
        .map_err(|e| format!("failed to register SIGUSR1: {e}"))?;

    let sock = socket_path();
    let _ = fs::remove_file(&sock);
    let listener = UnixListener::bind(&sock)
        .map_err(|e| format!("failed to bind {}: {e}", sock.display()))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("failed to set nonblocking socket: {e}"))?;

    app.init_desktop_layers(conn, qh);
    let mut last_refresh = Instant::now();

    while !app.exit_requested {
        if toggle_flag.swap(false, Ordering::SeqCst) {
            app.toggle(conn, qh, eq);
        }

        while let Ok((mut stream, _)) = listener.accept() {
            let mut cmd = String::new();
            let _ = stream.read_to_string(&mut cmd);
            let trimmed = cmd.trim();
            if let Some(tab_name) = trimmed.strip_prefix("tab:") {
                if let Some(tab) = CampTab::parse(tab_name) {
                    app.set_camp_tab(tab, conn, qh, eq);
                }
            } else if let Some(q) = trimmed.strip_prefix("query:") {
                if let Some(ui) = app.camp_ui.as_mut() {
                    ui.search_query = q.to_string();
                    ui.list_cursor = 0;
                    ui.version = ui.version.wrapping_add(1);
                }
                if app.visible {
                    app.render_one_frame(qh, false);
                }
            } else {
                match trimmed {
                    "toggle" => app.toggle(conn, qh, eq),
                    "show" => app.show(conn, qh, eq),
                    "hide" => app.hide(conn),
                    "quit" => app.exit_requested = true,
                    _ => {}
                }
            }
        }
        if app.exit_requested {
            break;
        }

        if last_refresh.elapsed() >= Duration::from_secs(1) {
            last_refresh = Instant::now();
            app.refresh_system_telemetry(qh);
        } else if let Some(interval) = app.bg_frame_interval() {
            for idx in 0..app.bg_layers.len() {
                let bg = &app.bg_layers[idx];
                if bg.is_primary
                    && bg.gpu_surface.is_some()
                    && !bg.frame_pending
                    && bg.last_frame_at.elapsed() >= interval
                {
                    app.render_primary_background(qh, idx);
                }
            }
        }

        let _ = eq.dispatch_pending(app);
        let _ = conn.flush();

        if let Some(guard) = eq.prepare_read() {
            let wl_fd = conn.as_fd().as_raw_fd();
            let sock_fd = listener.as_raw_fd();
            let mut fds = [
                PollFd {
                    fd: wl_fd,
                    events: POLLIN,
                    revents: 0,
                },
                PollFd {
                    fd: sock_fd,
                    events: POLLIN,
                    revents: 0,
                },
            ];
            let ret = unsafe { poll(fds.as_mut_ptr(), 2, 16) };
            if ret > 0 && (fds[0].revents & POLLIN) != 0 {
                let _ = guard.read();
            } else {
                drop(guard);
            }
        }
        let _ = eq.dispatch_pending(app);
    }

    for bg in &mut app.bg_layers {
        if let Some(buf) = bg.shm_buf.take() {
            buf.destroy();
        }
        bg.gpu_surface = None;
    }
    app.bg_layers.clear();
    if let Some(hud) = &mut app.hud_layer {
        if let Some(buf) = hud.shm_buf.take() {
            buf.destroy();
        }
    }
    app.hud_layer = None;
    app.gpu = None;

    let _ = fs::remove_file(&sock);
    Ok(())
}

impl CompositorHandler for ShellApp {
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_factor: i32,
    ) {
    }

    fn transform_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_transform: wayland_client::protocol::wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        _time: u32,
    ) {
        if surface == self.layer_surface.wl_surface() {
            self.frame_pending = false;
            if !self.visible {
                self.hidden_frame_callbacks += 1;
                return;
            }
            self.render_one_frame(qh, true);
            return;
        }

        if let Some(bg_idx) = self
            .bg_layers
            .iter()
            .position(|b| b.layer_surface.wl_surface() == surface)
        {
            self.bg_layers[bg_idx].frame_pending = false;
            if let Some(interval) = self.bg_frame_interval() {
                if self.bg_layers[bg_idx].last_frame_at.elapsed() >= interval {
                    self.render_primary_background(qh, bg_idx);
                }
            }
        }
    }

    fn surface_enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for ShellApp {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
    }
    fn update_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
    }
    fn output_destroyed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
    }
}

impl LayerShellHandler for ShellApp {
    fn closed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _layer: &LayerSurface) {
        self.exit_requested = true;
    }

    fn configure(
        &mut self,
        conn: &Connection,
        qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        if layer == &self.layer_surface {
            let w = if configure.new_size.0 > 0 {
                configure.new_size.0
            } else {
                1280
            };
            let h = if configure.new_size.1 > 0 {
                configure.new_size.1
            } else {
                720
            };
            self.width = w;
            self.height = h;
            self.configured = true;

            if self.gpu.is_none() {
                if let Some(gpu_thread) = self.pending_gpu.take() {
                    let prebuilt = match gpu_thread.join() {
                        Ok(Ok(p)) => p,
                        Ok(Err(err)) => {
                            self.startup_error = Some(err);
                            return;
                        }
                        Err(_) => {
                            self.startup_error = Some("GPU prebuild thread panicked".to_string());
                            return;
                        }
                    };
                    let display_ptr = conn.backend().display_ptr() as *mut std::ffi::c_void;
                    let surface_ptr = layer.wl_surface().id().as_ptr() as *mut std::ffi::c_void;
                    match GpuRenderer::attach_surface(prebuilt, display_ptr, surface_ptr, w, h) {
                        Ok((gpu, assets, timings)) => {
                            let eff =
                                effective_power_policy(&self.config.power, gpu.resolved_quality_tier);
                            self.power_gov = PowerGovernor::new(eff);
                            self.animator = Some(SkeletonAnimator::new(assets.bundle.bones.len()));
                            if !self.spike_bench {
                                self.camp_ui = Some(CampUiState::new(
                                    gpu.resolved_quality_tier,
                                    gpu.gpu_vendor_hex.clone(),
                                    gpu.adapter_name.clone(),
                                    assets.bundle.bones.len(),
                                    assets.bundle.indices.len() / 3,
                                    gpu.vram_mb(),
                                ));
                            }
                            self.assets = Some(assets);
                            self.gpu = Some(gpu);
                            self.startup_timings = Some(timings);
                        }
                        Err(err) => {
                            self.startup_error = Some(err);
                            return;
                        }
                    }
                }
            } else if let Some(gpu) = self.gpu.as_mut() {
                gpu.resize_and_recover(w, h);
            }

            if !self.visible {
                let wl_surf = layer.wl_surface();
                wl_surf.attach(None, 0, 0);
                wl_surf.commit();
            }
            return;
        }

        if let Some(hud) = self.hud_layer.as_mut() {
            if &hud.layer_surface == layer {
                hud.width = if configure.new_size.0 > 0 {
                    configure.new_size.0
                } else {
                    HUD_WIDTH
                };
                hud.height = if configure.new_size.1 > 0 {
                    configure.new_size.1
                } else {
                    HUD_HEIGHT
                };
                hud.configured = true;
                self.update_hud(qh, true);
                return;
            }
        }

        if let Some(bg_idx) = self
            .bg_layers
            .iter()
            .position(|b| &b.layer_surface == layer)
        {
            let w = if configure.new_size.0 > 0 {
                configure.new_size.0
            } else {
                1280
            };
            let h = if configure.new_size.1 > 0 {
                configure.new_size.1
            } else {
                720
            };
            self.bg_layers[bg_idx].width = w;
            self.bg_layers[bg_idx].height = h;
            self.bg_layers[bg_idx].static_rendered = false;

            if self.bg_layers[bg_idx].is_primary {
                let display_ptr = conn.backend().display_ptr() as *mut std::ffi::c_void;
                let surface_ptr = layer.wl_surface().id().as_ptr() as *mut std::ffi::c_void;
                if let Some(gpu) = self.gpu.as_mut() {
                    if let Some(bg_surf) = self.bg_layers[bg_idx].gpu_surface.as_mut() {
                        gpu.resize_background_surface(bg_surf, w, h);
                    } else if let Ok(created) =
                        gpu.create_background_surface(display_ptr, surface_ptr, w, h)
                    {
                        self.bg_layers[bg_idx].gpu_surface = Some(created);
                    }
                }
                self.render_primary_background(qh, bg_idx);
            } else {
                self.commit_secondary_solid_background(qh, bg_idx);
            }
        }
    }
}

impl SeatHandler for ShellApp {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }
    fn new_seat(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _seat: wl_seat::WlSeat) {}
    fn new_capability(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            self.keyboard = self.seat_state.get_keyboard(qh, &seat, None).ok();
        }
    }
    fn remove_capability(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard {
            if let Some(kb) = self.keyboard.take() {
                kb.release();
            }
        }
    }
    fn remove_seat(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _seat: wl_seat::WlSeat) {}
}

impl KeyboardHandler for ShellApp {
    fn enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _surface: &wl_surface::WlSurface,
        _serial: u32,
        _raw: &[u32],
        _keysyms: &[Keysym],
    ) {
    }
    fn leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _surface: &wl_surface::WlSurface,
        _serial: u32,
    ) {
    }
    fn press_key(
        &mut self,
        conn: &Connection,
        qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _serial: u32,
        event: KeyEvent,
    ) {
        if event.keysym == Keysym::Escape {
            self.hide(conn);
            return;
        }
        if !self.visible {
            return;
        }
        let Some(ui) = self.camp_ui.as_mut() else {
            return;
        };
        let sfx = ui.sfx_enabled;
        match event.keysym {
            Keysym::Up | Keysym::KP_Up => {
                ui.move_cursor(-1);
                play_cue(sfx, "0000_Sys_Cursor.wav");
                self.render_one_frame(qh, false);
            }
            Keysym::Down | Keysym::KP_Down => {
                ui.move_cursor(1);
                play_cue(sfx, "0000_Sys_Cursor.wav");
                self.render_one_frame(qh, false);
            }
            Keysym::Left | Keysym::KP_Left => {
                if ui.tab == CampTab::Equip {
                    match ui.list_cursor {
                        0 => {
                            let _ = std::process::Command::new("wpctl")
                                .args(["set-volume", "@DEFAULT_AUDIO_SINK@", "5%-"])
                                .status();
                        }
                        2 => {
                            let _ = std::process::Command::new("brightnessctl")
                                .args(["set", "10%-"])
                                .status();
                        }
                        _ => {}
                    }
                    ui.refresh_dynamic();
                    play_cue(sfx, "0000_Sys_Cursor.wav");
                    self.render_one_frame(qh, false);
                }
            }
            Keysym::Right | Keysym::KP_Right => {
                if ui.tab == CampTab::Equip {
                    match ui.list_cursor {
                        0 => {
                            let _ = std::process::Command::new("wpctl")
                                .args(["set-volume", "@DEFAULT_AUDIO_SINK@", "5%+"])
                                .status();
                        }
                        2 => {
                            let _ = std::process::Command::new("brightnessctl")
                                .args(["set", "+10%"])
                                .status();
                        }
                        _ => {}
                    }
                    ui.refresh_dynamic();
                    play_cue(sfx, "0000_Sys_Cursor.wav");
                    self.render_one_frame(qh, false);
                }
            }
            Keysym::Return | Keysym::KP_Enter => {
                self.execute_selected_action(conn);
                if self.visible {
                    self.render_one_frame(qh, false);
                }
            }
            Keysym::BackSpace => {
                if ui.tab == CampTab::Skill && !ui.search_query.is_empty() {
                    ui.pop_search_char();
                    play_cue(sfx, "0002_cancel.wav");
                    self.render_one_frame(qh, false);
                } else if ui.tab != CampTab::Root {
                    ui.set_tab(CampTab::Root);
                    play_cue(sfx, "0002_cancel.wav");
                    self.render_one_frame(qh, false);
                }
            }
            Keysym::_0 | Keysym::KP_0 => {
                ui.set_tab(CampTab::Root);
                play_cue(sfx, "0005_page.wav");
                self.render_one_frame(qh, false);
            }
            Keysym::_1 | Keysym::KP_1 => {
                ui.set_tab(CampTab::Skill);
                play_cue(sfx, "0005_page.wav");
                self.render_one_frame(qh, false);
            }
            Keysym::_2 | Keysym::KP_2 => {
                ui.set_tab(CampTab::Item);
                play_cue(sfx, "0005_page.wav");
                self.render_one_frame(qh, false);
            }
            Keysym::_3 | Keysym::KP_3 => {
                ui.set_tab(CampTab::Equip);
                play_cue(sfx, "0005_page.wav");
                self.render_one_frame(qh, false);
            }
            Keysym::_4 | Keysym::KP_4 => {
                ui.set_tab(CampTab::Persona);
                play_cue(sfx, "0005_page.wav");
                self.render_one_frame(qh, false);
            }
            Keysym::_5 | Keysym::KP_5 => {
                ui.set_tab(CampTab::Status);
                play_cue(sfx, "0005_page.wav");
                self.render_one_frame(qh, false);
            }
            Keysym::_6 | Keysym::KP_6 => {
                ui.set_tab(CampTab::System);
                play_cue(sfx, "0005_page.wav");
                self.render_one_frame(qh, false);
            }
            Keysym::slash => {
                ui.set_tab(CampTab::Skill);
                ui.search_focused = true;
                play_cue(sfx, "0005_page.wav");
                self.render_one_frame(qh, false);
            }
            _ => {
                if ui.tab == CampTab::Skill {
                    if let Some(ch) = event.utf8.as_deref().and_then(|s| s.chars().next()) {
                        if ch.is_ascii_alphanumeric() || matches!(ch, ' ' | '-' | '_' | '.') {
                            ui.push_search_char(ch);
                            self.render_one_frame(qh, false);
                        }
                    }
                }
            }
        }
    }
    fn release_key(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _serial: u32,
        _event: KeyEvent,
    ) {
    }
    fn update_modifiers(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _serial: u32,
        _modifiers: Modifiers,
        _raw_modifiers: RawModifiers,
        _layout: u32,
    ) {
    }
    fn repeat_key(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _serial: u32,
        _event: KeyEvent,
    ) {
    }
}

impl ShmHandler for ShellApp {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for ShellApp {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

impl Dispatch<zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1, ()> for ShellApp {
    fn event(
        _state: &mut Self,
        _proxy: &zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
        _event: zwlr_screencopy_manager_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<zwlr_screencopy_frame_v1::ZwlrScreencopyFrameV1, ()> for ShellApp {
    fn event(
        state: &mut Self,
        proxy: &zwlr_screencopy_frame_v1::ZwlrScreencopyFrameV1,
        event: zwlr_screencopy_frame_v1::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        handle_screencopy_frame_event::<Self>(&mut state.screencopy, &state.shm, qh, proxy, event);
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for ShellApp {
    fn event(
        _state: &mut Self,
        _proxy: &wl_buffer::WlBuffer,
        _event: wl_buffer::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

delegate_registry!(ShellApp);
smithay_client_toolkit::delegate_dispatch2!(ShellApp);

#[allow(clippy::too_many_arguments)]
fn commit_shm_buffer(
    shm: &Shm,
    qh: &QueueHandle<ShellApp>,
    wl_surface: &wl_surface::WlSurface,
    pool_slot: &mut Option<RawPool>,
    buf_slot: &mut Option<wl_buffer::WlBuffer>,
    w: u32,
    h: u32,
    pixels: &[u8],
) {
    let Ok(mut pool) = RawPool::new(pixels.len(), shm) else {
        return;
    };
    pool.mmap()[..pixels.len()].copy_from_slice(pixels);
    let buffer = pool.create_buffer(
        0,
        w as i32,
        h as i32,
        (w * 4) as i32,
        wl_shm::Format::Argb8888,
        (),
        qh,
    );
    wl_surface.attach(Some(&buffer), 0, 0);
    wl_surface.damage_buffer(0, 0, w as i32, h as i32);
    wl_surface.commit();

    if let Some(old) = buf_slot.replace(buffer) {
        old.destroy();
    }
    *pool_slot = Some(pool);
}
