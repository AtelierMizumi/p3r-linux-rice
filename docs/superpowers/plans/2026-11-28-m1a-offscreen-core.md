# M1a: Offscreen Renderer Core and Comparison Harness Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use subagent-driven-development (recommended) or executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the parts of M1 whose design is already known: Intel-only Vulkan device selection, an offscreen render target with exact pixel readback, SPIR-V loading, and the SSIM comparison harness that scores a render against footage. Locate the reference footage frame that M1 will be judged against.

**Architecture:** `p3r-render` (Vulkan via `ash`, one code path for offscreen and later swapchain) and `p3r-golden` (image metrics, PNG IO, comparison CLI). Both are proven on a tiny test shader of our own, so the later game-shader work (M1b/M1c) starts from a verified harness. No game asset is rendered in this plan.

**Tech Stack:** Rust, `ash 0.38`, `png 0.17`, `thiserror`; `glslangValidator` (present) to compile our own test shaders; `ffmpeg` for the contact sheet.

**Spec:** `docs/superpowers/specs/2026-11-28-p3r-desktop-design.md` (4.3, 4.4, 7 M1, 8, 10). Builds on `docs/superpowers/plans/2026-11-28-foundation-m0.md` (done).

## Scope note

M1 as written in the spec (one Makoto Item frame, decides Xrd777 vs Astrea) spans several subsystems and depends on facts not yet known: vertex layouts and pipeline state of the UE vertex factories, Makoto's skinning and the exact pose and camera for the chosen frame, and how the backdrop pass is composed. Planning those now would mean guessing. So M1 is split:

- **M1a (this plan):** everything knowable now.
- **M1b:** Makoto mesh, skeleton, animation pose, camera for the reference frame.
- **M1c:** camp and outline material passes with uniform filling, backdrop pass, the Xrd777-vs-Astrea render, the numeric comparison, and the ADR that settles `camp.makoto.material_tree`.

M1b and M1c get their own plans once M1a lands and the open items below are answered from its output.

## Global Constraints

- One pipeline, two targets: nothing in `p3r-render` may be offscreen-only logic that the swapchain path could not share (spec 4.3).
- Never fall back from the Intel iGPU to the discrete GPU silently; report instead (spec 4.4, 10). Intel vendor id is `0x8086`.
- Values come from asset data or labelled footage measurements only. Frame identification goes to `data/measured/` with `sourceFrames`, `method`, `toolVersion` (spec 5).
- Golden/footage tests run only when the files exist; otherwise they print `SKIPPED: <reason>` and never count as a pass (spec 8). GPU tests likewise skip with a reason when no Vulkan device is available.
- No game asset, footage frame or render of game content is committed. Test shaders are our own source.
- Test-first for all logic; never weaken an assertion. Commit steps run only when the owner has authorised commits; otherwise skip and report. No `sudo`, no push.
- Code, comments and docs in English; replies to the owner in Vietnamese.

## Review Focus

- Only the NVIDIA device present, or Intel present but API version below 1.3 → an error naming the reason, never the discrete GPU.
- Render width not a multiple of the driver's row pitch (e.g. 1281×721) → readback pixels are still exact, not sheared.
- Images of different size, or a region outside the image, passed to a metric → an error, never a silent resize or clamp.
- A footage frame that is 16-bit, has alpha, or is grayscale → converted by one documented rule, or rejected; never read as garbage.
- Footage or GPU absent → the test prints a SKIPPED line and the process still exits 0 without claiming a pass.

## File Structure

```
Cargo.toml                                   add members crates/p3r-render, crates/p3r-golden
crates/p3r-golden/src/{lib,image,ssim,compare}.rs, src/main.rs
crates/p3r-render/src/{lib,device,target,shader}.rs
crates/p3r-render/tests/fixtures/{fullscreen.vert,gradient.frag}   our own test shaders
crates/p3r-render/tests/offscreen.rs
data/measured/reference-frames.json          identified footage frames
docs/reports/m1a-footage-contact-sheet.md    how the frame was identified
```

---

### Task 1: Image type and SSIM

**Files:**
- Create: `crates/p3r-golden/Cargo.toml`, `src/{lib,image,ssim}.rs`; modify `Cargo.toml` (members)
- Test: in `ssim.rs`, `image.rs`

