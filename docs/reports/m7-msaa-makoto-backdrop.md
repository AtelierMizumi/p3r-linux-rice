# Milestone 7 Report — 4x MSAA, Water-Caustic Backdrop & Live 3D Makoto Rendering

## 1. Overview
Milestone 7 (M7) resolves the rendering quality and visual authenticity gaps identified after M6 by introducing hardware 4x MSAA, an extracted-asset cobalt water-caustic backdrop pipeline, live 3D Makoto Yuki (`PC0051`) cel-shaded rendering inside `p3r-daemon`, bone-projected Evoker crosshair targeting on the Skill screen, and an Adaptive Motion Budget (`Full` / `Balanced` / `Reduced`).

Architectural decisions and domain terms established in M7:
- `GLOSSARY.md`
- `docs/adr/0003-hybrid-native-vulkan-shaders.md`
- `docs/adr/0004-ergonomic-navigation-and-pointer.md`

## 2. Implemented Subsystems

### 2.1 Asset Pack & Data Parsers (`data/pack-recipe.json`, `p3r-data`)
- Extended `data/pack-recipe.json` with 28 M7 entries (`160` entries total; M6 dev pack backed up to `~/.local/share/p3r-desktop/pack-dev.before-m7`).
- Added `CampCharaLookAdjust`, `CampCharaLookAdjustEntry`, `CampCameraTable`, and `CampCameraRow` in `crates/p3r-data/src/ui_tables.rs`.
- Added 8-bit `Grayscale` and `GrayscaleAlpha` PNG decoding in `crates/p3r-data/src/texture.rs` (required by `T_UI_Field_Day_Wave_Warp_00` / `_01`).
- Added shared `bone_worlds()` alongside `pose_at()` in `crates/p3r-data/src/pose.rs` for direct world-space skeletal joint projection without redundant `inverse_bind` inversion.

### 2.2 4x MSAA, Depth/Stencil & Mipmaps (`crates/p3r-render`)
- Extended `Renderer` (`target.rs`) to negotiate up to `SampleCountFlags::TYPE_4` MSAA (`D24_UNORM_S8_UINT` / `D32_SFLOAT_S8_UINT`) and mipmap blit support on Intel Iris Xe (`0x8086`).
- Extended `UiPass` (`ui_pass.rs`) and `PresentTarget` (`present.rs`) with MSAA color/depth-stencil attachments, `ResolveModeFlags::AVERAGE`, `StencilMode`, linear mipmap generation on UI atlases, and GPU-resident external view registration (`register_external_ui_view` / `unregister_external_ui_view`).

### 2.3 Native Vulkan Shaders & `BackdropPass` (`crates/p3r-render`)
- Authored and compiled 10 GLSL 450 -> SPIR-V shaders via `scripts/build-ui-shaders.sh` (`glslc -O` + `spirv-val`, 0 errors):
  - `fullscreen.vert`, `backdrop_mono.frag`, `backdrop_water.frag`
  - `chara_toon.vert`, `chara_toon.frag`, `chara_outline.vert`, `chara_outline.frag`, `chara_blit.frag`
  - `ui.vert`, `ui.frag`
- Implemented `BackdropPass<'r>` (`backdrop_pass.rs`) converting the compositor desktop snapshot via `CA_UI_CampColorCurve` + Laplacian ink edge detection into `RT_BackdropMono`, then layering `T_UI_Field_Day_Wave_Warp_00/01`, `T_UI_Camp_Caustics_00`, and `T_UI_HologramMask_A_00_Alp` into `RT_BackdropFinal` (`BACKDROP_FINAL_UI_ID`).

### 2.4 Live 3D Makoto `HeroPass` (`crates/p3r-render/src/hero_pass.rs`)
- `HeroAssets::load` loads `SK_PC0051_C002`, `SK_PC0051_F000`, `SK_PC0051_H000`, `MI_PC0051_*` material parameters, and `T_PC0051_{C002,F000,E000}_00_Col` + `T_CH_{White,Black}_00_Col`, stripping triangles heavily weighted to `Jnt_C_AttachRoot*`.
- Renders 4x MSAA cel-shaded `CaBaOp`, screen-aligned `CaRtOp` backdrop cutouts, flat `CaFiOp`, unbleached `CaEyOp` iris, and front-culled extruded `OlOpCamp` outlines into `RT_Hero` -> resolve -> `chara_blit.frag` linear-to-sRGB pass (`RT_HeroFinal` at `HERO_FINAL_UI_ID`).
- `HeroPass::project_bone_to_canvas` projects Makoto's Evoker hand bone (`Jnt_L_AttachHand01_00` / `Jnt_L_Hand_00`) into canvas space to drive `CrosshairParams.anchor` on the Skill screen.

