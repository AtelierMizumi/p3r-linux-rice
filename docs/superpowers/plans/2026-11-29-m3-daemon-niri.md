# M3 Daemon on niri Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use subagent-driven-development (recommended) or executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A resident, event-driven `p3r-daemon` that shows the M2 Root scene as a layer-shell Overlay surface inside niri, on the Intel iGPU only, over a snapshot of the desktop, with no frames submitted while idle, previewed in a nested niri window.

**Architecture:** `p3r-render` gains a swapchain `PresentTarget` (same draw code as the offscreen target). `p3r-daemon` (new crate) holds thin glue: a layer-shell `Surface` (smithay-client-toolkit), a screencopy snapshot, a unix-socket command channel, and a pure `FramePolicy` that decides when a frame may be requested. Menu logic stays in `p3r-ui`.

**Tech Stack:** Rust, ash (`VK_KHR_wayland_surface`, `VK_KHR_swapchain`), smithay-client-toolkit 0.21, wayland-client 0.31, wayland-protocols-wlr 0.3 (`zwlr_layer_shell_v1`, `zwlr_screencopy_manager_v1`), calloop 0.14. All are already in the cargo registry.

**Spec:** `docs/superpowers/specs/2026-11-28-p3r-desktop-design.md` (sections 4.3, 4.4, 8, 10; M3 in section 7). Earlier work: `docs/reports/m2-root.md`, `data/unknown.json`.

## Findings that shape this plan

- Probed on this machine: niri 26.04 advertises `zwlr_layer_shell_v1` v5, `zwlr_screencopy_manager_v1` v3, `wp_viewporter`, `zwp_linux_dmabuf_v1`, `wl_seat` v9. Vulkan lists `VK_KHR_wayland_surface` on **both** GPUs (Intel Iris Xe 0x8086:0x46a6, NVIDIA RTX 3050 0x10de:0x25a2), so device choice must stay in `Policy`, not in the loader.
- `Renderer::new` creates its instance with no extensions and `draw_ui` renders into an `OffscreenTarget`. Presenting needs instance extensions `VK_KHR_surface` + `VK_KHR_wayland_surface`, device extension `VK_KHR_swapchain`, and a queue family that supports presentation on the Intel device.
- Layer-shell reports the surface size through `configure`; the size is never known before the first configure.
- **Not recoverable, so not drawn in M3** (recorded in `data/unknown.json`, Task 1): Makoto's 3D figure (Camp composition and camera unknown, M1d), the game's monochrome backdrop pass (no recovered shader chain for it; `camp.compose_pass`), and the mapping of the 1920x1080 UI canvas onto an output of another size (`daemon.output_fit`). M3 shows the raw snapshot and the Root UI items only, and says so on the report.
- Key bindings in M3 (Up, Down, Escape) are a temporary smoke-test set, not the game's: `DefaultInput.ini` bindings are M6. They are recorded as `input.m3_temporary_keys`.

## Global Constraints

- Nothing is built by eye. Values come from game assets or labelled footage measurements under `data/measured/`; anything else goes to `data/unknown.json` and is asked about.
- Intel iGPU only; never fall back silently to the RTX 3050 (spec 4.4). The agent never runs `sudo`; installing the SDDM session stays an owner-run script (M6).
- Never alter KDE Plasma or niri — Mizu defaults. The preview runs a nested niri with its own config under `$XDG_RUNTIME_DIR`, touching nothing under `~/.config`.
- Test-first (each new test seen failing for the stated reason). GPU tests skip unless `P3R_REQUIRE_GPU=1`; Wayland tests skip unless `P3R_REQUIRE_WAYLAND=1`, then fail. No commits (the owner has not authorised any).
- Error handling per spec 10: missing compositor protocol, no Intel device, or a corrupt pack is a named error and a non-zero exit, never a stand-in.

## Review Focus

- A compositor without layer-shell or screencopy must give an error naming the missing global, not a crash or a black overlay (Task 4).
- `configure` with a size of 0 in either axis, and a later resize, must never create a zero-extent swapchain; the swapchain is rebuilt and the frame redrawn (Tasks 2, 4).
- The compositor closing the surface (output unplugged) must hide the overlay and keep the daemon alive and idle (Task 4).
- A second `p3r-daemon` started while one runs must forward its command and exit; a stale socket file from a crashed daemon must be replaced, not trusted (Task 3).
- With only the NVIDIA ICD visible, startup must refuse with a message, and the NVIDIA device must stay in runtime suspend during a full run (Task 6).

