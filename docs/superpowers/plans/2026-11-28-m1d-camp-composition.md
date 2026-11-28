# M1d Camera From Footage Without The Compose Pass: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use subagent-driven-development (recommended) or executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Measure the Item-screen camera of Makoto from real footage using only colour-independent evidence (rendered silhouette edges against footage edges, across many frames), and record it only if a held-out test passes.

**Architecture:** The Camp composition chain (tint, hologram layer, camera placement) is not recoverable from the assets (Task 2 audit). So the render is not compared by appearance. Instead a rendered silhouette boundary is scored by how much footage edge strength lies under it, jointly over several Item-screen frames that share one camera, with the clip time tied to the frame number by the known frame rates. Held-out frames and random null cameras decide whether the result is evidence.

**Tech Stack:** Rust workspace (`p3r-golden`, `p3r-render`, `p3r-data`), Vulkan on the Intel iGPU, Python 3 scripts.

**Spec:** `docs/superpowers/specs/` (approved design); earlier work `docs/superpowers/plans/2026-11-28-m1c-render-and-compare.md`, reports `docs/reports/m1b-pose-fit.md` and `docs/reports/m1c-render-compare.md`, ADR `docs/adr/0002-camp-material-tree.md`.

## Status of the original plan

- Task 1 (re-baseline frame 640) and Task 2 (audit of composition materials and camera sources) are **done** (ledger `ledger-m1d.md`). Findings: the Camp composition is not described by the extracted assets; the Item rows of `DT_CampCameraTable` are all zero; `MPC_CampCharaLookAdjust` and its materials belong to Astrea PC0062, not Makoto; `MM_UI_P_Hologram` is a background mask layer. Compose-pass tasks (pack shaders, `Renderer::compose`, compose compare) are **dropped**; the unknowns stay in `data/unknown.json`.
- The tasks below replace them and are numbered from 3.

## Global Constraints

- Nothing is built by eye. Values come from game assets, game shaders, or labelled footage measurements under `data/measured/`. Anything else goes to `data/unknown.json` and is asked about.
- Footage `4d6x1CIgLSc` (1280x720, 60 fps): frames under `~/.local/state/agent-artifacts/p3r-re/2026-11/r2/ground-truth/4d6x1CIgLSc/frames/`, Item screen frames 610..790 (reference frame 640, tolerance 10 frames, from `data/measured/reference-frames.json`). `p3r-ui` is not game footage.
- Clips run at 30 fps and footage at 60 fps (from M1b); the Item Start clip is 101 frames.
- The FOV 37.35 from `BP_Camp_Scene_Capture` is a hypothesis for Camp (`camp.capture_user_screen` is unknown): every fit runs once with FOV locked to it and once free, and both are reported.
- Intel iGPU only. GPU or asset tests skip unless `P3R_REQUIRE_GPU=1` / `P3R_REQUIRE_ASSETS=1`, then fail.
- Test-first (each new test seen failing for the stated reason). No commits (the owner has not authorised any). Thresholds chosen here are recorded in `data/unknown.json` as `render.chosen_constants` entries, not presented as measurements.

## Review Focus

- A render that covers none of the scored region must score "no result", never 0 or a high value (test in Task 3).
- Footage UI edges (list text, bars) far from the character must not raise the score: the band is limited to the rendered silhouette boundary (test in Task 3).
- All fit frames need a clip time inside the clip: the tie `t = t0 + (frame - first)/60` must be clamped or refused, never wrap silently (test in Task 4).
- The held-out frames must be disjoint from the fit frames and the nulls must share the held-out scoring path (test in Task 4).
- The result file is only written when the criterion passes; a failing run writes the unknown, not a camera (test in Task 5).

---

### Task 3: Edge-support objective

**Files:**
- Create: `crates/p3r-golden/src/edges.rs`
- Modify: `crates/p3r-golden/src/lib.rs`

**Interfaces:**
- Consumes: `Rgb8Image`, `Region`, `gradient_image(&Rgb8Image) -> Rgb8Image` from `makoto.rs`.
- Produces: `pub fn edge_support(coverage: &[bool], width: u32, height: u32, footage_grad: &Rgb8Image, region: Region, band_px: u32, shift_px: u32) -> Option<f64>`. `coverage` is the rendered silhouette mask. The score is mean footage gradient over the band of `band_px` around the silhouette boundary minus the mean over the same band shifted by `shift_px` in both axes, divided by the 90th percentile of gradient inside `region`. `None` when the band has no pixel inside `region`.

- [ ] **Step 1: Write failing tests** in `edges.rs`: (a) footage gradient from a filled rectangle, coverage the same rectangle: score > 0.3; (b) coverage shifted by 15 px: score <= 0.05; (c) a bright vertical bar far from the coverage boundary (UI-like) does not change the score by more than 0.02; (d) coverage with no pixel in the region returns `None`.
- [ ] **Step 2: Run** `cargo test -p p3r-golden edges`. Expected: FAIL, function missing.
- [ ] **Step 3: Implement `edge_support`** per the Interfaces (boundary = covered pixels with an uncovered 4-neighbour; band by chessboard distance).
- [ ] **Step 4: Run the tests.** Expected: PASS.

