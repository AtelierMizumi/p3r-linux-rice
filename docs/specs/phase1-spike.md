# Phase 1 Spike Specification: `p3r-baker` & `p3r-shell` (`Layer::Overlay`)

- **Status:** Accepted (Phase 1 Spike)
- **Related ADRs:** [ADR-0002](../adr/0002-intel-igpu-isolation-and-ktx2-bc7-asset-budget.md), [ADR-0003](../adr/0003-wgsl-adr0008-parity-and-freeze-capture.md), [ADR-0005](../adr/0005-zero-bloat-package-budget-and-phase1-spike-gate.md)

## 1. Scope Boundary

Phase 1 Spike proves the four highest-risk technical subsystems on the target hybrid GPU laptop (`Intel Iris Xe` + `NVIDIA RTX 3050`, `Niri 26.04`) inside an isolated nested Niri session:

1. **Intel iGPU Vulkan Isolation:** `p3r-shell` runs under `VK_DRIVER_FILES=/usr/share/vulkan/icd.d/intel_icd.json` and enforces `DeviceType::IntegratedGpu && vendor == 0x8086`, with zero `/dev/dri/renderD*` handles or maps touching `0x10de`.
2. **Pre-Baked `.p3rbin` + `KTX2/BC7` Pipeline:** `p3r-baker` compiles extracted 4-part `SK_PC0051` GLBs (`BaseSkelton`, `C002`, `F000`, `H000`) + `A_PC0051_UIA0002_BASE_CampTopLoop` + 7 textures compressed with pure-Rust `intel_tex_2` BC7 into `$P3R_BAKED_DIR` (`~/.cache/p3r-rice/baked/`).
3. **WGSL ADR-0008 Flat Graphic Parity on `Layer::Overlay`:** `camp_monochrome`, `camp_wave`, `CaRtOp`, `CaBaOp`, `CaFiOp`, `CaEyOp`, and `OlOpCamp` (`BackSide` / `Front` culling, `u_outline_sign = +1`) sustaining `< 16.67 ms` p95 frame time and `0` frame callbacks/s when hidden.
4. **1-Shot Freeze Capture + Swapchain Recovery:** Single-frame `zwlr_screencopy_manager_v1` (`wl_shm`) capture (`< 16 ms`) guarded by `block-out-from "screen-capture"`, plus clean recovery from `SurfaceError::Lost | Outdated` and surface resize (`<= 4.0 MB` RSS delta).

Deferred to Phase 2: `Layer::Background` (`WaterLight`), `Layer::Top` HUD (`cosmic-text`), `zwp_text_input_v3` (`fcitx5`), PipeWire SFX, and `F_camp(PC0005)` Kirijo conversion.

## 2. `.p3rbin` v1 Binary Format

All multi-byte fields are little-endian. Strings are `u32` byte length followed by UTF-8 bytes.

- **Header:**
  - `magic`: `[u8; 4]` = `b"P3RB"`
  - `version`: `u32` = `1`
  - `bone_count`: `u32`
  - `vertex_count`: `u32`
  - `index_count`: `u32`
  - `submesh_count`: `u32`
  - `material_count`: `u32`
  - `clip_count`: `u32`
- **Skeleton Table (`bone_count` entries):**
  - `name`: string
  - `parent_index`: `i32` (`-1` for root)
  - `rest_translation`: `[f32; 3]`
  - `rest_rotation`: `[f32; 4]` (`xyzw`)
  - `rest_scale`: `[f32; 3]`
  - `inverse_bind_matrix`: `[f32; 16]` (column-major)
- **Vertex Buffer (`vertex_count` x 56 bytes, `SkinnedVertex`):**
  - `position`: `[f32; 3]`
  - `normal`: `[f32; 3]`
  - `uv`: `[f32; 2]`
  - `joints`: `[u16; 4]`
  - `weights`: `[f32; 4]`
- **Index Buffer (`index_count` x `u32`)**
- **Submesh Table (`submesh_count` entries):**
  - `material_index`: `u32`
  - `first_index`: `u32`
  - `index_count`: `u32`
