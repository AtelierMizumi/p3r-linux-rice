//! The compositor-facing side: layer-shell Overlay surface, keyboard, screencopy snapshot.
//! Everything Wayland-specific lives here so another compositor needs only another `Surface`.
use smithay_client_toolkit::reexports::protocols::wp::keyboard_shortcuts_inhibit::zv1::client::{
    zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1, zwp_keyboard_shortcuts_inhibitor_v1::ZwpKeyboardShortcutsInhibitorV1,
};
use crate::ime::{ImeOutput, ImeState};
use crate::input::{KeyMods, KeyPress};
use crate::pointer::{PointerInput, RestingPointer};
use crate::repeat::KeyRepeat;
use crate::snapshot::{convert, into_logical, SnapshotError, SnapshotImage};
use p3r_actions::runner::strip_daemon_env;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, Region},
    delegate_dispatch2, delegate_registry,
    dispatch2::Dispatch2,
    output::{OutputHandler, OutputState},
    reexports::protocols::wp::fractional_scale::v1::client::{
        wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
        wp_fractional_scale_v1::{self, WpFractionalScaleV1},
    },
    reexports::protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
    reexports::protocols::wp::text_input::zv3::client::{
        zwp_text_input_manager_v3::ZwpTextInputManagerV3,
        zwp_text_input_v3::{self, ContentHint, ContentPurpose, ZwpTextInputV3},
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers, RepeatInfo},
        pointer::{PointerEvent, PointerEventKind, PointerHandler, BTN_LEFT, BTN_RIGHT},
        Capability, SeatHandler, SeatState,
    },
    shell::{
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure},
        WaylandSurface,
    },
    shm::{
        Shm, ShmHandler,
    },
};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, RawFd};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use wayland_client::{
    backend::ObjectId,
    globals::{registry_queue_init, GlobalList},
    protocol::{wl_buffer, wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_shm_pool, wl_surface},
    Connection, EventQueue, Proxy, QueueHandle, WEnum,
};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1::{self, ZwlrScreencopyFrameV1},
    zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
};

/// Longest the daemon waits for the compositor to answer a request it is blocked on.
const LIMIT: Duration = Duration::from_secs(5);

/// Globals the daemon cannot work without, in the order they are reported.
const REQUIRED: [&str; 6] = ["wl_compositor", "wl_shm", "wl_seat", "wl_output", "zwlr_layer_shell_v1", "zwlr_screencopy_manager_v1"];