### 2.5 Adaptive Motion Budget & Daemon Wiring (`p3r-actions`, `p3r-ui`, `p3r-daemon`)
- Added `MotionMode` (`Full`, `Balanced` [default for live daemon], `Reduced`) persisted to `~/.config/p3r-desktop/settings.json` (`default_settings_path`, `load_motion_mode`, `save_motion_mode`) and exposed in Config `Display` detail (`ConfigCommand::SetMotionMode`).
- Updated `FramePolicy` (`policy.rs`) with `BALANCED_BOOST_WINDOW = 1.5s` (`60 fps`), ambient (`30 fps`), and `BALANCED_SLEEP_WINDOW = 3s` (`0 fps` sleep until input), while guaranteeing `0` frames whenever hidden.
- Wired `CampStageAssets`, `BackdropPass`, `HeroPass`, and `project_evoker_canvas` into `p3r-daemon/src/app.rs` and `examples/preview_offscreen.rs`.

## 3. Visual Inspection & Fixes Caught
All four 1920x1080 M7 renders (`out/m7-root.png`, `out/m7-skill.png`, `out/m7-system.png`, `out/m7-config.png`) were generated via `preview_offscreen` and inspected directly:
- **Fix 1 (Mesh Winding):** Initial render used `FrontFace::CLOCKWISE`, culling Makoto's front faces and leaving outline backfaces on top; switched `HeroPass` pipelines to `FrontFace::COUNTER_CLOCKWISE`.
- **Fix 2 (`CaBaOp` Fill & `HeroGaussMask` Fade):** Extracted `MI_PC0051_*` parameters carry `FillColor = [0.5, 0.5, 0.5, 1.0]` as a default slot value and `T_UI_HeroGaussMask*` alpha erodes the silhouette when applied as `1.0 - mask.a`. Removed the `FillColor` override from `CaBaOp` and defaulted `HeroBlitParams::mask_strength = 0.0`, restoring vivid cel skin, electric cyan `#00E7F8` bangs, eyes, and `CaRtOp` cutouts.
- **Fix 3 (`skill:scrim` Veiling):** Filtered legacy `skill:scrim` (`[9, 18, 48, 165]`) in `p3r-daemon::screens::build_skill_items` (keeping `p3r-ui` unit tests unchanged) so Makoto and the water caustics render unobscured on Skill.

Note: Root label sprites (`STATS`, `SOCIAL LINK`, `CALENDAR`, `SYSTEM`) still reference `T_UI_Camp_12_texture` sprites `1041..1045`; switching all 9 Root labels to crisp `T_UI_Camp_00_texture` sprites `15..23` + hardware stencil dual-color label cutouts is scoped to M8.

## 4. Verification Results
- `bash scripts/build-ui-shaders.sh`: exit `0` (`glslc -O` + `spirv-val` on all 10 shaders).
- `P3R_NO_AUDIO=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 cargo test --release --workspace -- --quiet`: `498` passed across `51` test suites, `0` failed, `0` warnings.
- Nested Niri Wayland + GPU suite (`scripts/in-nested-niri.sh ... cargo test --release -p p3r-daemon -- --test-threads=1 --quiet`): exit `0` on `Intel(R) Iris(R) Xe Graphics (ADL GT2)`.
- Idle / GPU residency checks in nested Niri:
  - `MEASURE_SCREEN=root bash scripts/measure-daemon.sh 10` (`Balanced`): `cpu_ticks_delta = 0`, `drm_engine_render_ns_delta = 0`, `nvidia_device_fds = 0`, `frames_before_window = 39`, `frames_presented_delta = 1`.
  - `P3R_MOTION_MODE=reduced MEASURE_SCREEN=root bash scripts/measure-daemon.sh 5`: `frames_presented_delta = 0`, `cpu_ticks_delta = 0`, `drm_engine_render_ns_delta = 0`, `nvidia_device_fds = 0`.
  - Hidden check (`show` -> 1.5s [`67` frames] -> `hide` -> 3s): `delta = 0`, `nvidia_fds = 0`.

## 5. Code Review Fixes (`deep-thinker` Diff Audit)
- Un-premultiplied `chara.rgb` by `chara.a` in `crates/p3r-render/shaders/chara_blit.frag` before straight-alpha drop shadow blending and `UiPass` `Blend::Alpha` compositing, eliminating dark MSAA silhouette halos.
- Added unconditional `UNDEFINED -> COLOR_ATTACHMENT_OPTIMAL` transition on `rt_hero_resolved` before Pass 1 when `msaa_samples == TYPE_1`, explicit `MAX_BONES_PER_MESH` bounds check, and `unregister_external_ui_view` before target destruction on resize in `hero_pass.rs` / `backdrop_pass.rs`.
- Deferred `BackdropPass::render`'s `register_external_ui_view` until after `submit_one_shot` succeeds and clamped `extent` to `>= 1`.
- Highlighted active subrow (`Brightness` vs `Motion Budget`) + updated hints in `crates/p3r-ui/src/config.rs`, made `save_motion_mode` atomic via temp file + rename with empty `XDG_CONFIG_HOME` filtering in `crates/p3r-actions/src/settings.rs`, and eliminated redundant `read_all_settings` spawns on `SetMotionMode` in `crates/p3r-daemon/src/app.rs`.
- Re-verified `bash scripts/build-ui-shaders.sh`, `cargo run --release --example preview_offscreen -p p3r-daemon -- out` + screenshot inspection (`m7-root.png`, `m7-skill.png`, `m7-config.png`), and `P3R_NO_AUDIO=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 cargo test --release --workspace -- --quiet` after the final edit.
