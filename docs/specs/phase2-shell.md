# Phase 2 Specification: Three-Layer `p3r-shell`, Multi-Monitor, Power Governor, & `PC0005`

- **Status:** Accepted
- **Vocabulary:** [GLOSSARY.md](../../GLOSSARY.md)
- **Related ADRs:** [ADR-0002](../adr/0002-intel-igpu-isolation-and-ktx2-bc7-asset-budget.md), [ADR-0003](../adr/0003-wgsl-adr0008-parity-and-freeze-capture.md), [ADR-0004](../adr/0004-single-source-theme-engine-and-live-hot-switch.md), [ADR-0005](../adr/0005-zero-bloat-package-budget-and-phase1-spike-gate.md), [ADR-0006](../adr/0006-hardware-portability-and-low-spec-tiers.md)

## 1. Scope & Guardrails

Phase 2 upgrades the proven `p3r-shell` `Layer::Overlay` spike (`2e3c332`) into a full three-layer Wayland desktop shell powered by Intel Iris Xe (`0x8086`), preserving every quantitative Phase 1 Spike threshold measured by `--spike-bench` (`cold_start_ms < 40.0 ms`, hidden overlay callbacks `== 0`, `RSS < 80 MB`, `VRAM < 64 MB`, p95 frame time `< 16.67 ms`, capture `< 16 ms`, `nvidia_nodes_opened == 0`, clean swapchain recovery `<= 4.0 MB` delta).

## 2. Three-Layer Wayland Surface Topology

1. **`Layer::Background` (`Background Surface`):**
   - Runs animated classroom monochrome backdrop + `WaterLight` caustics + character 3D loop ONLY on the configured `Primary Output` (`[outputs].primary_preference = ["HDMI-A-1", "eDP-1"]`, falling back to the first active Wayland output).
   - Secondary outputs render a lightweight solid `secondary_solid` surface (`0` 3D passes).
   - Configured with Niri `place-within-backdrop true` via window/layer rule so Niri Overview reveals the animated backdrop seamlessly.
2. **`Layer::Top` (`HUD Surface`):**
   - Non-focusable (`KeyboardInteractivity::None`) corner widget rendered with `cosmic-text` (`FOT-SkipPro-E`/`Amrys-Medium`/`DFHSGothic` + `Be Vietnam Pro` + `Noto Sans CJK JP`).
   - Displays date, weekday, clock, moon phase calculation, active Niri workspace index, and current MPRIS media metadata via `zbus` (zero `playerctl` binary dependency).
   - Event-driven updates only (wakes cleanly once per minute, on `niri-ipc` workspace change, or on `zbus` MPRIS `PropertiesChanged` signal — `0 FPS` idle).
3. **`Layer::Overlay` (`Overlay Surface`):**
   - Toggled via `Super` (`SIGUSR1` / `$XDG_RUNTIME_DIR/p3r-shell.sock`), always opening on the currently `Focused Output` queried via `niri-ipc`.
   - When hidden: buffer detached, `KeyboardInteractivity::None`, zero `wl_surface::frame` scheduling (`0%` GPU).
   - When opened: performs **One-Shot Freeze Capture** (`zwlr_screencopy_manager_v1` `wl_shm` + `block-out-from "screen-capture"`), seizes `KeyboardInteractivity::Exclusive`, plays an interruptible `150–250 ms` reveal animation, and exposes 5 tabs:
     - **`SKILL` (App Launcher):** reads `/usr/share/applications` + `~/.local/share/applications` `.desktop` entries, supports live incremental filtering with `zwp_text_input_v3` (`fcitx5` EN/VI/JP preedit + commit), launches via `niri-ipc` `Action::Spawn`.
     - **`EQUIP` (Quick Settings):** audio volume/mute via `wpctl`, brightness via `brightnessctl`, Wi-Fi/Bluetooth status via `nmcli`/`bluetoothctl`.
     - **`ITEM` (Media & Clipboard):** MPRIS playback control via `zbus` (`org.mpris.MediaPlayer2.Player`) and `cliphist list` selection copied back via `wl-copy`.
     - **`STATUS` (System & Workspaces):** CPU/RAM/Battery telemetry from `/proc` & `/sys`, plus Niri workspace switcher (`niri-ipc` `Action::FocusWorkspace`).
     - **`SYSTEM` (Power, Config, Theme):** Niri session exit/lock/power actions and character theme toggle (`Makoto Blue` `PC0051` ↔ `Kirijo Crimson` `PC0005` hot-reload hook).

