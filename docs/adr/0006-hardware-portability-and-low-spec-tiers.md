# 0006 — Cross-GPU Hardware Portability and Low-Spec Quality Tiers

- **Status:** accepted
- **Extends:** [ADR-0002](0002-intel-igpu-isolation-and-ktx2-bc7-asset-budget.md)

## Context

While the reference development machine pairs an Intel Iris Xe iGPU (`0x8086:46a6`) with an NVIDIA RTX 3050 dGPU (`0x10de:25a2`), `p3r-linux-rice` dotfiles must also run cleanly on constrained ultrabooks (such as a ThinkPad X280 with Intel UHD Graphics 620, 8 GiB RAM, and 4C/8T thermal envelope) as well as AMD APU laptops, hybrid AMD/NVIDIA laptops, and single-dGPU desktops (NVIDIA-only or AMD dGPU-only). Hardcoding `0x8086` everywhere would prevent `p3r-shell` from starting on AMD or desktop systems, while forcing continuous 60 FPS `WaterLight` caustics and multi-pass animations on an Intel UHD 620 causes unnecessary fan noise and battery drain.

## Decision

1. **Six Supported GPU Topologies & `[hardware].gpu_policy`:**
   - Configurable in `themes/p3r-theme.toml` under `[hardware].gpu_policy` (`"auto" | "strict-igpu" | "prefer-discrete"`), overridable via `P3R_GPU_POLICY`.
   - `scripts/detect-gpu-env.sh` inspects `/sys/class/drm/renderD*` (`device/vendor`, `device/device`) and `/usr/share/vulkan/icd.d/` to select the exact non-waking Vulkan ICD (`VK_DRIVER_FILES`):
     - **Hybrid Intel + NVIDIA (`hybrid-intel-nvidia`):** Selects `intel_icd.json` (or `intel_hasvk_icd.json` on Gen8–Gen11), keeping `nvidia_icd.json` isolated and RTX dGPU asleep in `D3cold`.
     - **Hybrid AMD + NVIDIA (`hybrid-amd-nvidia`) / Hybrid AMD Dual (`hybrid-amd-dual`):** Selects `radeon_icd.x86_64.json` (or `radeon_icd.json`) on the integrated APU, keeping the discrete GPU untouched.
     - **Intel iGPU-only (`intel-igpu-only`):** Automatically selects `intel_hasvk_icd.json` for legacy Gen8–Gen11 PCI IDs (e.g. ThinkPad X280 UHD 620 `0x5917`) and `intel_icd.json` for Gen12+ Iris Xe / Arc.
     - **AMD iGPU-only (`amd-igpu-only`):** Selects `radeon_icd.x86_64.json` / `radeon_icd.json`.
     - **Desktop NVIDIA-only (`nvidia-dgpu-only`) & AMD dGPU-only (`amd-dgpu-only`):** Under `gpu_policy = "auto"`, when no `IntegratedGpu` exists in Vulkan enumeration, `p3r-shell` falls back cleanly to `DeviceType::DiscreteGpu` instead of aborting. Under `"strict-igpu"` (used by hybrid iGPU verification gates), discrete fallback remains blocked.

2. **Automatic & Configurable Quality Tiering (`[hardware].quality_tier`):**
   - Configurable via `[hardware].quality_tier = "auto" | "full" | "balanced" | "lite"` and overridable at launch with `P3R_QUALITY_TIER`, or cycled live in the `EQUIP` tab.
   - `auto` inspects the Vulkan adapter name, `DeviceType`, `/proc/meminfo` `MemTotal`, and CPU thread count:
     - **`lite`:** Triggered on legacy/low-EU iGPUs (UHD Graphics 6xx / HD Graphics 4xx–6xx / Vega 3–6), software adapters (`llvmpipe`/`lavapipe`), `<= 8192 MiB` system RAM, or `<= 4` hardware threads. `Layer::Background` renders a static P3R gradient (`0 FPS` continuous loop), `Layer::Overlay` caps at `30 FPS` and omits the extra `camp_wave` animated pass, and Phase 3 theme generation disables heavy Niri custom GLSL window shaders.
     - **`balanced`:** Triggered on mid-tier integrated GPUs up to `12288 MiB` RAM (excluding Iris Xe / Arc / RDNA2+ 680M/780M). `Layer::Background` runs at `30 FPS` on AC and static `0 FPS` on battery; `Layer::Overlay` runs up to `60 FPS` on AC / `30 FPS` on battery.
     - **`full`:** Triggered on Iris Xe / Arc / RDNA2+ APUs or discrete GPUs with sufficient memory/threads. Full `60 FPS` AC / `30 FPS` battery pacing, full `WaterLight` + `camp_wave` passes, and custom GLSL window shaders enabled.

## Consequences

- Hybrid Intel + NVIDIA machines preserve strict `0x8086` isolation, zero NVIDIA DRM node opens, and all `10/10` `perf-gate.sh` guarantees untouched.
- Constrained ultrabooks like ThinkPad X280 run out of the box with zero background GPU loop (`0 FPS` idle/desktop) and lightweight 30 FPS overlay rendering.
- Single-GPU AMD and desktop NVIDIA/AMD setups work cleanly under `gpu_policy = "auto"`.
