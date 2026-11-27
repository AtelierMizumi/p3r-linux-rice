# 0005 — Zero-Bloat Package Budget and Phase 1 Spike Gate

- **Status:** accepted

## Context

Desktop ricing projects easily accumulate redundant daemons, overlapping utilities, and premature feature scope before core 3D Wayland rendering on hybrid iGPU/dGPU hardware is proven.

## Decision

1. **Strict v1 OS package budget (3 new packages only):** install only `rustup` (`stable` + `rust-analyzer` + `wgsl-analyzer` when available), `mako`, and `yazi`. Reuse 100% of installed host packages (`niri 26.04`, `vulkan-intel`, `shaderc`, `ghostty`, `fish`, `btop`, `fastfetch`, `nautilus`, `nvim`, `code`, `antigravity`, `zen-browser`, `pipewire`/`wireplumber`, `wl-clipboard`, `cliphist`, `wlsunset`, `fcitx5`, `polkit-kde-agent`, `xdg-desktop-portal-gnome/gtk`, `xwayland-satellite`).
2. **Scope boundary:** `ext-session-lock-v1` lockscreen and native Rust notification rendering are deferred to v2 (`mako` handles notifications in v1).
3. **Mandatory Phase 1 Spike exit gate (`scripts/perf-gate.sh`):** Phase 2 implementation cannot begin until a nested-Niri prototype of `p3r-shell` passes all 5 quantitative gates:
   - Cold-start to first frame `< 40 ms` from `~/.cache/p3r-rice/baked/`.
   - Hidden `Layer::Overlay` emits `0` frame callbacks/s, `RSS < 80 MB`, `VRAM < 64 MB`.
   - Active `Layer::Overlay` (`SK_PC0051` + WGSL ADR-0008 + `CampTopLoop` + 1-Shot Freeze Capture) sustains p95 frame time `< 16.67 ms` with capture `< 16 ms`.
   - `/proc/$PID/fd` and `/proc/$PID/maps` confirm only Intel `0x8086` GPU usage with `0` NVIDIA nodes opened.
   - Surface resize / `SurfaceError::Lost | Outdated` recovery completes without crash or `> 4 MB` RSS leak.

## Considered Options

1. **Build the full launcher, IME, D-Bus, and theme compiler before benchmarking `wgpu` on Niri** — rejected because compositor capture latency or Vulkan iGPU bugs would invalidate upper layers.

## Consequences

- Risk is front-loaded into Phase 1 with objective machine-checked thresholds via `scripts/nested-dev.sh` and `scripts/perf-gate.sh`.