#[derive(Debug, thiserror::Error)]
pub enum SurfaceError {
    #[error("the compositor does not offer {0}")]
    MissingGlobal(&'static str),
    #[error("cannot connect to the compositor: {0}")]
    Connect(String),
    #[error("the compositor reports no output")]
    NoOutput,
    #[error("the compositor closed the surface")]
    Closed,
    #[error("the compositor did not answer in time: {0}")]
    Timeout(&'static str),
    #[error("wayland: {0}")]
    Protocol(String),
    #[error(transparent)]
    Snapshot(#[from] SnapshotError),
}

/// First required global missing from `available` (interface names).
pub fn check_globals(available: &[String]) -> Result<(), SurfaceError> {
    match REQUIRED.iter().find(|r| !available.iter().any(|a| a == **r)) {
        Some(m) => Err(SurfaceError::MissingGlobal(m)),
        None => Ok(()),
    }
}

/// Output metadata used to pick the focused monitor and scale buffers cleanly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputMeta {
    pub name: Option<String>,
    pub scale_factor: i32,
    pub logical_size: Option<(i32, i32)>,
}

/// Picks the output whose `name` matches `focused_name`, falling back to `Some(0)` if unmatched or `None`.
pub fn choose_output_index(focused_name: Option<&str>, outputs: &[OutputMeta]) -> Option<usize> {
    if outputs.is_empty() {
        return None;
    }
    if let Some(name) = focused_name {
        if let Some(idx) = outputs.iter().position(|o| o.name.as_deref() == Some(name)) {
            return Some(idx);
        }
    }
    Some(0)
}

/// Parses `{"name": "..."}` from `niri msg --json focused-output`, returning `None` on empty or invalid JSON.
pub fn parse_niri_focused_output_name(json_bytes: &[u8]) -> Option<String> {
    let val: serde_json::Value = serde_json::from_slice(json_bytes).ok()?;
    val.get("name")?
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Scales logical dimensions to physical pixel dimensions, clamping non-positive scale factors to `1`.
pub fn physical_size(logical: (u32, u32), scale: i32) -> (u32, u32) {
    let s = scale.max(1) as u32;
    (logical.0.saturating_mul(s), logical.1.saturating_mul(s))
}

const NIRI_QUERY_TIMEOUT: Duration = Duration::from_millis(250);

fn query_niri_focused_output_name_with(
    program: &str,
    niri_socket: Option<&str>,
    timeout: Duration,
) -> Option<String> {
    let sock = niri_socket.filter(|s| !s.is_empty())?;
    let mut cmd = Command::new(program);
    cmd.args(["msg", "--json", "focused-output"])
        .env("NIRI_SOCKET", sock)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    strip_daemon_env(&mut cmd);
    let mut child = cmd.spawn().ok()?;
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    return None;
                }
                let mut stdout = child.stdout.take()?;
                let mut buf = Vec::new();
                use std::io::Read;
                stdout.read_to_end(&mut buf).ok()?;
                return parse_niri_focused_output_name(&buf);
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn query_niri_focused_output_name() -> Option<String> {
    let sock = std::env::var("NIRI_SOCKET").ok();
    query_niri_focused_output_name_with("niri", sock.as_deref(), NIRI_QUERY_TIMEOUT)
}

/// Returns `true` for XKB modifier keysyms that must neither arm nor cancel key repeat.
pub fn is_modifier_keysym(keysym: u32) -> bool {
    matches!(keysym, 0xffe1..=0xffee | 0xfe01..=0xfe13 | 0xff7e | 0xff7f)
}

fn clear_keyboard_input_state(focused: &mut bool, mods: &mut KeyMods, repeat: &mut KeyRepeat) {
    *focused = false;
    *mods = KeyMods::default();
    repeat.clear();
}

fn arm_repeat_if_active(
    repeat: &mut KeyRepeat,
    focused: bool,
    has_surface: bool,
    raw_code: u32,
    press: &KeyPress,
    mods: KeyMods,
    now: Instant,
) -> bool {
    if !focused || !has_surface || is_modifier_keysym(press.keysym) {
        return false;
    }
    repeat.key_down(raw_code, press.clone(), mods, now);
    true
}

/// Pixels of a screen of `logical` size at a scale given in 120ths, rounded as `wp_fractional_scale_v1` says.
pub fn buffer_size(logical: (u32, u32), scale_120: u32) -> (u32, u32) {
    let px = |v: u32| ((v as u64 * scale_120.max(1) as u64 + 60) / 120).max(1) as u32;
    (px(logical.0), px(logical.1))
}

fn apply_scale_factor_update(
    scale_factor: &mut i32,
    scale_changed: &mut bool,
    is_overlay_surface: bool,
    new_factor: i32,
    set_buffer_scale: impl FnOnce(i32),
) {
    if !is_overlay_surface {
        return;
    }
    let scale = new_factor.max(1);
    if *scale_factor != scale {
        *scale_factor = scale;
        *scale_changed = true;
        set_buffer_scale(scale);
    }
}

/// What the app needs from a compositor surface.
pub trait Surface {
    /// Maps the overlay and returns its size once the compositor has configured it.
    fn show(&mut self) -> Result<(u32, u32), SurfaceError>;
    fn hide(&mut self);
    /// Gives keyboard and pointer back at once while the picture stays, for the closing wipe.
    fn let_go(&mut self);
    fn is_visible(&self) -> bool;
}

/// A shared-memory buffer the compositor copies a frame into.
struct ShmBuf {
    wl: wl_buffer::WlBuffer,
    pool: wl_shm_pool::WlShmPool,
    map: memmap2::Mmap,
}

impl Drop for ShmBuf {
    fn drop(&mut self) {
        self.wl.destroy();
        self.pool.destroy();
    }
}

/// User data for objects whose events we ignore (`wl_buffer.release`, nothing on `wl_shm_pool`).
struct Ignore;
impl Dispatch2<wl_buffer::WlBuffer, State> for Ignore {
    fn event(&self, _: &mut State, _: &wl_buffer::WlBuffer, _: wl_buffer::Event, _: &Connection, _: &QueueHandle<State>) {}
}
impl Dispatch2<wl_shm_pool::WlShmPool, State> for Ignore {
    fn event(&self, _: &mut State, _: &wl_shm_pool::WlShmPool, _: wl_shm_pool::Event, _: &Connection, _: &QueueHandle<State>) {}
}

fn make_shm_buf(shm: &wl_shm::WlShm, qh: &QueueHandle<State>, format: wl_shm::Format, w: u32, h: u32, stride: u32) -> Result<ShmBuf, String> {
    let len = stride as u64 * h as u64;
    let fd = rustix::fs::memfd_create("p3r-snapshot", rustix::fs::MemfdFlags::CLOEXEC).map_err(|e| e.to_string())?;
    rustix::fs::ftruncate(&fd, len).map_err(|e| e.to_string())?;
    let file = std::fs::File::from(fd);
    let map = unsafe { memmap2::Mmap::map(&file) }.map_err(|e| e.to_string())?;
    let pool = shm.create_pool(file.as_fd(), len as i32, qh, Ignore);
    let wl = pool.create_buffer(0, w as i32, h as i32, stride as i32, format, qh, Ignore);
    Ok(ShmBuf { wl, pool, map })
}

#[derive(Default)]
struct Capture {
    format: Option<wl_shm::Format>,
    size: (u32, u32, u32),
    y_invert: bool,
    buffer: Option<ShmBuf>,
    ready: bool,
    failed: Option<String>,
}

struct State {
    registry_state: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    new_output: bool,
    shm: Shm,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    keys: Vec<(KeyPress, KeyMods)>,
    mods: KeyMods,
    repeat: KeyRepeat,
    pointer: Option<wl_pointer::WlPointer>,
    pointer_events: Vec<PointerInput>,
    scroll_accum: f64,
    resting: RestingPointer,
    /// The overlay has the keyboard (the compositor sent `enter`): keys sent earlier were not delivered to it.
    focused: bool,
    overlay_surface_id: Option<ObjectId>,
    scale_factor: i32,
    /// Set when the compositor speaks `wp_fractional_scale_v1`; the whole-number factor then plays no part.
    scale_120: Option<u32>,
    scale_changed: bool,
    configured: Option<(u32, u32)>,
    resized: bool,
    closed: bool,
    capture: Capture,
    text_input_manager: Option<ZwpTextInputManagerV3>,
    text_input: Option<ZwpTextInputV3>,
    text_input_entered: bool,
    ime: ImeState,
    ime_outputs: Vec<ImeOutput>,
    ime_serial: u32,
}

struct ManagerData;
impl Dispatch2<WpFractionalScaleManagerV1, State> for ManagerData {
    fn event(&self, _: &mut State, _: &WpFractionalScaleManagerV1, _: <WpFractionalScaleManagerV1 as Proxy>::Event, _: &Connection, _: &QueueHandle<State>) {}
}
impl Dispatch2<ZwpKeyboardShortcutsInhibitManagerV1, State> for ManagerData {
    fn event(&self, _: &mut State, _: &ZwpKeyboardShortcutsInhibitManagerV1, _: <ZwpKeyboardShortcutsInhibitManagerV1 as Proxy>::Event, _: &Connection, _: &QueueHandle<State>) {}
}
impl Dispatch2<ZwpKeyboardShortcutsInhibitorV1, State> for ManagerData {
    fn event(&self, _: &mut State, _: &ZwpKeyboardShortcutsInhibitorV1, _: <ZwpKeyboardShortcutsInhibitorV1 as Proxy>::Event, _: &Connection, _: &QueueHandle<State>) {}
}
impl Dispatch2<WpViewporter, State> for ManagerData {
    fn event(&self, _: &mut State, _: &WpViewporter, _: <WpViewporter as Proxy>::Event, _: &Connection, _: &QueueHandle<State>) {}
}
impl Dispatch2<WpViewport, State> for ManagerData {
    fn event(&self, _: &mut State, _: &WpViewport, _: <WpViewport as Proxy>::Event, _: &Connection, _: &QueueHandle<State>) {}
}
impl Dispatch2<WpFractionalScaleV1, State> for ManagerData {
    fn event(&self, st: &mut State, _: &WpFractionalScaleV1, ev: wp_fractional_scale_v1::Event, _: &Connection, _: &QueueHandle<State>) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = ev {
            if st.scale_120.is_some_and(|s| s != scale) {
                st.scale_120 = Some(scale);
                st.scale_changed = true;
            }
        }
    }
}

/// The overlay's exact-pixel objects. They go before its surface does.
struct Exact {
    viewport: WpViewport,
    scale: WpFractionalScaleV1,
}
impl Drop for Exact {
    fn drop(&mut self) {
        self.scale.destroy();
        self.viewport.destroy();
    }
}
impl Dispatch2<ZwlrScreencopyManagerV1, State> for ManagerData {
    fn event(&self, _: &mut State, _: &ZwlrScreencopyManagerV1, _: <ZwlrScreencopyManagerV1 as Proxy>::Event, _: &Connection, _: &QueueHandle<State>) {}
}
impl Dispatch2<ZwpTextInputManagerV3, State> for ManagerData {
    fn event(&self, _: &mut State, _: &ZwpTextInputManagerV3, _: <ZwpTextInputManagerV3 as Proxy>::Event, _: &Connection, _: &QueueHandle<State>) {}
}
impl Dispatch2<ZwpTextInputV3, State> for ManagerData {
    fn event(&self, st: &mut State, _: &ZwpTextInputV3, ev: zwp_text_input_v3::Event, _: &Connection, _: &QueueHandle<State>) {
        use zwp_text_input_v3::Event;
        match ev {
            Event::Enter { surface } => {
                if st.overlay_surface_id.as_ref() == Some(&surface.id()) {
                    st.text_input_entered = true;
                }
            }
            Event::Leave { surface } => {
                if st.overlay_surface_id.as_ref() == Some(&surface.id()) {
                    st.text_input_entered = false;
                    if let Some(out) = st.ime.leave() {
                        st.ime_outputs.push(out);
                    }
                }
            }
            Event::PreeditString { text, .. } => st.ime.preedit_string(text),
            Event::CommitString { text } => st.ime.commit_string(text),
            Event::DeleteSurroundingText {
                before_length,
                after_length,
            } => st.ime.delete_surrounding_text(before_length, after_length),
            Event::Done { serial: _ } => {
                if let Some(out) = st.ime.done() {
                    st.ime_outputs.push(out);
                }
            }
            _ => {}
        }
    }
}

struct FrameData;

/// Chooses whether `offered` should replace `current` during `zwlr_screencopy_frame_v1::buffer`.
/// Prefers formats supported by `snapshot::convert`, replacing an earlier unsupported fallback if a
/// supported format arrives later, while keeping the first supported format already offered.
pub fn pick_capture_format(
    current: Option<wl_shm::Format>,
    offered: wl_shm::Format,
) -> Option<wl_shm::Format> {
    match current {
        None => Some(offered),
        Some(cur) if !crate::snapshot::is_supported_format(cur) && crate::snapshot::is_supported_format(offered) => {
            Some(offered)
        }
        Some(cur) => Some(cur),
    }
}

impl Dispatch2<ZwlrScreencopyFrameV1, State> for FrameData {
    fn event(&self, st: &mut State, frame: &ZwlrScreencopyFrameV1, ev: zwlr_screencopy_frame_v1::Event, _: &Connection, qh: &QueueHandle<State>) {
        use zwlr_screencopy_frame_v1::Event;
        match ev {
            Event::Buffer { format, width, height, stride } => {
                if let WEnum::Value(f) = format {
                    let next = pick_capture_format(st.capture.format, f);
                    if next != st.capture.format {
                        st.capture.format = next;
                        st.capture.size = (width, height, stride);
                    }
                }
            }
            Event::BufferDone => { match (st.capture.format, st.capture.size) {
                (Some(f), (w, h, stride)) => {
                    let made = make_shm_buf(st.shm.wl_shm(), qh, f, w, h, stride);
                    match made {
                        Ok(buf) => {
                            frame.copy(&buf.wl);
                            st.capture.buffer = Some(buf);
                        }
                        Err(e) => st.capture.failed = Some(e),
                    }
                }
                _ => st.capture.failed = Some("the compositor offered no shm buffer format".into()),
            }},
            Event::Flags { flags } => st.capture.y_invert = matches!(flags, WEnum::Value(f) if f.contains(zwlr_screencopy_frame_v1::Flags::YInvert)),
            Event::Ready { .. } => st.capture.ready = true,
            Event::Failed => st.capture.failed = Some("the compositor refused the capture".into()),
            _ => {}
        }
    }
}

impl State {
    fn clear_input_state(&mut self) {
        clear_keyboard_input_state(&mut self.focused, &mut self.mods, &mut self.repeat);
    }

    fn reset_overlay_state(&mut self) {
        self.overlay_surface_id = None;
        self.clear_input_state();
        self.keys.clear();
        self.pointer_events.clear();
        self.scroll_accum = 0.0;
        self.configured = None;
        self.resized = false;
        self.scale_changed = false;
        self.text_input_entered = false;
        if let Some(out) = self.ime.leave() {
            self.ime_outputs.push(out);
        }
    }
}

impl CompositorHandler for State {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, new_factor: i32) {
        let is_overlay = self.scale_120.is_none() && self.overlay_surface_id.as_ref() == Some(&surface.id());
        // Never call `surface.commit()` here: Vulkan swapchain resize/present commits the new buffer size atomically.
        apply_scale_factor_update(
            &mut self.scale_factor,
            &mut self.scale_changed,
            is_overlay,
            new_factor,
            |scale| surface.set_buffer_scale(scale),
        );
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for State {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.new_output = true;
    }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl LayerShellHandler for State {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        if self.overlay_surface_id.as_ref() != Some(&layer.wl_surface().id()) {
            return;
        }
        self.reset_overlay_state();
        self.closed = true;
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface, c: LayerSurfaceConfigure, _: u32) {
        if self.overlay_surface_id.as_ref() != Some(&layer.wl_surface().id()) {
            return;
        }
        let size = c.new_size;
        // A zero side means "your choice"; with a full-screen anchor niri always sends the output size, so
        // zero is kept as "not configured" rather than guessed.
        if size.0 > 0 && size.1 > 0 {
            if self.configured.is_some() && self.configured != Some(size) {
                self.resized = true;
            }
            self.configured = Some(size);
        }
    }
}

impl SeatHandler for State {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }
    fn new_seat(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        if self.text_input.is_none() {
            if let Some(mgr) = self.text_input_manager.as_ref() {
                self.text_input = Some(mgr.get_text_input(&seat, qh, ManagerData));
            }
        }
    }
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, cap: Capability) {
        if cap == Capability::Keyboard && self.keyboard.is_none() {
            self.keyboard = self.seat_state.get_keyboard(qh, &seat, None).ok();
        }
        if cap == Capability::Pointer && self.pointer.is_none() {
            self.pointer = self.seat_state.get_pointer(qh, &seat).ok();
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, cap: Capability) {
        if cap == Capability::Keyboard {
            if let Some(k) = self.keyboard.take() {
                k.release();
            }
            self.clear_input_state();
        }
        if cap == Capability::Pointer {
            if let Some(p) = self.pointer.take() {
                p.release();
            }
            self.pointer_events.clear();
            self.scroll_accum = 0.0;
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {
        self.clear_input_state();
        if let Some(p) = self.pointer.take() {
            p.release();
        }
        self.pointer_events.clear();
        self.scroll_accum = 0.0;
        self.text_input_entered = false;
        if let Some(ti) = self.text_input.take() {
            ti.destroy();
        }
    }
}

impl KeyboardHandler for State {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, surface: &wl_surface::WlSurface, _: u32, _: &[u32], _: &[Keysym]) {
        if self.overlay_surface_id.as_ref() != Some(&surface.id()) {
            return;
        }
        self.focused = true;
    }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, surface: &wl_surface::WlSurface, _: u32) {
        if self.overlay_surface_id.as_ref() != Some(&surface.id()) {
            return;
        }
        self.clear_input_state();
    }
    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, e: KeyEvent) {
        let press = KeyPress { keysym: e.keysym.raw(), text: e.utf8 };
        let has_surface = self.overlay_surface_id.is_some();
        arm_repeat_if_active(&mut self.repeat, self.focused, has_surface, e.raw_code, &press, self.mods, Instant::now());
        self.keys.push((press, self.mods));
    }
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: KeyEvent) {
        // KeyRepeat drives repeat deterministically from wl_keyboard::Event::RepeatInfo; ignore wl_keyboard v10
        // KeyState::Repeated events if ever delivered so keys never double-repeat.
    }
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, e: KeyEvent) {
        self.repeat.key_up(e.raw_code);
    }
    fn update_modifiers(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, modifiers: Modifiers, _: RawModifiers, _: u32) {
        self.mods = KeyMods {
            shift: modifiers.shift,
            ctrl: modifiers.ctrl,
            alt: modifiers.alt,
            logo: modifiers.logo,
        };
    }
    fn update_repeat_info(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, info: RepeatInfo) {
        match info {
            RepeatInfo::Repeat { rate, delay } => {
                self.repeat.set_rate(rate.get() as i32, delay);
            }
            RepeatInfo::Disable => {
                self.repeat.set_rate(0, 0);
            }
        }
    }
}

