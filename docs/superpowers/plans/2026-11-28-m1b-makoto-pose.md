# M1b: Makoto Mesh, Animation and Pose Fit Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use subagent-driven-development (recommended) or executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Read Makoto's skinned meshes and Camp animations from the asset pack, pose them at a given clip time, and fit a camera plus clip time against the real footage by silhouette overlap, recording the result as labelled measurements (or as unknown when the fit is poor).

**Architecture:** Asset readers and pose maths live in `p3r-data` (pure, no GPU). A small silhouette toolkit (camera projection, triangle rasteriser, mask IoU, coordinate-descent fit) lives in `p3r-golden`. The result is data in `data/measured/`, consumed by M1c; nothing here draws game pixels with game shaders.

**Tech Stack:** Rust, `gltf 1`, `glam 0.29`, existing `p3r-pack`, `p3r-golden`.

**Spec:** `docs/superpowers/specs/2026-11-28-p3r-desktop-design.md` (4.3, 5, 7 M1, 8). Follows `2026-11-28-m1a-offscreen-core.md`.

## What the survey found (inputs to this plan)

- Makoto meshes exist only under `Xrd777` (`SK_PC0051_{BaseSkelton,C002,F000,H000}`); the extract has no `Astrea` PC0051 mesh. C002 has 166 bones, LOD0 with 19762 vertices and 25746 triangles, and materials `MI_PC0051_C002_00_CaRtOp`, `…_CaBaOp`, `MI_PC0051_OlOpCamp`.
- Camp animations are glTF clips on skeleton `SKEL_Human` (2779 tracks, 475 keyed), 30 fps: `A_PC0051_UIA0005_BASE_CampItemStart` (101 frames) and `…UIA0006_BASE_CampItemLoop` (201 frames).
- `Astrea/UI/Camp/Param/DT_CampCameraTable` has real rows with `CameraPos`, `CameraRot`, `CharaPos`, `CharaRot`. The **Item row is all zeros**; Skill has `CameraPos (0,0,5)`, `CharaPos (6.869,0,0)`, `CharaRot yaw -2`. No row gives a field of view, projection or aspect, so those are unknown.
- Footage `4d6x1CIgLSc` is 60 fps; reference Item frame is 640 (`reference.item_screen.frames`), the Item transition starts around frame 600. Frames are 1280×720.
- In the Item screen Makoto is a dark navy figure behind the list, so a footage silhouette is hard to segment there. In the Skill screen he is high-contrast white. The Skill row has real `CharaPos`, so the Skill frame is a check on the data chain before the Item frame is attempted.
- The old extract (`$P3R_EXTRACT_DIR`) holds these glb files, produced by an older tool. This plan reads them read-only through `p3r-pack`; `p3r-extract` does not yet export glb (a later task, not needed for the fit).

## Scope note

Not in this plan: materials, textures, the backdrop pass, shader execution, rendering, the Xrd777-vs-Astrea verdict (all M1c). If the silhouette fit fails its stop condition (Task 6), M1b ends with entries in `data/unknown.json`, and M1c is re-planned around them.

## Global Constraints

- Values come from asset data or labelled footage measurements only. Fit outputs go to `data/measured/` with `sourceFrames`, `method`, `toolVersion` (spec 5). A thresholded footage mask is a measurement and says so.
- Fit parameters whose range or prior is a guess must be listed as such in the output; no parameter is tuned by eye.
- Stop condition: if the best silhouette IoU is below the threshold in Task 6, record the unknown instead of reporting a fit.
- Pack reads go through `p3r_data::Pack` (hash-verified); tests that need real game files read `$P3R_EXTRACT_DIR` and print `SKIPPED: <reason>` when absent; `P3R_REQUIRE_GPU` is not relevant here but `P3R_REQUIRE_ASSETS=1` turns such skips into failures.
- Test-first; never weaken an assertion. Commit steps run only when the owner has authorised commits; otherwise skip and report. No `sudo`, no push, no game asset committed.
- Code, comments and docs in English; replies to the owner in Vietnamese.

## Review Focus

- A glb whose mesh has no skin, or joint indices outside the joint list → an error naming the primitive, never an out-of-range panic.
- Skin weights that do not sum to 1 (or all zero) → normalised or rejected by one documented rule; never NaN positions.
- A clip with zero keys on a track, a time before 0 or past the end → clamped by `sample`, wrapped only by the explicit `looped` helper.
- Bones present in the mesh but absent from the clip → bind pose, and the count is reported rather than hidden.
- Points behind the camera, zero-area triangles, masks of different sizes → dropped or an error; never a wrapped index or silent resize.

## File Structure