### Task 4: Multi-frame camera fit

**Files:**
- Modify: `crates/p3r-golden/src/makoto.rs`, `crates/p3r-golden/src/main.rs`
- Test: `crates/p3r-golden/tests/camera_frames.rs`

**Interfaces:**
- Consumes: `edge_support` (Task 3), `MakotoAssets::render`, `fit_camera`'s `CamParams`.
- Produces: `pub struct FrameSet { pub frames: Vec<(u32, crate::Rgb8Image)>, pub first_frame: u32 }`; `pub fn fit_camera_frames(assets: &MakotoAssets, r: &Renderer, fit: &FrameSet, held_out: &FrameSet, region: Region, fov_deg: FovMode, centre: Vec3, null_samples: usize) -> Result<FramesFit, MakotoError>` where `FovMode` is `Locked(f32)` or `Free`, and `FramesFit { best: CamParams, fov_deg: f32, t0: f32, fit_score: f64, held_out_score: f64, null_max_held_out: f64, null_samples: usize, per_frame: Vec<(u32, f64)> }`. Clip time for frame `n` is `t0 + (n - first_frame) / 60.0` and an out-of-range time returns `MakotoError`. CLI: `fit-camera-frames --frames A..B --step N --held-out-offset K ...`.

- [ ] **Step 1: Write failing tests** (GPU-gated): footage frames synthesised by rendering a known camera and `t0` at five frames, held-out frames rendered the same way at other frame numbers; the fit recovers the camera centre within 12 px projected error and `t0` within 0.05 s, `held_out_score > null_max_held_out`. A second test: frame numbers whose clip time falls outside the clip return an error. A third: fit and held-out frame sets sharing a frame number are refused.
- [ ] **Step 2: Run** `cargo test --release -p p3r-golden --test camera_frames`. Expected: FAIL, function missing.
- [ ] **Step 3: Implement `fit_camera_frames`**: coordinate descent as in `fit_camera` over the six camera parameters plus `t0` (and FOV when `Free`); objective = mean `edge_support` over fit frames; null cameras scored on held-out frames through the same function.
- [ ] **Step 4: Run the tests on the Intel GPU.** Expected: PASS.
- [ ] **Step 5: Add the CLI subcommand** and run it on the synthetic-footage path to check wiring.

### Task 5: Measure on real footage

**Files:**
- Create: `data/measured/camp-camera-item.json` (only if the criterion passes), `docs/reports/m1d-camera-from-frames.md`
- Modify: `data/unknown.json`

**Interfaces:**
- Consumes: `fit-camera-frames`.
- Produces: criterion and outcome. Criterion, chosen before running and recorded as a chosen constant: held-out score above the best of 200 null cameras, and two fits on disjoint frame halves agree within 5% of camera distance and 2 degrees in each angle.

- [ ] **Step 1: Run** FOV locked at 37.35 and FOV free on frames 612..786 step 6 (fit) with held-out offset 3, region from `data/measured` or the M1c region 560,80,140,620. Expected: JSON with scores for both modes.
- [ ] **Step 2: Run the half-split agreement check** (fit on the first half, then second half, of the fit frames).
- [ ] **Step 3: Apply the criterion.** If it passes, write `data/measured/camp-camera-item.json` with label "measured from footage, edge support", method, frames used, both FOV modes and the null result. If it fails, write nothing there and update `camera.table_semantics` / `camera.projection` in `data/unknown.json` with the numbers.
- [ ] **Step 4: Write the report** stating what was and was not recovered, including that silhouette evidence cannot separate distance from FOV (M1b) and whether the multi-frame tie changed that.

### Task 6: Close M1d

**Files:**
- Modify: `docs/adr/0002-camp-material-tree.md`, `docs/reports/m1c-render-compare.md` (pointer only), `data/unknown.json`

- [ ] **Step 1: Run the whole suite** `P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 cargo test --release --workspace` and `python3 -I scripts/test_audit_camp_compose.py`. Expected: all pass.
- [ ] **Step 2: Update ADR and unknown entries** with the Task 5 outcome, and refresh the handoff.
- [ ] **Step 3: Independent review and one fix pass** per the executing-plans skill.

## Self-Review

- Spec coverage: camera evidence (Tasks 3-5), honest unknowns (Tasks 5-6). Not covered, on purpose: reproducing the Camp composition, the Makoto tint, the outline pass and Astrea Makoto. These need assets or code that the pak does not expose; they stay recorded unknowns.
- Risk: the character region may be too thin for edge support to discriminate (M1b's mask was 1141 px). Task 5 then ends with an unknown, which is an acceptable result.