impl PointerHandler for State {
    fn pointer_frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for ev in events {
            if self.overlay_surface_id.as_ref() != Some(&ev.surface.id()) {
                continue;
            }
            let (x, y) = (ev.position.0 as f32, ev.position.1 as f32);
            match ev.kind {
                PointerEventKind::Enter { .. } => self.resting.enter(x, y),
                PointerEventKind::Motion { .. } if !self.resting.moved(x, y) => {}
                PointerEventKind::Motion { .. } => {
                    if let Some(PointerInput::Move { x: prev_x, y: prev_y }) = self.pointer_events.last_mut() {
                        *prev_x = x;
                        *prev_y = y;
                    } else {
                        self.pointer_events.push(PointerInput::Move { x, y });
                    }
                }
                PointerEventKind::Leave { .. } => {
                    self.scroll_accum = 0.0;
                }
                PointerEventKind::Press { button, .. } => {
                    if button == BTN_LEFT {
                        self.pointer_events.push(PointerInput::LeftClick { x, y });
                    } else if button == BTN_RIGHT {
                        self.pointer_events.push(PointerInput::RightClick { x, y });
                    }
                }
                PointerEventKind::Release { button, .. } if button == BTN_LEFT => self.pointer_events.push(PointerInput::Release),
                PointerEventKind::Axis { vertical, .. } => {
                    let delta = if vertical.value120 != 0 {
                        vertical.value120 as f64 / 120.0
                    } else if vertical.discrete != 0 {
                        vertical.discrete as f64
                    } else {
                        vertical.absolute / 15.0
                    };
                    self.scroll_accum += delta;
                    let steps = self.scroll_accum.trunc() as i32;
                    if steps != 0 {
                        self.scroll_accum -= steps as f64;
                        self.pointer_events.push(PointerInput::Scroll { steps });
                    }
                }
                _ => {}
            }
        }
    }
}