**Interfaces:**
- Produces:
  - `struct Rgb8Image { width: u32, height: u32, data: Vec<u8> }` (row-major RGB, 3 bytes per pixel)
  - `Rgb8Image::from_png(bytes: &[u8]) -> Result<Rgb8Image, ImageError>`; `Rgb8Image::to_png(&self) -> Vec<u8>`
  - `struct Region { x: u32, y: u32, w: u32, h: u32 }`
  - `ssim(a: &Rgb8Image, b: &Rgb8Image, region: Option<Region>) -> Result<f64, MetricError>`
  - `enum ImageError { Decode(String), Unsupported(String) }`, `enum MetricError { SizeMismatch, RegionOutOfBounds }`

- [ ] **Step 1: Failing tests:** `identical_images_score_one` (random-ish 64×64 pattern, `ssim == 1.0` within 1e-9); `inverted_image_scores_low` (`ssim(img, 255-img) < 0.1`); `constant_shift_scores_below_one_above_zero` (every channel +10); `size_mismatch_is_error`; `region_out_of_bounds_is_error`; `region_scores_only_the_region` (images differ only outside the region → 1.0 inside); `png_roundtrip_is_lossless`; `rgba_png_is_converted_by_dropping_alpha_over_black` and `sixteen_bit_png_is_scaled_to_8_bit` and `grayscale_png_is_expanded` (one documented conversion rule each, stated in the doc comment).
- [ ] **Step 2: Run** `cargo test -p p3r-golden` → FAIL (crate missing).
- [ ] **Step 3: Implement.** SSIM on BT.601 luma (`0.299R+0.587G+0.114B`), 11×11 Gaussian window σ=1.5, `K1=0.01`, `K2=0.03`, `L=255`, mean over valid window positions (no padding), region restricts the evaluated window centres. Use the `png` crate; `Rgb8Image::from_png` normalises with the rules above.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(golden): image type and SSIM`.

### Task 2: Device selection (Intel only, no silent fallback)

**Files:**
- Create: `crates/p3r-render/Cargo.toml`, `src/{lib,device}.rs`; modify `Cargo.toml`
- Test: in `device.rs`

**Interfaces:**
- Produces:
  - `struct DeviceInfo { name: String, vendor_id: u32, device_type: DeviceKind, api_version: (u32, u32) }`; `enum DeviceKind { Integrated, Discrete, Other }`
  - `select_device(devices: &[DeviceInfo], policy: Policy) -> Result<usize, SelectError>`; `struct Policy { vendor_id: u32, min_api: (u32, u32) }`; `Policy::intel_igpu() -> Policy` (`0x8086`, `(1,3)`)
  - `enum SelectError { NoMatchingVendor { wanted: u32, found: Vec<u32> }, ApiTooOld { name: String, have: (u32,u32), need: (u32,u32) } }`
  - `enumerate() -> Result<Vec<DeviceInfo>, RenderError>` (real Vulkan instance, no surface needed)

- [ ] **Step 1: Failing tests (pure):** `picks_intel_when_both_present`; `only_nvidia_is_an_error_not_a_fallback` (→ `NoMatchingVendor{wanted:0x8086, found:[0x10de]}`); `intel_below_1_3_is_api_too_old`; `two_intel_devices_prefers_integrated`; `empty_list_is_error`. One real test `enumerate_lists_this_machine`: if `enumerate()` fails because no loader/device, print `SKIPPED: <reason>` and return; otherwise assert it is non-empty.
- [ ] **Step 2: Run** `cargo test -p p3r-render device` → FAIL.
- [ ] **Step 3: Implement.** `enumerate` uses `ash::Entry::load()`, an instance with API 1.3, and `get_physical_device_properties`; no layers or extensions beyond defaults.
- [ ] **Step 4: Run** → PASS; on this machine the real test should list Intel and NVIDIA.
- [ ] **Step 5: Commit** `feat(render): intel-only device selection`.

### Task 3: Offscreen target with exact readback

**Files:**
- Create: `crates/p3r-render/src/target.rs`, `tests/offscreen.rs`; modify `lib.rs`
- Test: `tests/offscreen.rs`

**Interfaces:**
- Consumes: `select_device`, `Policy`, `DeviceInfo` (Task 2)
- Produces:
  - `struct Renderer` with `Renderer::new(policy: Policy) -> Result<Renderer, RenderError>` (creates instance, picks the device, queue, command pool)
  - `struct OffscreenTarget`; `Renderer::offscreen(&self, width: u32, height: u32) -> Result<OffscreenTarget, RenderError>` (RGBA8 UNORM colour image)
  - `Renderer::clear_and_read(&self, t: &OffscreenTarget, rgba: [f32; 4]) -> Result<Vec<u8>, RenderError>` (tightly packed RGBA8, `width*height*4` bytes)
  - `enum RenderError { Vulkan(String), Select(SelectError), NoLoader(String), ShaderInvalid(String) }`

- [ ] **Step 1: Failing tests** (each begins with `let Some(r) = renderer_or_skip()` helper that prints `SKIPPED: <reason>` when `Renderer::new` returns `NoLoader` or a device error): `clear_color_reads_back_exactly` (64×64, `[1.0,0.0,0.5,1.0]` → every pixel `[255,0,128,255]`); `odd_size_has_no_row_shear` (1281×721, clear → length `1281*721*4` and all pixels equal); `intel_device_is_used` (the selected device's vendor is `0x8086`).
- [ ] **Step 2: Run** `cargo test -p p3r-render --test offscreen` → FAIL.
- [ ] **Step 3: Implement** with Vulkan 1.3 dynamic rendering and `copy_image_to_buffer` into a host-visible buffer; copy row by row only if the driver's pitch differs from `width*4`. Barrier layouts: `UNDEFINED → COLOR_ATTACHMENT_OPTIMAL → TRANSFER_SRC_OPTIMAL`. Free all objects in `Drop`.
- [ ] **Step 4: Run** → PASS (on this machine, not skipped). Run once with `VK_DRIVER_FILES=/usr/share/vulkan/icd.d/nvidia_icd.json` and confirm `Renderer::new` returns `Select(NoMatchingVendor…)` rather than using NVIDIA.
- [ ] **Step 5: Commit** `feat(render): offscreen target and readback`.

### Task 4: SPIR-V modules and a draw through the shared pipeline

**Files:**
- Create: `crates/p3r-render/src/shader.rs`, `tests/fixtures/{fullscreen.vert,gradient.frag}`; modify `lib.rs`, `tests/offscreen.rs`
- Test: `shader.rs` (pure), `tests/offscreen.rs`

**Interfaces:**
- Consumes: `Renderer`, `OffscreenTarget` (Task 3)
- Produces:
  - `struct SpirvModule(Vec<u32>)`; `SpirvModule::from_bytes(bytes: &[u8]) -> Result<SpirvModule, RenderError>` (length multiple of 4, magic `0x07230203`, else `ShaderInvalid`)
  - `Renderer::draw_fullscreen(&self, t: &OffscreenTarget, vs: &SpirvModule, fs: &SpirvModule) -> Result<Vec<u8>, RenderError>` (one triangle covering the target, no vertex buffers, no descriptors)

- [ ] **Step 1: Failing tests:** pure `rejects_bad_magic`, `rejects_length_not_multiple_of_four`, `accepts_glslang_output`; GPU `gradient_matches_cpu_reference` (compile the fixtures with `glslangValidator -V` into a temp dir; draw 128×64 where the fragment shader outputs `(x/width, y/height, 0, 1)` from `gl_FragCoord`; expected per pixel `((px+0.5)/w*255).round()` within ±1 per channel; if `glslangValidator` is missing print `SKIPPED: glslangValidator not found`).
- [ ] **Step 2: Run** `cargo test -p p3r-render` → FAIL.
- [ ] **Step 3: Implement** `from_bytes`, pipeline creation (dynamic rendering, no culling, no depth, no blend) and `draw_fullscreen`. The two fixtures are our own GLSL (`gl_VertexIndex` fullscreen triangle; gradient from `gl_FragCoord` and a push constant carrying width and height).
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(render): spirv modules and fullscreen draw`.