---

### Task 1: Unknowns and crate scaffold

**Files:**
- Modify: `data/unknown.json`, `Cargo.toml`
- Create: `crates/p3r-daemon/Cargo.toml`, `crates/p3r-daemon/src/lib.rs`, `crates/p3r-daemon/src/main.rs`

**Interfaces:**
- Produces: workspace member `p3r-daemon` (lib + bin); unknown entries `daemon.output_fit`, `daemon.backdrop_monochrome`, `daemon.makoto_absent`, `input.m3_temporary_keys`, each with `question`, `blocks`, `recommendation`.

- [ ] **Step 1: Write the failing test** `crates/p3r-daemon/tests/unknowns.rs`: `m3_unknowns_are_recorded` loads `data/unknown.json` and asserts the four ids exist, each with non-empty `question`. Run `cargo test -p p3r-daemon`. Expected: FAIL, package not found.
- [ ] **Step 2: Add the crate** to workspace `members`, with deps `p3r-render`, `p3r-ui`, `p3r-data`, `serde_json`, `thiserror`; add the four unknown entries (text per Findings).
- [ ] **Step 3: Run it.** Expected: PASS.

### Task 2: Presentation target in `p3r-render`

**Files:**
- Modify: `crates/p3r-render/src/target.rs`, `device.rs`, `lib.rs`, `Cargo.toml`
- Create: `crates/p3r-render/src/present.rs`, `crates/p3r-render/tests/present.rs`

**Interfaces:**
- Consumes: `Renderer`, `draw_ui(&Renderer, &UiTarget, &[UiItem], ...)` as in M2 (read its exact target parameter before editing; the goal is that `draw_ui` takes either target through one small trait `ColorTarget { view, extent }`).
- Produces: `Renderer::new_for_present(policy: Policy, wl_display: *mut c_void) -> Result<Renderer, RenderError>` (adds the three extensions, checks the chosen queue family supports presentation on this display via `get_physical_device_wayland_presentation_support`); `PresentTarget::new(&Renderer, wl_display, wl_surface: *mut c_void, width: u32, height: u32) -> Result<PresentTarget, RenderError>`; `PresentTarget::resize(&mut self, width, height) -> Result<(), RenderError>`; `PresentTarget::acquire(&mut self) -> Result<Frame, PresentError>` where `PresentError::OutOfDate` means rebuild and retry; `Frame::present(self) -> Result<(), PresentError>`; pure `choose_extent(requested: (u32,u32), caps_min, caps_max, current) -> Result<(u32,u32), RenderError>` and `choose_format(&[vk::SurfaceFormatKHR]) -> Result<vk::SurfaceFormatKHR, RenderError>`.

- [ ] **Step 1: Write failing pure tests** in `present.rs`: `choose_extent` rejects 0 in either axis, clamps to caps, and uses `current` when the compositor fixes it; `choose_format` picks the 8-bit UNORM format and returns an error naming the formats offered when none matches. Run. Expected: FAIL, functions not defined.
- [ ] **Step 2: Implement** the two pure functions and the error type `PresentError { OutOfDate, Lost, Other(String) }`. Run. Expected: PASS.
- [ ] **Step 3: Write the failing integration test** `present_draws_one_frame` (skips unless `P3R_REQUIRE_WAYLAND=1` and `P3R_REQUIRE_GPU=1`): connect to `WAYLAND_DISPLAY`, make a plain `xdg_toplevel` (smithay-client-toolkit dev-dependency), build `PresentTarget`, acquire, draw a clear colour, present, assert no error and that the device in use is Intel (`device_info().vendor_id == 0x8086`). Expected: FAIL, `new_for_present` not defined.
- [ ] **Step 4: Implement** `Renderer::new_for_present`, `PresentTarget` (swapchain, per-image views, one acquire and one render-finished semaphore, fence), and the `ColorTarget` trait so `draw_ui` and the offscreen target share one path. Run the full render suite: `P3R_REQUIRE_GPU=1 cargo test --release -p p3r-render`. Expected: all previous tests still pass, the new one passes inside a nested niri (Task 7 gives the command) or is skipped with the stated reason elsewhere.