impl ShmHandler for State {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

delegate_registry!(State);
delegate_dispatch2!(State);

impl ProvidesRegistryState for State {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

/// What woke `Wl::wait`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Wake {
    pub wayland: bool,
    pub extra_fd: bool,
}

/// Live connection plus the overlay surface (when shown).
pub struct Wl {
    conn: Connection,
    queue: EventQueue<State>,
    state: State,
    layer_shell: LayerShell,
    compositor: CompositorState,
    screencopy: ZwlrScreencopyManagerV1,
    exact_scale: Option<(WpViewporter, WpFractionalScaleManagerV1)>,
    exact: Option<Exact>,
    inhibit: Option<ZwpKeyboardShortcutsInhibitManagerV1>,
    /// While it lives, the keys of the session reach the menu instead of doing what they do.
    holding: Option<ZwpKeyboardShortcutsInhibitorV1>,
    /// The size told to the compositor as fully covered, `None` while something below may show.
    opaque: Option<(u32, u32)>,
    layer: Option<LayerSurface>,
    active_output: Option<wl_output::WlOutput>,
    ime_active: bool,
    ime_cursor_rect: Option<(i32, i32, i32, i32)>,
}

impl Wl {
    pub fn connect() -> Result<Wl, SurfaceError> {
        let conn = Connection::connect_to_env().map_err(|e| SurfaceError::Connect(e.to_string()))?;
        let (globals, mut queue) = registry_queue_init::<State>(&conn).map_err(|e| SurfaceError::Connect(e.to_string()))?;
        let names: Vec<String> = globals.contents().with_list(|l| l.iter().map(|g| g.interface.clone()).collect());
        check_globals(&names)?;
        let qh = queue.handle();
        let compositor = CompositorState::bind(&globals, &qh).map_err(|_| SurfaceError::MissingGlobal("wl_compositor"))?;
        let layer_shell = LayerShell::bind(&globals, &qh).map_err(|_| SurfaceError::MissingGlobal("zwlr_layer_shell_v1"))?;
        let shm = Shm::bind(&globals, &qh).map_err(|_| SurfaceError::MissingGlobal("wl_shm"))?;
        let screencopy = bind_screencopy(&globals, &qh)?;
        let text_input_manager: Option<ZwpTextInputManagerV3> = globals.bind(&qh, 1..=1, ManagerData).ok();
        let inhibit = globals.bind(&qh, 1..=1, ManagerData).ok();
        let exact_scale = globals.bind(&qh, 1..=1, ManagerData).ok().zip(globals.bind(&qh, 1..=1, ManagerData).ok());
        let mut state = State {
            registry_state: RegistryState::new(&globals),
            seat_state: SeatState::new(&globals, &qh),
            output_state: OutputState::new(&globals, &qh),
            new_output: false,
            shm,
            keyboard: None,
            keys: vec![],
            mods: KeyMods::default(),
            repeat: KeyRepeat::new(),
            pointer: None,
            pointer_events: vec![],
            scroll_accum: 0.0,
            resting: RestingPointer::default(),
            focused: false,
            overlay_surface_id: None,
            scale_factor: 1,
            scale_120: None,
            scale_changed: false,
            configured: None,
            resized: false,
            closed: false,
            capture: Capture::default(),
            text_input_manager,
            text_input: None,
            text_input_entered: false,
            ime: ImeState::default(),
            ime_outputs: Vec::new(),
            ime_serial: 0,
        };
        queue.roundtrip(&mut state).map_err(|e| SurfaceError::Protocol(e.to_string()))?;
        queue.roundtrip(&mut state).map_err(|e| SurfaceError::Protocol(e.to_string()))?;
        if state.text_input.is_none() {
            if let (Some(mgr), Some(seat)) = (state.text_input_manager.as_ref(), state.seat_state.seats().next()) {
                state.text_input = Some(mgr.get_text_input(&seat, &qh, ManagerData));
            }
        }
        if state.output_state.outputs().next().is_none() {
            return Err(SurfaceError::NoOutput);
        }
        Ok(Wl {
            conn,
            queue,
            state,
            layer_shell,
            compositor,
            screencopy,
            exact_scale,
            exact: None,
            inhibit,
            holding: None,
            opaque: None,
            layer: None,
            active_output: None,
            ime_active: false,
            ime_cursor_rect: None,
        })
    }