### Task 5: Comparison CLI

**Files:**
- Create: `crates/p3r-golden/src/compare.rs`, `src/main.rs`; modify `lib.rs`
- Test: in `compare.rs`

**Interfaces:**
- Consumes: `Rgb8Image`, `Region`, `ssim`, `MetricError` (Task 1)
- Produces:
  - `compare_files(render: &Path, footage: &Path, region: Option<Region>) -> Result<Outcome, CompareError>`
  - `enum Outcome { Score { ssim: f64 }, Skipped { reason: String } }` (`Skipped` when the footage file does not exist)
  - CLI: `p3r-golden compare --render <png> --footage <png> [--region x,y,w,h]` prints `ssim=<f>` or `SKIPPED: <reason>`; exit code 0 for both, 1 for real errors

- [ ] **Step 1: Failing tests:** `missing_footage_is_skipped_with_reason` (outcome `Skipped`, reason names the path); `same_file_scores_one`; `size_mismatch_is_an_error_naming_both_sizes`; `bad_region_text_is_an_error` (`"1,2,3"`).
- [ ] **Step 2: Run** `cargo test -p p3r-golden compare` → FAIL.
- [ ] **Step 3: Implement** `compare_files` and the CLI parser.
- [ ] **Step 4: Run** → PASS. Then run the CLI by hand on one footage frame against itself and against a different frame to see ~1.0 and a lower score.
- [ ] **Step 5: Commit** `feat(golden): compare CLI`.

