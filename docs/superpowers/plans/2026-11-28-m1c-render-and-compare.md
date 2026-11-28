# M1c Render-and-Compare Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use subagent-driven-development (recommended) or executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Render posed Makoto with the game's own SPIR-V shaders, textures and material parameters, compare it with real footage frame 640 (Item) by per-region SSIM, and settle `camp.makoto.material_tree` (Xrd777 vs Astrea) in an ADR.

**Architecture:** `p3r-data` gains typed material/texture/shader access from the pack. `p3r-render` gains a skinned-mesh pipeline built from reflected game SPIR-V (descriptor layout and vertex inputs come from the shader, not from us). `p3r-golden` gains a `render-compare` subcommand and a camera measurement that scores the *rendered game shader output* against footage, replacing the failed silhouette fit.

**Tech Stack:** Rust (`ash`, `glam`, `gltf`, `png`), existing `p3r-pack` recipe, `spirv-val` (host tool, optional in tests), original SPIR-V from `dxil-spirv` in `~/.local/state/agent-artifacts/p3r-re/2026-11/r2/`.

**Spec:** `docs/superpowers/specs/2026-11-28-p3r-desktop-design.md` (section 7, M1c). Prior state: `docs/reports/m1b-pose-fit.md`.

## Global Constraints

- Nothing is built by eye. Every number comes from a game asset, from the shader itself, or from a labelled footage measurement in `data/measured/` (`sourceFrames`, `method`, `toolVersion`). Anything else goes to `data/unknown.json` and is surfaced, never guessed.
- GPU selection stays Intel-only (vendor 0x8086, API >= 1.3), never NVIDIA. `P3R_REQUIRE_GPU=1` and `P3R_REQUIRE_ASSETS=1` turn skips into failures.
- Footage is `4d6x1CIgLSc` only (`p3r-ui` is not game footage). Item reference frame 640 (tolerance 10), 1280x720.
- No game bytes in git. Shaders, textures and meshes live only in the pack.
- No commits unless the owner asks.

## Findings from the survey (inputs, already verified)

- `MB_CH_CaBaOp` Pixel `6636ae1f0148` is a toon pass: `MSM_Unlit`, colour written to `SV_Target.xyz`, targets 1..5 written as zero. Shading is fully inside the shader (ToonThreshold/Softness, `ColorTex`), so no deferred lighting pass is needed for the body.
- Skinned vertex shader `Vertex_fd0df1de34f7` reads 11 attributes (loc 0 pos, 1 normal, 2 tangent, 3 and 4 `uvec4` bone ids, 5 and 6 weights, 7 uv, 8 and 9 offset vec3, 10 colour) and a 3-row-per-bone `samplerBuffer`; second influence set is used only when `View/Primitive` word `[1].y > 4`.
- The glb carries only `JOINTS_0/WEIGHTS_0` (4 influences). Whether Makoto needs more than 4 is unverified.
- Constant buffers: View `vec4[327]`, Primitive `vec4[37]`, Material `vec4[14]`. Slots the shaders read are known from the GLSL; their semantic names are not.
- The pak has 88+ compiled permutations for `MB_CH_OlOpCamp` and 3-6 for the other bases. Which permutation Camp selects is not recorded anywhere found so far.
- Textures present in the old extract: `T_PC0051_C002_00_Col`, `E000_00_Col`, `F000_00_Col` (PF_BC7, `srgb:true`). No H000 texture seen.
- Footage is VP9 4:2:0, colour matrix assumed bt709 tv: unverified.

## Review Focus

- A game SPIR-V module that fails `spirv-val` or reflects an unexpected descriptor set must stop the build with a named error, not crash the driver.
- A glb vertex whose bone index exceeds the skeleton, or whose weights do not sum to 1, must be rejected before upload.
- Unknown constant-buffer slots must be zero-filled *and* listed in the output report; a silent default is a defect.
- Region SSIM must refuse regions that fall partly outside the frame or the render mask.
- A render on a machine without the Intel GPU must skip (or fail under `P3R_REQUIRE_GPU=1`), never fall back to NVIDIA.

---

### Task 1: Pack shaders, textures and material parameters