### Task 3: Command channel and single instance

**Files:**
- Create: `crates/p3r-daemon/src/ipc.rs`, `crates/p3r-daemon/tests/ipc.rs`

**Interfaces:**
- Produces: `enum Command { Show, Hide, Toggle, Quit }`; `fn socket_path() -> PathBuf` (`$XDG_RUNTIME_DIR/p3r-daemon.sock`, error if the variable is unset); `Listener::bind(path) -> Result<Listener, IpcError>` where a path with no live listener behind it is replaced; `Listener::accept_command(&self) -> Result<Option<Command>, IpcError>` (non-blocking, pollable by calloop); `send(path, Command) -> Result<(), IpcError>` with `IpcError::NoDaemon` when nothing answers.

- [ ] **Step 1: Write failing tests** (tempdir paths): `toggle_round_trips`; `stale_socket_is_replaced` (create a socket file with no listener, `bind` succeeds); `second_bind_while_live_fails_with_already_running`; `unknown_command_text_is_rejected_without_panic`; `send_without_daemon_reports_no_daemon`. Expected: FAIL, module missing.
- [ ] **Step 2: Implement** with `std::os::unix::net`, one line of text per command (`show`, `hide`, `toggle`, `quit`), socket mode 0600. Expected: PASS.

### Task 4: Layer-shell surface, snapshot and input

**Files:**
- Create: `crates/p3r-daemon/src/surface.rs`, `snapshot.rs`, `input.rs`, `crates/p3r-daemon/tests/wayland.rs`
- Modify: `crates/p3r-daemon/Cargo.toml` (features `wayland-backend/client_system`)

**Interfaces:**
- Consumes: `PresentTarget` (Task 2), `Command` (Task 3).
- Produces: `trait Surface { fn show(&mut self) -> Result<(), SurfaceError>; fn hide(&mut self); fn request_frame(&mut self); fn size(&self) -> Option<(u32,u32)>; }` with `LayerSurface` implementing it (layer `Overlay`, anchored to all edges, size 0x0 so the compositor chooses, `KeyboardInteractivity::Exclusive`, namespace `p3r-desktop`); `Snapshot::capture(&Connection) -> Result<SnapshotImage, SnapshotError>` (wlr-screencopy of the output the surface will cover, `wl_shm` buffer, returns RGBA8 with the reported stride and Y-invert flag handled); `enum Intent { Up, Down, Cancel }` and pure `map_key(keysym: u32) -> Option<Intent>`; `SurfaceError::MissingGlobal(&'static str)` naming `zwlr_layer_shell_v1` or `zwlr_screencopy_manager_v1`.

- [ ] **Step 1: Write failing pure tests**: `map_key` maps Up, Down, Escape and nothing else; a `Surface` fake records that `closed` leads to `hide` and a later `show` works again.
- [ ] **Step 2: Write failing Wayland tests** (skip unless `P3R_REQUIRE_WAYLAND=1`): `snapshot_is_output_sized` (capture size equals the output mode, not all pixels equal); `layer_surface_gets_configure` (show, dispatch until `configure`, size non-zero); `missing_global_is_named` (bind against a registry that lacks the global, using a fake `GlobalList` filter, expects `MissingGlobal("zwlr_layer_shell_v1")`).
- [ ] **Step 3: Implement** `LayerSurface` and `Snapshot` with smithay-client-toolkit; capture happens **before** the surface maps so the overlay is not in its own snapshot. On `closed`, drop the surface, keep the connection, report `Hidden`. Run the tests inside the nested niri. Expected: PASS.

### Task 5: Frame policy and the event loop

**Files:**
- Create: `crates/p3r-daemon/src/policy.rs`, `app.rs`, `tests/policy.rs`
- Modify: `crates/p3r-daemon/src/main.rs`

**Interfaces:**
- Consumes: `Surface`, `Listener`, `Intent`, `root_scene` / `RootEntry` from `p3r-ui`, `draw_ui`.
- Produces: pure `FramePolicy { visible: bool, animating_until: Option<Instant>, dirty: bool }` with `fn wants_frame(&self, now: Instant) -> bool` (true only while visible and (dirty or animating)) and `fn after_present(&mut self)`; `App::run(self) -> Result<(), AppError>` on a calloop loop (wayland source, ipc fd, no timer unless `animating_until` is set); CLI `p3r-daemon [run|show|hide|toggle|quit]` (`run` starts the resident process, the others call `send`).

