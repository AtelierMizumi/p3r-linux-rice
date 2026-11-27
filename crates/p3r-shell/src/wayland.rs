use crate::anim::SkeletonAnimator;
use crate::capture::{handle_screencopy_frame_event, trigger_screencopy, ScreencopyHelper};
use crate::gpu::{GpuRenderer, PrebuiltGpu, StartupTimings};
use crate::loader::{BakedAssets, ShellThemeColors};
use crate::telemetry::{
    count_nvidia_nodes_opened, percentile_95, read_self_rss_mb, write_telemetry_json, PerfTelemetry,
};
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, FrameCallbackData};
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
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{delegate_registry, registry_handlers};
use std::env;
use std::fs;
use std::io::Read;
use std::os::fd::AsFd;
use std::os::unix::io::AsRawFd;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::{wl_buffer, wl_keyboard, wl_output, wl_seat, wl_surface};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1, zwlr_screencopy_manager_v1,
};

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

struct ShellApp {
    registry_state: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    shm: Shm,
    screencopy_mgr: Option<zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1>,
    screencopy: ScreencopyHelper,
    layer_surface: LayerSurface,
    keyboard: Option<wl_keyboard::WlKeyboard>,

    pending_gpu: Option<JoinHandle<Result<PrebuiltGpu, String>>>,
    gpu: Option<GpuRenderer>,
    assets: Option<BakedAssets>,
    startup_timings: Option<StartupTimings>,
    startup_error: Option<String>,
    animator: Option<SkeletonAnimator>,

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
}

impl ShellApp {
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
        let clip = assets.bundle.clips.first();
        animator.evaluate(&assets.bundle.bones, clip, elapsed_sec);

        let wl_surf = self.layer_surface.wl_surface().clone();
        let mut scheduled = false;
        let res = gpu.render_frame(animator, elapsed_sec, || {
            if request_next_frame {
                wl_surf.frame(qh, FrameCallbackData(wl_surf.clone()));
                scheduled = true;
            }
        });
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
            trigger_screencopy(mgr, out, qh, conn, &mut self.screencopy);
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
        self.visible = false;
        self.frame_pending = false;
        self.layer_surface
            .set_keyboard_interactivity(KeyboardInteractivity::None);
        let wl_surf = self.layer_surface.wl_surface();
        wl_surf.attach(None, 0, 0);
        wl_surf.commit();
        let _ = conn.flush();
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
    theme: ShellThemeColors,
    spike_bench: bool,
    telemetry_out: Option<PathBuf>,
) -> Result<(), String> {
    let _ = theme;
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

    let mut app = ShellApp {
        registry_state: RegistryState::new(&globals),
        seat_state: SeatState::new(&globals, &qh),
        output_state: OutputState::new(&globals, &qh),
        shm,
        screencopy_mgr,
        screencopy: ScreencopyHelper::new(),
        layer_surface,
        keyboard: None,
        pending_gpu: Some(gpu_thread),
        gpu: None,
        assets: None,
        startup_timings: None,
        startup_error: None,
        animator: None,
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

    while !app.exit_requested {
        if toggle_flag.swap(false, Ordering::SeqCst) {
            app.toggle(conn, qh, eq);
        }

        while let Ok((mut stream, _)) = listener.accept() {
            let mut cmd = String::new();
            let _ = stream.read_to_string(&mut cmd);
            match cmd.trim() {
                "toggle" => app.toggle(conn, qh, eq),
                "show" => app.show(conn, qh, eq),
                "hide" => app.hide(conn),
                "quit" => app.exit_requested = true,
                _ => {}
            }
        }
        if app.exit_requested {
            break;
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
            let ret = unsafe { poll(fds.as_mut_ptr(), 2, 25) };
            if ret > 0 && (fds[0].revents & POLLIN) != 0 {
                let _ = guard.read();
            } else {
                drop(guard);
            }
        }
        let _ = eq.dispatch_pending(app);
    }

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
        _surface: &wl_surface::WlSurface,
        _time: u32,
    ) {
        self.frame_pending = false;
        if !self.visible {
            self.hidden_frame_callbacks += 1;
            return;
        }
        self.render_one_frame(qh, true);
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
        _qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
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
                        self.animator = Some(SkeletonAnimator::new(assets.bundle.bones.len()));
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
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _serial: u32,
        event: KeyEvent,
    ) {
        if event.keysym == Keysym::Escape {
            self.hide(conn);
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
