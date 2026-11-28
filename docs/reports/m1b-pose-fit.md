# M1b: Makoto pose fit

Date: 2026-11-28. Outcome: **no camera or clip time is recorded.** The Item fit reached IoU 0.785 (just under the 0.80 stop condition) and, more importantly, did not identify a pose; the Skill fit reached 0.339. Three unknowns stay in `data/unknown.json` (`camera.projection`, `camera.item_clip_time`, `silhouette.footage_segmentation`).

## Correction to an earlier version of this report

The first version said the Item clip "hangs Makoto head-down and large" and blamed the failure on the footage mask alone. Both were wrong. The independent review found, and a test now pins (`parked_props_are_excluded_from_the_silhouette`), that the Item clips move the attachment bones `Jnt_C_AttachRoot_02..07` about 2.8 m away; 13% of the body mesh's vertices (the `CaFiOp` sections and the outline part) follow them. With them included the posed bounds span over 4 m in height; the body alone spans under 1 m, with the head at the top. The first fit was therefore matched against a mesh that included parked props, with a camera framed on that inflated box, and with a render that was not cropped to the mask's region. All three are fixed in the second run below.

## What works (verified)

- `p3r-data` reads the Makoto meshes and Camp clips from the dev pack, poses them, and skins on the CPU. The glb files are in metres, 0.01 of the Unreal centimetre unit to within 1% (extents match `SK_PC0051_C002.mesh.json`). All 166 body bones have a track in the Item loop clip.
- Readers reject hostile glb input with errors (bad accessor, joint, index and animation references, short attribute arrays, non-finite weights) instead of panicking.
- A camera fitted to a mask rendered from the real C002 mesh plus the Item loop clip is recovered (IoU above 0.9) from a start 1 m and 5 degrees of field of view away, using the same staged fit as the CLI. This shows the optimiser can climb back on a self-made mask; it says nothing about footage masks.
- A silhouette cannot separate camera translation from a small yaw, or distance from field of view, so even a good fit would reproduce the frame without giving unique camera parameters.

## Second run (props excluded, render cropped to the region, bounded clip time)

Footage `4d6x1CIgLSc` (1280x720). The mask is the pixels above an Otsu luma threshold inside a region, downsampled to 320x180; scores are the plain IoU at that resolution.

| Experiment | Frame | Clip | Region (x,y,w,h) | Otsu | Mask px | Best IoU | Best starts |
|---|---|---|---|---|---|---|---|
| A, Skill | 310 | `UIA0004 CampSkillLoop`, looped, time bounded to 0..4 | 560,0,540,720 | 128 | 5570 | 0.339 | bbox-close t=2.00 roll=90 = 0.339, bbox-close t=0.00 roll=90 = 0.311, bbox-close t=4.00 roll=90 = 0.309 |
| B, Item | 640 | `UIA0005 CampItemStart`, time bounded to 0..3.33 | 540,80,160,600 | 99 | 1141 | 0.785 | bbox-fit t=1.66 roll=270 = 0.785, bbox-fit t=3.33 roll=270 = 0.782, bbox-close t=0.00 roll=270 = 0.781, bbox-fit t=0.00 roll=0 = 0.781 |

(First run, with the props included and no crop: 0.210 and 0.548.)

What the second run shows:

- **Skill:** the asset-table start (camera `(0,0,5)`, character `(6.869,0,0)` yaw -2, used as metres) scored **0.0** in all six starts: the character landed completely outside the frame, so that start carries no information. The table's units are not established. The experiment did not check the data chain.
- **Item:** four of the top starts, with different rolls (270 and 0) and different clip times (0, 1.66, 3.33 s), all reach 0.77 to 0.785. The score does not discriminate between poses, so it cannot identify one. The mask is only 1141 pixels of thin bright lines (outline and hair highlights).
- The Item loop clip is almost still (the head moves by millimetres between t = 0, 1 and 2 s), so the clip time could not be recovered from a silhouette at this resolution in any case.
- Whether the Skill mask is dominated by white UI bands at the lower right was judged by eye and not measured.

## Other facts found

- `DT_CampCameraTable` has no field of view, aspect or projection. Its Item row is all zeros.
- Footage is 60 fps and the clips 30 fps; the Item Start clip is 101 frames (3.33 s), about 200 video frames.
- The clips animate the `Jnt_C_AttachRoot` bones far from their bind position; whether the game hides those props by visibility or by parking them is not known.

## What M1c can rely on, and what it cannot

Can rely on: mesh, skeleton and clip readers; CPU skinning in metres; `Scene` with prop exclusion; the `fit-pose` tooling as a way to test hypotheses.
Cannot rely on: any camera, field of view or clip time. M1c should judge Xrd777 against Astrea by **rendered-versus-footage comparison** of whole frames (SSIM, per region), and needs the camera from a different measurement (edge or landmark fitting, for example on the face outline) or leaves it as the open unknown.

## Reproduce

```bash
cargo build --release -p p3r-golden
M=Xrd777/Characters/Player/PC0051/Models; A=Xrd777/Characters/Player/PC0051/AnmUI
./target/release/p3r-golden fit-pose --pack ~/.local/share/p3r-desktop/pack-dev \
  --footage <4d6x1CIgLSc>/frames/000640.png --region 540,80,160,600 \
  --clip $A/A_PC0051_UIA0005_BASE_CampItemStart.glb \
  --meshes $M/SK_PC0051_C002.glb,$M/SK_PC0051_F000.glb,$M/SK_PC0051_H000.glb \
  --time-range 0,3.33 --exclude-bones Jnt_C_AttachRoot
# Skill: --footage .../000310.png --region 560,0,540,720 --clip $A/A_PC0051_UIA0004_BASE_CampSkillLoop.glb \
#        --looped --time-range 0,4 --prior 0,0,5,6.869,0,0,-2 --exclude-bones Jnt_C_AttachRoot
```