```
Cargo.toml                         add gltf, glam to [workspace.dependencies]
data/pack-recipe.json              add mesh and clip entries
crates/p3r-data/src/{mesh,anim,pose}.rs
crates/p3r-golden/src/{camera,raster,fit}.rs
crates/p3r-golden/src/bin or main.rs   subcommand fit-pose
data/measured/camera-fit.json      produced by Task 6
docs/reports/m1b-pose-fit.md
```

---

### Task 1: Pack recipe for Makoto assets

**Files:**
- Modify: `data/pack-recipe.json`; Test: `crates/p3r-pack/tests/recipe.rs` (create)

**Interfaces:**
- Consumes: recipe format of M0 Task 6 (`id`, `from`, `class`, `source`)
- Produces: pack ids `Xrd777/Characters/Player/PC0051/Models/SK_PC0051_{BaseSkelton,C002,F000,H000}.glb` and `Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA00{05_BASE_CampItemStart,06_BASE_CampItemLoop,03_BASE_CampSkillStart,04_BASE_CampSkillLoop}.glb`, plus `Astrea/UI/Camp/Param/DT_CampCameraTable.json`

- [ ] **Step 1: Failing test** `committed_recipe_lists_makoto_assets`: parse `data/pack-recipe.json`, assert the ids above exist, every `from` is relative with no `..`, class is `asset`, and `source` starts with `P3R/Content/`.
- [ ] **Step 2: Run** `cargo test -p p3r-pack --test recipe` → FAIL.
- [ ] **Step 3: Add the entries.** `from` points into the extract tree layout of `$P3R_EXTRACT_DIR` (`raw/meshes/...`, `raw/anims/...`); the camera table `from` points to the agent extract (`json/json/Astrea/...`), so copy it next to the others under one dev extract dir in Step 5 rather than mixing roots.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Build a dev pack.** Assemble a read-only view with symlinks in a new dir under `$XDG_STATE_HOME/p3r-desktop/dev-extract/` (links to the files; never write into `$P3R_EXTRACT_DIR`), run `p3r-pack --extract <dev-extract> --recipe data/pack-recipe.json --out ~/.local/share/p3r-desktop/pack-dev`, then check `Pack::open` succeeds. Report that these glb were produced by the older extractor.
- [ ] **Step 6: Commit** `feat(pack): recipe for Makoto assets`.

### Task 2: Skinned mesh reader

**Files:**
- Modify: `Cargo.toml`, `crates/p3r-data/Cargo.toml`, `src/lib.rs`; Create: `crates/p3r-data/src/mesh.rs`

**Interfaces:**
- Produces:
  - `struct Bone { name: String, parent: Option<usize>, bind_local: glam::Mat4 }`
  - `struct Section { material: String, first_index: u32, index_count: u32 }`
  - `struct SkinnedMesh { positions: Vec<[f32;3]>, normals: Vec<[f32;3]>, uv0: Vec<[f32;2]>, joints: Vec<[u16;4]>, weights: Vec<[f32;4]>, indices: Vec<u32>, sections: Vec<Section>, bones: Vec<Bone>, inverse_bind: Vec<glam::Mat4> }`
  - `SkinnedMesh::from_glb(bytes: &[u8]) -> Result<SkinnedMesh, MeshError>`
  - `enum MeshError { Parse(String), NoSkin, NoPositions, JointOutOfRange { primitive: usize, joint: u16 } }`

