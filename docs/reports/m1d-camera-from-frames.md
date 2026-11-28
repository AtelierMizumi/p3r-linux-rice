# M1d: camera from several Item-screen frames

Date: 2026-11-28. Outcome: **no camera is recorded.** The pre-set criterion fails: the two halves of the fit frames give different cameras, and a camera fitted on the first half scores below the null cameras on held-out frames.

## Why the compose route was dropped

The audit (`data/camp-compose-audit.json`, `scripts/audit-camp-compose.py`) found that the extracted assets do not describe the Camp composition: `RT_UI_CampSceneCapture2D` is referenced only by `BP_Camp_Scene_Capture` and by the Configuration screen's `Draw Hero Cap` (native `UIDrawBaseActor` calls); `MM_UI_CampCustomStencil`, `MI_UI_P_Monochrome`, `MI_UI_P_CampHologram`, `MM_UI_Camp_Wave` and `RT_UI_Camp_Temp0/1/2` have no referencing asset; the Item rows of `DT_CampCameraTable` are all zero. After extracting 32 more assets (`data/extract-lists/m1d-camp-assets.txt`): `MPC_CampCharaLookAdjust` and `DT_CampCharaLookAdjust` feed the Astrea Camp materials, which belong to PC0062 (`BP_CampCharaModel` builds `SK_PC0062_*`), while Xrd777 `MM_CH_Camp_OpMk` (Makoto) has no MPC reference; `MM_UI_P_Hologram` is a background mask layer driven by `DT_CampHologramTable`. Nothing in the assets tints Makoto, so the footage is not compared by appearance.

## Method

`p3r-golden fit-camera-frames`: the rendered silhouette boundary (game shaders on the Intel GPU, coverage from the alpha -1 marker) is scored against footage edges inside region 540,80,160,600 at 640x360 by `edges::edge_chamfer` (for each boundary pixel in the region, distance to the nearest footage pixel with Sobel gradient >= 40, capped at 30 px; score = 1 - mean/30; no score if fewer than 40 boundary pixels fall in the region). One camera (6 parameters) and one clip-time offset `t0` are shared by all fit frames; the clip time of frame n is `t0 + (n - 612)/60`. Held-out frames are disjoint from fit frames. 200 random cameras scored the same way on the held-out frames give the null. Search: six seeds (roll 90 or 270, distance 300/500/800 cm), coordinate descent, at most 40 rounds, confined to the box the null cameras are drawn from (x and y within 200 cm of the character centre, z 150 to 850 cm in front, yaw and pitch within 30 degrees): without the box the corrected descent drifted to a far, tiny silhouette on the synthetic frames (score 0.943 against 0.999 at the truth). All constants (edge threshold, cap, minimum boundary, seeds, steps, tolerances) are chosen, not measured (`render.chosen_constants.m1d`).

Deviations from the plan, ruled in `ledger-m1d.md`: frames 612..780 step 12 with held-out offset 6 (plan: step 6, offset 3), region from M1b (not from `data/measured/`), half-split runs with FOV locked only, no `t0` assertion on synthetic frames.

Synthetic check (`synthetic_frames_recover_the_camera_and_beat_the_null_on_held_out_frames`): frames rendered from a known camera are recovered to 12 px of the character centre and beat the null. Its weaknesses: black background, truth one search step from a seed, 8 nulls.

## Results on `4d6x1CIgLSc`

First version of this report used a descent whose steps halved every round, and a score without a minimum boundary; the independent review showed the "188 degrees of roll" was a seed effect and the null was inflated by tiny silhouettes. Rerun after the fixes (JSON in `~/.local/state/agent-artifacts/p3r-desktop-fresh/2026-11/m1d-runs/`):