**Files:**
- Modify: `data/pack-recipe.json`
- Create: `crates/p3r-data/src/material.rs`, `crates/p3r-data/src/texture.rs`
- Test: `crates/p3r-data/src/material.rs` (unit), `crates/p3r-pack/tests/recipe.rs` (extend)
- Modify: `crates/p3r-data/src/lib.rs`

**Interfaces:**
- Produces: `MaterialInstance { name: String, parent: String, scalars: BTreeMap<String,f32>, colors: BTreeMap<String,[f32;4]>, textures: BTreeMap<String,String> }` via `MaterialInstance::from_shadermap(&[u8]) -> Result<Self, MaterialError>`.
- Produces: `Texture { width: u32, height: u32, srgb: bool, rgba8: Vec<u8> }` via `Texture::from_png_and_meta(png: &[u8], meta: &[u8])`.
- Consumes: `Pack::read(id) -> Result<Vec<u8>, PackError>`.

- [ ] **Step 1: Write failing tests** `material_parses_scalars_and_textures` (fixture shadermap with `Toon2Softness_TS: 0.1`, `ToonThreshold_TS: -0.2`, texture `ColorTex`), `material_rejects_missing_parent`, `texture_rejects_size_mismatch` (png dims differ from meta), `texture_keeps_srgb_flag`.
- [ ] **Step 2:** Run `cargo test -p p3r-data material texture` — Expected: FAIL, modules missing.
- [ ] **Step 3:** Implement both parsers; error on any missing required field (no defaults).
- [ ] **Step 4:** Extend `data/pack-recipe.json` with: the C002/F000/H000 `MI_*CaBaOp|CaRtOp|OlOpCamp` `shadermap.json` files, the three `T_PC0051_*_Col.png`+`.tex.json`, and the chosen SPIR-V modules (ids under `shaders/<Material>/<Stage>_<hash>.spv`). Class `asset`. Selection of modules is Task 2's output; add them there, keep this step to materials/textures.
- [ ] **Step 5:** Run `P3R_REQUIRE_ASSETS=1 cargo test -p p3r-data -p p3r-pack` — Expected: all pass; rebuild dev pack with `p3r-pack --extract ... --recipe data/pack-recipe.json --out ~/.local/share/p3r-desktop/pack-dev`.

### Task 2: Shader permutation identity and SPIR-V validation

**Files:**
- Create: `crates/p3r-data/src/spirv.rs`, `crates/p3r-data/src/shader_set.rs`
- Modify: `data/unknown.json`, `data/pack-recipe.json`
- Test: unit tests in both new files; `crates/p3r-pack/tests/spirv_gate.rs`

**Interfaces:**
- Produces: `SpirvInfo { stage: Stage, inputs: Vec<(u32 location, ScalarKind, u32 components)>, descriptors: Vec<(u32 set, u32 binding, DescKind)> }` via `reflect(&[u8]) -> Result<SpirvInfo, SpirvError>` (header magic, word-aligned length, id bound, entry point, decorations parsed; no external crate required beyond the existing code).
- Produces: `ShaderSet { vertex: Vec<u8>, pixel: Vec<u8> }`, `ShaderSet::for_material(pack, &MaterialInstance) -> Result<_, ShaderSetError>`.

- [ ] **Step 1: Write failing tests**: `reflect_reads_locations_and_bindings` against a hand-assembled minimal module; `reflect_rejects_bad_magic`; `reflect_rejects_truncated`; `fixture_vertex_inputs_match_glsl` (real `Vertex_fd0df1de34f7.spv` -> 11 inputs, locations 0..10 with `uvec4` at 3 and 4) gated by `P3R_REQUIRE_ASSETS`.
- [ ] **Step 2:** Run — Expected: FAIL.
- [ ] **Step 3:** Implement `reflect`. Build gate: `p3r-pack` runs `spirv-val` on every `.spv` entry when the binary exists and fails the build on a non-zero exit; without it, only `reflect` runs and the manifest records `validatedWith: "reflect"`.
- [ ] **Step 4:** Resolve the permutation honestly: compare vertex input sets of the candidate `Vertex_*` against the glb attribute set and the descriptor sets against what the renderer can bind; if more than one candidate remains, add `shader.permutation` to `data/unknown.json` with the candidate hashes and render each candidate in Task 5 as separate labelled variants. Do not pick one by appearance.
- [ ] **Step 5:** Run `P3R_REQUIRE_ASSETS=1 cargo test -p p3r-data -p p3r-pack` — Expected: pass.