    /// Asks for the session's own keys too, while the Shortcuts page waits for new ones. `false`: the compositor cannot.
    pub fn hold_shortcuts(&mut self, on: bool) -> bool {
        if !on {
            if let Some(h) = self.holding.take() {
                h.destroy();
                // The key just pressed is still down and must not go on as one of the menu's.
                self.state.repeat.clear();
                let _ = self.queue.flush();
            }
            return true;
        }
        if self.holding.is_none() {
            let seat = self.state.seat_state.seats().next();
            if let (Some(m), Some(l), Some(seat)) = (&self.inhibit, &self.layer, seat) {
                self.holding = Some(m.inhibit_shortcuts(l.wl_surface(), &seat, &self.queue.handle(), ManagerData));
                let _ = self.queue.flush();
            }
        }
        self.holding.is_some()
    }

    /// Logical size of the output the overlay covers, when the compositor has said it.
    pub fn output_size(&self) -> Option<(i32, i32)> {
        let o = self
            .active_output
            .as_ref()
            .filter(|o| o.is_alive())
            .cloned()
            .or_else(|| self.choose_live_output().ok())?;
        self.state.output_state.info(&o).and_then(|i| i.logical_size)
    }

    /// Refresh rate of the output the overlay covers, in thousandths of a hertz.
    pub fn refresh_mhz(&self) -> Option<i32> {
        let info = self.state.output_state.info(self.active_output.as_ref().filter(|o| o.is_alive())?)?;
        info.modes.iter().find(|m| m.current).map(|m| m.refresh_rate)
    }

    /// Name and pixel size of the output the overlay will open on.
    pub fn next_output(&mut self) -> Option<(String, (u32, u32))> {
        let o = self.ensure_active_output().ok()?;
        let info = self.state.output_state.info(&o)?;
        let (pw, ph) = info.modes.iter().find(|m| m.current)?.dimensions;
        let (lw, lh) = info.logical_size?;
        // A turned screen has its mode the other way round.
        let (w, h) = if (pw > ph) == (lw > lh) { (pw, ph) } else { (ph, pw) };
        Some((info.name?, (w.max(1) as u32, h.max(1) as u32)))
    }

    /// Selects the focused live output via `niri msg --json focused-output`, falling back to the first live output.
    fn choose_live_output(&self) -> Result<wl_output::WlOutput, SurfaceError> {
        let live: Vec<wl_output::WlOutput> = self.state.output_state.outputs().filter(|o| o.is_alive()).collect();
        if live.is_empty() {
            return Err(SurfaceError::NoOutput);
        }
        let metas: Vec<OutputMeta> = live
            .iter()
            .map(|o| match self.state.output_state.info(o) {
                Some(info) => OutputMeta {
                    name: info.name,
                    scale_factor: info.scale_factor.max(1),
                    logical_size: info.logical_size,
                },
                None => OutputMeta {
                    name: None,
                    scale_factor: 1,
                    logical_size: None,
                },
            })
            .collect();
        let focused = query_niri_focused_output_name();
        let idx = choose_output_index(focused.as_deref(), &metas).ok_or(SurfaceError::NoOutput)?;
        live.into_iter().nth(idx).ok_or(SurfaceError::NoOutput)
    }

    fn ensure_active_output(&mut self) -> Result<wl_output::WlOutput, SurfaceError> {
        if let Some(o) = self.active_output.as_ref().filter(|o| o.is_alive()) {
            return Ok(o.clone());
        }
        let chosen = self.choose_live_output()?;
        self.active_output = Some(chosen.clone());
        Ok(chosen)
    }

    /// Dispatches compositor events until `done` holds, or fails with a named error after `LIMIT`.
    fn pump_until(&mut self, what: &'static str, done: impl Fn(&State) -> bool) -> Result<(), SurfaceError> {
        let deadline = std::time::Instant::now() + LIMIT;
        while !done(&self.state) {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return Err(SurfaceError::Timeout(what));
            }
            self.wait(None, Some(left))?;
        }
        Ok(())
    }

    /// Captures the output. Call before `show`, so the overlay is not in its own snapshot.
    pub fn snapshot(&mut self) -> Result<SnapshotImage, SurfaceError> {
        self.state.capture = Capture::default();
        self.active_output = None;
        let output = self.ensure_active_output()?;
        let qh = self.queue.handle();
        let frame = self.screencopy.capture_output(0, &output, &qh, FrameData);
        let waited = self.pump_until("the screencopy frame", |s| s.capture.ready || s.capture.failed.is_some());
        frame.destroy();
        if let Err(e) = waited {
            self.active_output = None;
            return Err(e);
        }
        if let Some(msg) = self.state.capture.failed.take() {
            self.active_output = None;
            return Err(SnapshotError::Failed(msg).into());
        }
        let c = &mut self.state.capture;
        let (w, h, stride) = c.size;
        let format = c.format.expect("set before ready");
        let y_invert = c.y_invert;
        let buf = c.buffer.as_ref().expect("copied before ready");
        let physical = match convert(format, w, h, stride, y_invert, &buf.map) {
            Ok(p) => p,
            Err(e) => {
                self.active_output = None;
                return Err(e.into());
            }
        };
        let Some(transform) = self.state.output_state.info(&output).map(|i| i.transform) else {
            self.active_output = None;
            return Err(SurfaceError::NoOutput);
        };
        match into_logical(physical, transform) {
            Ok(img) => Ok(img),
            Err(e) => {
                self.active_output = None;
                Err(e.into())
            }
        }
    }

    /// Tells the compositor whether the menu hides everything below it, so it need not draw that. Goes out with the next
    /// present, together with the picture it belongs to.
    pub fn set_opaque(&mut self, on: bool) {
        let want = self.state.configured.filter(|_| on);
        let Some(layer) = self.layer.as_ref().filter(|_| want != self.opaque) else { return };
        match want {
            Some((w, h)) => {
                let Ok(region) = Region::new(&self.compositor) else { return };
                region.add(0, 0, w as i32, h as i32);
                layer.wl_surface().set_opaque_region(Some(region.wl_region()));
            }
            None => layer.wl_surface().set_opaque_region(None),
        }
        self.opaque = want;
    }

    /// The `wl_display*` for Vulkan.
    pub fn display_ptr(&self) -> *mut std::ffi::c_void {
        self.conn.backend().display_ptr() as *mut std::ffi::c_void
    }

