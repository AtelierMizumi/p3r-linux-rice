# M1c: Makoto rendered with the game's own shaders

Date: 2026-11-28. Outcome: **the game's skinned toon shaders run on the Intel GPU on real Makoto data with every constant-buffer slot they read sourced; the camera was not recovered from footage and the Xrd777-versus-Astrea question stays open** (`camp.makoto.material_tree`, `camera.projection`).

## What was built and verified

| Piece | Where | Evidence |
|---|---|---|
| Material instance, texture and capture-settings readers | `p3r-data` `material`, `texture`, `capture` | unit tests, real-pack tests (13 Makoto material instances parse; `T_PC0051_C002_00_Col` is 1024x1024 sRGB) |
| Material constant buffer from a master material's expression set | `p3r-data` `material_buffer`, `data/uniform-layouts/*.material.json` | Xrd777 `MM_CH_Camp_OpMk` (16 vec4: 10 vector slots then 16 scalars packed by four) evaluates to the slot values the pixel shader reads; slots that depend on the inferred Add/Sub opcodes are listed (`inferred`) |
| SPIR-V reflection, per-stage descriptor-set remap, uniform-slot read analysis | `p3r-data` `spirv` | real skinned vertex shader: 11 inputs, UBO sizes 2/327/37, texel buffer; pixel shader: six targets, sampler, 2D image; read slots equal the slots found in the decompiled GLSL |
| `spirv-val` / reflection gate when packing | `p3r-pack` | a malformed module fails the build and leaves no pack |
| Vertex stream and bone texel buffer built from what the shader declares | `p3r-render` `mesh_gpu` | roles keyed by the `ATTRIBUTE_n` slot (locations differ between permutations); glb has no second influence set |
| View, Primitive, vertex-factory and Material buffers from known sources only | `p3r-render` `cbuffers` | `missing()` lists any slot a shader reads that nothing fills; the full-Makoto test asserts the list is empty |
| Skinned pipeline with the unmodified game modules, depth, D3D-style flipped viewport, RGBA16F readback | `p3r-render` `skinned` | triangle coverage equals the CPU projection (at most 4 edge pixels differ); a bone translation moves the covered area by the expected number of pixels |
| Whole-Makoto render, per-section materials, parked-prop triangles dropped | `p3r-golden` `makoto` | render covers the character, `unfilled_reads` is empty |
| `render-compare` and `fit-camera` CLIs | `p3r-golden` | region validation; ZNCC and Sobel-gradient helpers unit-tested |

## New facts from the game's files

- The Camp 3D view is a `SceneCaptureComponent2D` (`BP_Camp_Scene_Capture`): perspective, **FOVAngle 37.35** (horizontal), target `RT_UI_CampSceneCapture2D` 1920x1080 RGBA8, SRGB false, clear (0,0,0,0), `CaptureSource = SCS_FinalToneCurveHDR`, scene alpha written. This removes the field of view as an unknown.
- Xrd777 camp materials: `MI_*_CaBaOp` use `MB_CH_CaBaOp`, whose master is `MM_CH_Camp_OpMk`; the CaBaOp pixel shader writes all colour to target 0 (targets 1-5 are zero). The other bases (`CaRtOp`, `CaFiOp`, `CaFiOpTxRs`, `CaEyOp`) have their own shader maps and expression sets (translated with dxil-spirv, selected by the rules in `scripts/select-shaders.py`).
- `PC0051` hair uses `T_CH_White_00_Col`; clothing and `CaFiOp` slots sample `T_CH_DummyBC7_00_Col` or nothing.
- The Xrd777 camp master has no parameter collection; the Astrea camp and outline materials read `MPC_CampCharaLookAdjust`.

## What did not work

Camera recovery on real footage (`fit-camera`, frame 640 of `4d6x1CIgLSc`, Item clip at 0.5 s, region 560,80,140,620, 40 random null cameras): best fit score on the upper half 0.202, **held-out lower half undefined** (the best camera's render does not cover it), best null score 0.067. The held-out criterion is not met, so no camera is recorded.

Why: the footage shows Makoto tinted dark blue under UI with outlines; the render shows toon colours on black. The composition pass is not reproduced (`camp.compose_pass`). The optimiser itself is sound: on footage rendered by the same pipeline from a known camera it recovers the character centre within 12 px and beats the null cameras (`synthetic_footage_camera_is_recovered_and_beats_the_null`).

## Open (all in `data/unknown.json`)

`camp.compose_pass`, `camp.capture.output_encoding` (UNORM versus sRGB view is a parameter, not a finding), `render.handedness_and_winding`, `shader.outline_not_rendered`, `shader.permutation_cabaop`, `view.neutral_slots`, `primitive.bounds_and_scale_semantics`, `camp.xrd777.mat.opcodes_05_06`, `mesh.influences_over_4`, `camera.item_clip_time` (0.5 s into the Start clip is a derivation from the footage's screen-entry frame, not a measurement).

## Reproduce

```bash
cargo build --release -p p3r-golden
A=Xrd777/Characters/Player/PC0051/AnmUI
./target/release/p3r-golden render-compare --pack ~/.local/share/p3r-desktop/pack-dev --data data \
  --footage <4d6x1CIgLSc>/frames/000640.png --clip $A/A_PC0051_UIA0005_BASE_CampItemStart.glb \
  --time 0.5 --camera 0,100,500,0,0,0 --encode srgb --regions "face:560,230,140,110" --out out/
./target/release/p3r-golden fit-camera --pack ~/.local/share/p3r-desktop/pack-dev --data data \
  --footage <4d6x1CIgLSc>/frames/000640.png --clip $A/A_PC0051_UIA0005_BASE_CampItemStart.glb \
  --time 0.5 --region 560,80,140,620
```

## After fix pass (M1d Task 1, measured)

`fit-camera` re-run on frame 640 with the corrected shading (normal/tangent, Z-up world, primitive bounds): fit score 0.2025, held-out score undefined (-1.0, the best camera's render does not cover the lower half), best null held-out 0.067, 40 null samples, 453 evaluations. The held-out criterion is still not met; no camera is recorded. Without the composition pass the footage is not comparable (see M1d).