## 3. Multi-Monitor Policy & Power Governor

- **`niri-ipc` State Module (`crates/p3r-shell/src/niri.rs`):**
  - Connects to `$NIRI_SOCKET` (`Request::Outputs`, `Request::FocusedOutput`, `Request::Workspaces`, `Request::Windows`).
  - Evaluates `select_primary_output` from `[outputs].primary_preference` and `is_output_fullscreen_occluded` when an active window on an output matches or exceeds that output's logical size.
- **`PowerGovernor` (`crates/p3r-shell/src/power.rs`):**
  - Reads `/sys/class/power_supply/` (`ACAD`/`AC*` `online` + `BAT*` `capacity`) and `[power]` settings from `themes/p3r-theme.toml`:
    - `AC` active: `60 FPS` (`background_pacing = Fps(ac_fps)`).
    - `Battery` active (`battery_static_background == false`): `30 FPS` (`Fps(battery_fps)`).
    - `Battery` static (`battery_static_background == true`) OR `fullscreen_occluded` OR `idle_secs >= idle_pause_seconds` OR `dpms_off`: `0 FPS` (`FramePacing::Paused`, stopping `wl_surface::frame` requests on `Background Surface`).
    - `Overlay Surface` while hidden: unconditionally `FramePacing::Paused` (`0 FPS`).
- **Hardware Portability & Quality Tiers (`[hardware]`):**
  - `gpu_policy = "auto" | "strict-igpu" | "prefer-discrete"` (`P3R_GPU_POLICY`): prefers integrated GPU on hybrid hosts (Intel `0x8086` / AMD `0x1002`), and cleanly uses `DiscreteGpu` when a desktop only has a single NVIDIA or AMD card. `scripts/detect-gpu-env.sh` sets non-waking `VK_DRIVER_FILES` (`intel_hasvk_icd.json` for Gen8–Gen11 UHD 620, `intel_icd.json` for Gen12+, `radeon_icd.x86_64.json` for AMD, `nvidia_icd.json` only on single-NVIDIA desktops).
  - `quality_tier = "auto" | "full" | "balanced" | "lite"` (`P3R_QUALITY_TIER`): `lite` locks `Layer::Background` to static `0 FPS`, caps `Layer::Overlay` at `30 FPS`, and omits `camp_wave` backdrop ripple passes for low-TDP ultrabooks like ThinkPad X280.

## 4. `zwp_text_input_v3` (`fcitx5`), PipeWire SFX, & `PC0005` `F_camp` Conversion

- **IME (`zwp_text_input_v3`):** Active exclusively when `Layer::Overlay` holds keyboard focus on the `SKILL` search input; forwards `preedit_string` cursor range, `commit_string`, and surrounding cursor rect updates to `cosmic-text` input buffers so EN/VI (`Bamboo`/`Unikey`) and JP (`Mozc`) work seamlessly.
- **Audio SFX:** Triggered via non-blocking `pw-play` spawned from `$P3R_EXTRACT_DIR/audio/cues/` (`0003_camp_open.wav`, `0004_camp_close.wav`, `0000_Sys_Cursor.wav`, `0001_ok_1.wav`, `0002_cancel.wav`, `0005_page.wav`) when opening/closing/navigating tabs.
- **`F_camp(PC0005)` Kirijo Crimson:** `p3r-baker` supports baking `--character PC0005` (`SK_PC0005_BaseSkelton`, `C002`, `F000`, `H000`, plus `KTX2/BC7` textures into `$P3R_BAKED_DIR`) and `p3r-shell` extends `chara_camp.wgsl` with `F_camp` procedural shadow/rim partitioning (`f_camp_mode = true`) + theme switching without restarting the daemon.