    /// The overlay's `wl_surface*` for Vulkan, while shown.
    pub fn surface_ptr(&self) -> Option<*mut std::ffi::c_void> {
        self.layer.as_ref().map(|l| l.wl_surface().id().as_ptr() as *mut std::ffi::c_void)
    }

    pub fn size(&self) -> Option<(u32, u32)> {
        self.state.configured
    }

    /// The scale as a whole number, rounded up (>= 1).
    pub fn scale_factor(&self) -> i32 {
        self.scale().ceil().max(1.0) as i32
    }

    /// Pixels of the screen per logical unit, fractions included.
    pub fn scale(&self) -> f32 {
        self.state.scale_120.map_or(self.state.scale_factor as f32, |s| s as f32 / 120.0)
    }

    /// Tells the compositor which logical size the buffer fills, so it shows pixel for pixel.
    fn fit_viewport(&self) {
        if let (Some(x), Some((w, h))) = (&self.exact, self.state.configured) {
            x.viewport.set_destination(w as i32, h as i32);
        }
    }

    /// Physical swapchain extent for the configured overlay (`logical * scale`).
    pub fn physical_size(&self) -> Option<(u32, u32)> {
        self.size().map(|logical| match self.state.scale_120 {
            Some(s) => buffer_size(logical, s),
            None => physical_size(logical, self.state.scale_factor),
        })
    }

    /// True once after the compositor changed the overlay surface's scale factor while shown.
    pub fn take_scale_changed(&mut self) -> bool {
        std::mem::take(&mut self.state.scale_changed)
    }

    /// True once after the compositor changed the overlay's size.
    pub fn take_resized(&mut self) -> bool {
        let resized = std::mem::take(&mut self.state.resized);
        if resized {
            self.fit_viewport();
        }
        resized
    }

    /// True once after the compositor closed the overlay (for example the output went away).
    /// A screen was connected since the last call; true at the first one for those that were there already.
    pub fn take_new_output(&mut self) -> bool {
        std::mem::take(&mut self.state.new_output)
    }

    pub fn take_closed(&mut self) -> bool {
        // The layer stays until the caller has released everything drawn on it (`hide`).
        let closed = std::mem::take(&mut self.state.closed);
        if closed {
            self.state.reset_overlay_state();
        }
        closed
    }

    pub fn has_keyboard_focus(&self) -> bool {
        self.state.focused
    }

    pub fn take_keys(&mut self) -> Vec<KeyPress> {
        std::mem::take(&mut self.state.keys)
            .into_iter()
            .map(|(k, _)| k)
            .collect()
    }

    pub fn take_keys_with_mods(&mut self) -> Vec<(KeyPress, KeyMods)> {
        std::mem::take(&mut self.state.keys)
    }

    pub fn take_pointer_events(&mut self) -> Vec<PointerInput> {
        std::mem::take(&mut self.state.pointer_events)
    }

    pub fn has_text_input(&self) -> bool {
        self.state.text_input.is_some()
    }

    pub fn take_ime_events(&mut self) -> Vec<ImeOutput> {
        std::mem::take(&mut self.state.ime_outputs)
    }

    /// Synchronizes `zwp_text_input_v3` enablement and cursor rectangle with `Screen::Skill`.
    pub fn sync_ime(&mut self, active: bool, cursor_rect: Option<(i32, i32, i32, i32)>) {
        if !self.state.text_input_entered {
            self.ime_active = false;
            self.ime_cursor_rect = None;
            return;
        }
        let Some(ti) = self.state.text_input.as_ref() else {
            return;
        };
        if active && !self.ime_active {
            ti.enable();
            ti.set_content_type(ContentHint::None, ContentPurpose::Normal);
            if let Some((x, y, w, h)) = cursor_rect {
                ti.set_cursor_rectangle(x, y, w, h);
            }
            ti.commit();
            self.state.ime_serial = self.state.ime_serial.wrapping_add(1);
            self.ime_active = true;
            self.ime_cursor_rect = cursor_rect;
        } else if active && cursor_rect != self.ime_cursor_rect {
            if let Some((x, y, w, h)) = cursor_rect {
                ti.set_cursor_rectangle(x, y, w, h);
                ti.commit();
                self.state.ime_serial = self.state.ime_serial.wrapping_add(1);
                self.ime_cursor_rect = cursor_rect;
            }
        } else if !active && self.ime_active {
            ti.disable();
            ti.commit();
            self.state.ime_serial = self.state.ime_serial.wrapping_add(1);
            self.ime_active = false;
            self.ime_cursor_rect = None;
        }
    }

    /// Clears local IME preedit state and resets compositor/fcitx5 preedit when Skill discards composing text.
    pub fn reset_ime(&mut self) {
        let _ = self.state.ime.leave();
        self.state.ime_outputs.clear();
        if self.ime_active && self.state.text_input_entered {
            if let Some(ti) = self.state.text_input.as_ref() {
                ti.disable();
                ti.enable();
                ti.set_content_type(ContentHint::None, ContentPurpose::Normal);
                if let Some((x, y, w, h)) = self.ime_cursor_rect {
                    ti.set_cursor_rectangle(x, y, w, h);
                }
                ti.commit();
                self.state.ime_serial = self.state.ime_serial.wrapping_add(1);
            }
        }
    }

    /// Duration until the next scheduled key-repeat tick, or `None` when no repeating key is held.
    pub fn next_repeat_timeout(&self, now: Instant) -> Option<Duration> {
        self.state
            .repeat
            .next_deadline()
            .map(|deadline| deadline.saturating_duration_since(now))
    }

    /// Emits due key-repeat events at `now` without timer drift.
    pub fn poll_repeats(&mut self, now: Instant) -> Vec<(KeyPress, KeyMods)> {
        self.state.repeat.poll_due(now)
    }

