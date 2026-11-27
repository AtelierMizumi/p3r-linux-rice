# 0002 — Intel iGPU Isolation and Pre-Baked KTX2/BC7 Asset Budget

- **Status:** accepted

## Context

This laptop pairs an Intel Iris Xe iGPU (`0x8086:46a6`) with an NVIDIA RTX 3050 dGPU (`0x10de:25a2`). Probing the host DRM tree showed that DRM render node numbering is boot-order dependent: on the current boot Intel Iris Xe is `/dev/dri/renderD128` and NVIDIA RTX 3050 is `/dev/dri/renderD129`. Moreover, standard `wgpu::Instance::enumerate_adapters` can load `nvidia_icd.json` and wake the RTX 3050 even when `IntegratedGpu` is chosen later. Meanwhile, loading raw 4-part glTF models and uncompressed PNG textures at startup exceeds the `< 40 ms` cold-start and `< 64 MB` VRAM budgets.

## Decision

1. **Two-layer Intel iGPU enforcement (no hardcoded `renderD129`):**
   - Process isolation: launch `p3r-shell` with `VK_DRIVER_FILES=/usr/share/vulkan/icd.d/intel_icd.json` so the Vulkan loader never opens NVIDIA's ICD or DRM node.
   - Runtime guard: `p3r-shell` asserts `adapter.get_info().device_type == DeviceType::IntegratedGpu && info.vendor == 0x8086` and panics cleanly rather than falling back to a discrete GPU.
2. **Pure-Rust offline baking (`crates/p3r-baker`) outside git:**
   - Merge each character's 4 extracted GLBs (`BaseSkelton`, `C002`, `F000`, `H000`) plus `AnmUI/*.glb` clips from `$P3R_EXTRACT_DIR` into a single `.p3rbin` binary with pre-tagged ADR-0008 material slots.
   - Encode textures to `KTX2/BC7` using pure-Rust crates (preserving the 3-package Arch budget without installing `ktx-software`/`toktx`), stored in `~/.cache/p3r-rice/baked/` (git-ignored).
3. **Hard runtime budget:** cold-start `< 40 ms`, `RSS < 80 MB`, `VRAM < 64 MB`, zero `/dev/dri/renderD*` handles opened on `0x10de`.

## Considered Options

1. **Filter only in `wgpu::Instance` without `VK_DRIVER_FILES`** — rejected because Vulkan loader enumeration itself touches `nvidia_icd.json` and can wake `card2` from `D3cold`.
2. **Hardcode `renderD129` in shell or scripts** — rejected because Intel and NVIDIA nodes swap (`renderD128` vs `renderD129`) across boots.
3. **Install `toktx` / `ktx-software` CLI for texture compression** — rejected to honor the strict 3-package v1 OS budget.

## Consequences

- `p3r-shell` never wakes the RTX 3050 (`prime-run` stays reserved on demand for games/CUDA).
- Binary P3R assets stay strictly in `$P3R_EXTRACT_DIR` and `~/.cache/p3r-rice/baked/`, never inside git.