### Task 3: Skinned vertex streams and bone texel buffer

**Files:**
- Create: `crates/p3r-render/src/mesh_gpu.rs`
- Modify: `crates/p3r-data/src/mesh.rs` (expose tangent, uv0, `_UE_COLOR_0`, per-submesh index ranges and material index)
- Test: `crates/p3r-render/tests/mesh_gpu.rs`, unit tests in `mesh.rs`

**Interfaces:**
- Consumes: `SkinnedMesh`, `Pose` (M1b).
- Produces: `VertexStream { bytes: Vec<u8>, stride: u32, attrs: Vec<(u32 location, vk::Format, u32 offset)> }` via `build_vertex_stream(&SkinnedMesh, &SpirvInfo) -> Result<VertexStream, StreamError>`; every shader input must be satisfied by a glb attribute or by an explicit documented constant recorded in the report (locations 8, 9 = offset vectors, 4/6 second influence set).
- Produces: `bone_texels(&Pose, inverse_bind: &[Mat4]) -> Vec<[f32;4]>` giving 3 rows per bone in the row order the shader reads.

- [ ] **Step 1: Write failing tests**: `stream_fails_when_shader_input_unsatisfied`; `stream_rejects_bone_index_out_of_range`; `bone_texels_three_rows_per_bone` (identity pose -> rows 0,1,2 of identity); `second_influence_set_is_zero_for_four_influence_glb` (weights set 2 all zero, ids 0).
- [ ] **Step 2:** Run `cargo test -p p3r-render mesh_gpu` — Expected: FAIL.
- [ ] **Step 3:** Implement. Decide row/transposition convention by reading the shader (`_153/_159/_165` are rows 0/1/2 of a 3x4 weighted sum, then `ATTRIBUTE_1.xyz` is dotted with columns): test against a known rotation. No convention is chosen without a test that distinguishes it.
- [ ] **Step 4:** Run `cargo test -p p3r-render mesh_gpu` — Expected: pass. Record in the report whether any vertex in the real glb needs more than 4 influences (if the original had 8, the glb is lossy: add `mesh.influences_over_4` to `unknown.json` and stop M1c until the extractor is checked).

### Task 4: Constant buffers from known sources only

**Files:**
- Create: `crates/p3r-render/src/cbuffers.rs`, `data/uniform-layouts/view.json`, `data/uniform-layouts/primitive.json`
- Modify: `data/unknown.json`
- Test: `crates/p3r-render/tests/cbuffers.rs`

**Interfaces:**
- Produces: `CBuffer { words: Vec<[f32;4]>, written: BTreeSet<usize>, unknown_read: BTreeSet<usize> }`; `fill_material(&MaterialInstance, &Layout) -> CBuffer`, `fill_primitive(model: Mat4, ...)`, `fill_view(&Camera, viewport)`.
- A slot the shader reads but no source provides lands in `unknown_read`; `CBuffer::report()` lists them. Zero-fill is permitted only for slots listed there.

- [ ] **Step 1: Write failing tests**: `material_slots_follow_layout` (scalar `ToonThreshold_TS` lands where `data/uniform-layouts` says); `unprovided_slot_is_reported_not_defaulted`; `view_matrix_rows_match_camera` (projection of a known point equals CPU `Camera::project` from M1b).
- [ ] **Step 2:** Run — Expected: FAIL.
- [ ] **Step 3:** Implement. View slots `[0..3]` (view-projection rows), `[70]` (camera position), `[127]` (clip plane), `[24..26]`, `[44..47]` (inverse projection used for depth reconstruction), `[135].y` (exposure-like scale) and `[140].x` are the slots the CaBaOp shaders read; only those get roles, each with a confidence grade, the rest stay unknown.
- [ ] **Step 4:** Run `cargo test -p p3r-render cbuffers` — Expected: pass.

### Task 5: Pipeline and offscreen render