    /// Waits for compositor events or `extra_fd`, up to `timeout` (None = forever), and dispatches events.
    pub fn wait(&mut self, extra_fd: Option<RawFd>, timeout: Option<Duration>) -> Result<Wake, SurfaceError> {
        use rustix::event::{poll, PollFd, PollFlags};
        let perr = |e: &dyn std::fmt::Display| SurfaceError::Protocol(e.to_string());
        // Events another reader (the Vulkan driver) already pulled off the socket are queued here; report them
        // now, because the socket will not wake us for them.
        if self.queue.dispatch_pending(&mut self.state).map_err(|e| perr(&e))? > 0 {
            return Ok(Wake { wayland: true, extra_fd: false });
        }
        self.queue.flush().map_err(|e| perr(&e))?;
        let Some(guard) = self.queue.prepare_read() else {
            // Events arrived while we were flushing; dispatch them first.
            self.queue.dispatch_pending(&mut self.state).map_err(|e| perr(&e))?;
            return Ok(Wake { wayland: true, extra_fd: false });
        };
        let wl_fd = guard.connection_fd().as_raw_fd();
        // SAFETY: both descriptors outlive this call (the guard and the caller's listener).
        let (a, b) = unsafe { (BorrowedFd::borrow_raw(wl_fd), BorrowedFd::borrow_raw(extra_fd.unwrap_or(wl_fd))) };
        let mut fds = [PollFd::new(&a, PollFlags::IN), PollFd::new(&b, PollFlags::IN)];
        // Exact (nanosecond) timeout: rounding down to whole milliseconds turned sub-millisecond waits into a busy loop.
        let ts = timeout.map(|t| rustix::event::Timespec { tv_sec: t.as_secs() as i64, tv_nsec: t.subsec_nanos() as i64 });
        match poll(&mut fds, ts.as_ref()) {
            Ok(_) => {}
            Err(rustix::io::Errno::INTR) => {
                drop(guard);
                return Ok(Wake::default());
            }
            Err(e) => return Err(perr(&e)),
        }
        let ready = PollFlags::IN | PollFlags::ERR | PollFlags::HUP | PollFlags::NVAL;
        let wake = Wake { wayland: fds[0].revents().intersects(ready), extra_fd: extra_fd.is_some() && fds[1].revents().intersects(PollFlags::IN) };
        if wake.wayland {
            guard.read().map_err(|e| perr(&e))?;
            self.queue.dispatch_pending(&mut self.state).map_err(|e| perr(&e))?;
        } else {
            drop(guard);
        }
        Ok(wake)
    }
}

fn bind_screencopy(globals: &GlobalList, qh: &QueueHandle<State>) -> Result<ZwlrScreencopyManagerV1, SurfaceError> {
    globals.bind(qh, 3..=3, ManagerData).map_err(|_| SurfaceError::MissingGlobal("zwlr_screencopy_manager_v1"))
}

impl Surface for Wl {
    fn show(&mut self) -> Result<(u32, u32), SurfaceError> {
        if self.layer.is_some() {
            if let Some(size) = self.state.configured {
                return Ok(size);
            }
        }
        let output = self.ensure_active_output()?;
        let scale = self
            .state
            .output_state
            .info(&output)
            .map(|i| i.scale_factor.max(1))
            .unwrap_or(1);
        // A first guess from the size of the output; the compositor corrects it if needed.
        let guess = self.state.output_state.info(&output).and_then(|i| {
            let (lw, lh) = i.logical_size?;
            let (pw, ph) = i.modes.iter().find(|m| m.current)?.dimensions;
            (lw > 0 && lh > 0).then(|| ((pw.max(ph) as f32 / lw.max(lh) as f32) * 120.0).round() as u32)
        });
        let qh = self.queue.handle();
        self.state.closed = false;
        self.state.configured = None;
        self.state.resized = false;
        self.state.scale_factor = scale;
        self.state.scale_changed = false;
        let surface = self.compositor.create_surface(&qh);
        self.opaque = None;
        self.state.overlay_surface_id = Some(surface.id());
        self.exact = None;
        self.state.scale_120 = None;
        match &self.exact_scale {
            Some((viewporter, manager)) => {
                self.state.scale_120 = Some(guess.unwrap_or(scale as u32 * 120));
                self.exact = Some(Exact {
                    viewport: viewporter.get_viewport(&surface, &qh, ManagerData),
                    scale: manager.get_fractional_scale(&surface, &qh, ManagerData),
                });
            }
            None => surface.set_buffer_scale(scale),
        }
        let layer = self.layer_shell.create_layer_surface(&qh, surface, Layer::Overlay, Some("p3r-desktop"), Some(&output));
        layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        layer.set_size(0, 0);
        layer.commit();
        self.layer = Some(layer);
        let waited = self.pump_until("the layer surface configure", |s| s.configured.is_some() || s.closed);
        if let Err(e) = waited {
            self.exact = None;
            self.layer = None;
            self.active_output = None;
            self.state.reset_overlay_state();
            return Err(e);
        }
        if self.state.closed {
            self.state.closed = false;
            self.exact = None;
            self.layer = None;
            self.active_output = None;
            self.state.reset_overlay_state();
            return Err(SurfaceError::Closed);
        }
        self.state.scale_changed = false;
        self.state.resized = false;
        self.fit_viewport();
        Ok(self.state.configured.expect("pump exits when configured"))
    }

    fn hide(&mut self) {
        self.hold_shortcuts(false);
        self.sync_ime(false, None);
        self.ime_active = false;
        self.ime_cursor_rect = None;
        self.exact = None;
        self.layer = None;
        self.active_output = None;
        self.state.reset_overlay_state();
        let _ = self.queue.flush();
    }

    fn let_go(&mut self) {
        self.hold_shortcuts(false);
        self.sync_ime(false, None);
        let Some(layer) = &self.layer else { return };
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        // An empty region takes no pointer. Without one the keyboard still goes back.
        if let Ok(region) = Region::new(&self.compositor) {
            layer.wl_surface().set_input_region(Some(region.wl_region()));
        }
        layer.commit();
        self.state.clear_input_state();
        let _ = self.queue.flush();
    }