- [ ] **Step 1: Write failing tests**: `hidden_never_wants_frame`; `visible_clean_idle_wants_no_frame` (after one present nothing is requested, even after 10 s of fake time); `selection_change_marks_dirty_once`; `animating_wants_frames_until_deadline_then_stops`. Expected: FAIL, type missing.
- [ ] **Step 2: Implement** `FramePolicy` and the loop. Rendering path: `root_scene(...)` → `draw_ui` on the `PresentTarget` with the snapshot as the first item (unprocessed, per Findings) → present. Counter `frames_presented` exposed for Task 6. Expected: PASS, then `cargo build --release -p p3r-daemon`.

### Task 6: Intel-only and idle measurements

**Files:**
- Create: `scripts/measure-daemon.sh`, `crates/p3r-daemon/tests/gpu_policy.rs`, `docs/reports/m3-daemon.md`
- Modify: `data/measured/` is not touched (these are test measurements, not game values).

**Interfaces:**
- Produces: `p3r-daemon run --stats-file PATH` writes `frames_presented` and `device` once per second.

- [ ] **Step 1: Write failing tests** (GPU, skip without `P3R_REQUIRE_GPU=1`): `only_nvidia_icd_is_refused` (set `VK_DRIVER_FILES` to the NVIDIA ICD json found by `vulkaninfo`, expect the "no suitable Intel device" error and exit code 1); `intel_is_selected_by_pci_id` (device vendor 0x8086, id read from `describe`, equals the id `vulkaninfo` prints).
- [ ] **Step 2: Implement** the stats file and `scripts/measure-daemon.sh` (bash): starts the nested niri (Task 7), shows the overlay, waits 5 s, then for 30 s samples (a) `frames_presented` delta, (b) the daemon's `utime+stime` from `/proc/PID/stat`, (c) the NVIDIA device's `power/runtime_status` in sysfs, (d) the daemon's DRM engine time from `/proc/PID/fdinfo` when the driver exposes it. Writes `out/m3-idle.json`.
- [ ] **Step 3: Run it.** Expected: frames delta 0, CPU under 1 % of one core, NVIDIA `suspended` at start and end. Numbers go to `docs/reports/m3-daemon.md` as measured on this machine, with the sampling method; a miss is reported as a miss.

### Task 7: Nested preview and visual proof

**Files:**
- Create: `scripts/preview-nested.sh`, `scripts/p3r-nested-niri.kdl`
- Modify: `docs/reports/m3-daemon.md`

**Interfaces:**
- Produces: `scripts/preview-nested.sh [--shot out/m3-root.png]` runs `niri -c scripts/p3r-nested-niri.kdl` as a window under the current compositor with `XDG_RUNTIME_DIR`-scoped socket, starts a coloured test window behind (any app already installed, e.g. a terminal) so the snapshot has content, starts the daemon, sends `show`, optionally captures the nested output with `p3r-daemon capture PATH` (uses `Snapshot`) after the overlay is shown, then `quit`s everything.

- [ ] **Step 1: Write the script** (bash, `#!/usr/bin/env bash`, `set -euo pipefail`, cleans its processes on exit); the KDL has no keybinds that touch the host and no `spawn-at-startup` beyond the test window.
- [ ] **Step 2: Run it**, view `out/m3-root.png`, and write in the report what is on screen (snapshot behind, Root labels, wedge on SKILL), what is absent (Makoto, monochrome pass) and why, with the numbers from Task 6.
- [ ] **Step 3: Run the whole suite:** `P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 cargo test --release --workspace` plus the three Python checks. Expected: 279 previous tests still pass, the new ones pass or are skipped with a stated reason (Wayland tests are run once inside the nested niri with `P3R_REQUIRE_WAYLAND=1`).

## Out of scope for M3

SKILL launcher content (M4), SYSTEM/Config (M5), the `p3r-niri` SDDM session script, crash restart with back-off, text-menu fallback, PipeWire cues and `DefaultInput.ini` bindings (M6).