- [ ] **Step 1: Failing tests:** synthetic (built in the test with `gltf::json` or a hand-assembled glb): `one_triangle_skinned_mesh_roundtrips`, `rejects_mesh_without_skin` → `NoSkin`, `rejects_joint_index_out_of_range`, `zero_weights_are_rejected_or_normalised` (pick one rule, document it, assert it; weights summing to 2 are normalised to 1). Real (local, skip with reason): `makoto_body_matches_mesh_json` loads `SK_PC0051_C002.glb` and asserts 166 bones, 19762 vertices and 25746 triangles for the combined sections (or the per-section sums the glb actually has; read `SK_PC0051_C002.mesh.json` for the expected counts) and that the section materials include the three names above.
- [ ] **Step 2: Run** `cargo test -p p3r-data mesh` → FAIL.
- [ ] **Step 3: Implement** with the `gltf` crate: merge primitives of the one skinned mesh in order, record one `Section` per primitive with the material name, read `bind_local` from node transforms.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(data): skinned mesh reader`.

### Task 3: Animation clips

**Files:** Create: `crates/p3r-data/src/anim.rs`; modify `lib.rs`

**Interfaces:**
- Produces:
  - `struct Transform { translation: glam::Vec3, rotation: glam::Quat, scale: glam::Vec3 }`
  - `struct Clip { pub duration: f32, pub fps: f32, pub tracks: std::collections::HashMap<String, Track> }`; `struct Track { translation: Vec<(f32, glam::Vec3)>, rotation: Vec<(f32, glam::Quat)>, scale: Vec<(f32, glam::Vec3)> }`
  - `Clip::from_glb(bytes: &[u8]) -> Result<Clip, AnimError>`
  - `Clip::sample(&self, bone: &str, t: f32) -> Option<Transform>` (clamps `t` to `[0, duration]`; linear for translation and scale, normalised slerp for rotation; `None` when the bone has no track)
  - `Clip::looped(&self, t: f32) -> f32` (wraps into `[0, duration)`)
  - `enum AnimError { Parse(String), NoAnimation }`

- [ ] **Step 1: Failing tests:** synthetic `linear_translation_midpoint`, `slerp_halfway_rotation`, `time_is_clamped_not_wrapped`, `looped_wraps`, `missing_bone_is_none`, `track_with_single_key_is_constant`; real (skip with reason) `item_loop_has_201_frames_at_30fps` asserting `duration ≈ 6.6667` and that bone `Root` and `Jnt_C_Head_00` have tracks, and `item_start_duration_is_101_frames`.
- [ ] **Step 2: Run** `cargo test -p p3r-data anim` → FAIL.
- [ ] **Step 3: Implement** by reading glTF animation samplers by node name; `fps` from `201` frames over `duration`.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(data): animation clip sampler`.

### Task 4: Pose evaluation and CPU skinning

**Files:** Create: `crates/p3r-data/src/pose.rs`; modify `lib.rs`

**Interfaces:**
- Consumes: `SkinnedMesh`, `Bone` (Task 2); `Clip`, `Transform` (Task 3)
- Produces:
  - `struct Pose { pub skin: Vec<glam::Mat4>, pub unanimated: Vec<String> }`
  - `pose_at(mesh: &SkinnedMesh, clip: Option<&Clip>, t: f32) -> Pose` (`None` or bones without a track use `bind_local`; `unanimated` lists their names; `skin[i] = world[i] * inverse_bind[i]`)
  - `skin_positions(mesh: &SkinnedMesh, pose: &Pose) -> Vec<[f32;3]>` (`Σ weight * skin[joint] * position`)

- [ ] **Step 1: Failing tests:** synthetic `bind_pose_reproduces_positions` (2-bone chain, no clip, max error 1e-5), `root_rotation_rotates_everything` (clip rotating Root by 90° about Y moves every vertex accordingly), `missing_track_is_reported_not_hidden` (`unanimated` contains the bone), `nan_free_for_zero_scale_bone`; real (skip with reason) `bind_pose_extents_match_mesh_json`: bounding box of `skin_positions` at bind has sorted extents within 1% of the ratios in `SK_PC0051_C002.mesh.json` `bounds` (unit and axis conventions differ, so compare sorted extent ratios, and record the measured scale factor in the test output), and `item_loop_pose_moves_head` (head vertex position differs between t=0 and t=2 s).
- [ ] **Step 2: Run** `cargo test -p p3r-data pose` → FAIL.
- [ ] **Step 3: Implement** world transforms by walking `bones` in index order (parents precede children; assert this and error otherwise).
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(data): pose evaluation and cpu skinning`.

### Task 5: Silhouette toolkit

**Files:** Create: `crates/p3r-golden/src/{camera,raster,fit}.rs` (fit is Task 6); modify `lib.rs`, `Cargo.toml` (glam)

**Interfaces:**
- Produces:
  - `struct Camera { position: glam::Vec3, yaw_deg: f32, pitch_deg: f32, roll_deg: f32, fov_y_deg: f32 }`; `Camera::project(&self, p: glam::Vec3, width: u32, height: u32) -> Option<[f32; 2]>` (pixel coordinates, `None` for points at or behind the camera; right-handed, looking down −Z at zero rotation; this convention is ours and is recorded in the output, not claimed to be the game's)
  - `struct Mask { width: u32, height: u32, bits: Vec<bool> }`; `Mask::from_luma_threshold(img: &Rgb8Image, region: Region, min_luma: u8) -> Result<Mask, MetricError>`
  - `rasterize(tris: &[[[f32;2];3]], width: u32, height: u32) -> Mask` (pixel centres, either winding, zero-area triangles skipped)
  - `iou(a: &Mask, b: &Mask) -> Result<f64, MetricError>` (`SizeMismatch` on different sizes; both empty → 0.0)

- [ ] **Step 1: Failing tests:** `point_in_front_projects_to_centre`, `point_behind_camera_is_none`, `fov_changes_screen_size`, `yaw_90_moves_point_off_axis`, `rasterize_unit_square_covers_expected_pixels`, `rasterize_ignores_zero_area`, `either_winding_covers_the_same_pixels`, `iou_identical_is_one`, `iou_disjoint_is_zero`, `iou_size_mismatch_is_error`, `mask_from_luma_selects_bright_pixels_in_region_only`.
- [ ] **Step 2: Run** `cargo test -p p3r-golden camera raster` → FAIL.
- [ ] **Step 3: Implement** with `glam`; rasterise by edge functions over the bounding box.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(golden): camera, rasteriser, mask iou`.