    fn is_visible(&self) -> bool {
        self.layer.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choose_output_index_picks_focused_output_and_falls_back_cleanly() {
        assert_eq!(choose_output_index(Some("HDMI-A-1"), &[]), None);
        let outputs = vec![
            OutputMeta {
                name: Some("eDP-1".into()),
                scale_factor: 2,
                logical_size: Some((1920, 1080)),
            },
            OutputMeta {
                name: Some("HDMI-A-1".into()),
                scale_factor: 1,
                logical_size: Some((1920, 1080)),
            },
        ];
        assert_eq!(choose_output_index(Some("HDMI-A-1"), &outputs), Some(1));
        assert_eq!(choose_output_index(Some("eDP-1"), &outputs), Some(0));
        assert_eq!(choose_output_index(Some("DP-3"), &outputs), Some(0));
        assert_eq!(choose_output_index(None, &outputs), Some(0));
    }

    #[test]
    fn parse_niri_focused_output_name_handles_valid_and_garbage() {
        let valid = br#"{"name":"HDMI-A-1","make":"ASUSTek","logical":{"scale":1.0}}"#;
        assert_eq!(
            parse_niri_focused_output_name(valid),
            Some("HDMI-A-1".to_string())
        );
        assert_eq!(parse_niri_focused_output_name(b""), None);
        assert_eq!(parse_niri_focused_output_name(b"not-json"), None);
        assert_eq!(parse_niri_focused_output_name(br#"{"name":123}"#), None);
        assert_eq!(parse_niri_focused_output_name(br#"{"name":""}"#), None);
        assert_eq!(parse_niri_focused_output_name(br#"{}"#), None);
    }

    #[test]
    fn fractional_scales_give_the_exact_pixels_of_the_screen() {
        assert_eq!(buffer_size((1536, 864), 150), (1920, 1080));
        assert_eq!(buffer_size((1920, 1080), 120), (1920, 1080));
        assert_eq!(buffer_size((1280, 720), 180), (1920, 1080));
        assert_eq!(buffer_size((1097, 617), 210), (1920, 1080));
    }

    #[test]
    fn physical_size_scales_logical_extent_and_clamps_non_positive_scale() {
        assert_eq!(physical_size((1920, 1080), 2), (3840, 2160));
        assert_eq!(physical_size((1920, 1080), 1), (1920, 1080));
        assert_eq!(physical_size((1920, 1080), 0), (1920, 1080));
        assert_eq!(physical_size((1920, 1080), -3), (1920, 1080));
    }

    #[test]
    fn query_niri_focused_output_skips_when_socket_unset_and_times_out_on_hung_process() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("invoked");
        let stub = dir.path().join("stub-niri");
        std::fs::write(
            &stub,
            format!("#!/bin/sh\ntouch '{}'\nsleep 5\n", marker.display()),
        )
        .unwrap();
        std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();

        // Empty or missing socket must not spawn at all.
        assert_eq!(
            query_niri_focused_output_name_with(
                stub.to_str().unwrap(),
                Some(""),
                Duration::from_millis(100),
            ),
            None
        );
        assert!(!marker.exists(), "empty NIRI_SOCKET must not spawn niri");

        // Hung process must be killed and return None within bounded timeout.
        let t0 = Instant::now();
        let got = query_niri_focused_output_name_with(
            stub.to_str().unwrap(),
            Some("/tmp/nonexistent-niri.sock"),
            Duration::from_millis(100),
        );
        let elapsed = t0.elapsed();
        assert_eq!(got, None);
        assert!(
            elapsed < Duration::from_millis(500),
            "hung niri query took {elapsed:?}"
        );

        // Valid JSON response when NIRI_SOCKET is set returns the output name.
        let ok_stub = dir.path().join("stub-niri-ok");
        std::fs::write(&ok_stub, "#!/bin/sh\necho '{\"name\":\"HDMI-A-1\"}'\n").unwrap();
        std::fs::set_permissions(&ok_stub, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(
            query_niri_focused_output_name_with(
                ok_stub.to_str().unwrap(),
                Some("/tmp/valid-niri.sock"),
                Duration::from_millis(250),
            ),
            Some("HDMI-A-1".to_string())
        );
    }

    #[test]
    fn modifier_keysym_does_not_arm_or_cancel_held_key_repeat() {
        assert!(is_modifier_keysym(0xffe1)); // Shift_L
        assert!(is_modifier_keysym(0xffe3)); // Control_L
        assert!(is_modifier_keysym(0xffe9)); // Alt_L
        assert!(is_modifier_keysym(0xffeb)); // Super_L
        assert!(is_modifier_keysym(0xfe03)); // ISO_Level3_Shift
        assert!(!is_modifier_keysym(0xff54)); // Down
        assert!(!is_modifier_keysym(b'a' as u32));

        let mut repeat = KeyRepeat::new();
        repeat.set_rate(25, 100);
        let t0 = Instant::now();
        let down = KeyPress {
            keysym: 0xff54,
            text: None,
        };
        let shift = KeyPress {
            keysym: 0xffe1,
            text: None,
        };

        // Disarmed when unfocused or no active surface.
        assert!(!arm_repeat_if_active(&mut repeat, false, true, 108, &down, KeyMods::default(), t0));
        assert!(!arm_repeat_if_active(&mut repeat, true, false, 108, &down, KeyMods::default(), t0));
        assert_eq!(repeat.next_deadline(), None);

        // Armed for Down when focused and active.
        assert!(arm_repeat_if_active(&mut repeat, true, true, 108, &down, KeyMods::default(), t0));
        let deadline = repeat.next_deadline().expect("Down armed");

        // Pressing Shift_L must neither arm Shift nor cancel Down's repeat.
        assert!(!arm_repeat_if_active(
            &mut repeat,
            true,
            true,
            42,
            &shift,
            KeyMods { shift: true, ctrl: false, alt: false, logo: false },
            t0 + Duration::from_millis(20),
        ));
        assert_eq!(repeat.next_deadline(), Some(deadline));
        repeat.key_up(42);
        assert_eq!(repeat.next_deadline(), Some(deadline));
    }

    #[test]
    fn scale_factor_changed_ignores_foreign_surface_and_updates_without_commit() {
        let mut scale = 1;
        let mut changed = false;
        let mut applied = Vec::new();

        // Foreign surface must be ignored completely.
        apply_scale_factor_update(&mut scale, &mut changed, false, 2, |s| applied.push(s));
        assert_eq!(scale, 1);
        assert!(!changed);
        assert!(applied.is_empty());

        // Same scale on active surface is a no-op.
        apply_scale_factor_update(&mut scale, &mut changed, true, 1, |s| applied.push(s));
        assert_eq!(scale, 1);
        assert!(!changed);
        assert!(applied.is_empty());

        // Scale change on active surface updates scale, sets flag, calls set_buffer_scale once.
        apply_scale_factor_update(&mut scale, &mut changed, true, 2, |s| applied.push(s));
        assert_eq!(scale, 2);
        assert!(changed);
        assert_eq!(applied, vec![2]);
    }

    #[test]
    fn capability_removal_clears_focus_mods_and_repeat() {
        let mut repeat = KeyRepeat::new();
        repeat.set_rate(25, 100);
        let t0 = Instant::now();
        let down = KeyPress {
            keysym: 0xff54,
            text: None,
        };
        let mut focused = true;
        let mut mods = KeyMods {
            shift: true,
            ctrl: true,
            alt: false,
            logo: false,
        };
        assert!(arm_repeat_if_active(&mut repeat, focused, true, 108, &down, mods, t0));
        assert!(repeat.next_deadline().is_some());

        clear_keyboard_input_state(&mut focused, &mut mods, &mut repeat);
        assert!(!focused);
        assert_eq!(mods, KeyMods::default());
        assert_eq!(repeat.next_deadline(), None);
        assert!(repeat.poll_due(t0 + Duration::from_secs(1)).is_empty());
    }

    #[test]
    fn pick_capture_format_replaces_unsupported_with_supported_and_keeps_first_supported() {
        assert_eq!(
            pick_capture_format(None, wl_shm::Format::Abgr2101010),
            Some(wl_shm::Format::Abgr2101010)
        );
        assert_eq!(
            pick_capture_format(Some(wl_shm::Format::Abgr2101010), wl_shm::Format::Xrgb8888),
            Some(wl_shm::Format::Xrgb8888)
        );
        assert_eq!(
            pick_capture_format(Some(wl_shm::Format::Xrgb8888), wl_shm::Format::Argb8888),
            Some(wl_shm::Format::Xrgb8888)
        );
        assert_eq!(
            pick_capture_format(Some(wl_shm::Format::Abgr2101010), wl_shm::Format::Rgb565),
            Some(wl_shm::Format::Abgr2101010)
        );
    }
}