- **Material Table (`material_count` entries):**
  - `name`: string
  - `kind`: `u8` (`0 = CaRtOp`, `1 = CaBaOp`, `2 = CaFiOp`, `3 = CaEyOp`, `4 = OlOpCamp`)
  - `color_tex_name`: string (KTX2 filename without directory, or empty)
  - `light_color`: `[f32; 3]`
  - `shadow_color`: `[f32; 3]`
  - `fill_color`: `[f32; 3]`
  - `line_color`: `[f32; 3]`
  - `toon_threshold`: `f32`
  - `shadow_desaturation`: `f32`
  - `paint_intensity`: `f32`
  - `line_width_near`: `f32`
  - `line_width_far`: `f32`
- **Animation Clip Table (`clip_count` entries):**
  - `name`: string
  - `duration_sec`: `f32`
  - `track_count`: `u32`
  - Per track: `bone_index: u32`, `property: u8` (`0 = translation`, `1 = rotation`, `2 = scale`), `keyframe_count: u32`, `times: [f32; keyframe_count]`, `values: [f32; keyframe_count * stride]` (`stride = 3` for T/S, `4` for R).

## 3. Baked `KTX2/BC7` Texture Set (`$P3R_BAKED_DIR/textures/`)

- `T_PC0051_C002_00_Col.ktx2` (`VK_FORMAT_BC7_SRGB_BLOCK`, 1024x1024)
- `T_PC0051_F000_00_Col.ktx2` (`VK_FORMAT_BC7_SRGB_BLOCK`, 1024x1024)
- `T_PC0051_E000_00_Col.ktx2` (`VK_FORMAT_BC7_SRGB_BLOCK`, 512x512)
- `CA_UI_CampColorCurve.ktx2` (`VK_FORMAT_BC7_UNORM_BLOCK`, 64x64)
- `T_UI_Camp_Caustics_00.ktx2` (`VK_FORMAT_BC7_UNORM_BLOCK`, 512x512)
- `T_UI_Field_Day_Wave_Warp_00.ktx2` (`VK_FORMAT_BC7_UNORM_BLOCK`, 256x256)
- `T_UI_Field_Day_Wave_Warp_01.ktx2` (`VK_FORMAT_BC7_UNORM_BLOCK`, 256x256)

## 4. Overlay Control & Telemetry Contract

- **Interactive mode:** starts hidden (`KeyboardInteractivity::None`, zero `wl_surface::frame` requests, buffer detached). Toggled via `SIGUSR1`, `$XDG_RUNTIME_DIR/p3r-shell.sock` (`toggle` / `show` / `hide` / `quit`), or `p3r-shell --toggle`. Pressing `Escape` hides the overlay.
- **Automated Gate (`--spike-bench`):** requires `P3R_TELEMETRY_OUT`. Measures `cold_start_ms`, dwells hidden for `1.5 s` confirming `hidden_frame_callbacks_per_sec == 0`, runs 1-Shot Freeze Capture + renders 120 active frames measuring `active_frame_p95_ms`, forces surface resize/recovery measuring `recovery_rss_delta_mb`, inspects `/proc/self/{status,fd,maps}`, and writes JSON for `scripts/perf-gate.sh --evaluate-json`.

## 5. Verified Spike Results

All 5 quantitative gates pass (`10/10`) in steady-state `scripts/perf-gate.sh --run ./target/release/p3r-shell --spike-bench` (with persistent `$P3R_BAKED_DIR/mesa-cache` and `pipeline-cache-spv-v1.bin` after first-run cache warmup):

- `cold_start_ms`: `36.92–37.15 ms` (`< 40.0 ms`, precompiled build-time SPIR-V via `naga` + `PASSTHROUGH_SHADERS`, parallel `prebuild_gpu`, deferred hidden swapchain configure)
- `hidden_frame_callbacks_per_sec`: `0.0` (`== 0`)
- `rss_mb`: `34.29–34.32 MB` (`< 80.0 MB`)
- `vram_mb`: `26.15 MB` (`< 64.0 MB`)
- `active_frame_p95_ms`: `2.04–2.51 ms` (`< 16.67 ms`)
- `capture_ms`: `10.52–12.23 ms` (`< 16.0 ms` via `zwlr_screencopy_manager_v1` + exact-size `RawPool`)
- `gpu_vendor`: `0x8086`, `nvidia_nodes_opened`: `0`
- `surface_recovery_ok`: `true`, `recovery_rss_delta_mb`: `0.0 MB` (`<= 4.0 MB`)