### Task 6: Locate the reference frame

**Files:**
- Create: `data/measured/reference-frames.json`, `docs/reports/m1a-footage-contact-sheet.md`
- Test: extend `crates/p3r-data` with a test that loads the committed `data/measured/`

**Interfaces:**
- Consumes: `Measured::load_dir` (M0 Task 5)
- Produces: measurement ids `reference.item_screen.frames` and `reference.skill_screen.frames`, values `{ "footage": "p3r-ui" | "4d6x1CIgLSc", "first": <int>, "last": <int> }`

- [ ] **Step 1: Failing test** in `crates/p3r-data/src/measured.rs`: `committed_reference_frames_are_labelled` loads `data/measured/` and asserts `reference.item_screen.frames` or `reference.skill_screen.frames` exists with non-empty `sourceFrames`, `method`, `toolVersion`.
- [ ] **Step 2: Run** `cargo test -p p3r-data measured` → FAIL.
- [ ] **Step 3: Find the frames.** With `ffmpeg`, tile every 8th frame of `$P3R_EXTRACT_DIR/ground-truth/p3r-ui/frames` (876 frames, 1920×1080) into contact sheets, and do the same for `4d6x1CIgLSc` (10034 frames, 1280×720, sampled every 100). View the sheets and identify the Item screen (and the Skill screen; the audit mentions frame 310 for the Evoker colour and frames 8744–8752 for the cursor bounce, but does not say which footage each belongs to, so check both). Record the ranges in `reference-frames.json` with `method: "visual identification of the screen from an ffmpeg contact sheet"`; this identifies which screen a frame shows, it measures no value. Write the commands and sheet paths into the report.
- [ ] **Step 4: If no Item frame exists in either footage,** record that as an entry in `data/unknown.json` (`reference.item_screen.missing`) and let M1 target the Skill screen instead, noting the ruling in the ledger; the Evoker colour datapoint at frame 310 already exists for Skill.
- [ ] **Step 5: Run** the test → PASS. Run `cargo test --workspace` → all PASS. **Commit** `docs: reference frames for M1`.

---

## Open items this plan hands to M1b/M1c (answer them from M1a output, do not guess)

1. Vertex inputs and pipeline state (blend, depth, culling) for the camp materials: look in the shadermap dump and the vertex-factory permutation before M1c; record anything not found in `data/unknown.json`.
2. Which Makoto animation and time reproduces the chosen frame's pose (`A_PC0051_UIA0005/0006` Item Start/Loop; Astrea has its own set); the camera for that frame from `DT_CampCameraTable*`, which the audit lists as "path only".
3. Where the backdrop render target (`RT_UI_Camp_Temp1`) is filled and with what, for the offscreen test.
4. Which of View and Primitive buffer slots must hold real values for one frame (the audit lists roles only).

## Self-review notes

- Coverage: spec 4.3 (one pipeline, two targets: Tasks 3–4 share the same renderer), 4.4 (Intel only: Task 2), 8 (skip with reason: Tasks 2–6), 7 M1 (reference frame: Task 6; the rest explicitly deferred to M1b/M1c with reasons).
- Types: `Renderer`, `OffscreenTarget`, `SpirvModule`, `Rgb8Image`, `Region` are defined once and consumed with the same names.
- Risk: Task 3 assumes Vulkan 1.3 dynamic rendering on Intel Iris Xe (Mesa); Task 2 enforces it and errors clearly if absent.