**Files:**
- Create: `crates/p3r-render/src/skinned.rs`
- Modify: `crates/p3r-render/src/shader.rs`, `target.rs`
- Test: `crates/p3r-render/tests/skinned.rs`

**Interfaces:**
- Produces: `SkinnedPipeline::new(&Renderer, &ShaderSet, &SpirvInfo, color_format) -> Result<Self, PipelineError>`; `Renderer::draw_skinned(&target, &SkinnedPipeline, &[Draw]) -> Result<(), RenderError>` where `Draw { stream, indices, view, primitive, material, bones, texture }`.
- Descriptor layout, vertex input bindings, and render-target count (6) come from `SpirvInfo`, never from constants in our code.

- [ ] **Step 1: Write failing tests** (GPU, `P3R_REQUIRE_GPU` aware): `triangle_skinned_with_identity_bones_matches_cpu` (one triangle, game VS + a fixture PS, compare covered pixel count to the CPU rasteriser from M1b exactly); `unused_targets_are_written_zero`; `pipeline_rejects_unreflected_binding`.
- [ ] **Step 2:** Run `P3R_REQUIRE_GPU=1 cargo test -p p3r-render skinned` — Expected: FAIL.
- [ ] **Step 3:** Implement with dynamic rendering, 6 colour attachments (only attachment 0 read back), depth attachment, back-face handling taken from the material (`TwoSided` flag in the MI json) rather than assumed.
- [ ] **Step 4:** Run the same command — Expected: pass.

### Task 6: Camera measured from the rendered output, and the comparison

**Files:**
- Create: `crates/p3r-golden/src/rendercmp.rs`; wire `render-compare` in `main.rs`
- Create: `data/measured/camp-item-camera.json` (written by the tool, not by hand)
- Create: `docs/reports/m1c-render-compare.md`, `docs/adr/0002-camp-material-tree.md`
- Test: `crates/p3r-golden/tests/rendercmp.rs`

**Interfaces:**
- Consumes: Tasks 1-5, `fit.rs` coordinate-descent from M1b, `ssim.rs` region SSIM.
- Produces: CLI `p3r-golden render-compare --pack --footage --frame 640 --tree xrd777|astrea --regions <json> --out <dir>` writing `render.png`, `diff.png`, `report.json` (per-region SSIM, unknown slots, candidates).
- Produces: a `measured` entry with `sourceFrames`, `method: "render-ssim coordinate descent"`, `toolVersion`, and the held-out region result.

- [ ] **Step 1: Write failing tests**: `region_outside_frame_is_rejected`; `descent_recovers_known_camera_on_synthetic_footage` (render with a known camera, feed it back as "footage", recover within 1 px reprojection error — identifiability is checked via reprojection, not parameters, per the M1b ruling); `measured_entry_requires_method_and_frames`.
- [ ] **Step 2:** Run — Expected: FAIL.
- [ ] **Step 3:** Implement. Score = SSIM over a fit region, camera fit on one half of the frame and judged on a held-out half; if held-out SSIM is not better than the baseline of an empty render, nothing is recorded and `camera.projection` stays unknown.
- [ ] **Step 4:** Run the real comparison for each material tree and candidate permutation. Colour handling is a measured choice: render both UNORM and sRGB-view targets and compare with the footage under the bt709 tv conversion; record the winner and the evidence in the report, with `ffprobe` colour metadata in the measured entry.
- [ ] **Step 5:** Write the report and ADR from the numbers. Decision rule fixed in advance: the tree with higher held-out region SSIM wins only if the margin exceeds 0.02 over both candidates' re-run variation; otherwise `camp.makoto.material_tree` stays unknown and the ADR says so.
- [ ] **Step 6:** Run the full gates: `P3R_REQUIRE_ASSETS=1 P3R_REQUIRE_GPU=1 cargo test --workspace` — Expected: all pass.

## Stop conditions

- A game SPIR-V module fails `spirv-val` or cannot be reflected: stop, record, ask.
- The glb is lossy for skinning (more than 4 influences in the source): stop, fix the extractor path first.
- Held-out SSIM does not beat the empty-render baseline: record `camera.projection` as still unknown and report; do not tune by eye.
