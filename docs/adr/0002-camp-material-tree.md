# ADR 0002: Which material tree does Camp use for Makoto?

Date: 2026-11-28. Status: **undecided** (`camp.makoto.material_tree` stays open in `data/unknown.json`).

## Question

Xrd777 and Astrea both ship camp character materials. Makoto's meshes and Camp clips are Xrd777 assets. Is the Camp pass lit by the Xrd777 toon materials (`MM_CH_Camp_OpMk`, `MB_CH_CaBaOp`, ...) or by the Astrea ones (`MM_CH_Camp_OpMk_Astrea`, `MB_CH_OlOpCamp_Astrea`) that `DT_CampCharaLookAdjust` and `MPC_CampCharaLookAdjust` feed?

## What M1c established from the game's own files

- Makoto's Camp meshes (`SK_PC0051_C002/F000/H000`) reference only Xrd777 material instances; all 13 render-relevant instances resolve to Xrd777 base materials. No Astrea Makoto mesh or material instance is in the extract.
- The Xrd777 master `MM_CH_Camp_OpMk` has no parameter collection (its light is the `LightVectorOffset` vector parameter). The Astrea camp material and the Astrea outline material read `MPC_CampCharaLookAdjust`, the collection the Astrea `DT_CampCharaLookAdjust` table feeds. The data-driven per-character look therefore targets Astrea materials; it does not show that Makoto's Camp pass uses them.
- The Xrd777 camp shaders run unmodified on the Intel GPU (see `docs/reports/m1c-render-compare.md`): body, face, hair and clothing sections render with every constant slot sourced.

## Why render-and-compare did not decide it

The Camp scene may be captured into `RT_UI_CampSceneCapture2D` and composited into the screen (blue tint, outlines, UI); whether the Camp screens use that capture at all is not established (`camp.capture_user_screen`). The composition is not reproduced, so the footage and the render differ in polarity and the camera could not be measured on real footage (best held-out score did not beat the null cameras). A comparison that cannot identify the camera cannot rank two shading trees.

## Decision

Keep the question open. The renderer uses the Xrd777 tree because it is the only tree whose meshes, material instances and shaders are available, not because it was shown to be the one Camp uses.

## What would decide it

1. Extract the Astrea camp character material instances for Makoto, if they exist (`Astrea/Characters/...`), and render them with the same harness.
2. Reproduce the composition pass so footage is comparable, then compare the face region of frames 300..500 (Skill) and 610..790 (Item) for both trees.

## Evidence added 2026-11-28 (M1d)

- (Checked in the extracted JSON; the pak index lists no Astrea PC0051 asset.) Astrea `BP_CampCharaModel` instantiates `SK_PC0062_*` (not PC0051); Astrea `MM_CH_Camp_OpMk_Astrea` and `MM_CH_CampOutline_OpMk_Astrea` read `MPC_CampCharaLookAdjust`, which `DT_CampCharaLookAdjust` (Astrea only) feeds.
- Xrd777 `MM_CH_Camp_OpMk` (the tree M1c renders Makoto with) has no MPC reference and no look-adjust parameters.
- No Astrea asset for PC0051 exists in the pak index. Status stays undecided, but nothing found so far supports using Astrea for Makoto.

## M1d outcome (2026-11-28)

The Camp composition is not recoverable from the extracted assets and the camera could not be measured from footage (`docs/reports/m1d-camera-from-frames.md`). The decision stays open; the evidence above favours Xrd777 for Makoto.
