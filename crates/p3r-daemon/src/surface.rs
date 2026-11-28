//! The compositor-facing side: layer-shell Overlay surface, keyboard, screencopy snapshot.
//! Everything Wayland-specific lives here so another compositor needs only another `Surface`.
use crate::input::KeyPress;
use crate::snapshot::{convert, to_logical, SnapshotError, SnapshotImage};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_dispatch2, delegate_registry,
    dispatch2::Dispatch2,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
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
use std::time::Duration;
use wayland_client::{
    globals::{registry_queue_init, GlobalList},
    protocol::{wl_buffer, wl_keyboard, wl_output, wl_seat, wl_shm, wl_shm_pool, wl_surface},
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

/// What the app needs from a compositor surface.
pub trait Surface {
    /// Maps the overlay and returns its size once the compositor has configured it.
    fn show(&mut self) -> Result<(u32, u32), SurfaceError>;
    fn hide(&mut self);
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
    shm: Shm,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    keys: Vec<KeyPress>,
    /// The overlay has the keyboard (the compositor sent `enter`): keys sent earlier were not delivered to it.
    focused: bool,
    configured: Option<(u32, u32)>,
    resized: bool,
    closed: bool,
    capture: Capture,
}

struct ManagerData;
impl Dispatch2<ZwlrScreencopyManagerV1, State> for ManagerData {
    fn event(&self, _: &mut State, _: &ZwlrScreencopyManagerV1, _: <ZwlrScreencopyManagerV1 as Proxy>::Event, _: &Connection, _: &QueueHandle<State>) {}
}

struct FrameData;
impl Dispatch2<ZwlrScreencopyFrameV1, State> for FrameData {
    fn event(&self, st: &mut State, frame: &ZwlrScreencopyFrameV1, ev: zwlr_screencopy_frame_v1::Event, _: &Connection, qh: &QueueHandle<State>) {
        use zwlr_screencopy_frame_v1::Event;
        match ev {
            Event::Buffer { format, width, height, stride } => {
                
                if st.capture.format.is_none() {
                    if let WEnum::Value(f) = format {
                        st.capture.format = Some(f);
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

impl CompositorHandler for State {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: i32) {}
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for State {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl LayerShellHandler for State {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.closed = true;
        self.configured = None;
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface, c: LayerSurfaceConfigure, _: u32) {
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
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, cap: Capability) {
        if cap == Capability::Keyboard && self.keyboard.is_none() {
            self.keyboard = self.seat_state.get_keyboard(qh, &seat, None).ok();
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, cap: Capability) {
        if cap == Capability::Keyboard {
            if let Some(k) = self.keyboard.take() {
                k.release();
            }
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl KeyboardHandler for State {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32, _: &[u32], _: &[Keysym]) {
        self.focused = true;
    }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32) {
        self.focused = false;
    }
    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, e: KeyEvent) {
        self.keys.push(KeyPress { keysym: e.keysym.raw(), text: e.utf8 });
    }
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, e: KeyEvent) {
        self.keys.push(KeyPress { keysym: e.keysym.raw(), text: e.utf8 });
    }
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: KeyEvent) {}
    fn update_modifiers(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: Modifiers, _: RawModifiers, _: u32) {}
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
    layer: Option<LayerSurface>,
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
        let mut state = State {
            registry_state: RegistryState::new(&globals),
            seat_state: SeatState::new(&globals, &qh),
            output_state: OutputState::new(&globals, &qh),
            shm,
            keyboard: None,
            keys: vec![],
            focused: false,
            configured: None,
            resized: false,
            closed: false,
            capture: Capture::default(),
        };
        queue.roundtrip(&mut state).map_err(|e| SurfaceError::Protocol(e.to_string()))?;
        queue.roundtrip(&mut state).map_err(|e| SurfaceError::Protocol(e.to_string()))?;
        if state.output_state.outputs().next().is_none() {
            return Err(SurfaceError::NoOutput);
        }
        Ok(Wl { conn, queue, state, layer_shell, compositor, screencopy, layer: None })
    }

    /// Logical size of the output the overlay covers, when the compositor has said it.
    pub fn output_size(&self) -> Option<(i32, i32)> {
        let o = self.live_output().ok()?;
        self.state.output_state.info(&o).and_then(|i| i.logical_size)
    }

    /// An output the compositor still advertises (the first listed). Chosen at every use: a removed output's
    /// object is dead and a request naming it would never be answered.
    fn live_output(&self) -> Result<wl_output::WlOutput, SurfaceError> {
        self.state.output_state.outputs().find(|o| o.is_alive()).ok_or(SurfaceError::NoOutput)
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
        let output = self.live_output()?;
        let qh = self.queue.handle();
        let frame = self.screencopy.capture_output(0, &output, &qh, FrameData);
        let waited = self.pump_until("the screencopy frame", |s| s.capture.ready || s.capture.failed.is_some());
        frame.destroy();
        waited?;
        if let Some(msg) = self.state.capture.failed.take() {
            return Err(SnapshotError::Failed(msg).into());
        }
        let c = &mut self.state.capture;
        let (w, h, stride) = c.size;
        let format = c.format.expect("set before ready");
        let y_invert = c.y_invert;
        let buf = c.buffer.as_ref().expect("copied before ready");
        let physical = convert(format, w, h, stride, y_invert, &buf.map)?;
        let transform = self.state.output_state.info(&output).map(|i| i.transform).ok_or(SurfaceError::NoOutput)?;
        Ok(to_logical(&physical, transform)?)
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

    /// True once after the compositor changed the overlay's size.
    pub fn take_resized(&mut self) -> bool {
        std::mem::take(&mut self.state.resized)
    }

    /// True once after the compositor closed the overlay (for example the output went away).
    pub fn take_closed(&mut self) -> bool {
        // The layer stays until the caller has released everything drawn on it (`hide`).
        std::mem::take(&mut self.state.closed)
    }

    pub fn has_keyboard_focus(&self) -> bool {
        self.state.focused
    }

    pub fn take_keys(&mut self) -> Vec<KeyPress> {
        std::mem::take(&mut self.state.keys)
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
        if self.layer.is_some() && self.state.configured.is_some() {
            return Ok(self.state.configured.expect("checked"));
        }
        let qh = self.queue.handle();
        self.state.closed = false;
        self.state.configured = None;
        let output = self.live_output()?;
        let surface = self.compositor.create_surface(&qh);
        let layer = self.layer_shell.create_layer_surface(&qh, surface, Layer::Overlay, Some("p3r-desktop"), Some(&output));
        layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        layer.set_size(0, 0);
        layer.commit();
        self.layer = Some(layer);
        let waited = self.pump_until("the layer surface configure", |s| s.configured.is_some() || s.closed);
        if let Err(e) = waited {
            self.layer = None;
            return Err(e);
        }
        if self.state.closed {
            self.state.closed = false;
            self.layer = None;
            return Err(SurfaceError::Closed);
        }
        Ok(self.state.configured.expect("pump exits when configured"))
    }

    fn hide(&mut self) {
        self.layer = None;
        self.state.configured = None;
        let _ = self.queue.flush();
    }

    fn is_visible(&self) -> bool {
        self.layer.is_some()
    }
}