| Run | Fit frames | fit | held-out | best null | Distance to centre (cm) | yaw | pitch | roll | t0 (s) | FOV (h) |
|---|---|---|---|---|---|---|---|---|---|---|
| FOV locked, all | 15 | 0.968 | 0.970 | 0.853 | 652 | -3.8 | 4.0 | 88.2 | 0.45 | 37.35 |
| locked, first half | 7 | 0.974 | 0.975 | 0.852 | 794 | -0.5 | 4.0 | 90.2 | 0.63 | 37.35 |
| locked, second half | 8 | 0.975 | 0.813 | 0.850 | 676 | -0.1 | 4.1 | 89.0 | 0.23 | 37.35 |
| FOV free, all | 15 | 0.964 | 0.965 | 0.853 | 580 | 0.0 | 4.0 | 89.0 | 0.51 | 31.72 |

Criterion (set before the runs, applied by `p3r-golden camera-criterion`): every run's held-out score above its best null with no held-out frame missing, and the two halves' cameras within 5 % in distance and 2 degrees per angle. Output of the gate: `second: 1 held-out frame(s) have no result`; `second: held-out 0.8128 does not beat the best null 0.8503`; `halves disagree in distance: 794 against 676 cm`. **Not met; no camera is recorded.**

- The second-half held-out mean (0.813) is pulled down by one held-out frame without a result (floored to -1); the other 13 frames score 0.83 to 0.98 (`heldOutPerFrame`).
- Roll, yaw and pitch of the three FOV-locked runs agree within 1.2 degrees of roll, 3.7 of yaw and 0.1 of pitch (the free-FOV run: roll 89.0, yaw 0.0, pitch 4.0) (the pitch values sit on the search lattice and are not independent measurements). Distance does not agree: 652, 794, 676 cm. That is the distance-against-FOV ambiguity M1b described; the free-FOV run moves to FOV 31.7 and 580 cm at an equal score (0.965 against 0.970). This is an observation, not a result: the criterion was not written for angles alone, and a new angle-only criterion would have to be fixed before running on other frames.
- `t0` ranges from 0.23 to 0.63 s across runs; the Item clip is nearly still, so it is not identified.
- Held-out frames are interleaved with fit frames on a nearly still clip, so they are not independent evidence.

## What this does not show

- The score still has a floor near 0.85 for random cameras on this footage: a held-out score of 0.97 shows the silhouette boundary lies near footage edges, not that the camera is the game's camera.
- Nothing says the Camp camera's FOV differs from the blueprint's 37.35; the fits cannot tell.
- `T_UI_HeroGaussMaskItem` (1280x720, alpha 0..255, mean 170.1) is a screen-space mask in the assets whose role is unknown (`camp.hero_gauss_mask`); it was not compared with the footage.

## Consequences

- `data/measured/camp-camera-item.json` is not written. `camera.footage_fit`, `camp.compose_pass` and `camp.capture_user_screen` stay unknown.
- A better score would penalise footage edges that the render does not explain, which needs a character mask from the footage that is measured, not drawn; or use of `HeroGaussMask` once its role is known.

## Speed

The first runs took 8 to 15 minutes each, one thread, with the GPU idle. After caching (vertex streams and indices, GPU textures and buffers, Vulkan pipelines, the footage distance field) and running seeds and null cameras on worker threads, a small fit (frames 612..684 step 24, 6 nulls) went from 325 s to 68 s on one thread and 22 s on eight, under a machine load average above 15, with a byte-identical result JSON (checked for 1 and 8 threads). `--threads` defaults to 8.

## Reproduce

```bash
cargo build --release -p p3r-golden
A=Xrd777/Characters/Player/PC0051/AnmUI
./target/release/p3r-golden fit-camera-frames --pack ~/.local/share/p3r-desktop/pack-dev --data data \
  --clip $A/A_PC0051_UIA0005_BASE_CampItemStart.glb \
  --frames-dir <4d6x1CIgLSc>/frames --first 612 --last 780 --step 12 --held-out-offset 6 \
  --region 540,80,160,600 --fov 37.35 --subset all --null 200 --threads 8 --out all.json
# also --subset first|second; --fov free for the free-FOV run; then:
./target/release/p3r-golden camera-criterion --all all.json --first first.json --second second.json --out data/measured/camp-camera-item.json
```