### Task 6: Pose fit experiment

**Files:** Create: `crates/p3r-golden/src/fit.rs`, `docs/reports/m1b-pose-fit.md`, `data/measured/camera-fit.json`; modify `main.rs` (subcommand `fit-pose`)

**Interfaces:**
- Consumes: Tasks 2–5; `Measured` (M0)
- Produces:
  - `struct FitParams { camera: Camera, clip_time: f32, chara_pos: glam::Vec3, chara_yaw_deg: f32 }`
  - `fit(objective: &dyn Fn(&FitParams) -> f64, start: FitParams, steps: &FitSteps) -> FitResult` (coordinate descent: for each parameter try ±step, keep improvements, halve steps until below a floor; deterministic)
  - `struct FitResult { params: FitParams, score: f64, evaluations: u32 }`
  - CLI `p3r-golden fit-pose --pack <dir> --footage <png> --region x,y,w,h --min-luma N --clip <id> --out <json>`

- [ ] **Step 1: Failing tests:** `recovers_synthetic_camera` (render a synthetic triangle mesh with a known camera into a mask, start the fit away from it, assert the recovered position and fov within tolerance and `iou > 0.98`); `fit_is_deterministic`; `objective_is_called_within_budget`.
- [ ] **Step 2: Run** `cargo test -p p3r-golden fit` → FAIL.
- [ ] **Step 3: Implement** `fit` and the CLI. The objective projects the posed mesh through the camera, rasterises it, and returns `iou` against the footage mask.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Experiment A (data-chain check, Skill screen).** Footage frame inside `reference.skill_screen.frames` where Makoto is white; start from the asset values (`CameraPos (0,0,5)`, `CharaPos (6.869,0,0)`, `CharaRot yaw −2`), clip `UIA0004_CampSkillLoop`; fit the rest; record the best IoU, every parameter with its start, step floor and final value, and `--min-luma` with the reason it was chosen. Note which parameters moved far from their asset values: that says whether the table's units or conventions match ours.
- [ ] **Step 6: Experiment B (Item screen, frame 640).** Same method with `UIA0005/0006` (clip time bounded by 60 fps footage versus 30 fps clips, start offset free within the transition window). The silhouette is low-contrast here: choose the region and threshold from the Skill result, state the choice, and judge by IoU only.
- [ ] **Step 7: Stop condition.** If best IoU < 0.80 for an experiment, do not write a fit; add `camera.projection` and/or `camera.item_clip_time` to `data/unknown.json` with what was tried. Otherwise write `data/measured/camera-fit.json` entries (`camera.item.fit`, `camera.skill.fit`) with `sourceFrames`, `method` and the full parameter table.
- [ ] **Step 8: Write** `docs/reports/m1b-pose-fit.md`: results, parameters that did not converge, the coordinate and unit conventions found, and what M1c can rely on. **Commit** `feat: pose fit experiment` and `cargo test --workspace` PASS.

---

## Open items handed to M1c

1. Field of view, aspect handling and projection type: unknown unless the fit recovers them (report Task 6).
2. Whether Item uses the same camera as Top (all-zero rows) or a level camera not in the table.
3. Face and hair meshes (`F000`, `H000`) are read but their attachment to the body pose is only assumed to share `SKEL_Human`; Task 4 reports unanimated bones for each.
4. Materials, textures and shaders for these meshes: Xrd777 `MI_PC0051_*` are named in the mesh, but which tree Camp uses is still `camp.makoto.material_tree`.

## Self-review notes

- Coverage: spec 7 M1 (pose and camera for the reference frame) → Tasks 2–6; spec 5 (measured labelled, unknown on failure) → Task 6 Step 7; spec 8 (skip with reason, golden local) → Tasks 2–4 real tests.
- Types: `SkinnedMesh`, `Clip`, `Pose`, `Camera`, `Mask`, `FitParams` are defined once and used with the same names.
- Risk: the silhouette on the Item screen is low-contrast, so Experiment B may fail its stop condition; the plan treats that as a valid, recorded outcome.
