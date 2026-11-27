# 0003 — WGSL ADR-0008 Shader Parity, 3-Layer Shell, and Freeze Capture

- **Status:** accepted

## Context

`p3r-reload-menu` proved in ADR-0008 that authentic Persona 3 Reload Camp visuals require flat graphic `CaRtOp` (`ScreenAlignedUVs` projection of `RT_UI_Camp_Temp1`, zero Fresnel rim, zero directional `N·L`), unlit `CaFiOp`, hard-stepped `CaBaOp`, `BackSide` `OlOpCamp` outlines (`uOutlineSign = +1`), three-tier `Item Silhouette`, and `F_camp(PC000x)` material partitioning. On Wayland, `wayland-info` confirms Niri `26.04` exposes `zwlr_layer_shell_v1` (v5), `zwp_text_input_manager_v3` (v1), `zwlr_screencopy_manager_v1` (v3), and `zwp_linux_dmabuf_v1` (v5), while `ext-image-copy-capture-v1` is not advertised yet.

## Decision

1. **WGSL ADR-0008 parity:** Port `CaRtOp`, `CaFiOp`, `CaBaOp`, `CaEyOp`, `OlOpCamp` (`BackSide`, `uOutlineSign = +1`), `camp_monochrome`, `camp_wave`, and `WaterLight` to WGSL in `crates/p3r-shell/shaders/`, supporting `F_camp(PC000x)` conversion for `PC0005` Kirijo Mitsuru.
2. **Three-layer Wayland architecture & multi-monitor policy:**
   - `Layer::Background`: 3D scene + `WaterLight` caustics run only on `Primary Output` (`HDMI-A-1` preferred, auto-fallback to `eDP-1`, configurable in `themes/p3r-theme.toml`, `place-within-backdrop true` for Niri Overview); secondary outputs use a flat solid P3R surface.
   - `Layer::Top`: non-interactive corner HUD (date, weekday, clock, moon phase, MPRIS, workspace).
   - `Layer::Overlay`: toggled via `Super`, opens on `Focused Output` (`niri-ipc`) with `KeyboardInteractivity::Exclusive`, interruptible `150–250 ms` transitions, PipeWire SFX, and `0%` GPU when hidden.
3. **One-Shot Freeze Capture:** Capture a single frame via `zwlr_screencopy_manager_v1` v3 into `wl_shm` (safe Rust, uploaded once per overlay open, guarded by `block-out-from "screen-capture"` on the overlay namespace) with static theme fallback if capture fails; retain DMA-BUF zero-copy (`unsafe wgpu_hal`) as an explicit upgrade path only if measured capture exceeds `8 ms`.
4. **Power Governor & Suspend Recovery:** `AC 60 FPS` -> `Battery 30 FPS or static` -> `Fullscreen / Idle > 60s / DPMS-off = 0 FPS` (stop scheduling `wl_surface::frame`), and recreate swapchain cleanly on `wgpu::SurfaceError::Lost | Outdated`.

## Considered Options

1. **Immediate `unsafe wgpu_hal::vulkan` DMA-BUF import for screencopy** — deferred because `wl_shm` 1920x1080 single-shot upload is safe Rust, takes ~2–5 ms on Iris Xe, and only triggers once per `Super` press.
2. **Continuous live PipeWire screencast behind the overlay** — rejected because it burns compositor/GPU bandwidth for a backdrop that only needs a crisp one-shot freeze.

## Consequences

- Phase 1 Spike stays 100% safe Rust on `wgpu` + `smithay-client-toolkit` while preserving an explicit `< 8 ms` benchmark trigger for DMA-BUF optimization.
