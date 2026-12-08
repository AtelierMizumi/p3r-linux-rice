# ADR 0003: Hybrid Native Vulkan Shaders for Live `p3r-daemon` Rendering

Date: 2026-12-03. Status: **accepted**.

## Context
M1–M6 proved that the game's extracted DXIL-translated SPIR-V shaders run on the Intel iGPU in `p3r-golden`, while revealing key gaps in `p3r-daemon` live rendering:
1. Unresolved C++ native compose passes (`camp.compose_pass` in `data/unknown.json`: monochrome water backdrop, caustics, hero fade mask, diagonal clip, and hard drop shadow).
2. `CaEyOp` eye pixel shader declaring 2 sampled images where the second image slot was unresolved in the generic `SkinnedDraw` path.
3. `OlOpCamp` outline having 68/80 shader permutations without a single trivial skinned permutation.
4. `SkinnedDraw` rebuilding Vulkan shader modules, descriptor set layouts, and pipelines on every draw call, making 60 fps live rendering impractical on low-power iGPUs, and `ui_pass` running at 1x MSAA without stencil support.

## Decision
Use a **Hybrid Native Vulkan Shader** architecture in `p3r-render` for live `p3r-daemon` rendering:
- **100% Real Extracted Game Assets:** All character meshes (`SK_PC0051_{C002,F000,H000}.glb`), `AnmUI` skeletal clips, textures (`T_PC0051_*`, `CA_UI_CampColorCurve`, `T_UI_Camp_Caustics_00`, `T_UI_Field_Day_Wave_Warp_*`, `T_UI_HeroGaussMask*`, `T_UI_Camp_00_texture`), fonts, audio cues, `PLG`/`SPR` geometry, and DataTables (`DT_CampParamTop`, `DT_CampCharaLookAdjust`, `DT_CampCameraTable`) come directly from the owner's local P3R asset pack.
- **Native GLSL 450 → SPIR-V Shaders:** Implement persistent, cached Vulkan passes (`BackdropPass`, `HeroPass`, and 4x MSAA + Depth/Stencil `UiPass`) using GLSL 450 shaders compiled via `glslc -O` and validated with `spirv-val`, grounded in the extracted UE shader graphs and measured against reference footage.
- **Preserve RE Harness:** Keep `p3r-golden`'s translated DXIL→SPIR-V `draw_skinned` path intact for ongoing reverse-engineering verification.

## Consequences
- **Positive:** Eliminates shape aliasing (4x MSAA), unlocks hardware stencil dual-color cutouts, enables live 60 fps 3D Makoto (body + hair + eyes + outline) and animated water-caustic monochrome backdrop with persistent GPU resource caches and zero per-frame pipeline creation.
- **Negative / Trade-off:** `p3r-daemon` shaders are maintained in GLSL 450 alongside the repo instead of executing raw UE DXIL bytecode directly at runtime; visual fidelity is verified by inspecting real screenshots against reference frames.
