# Milestone 8 Report — Root VFX, Hardware Stencil Cutouts & Crisp Typography

## 1. Overview
Milestone 8 (M8) upgrades the Camp Root screen in `p3r-desktop-fresh` to full Persona 3 Reload visual fidelity using extracted assets already bundled in `pack-dev` (zero new game file extractions required):
- Crisp typography across all 9 Root menu labels (`SKILL`..`SYSTEM`) sourced uniformly from `T_UI_Camp_00_texture`.
- Hardware-stenciled dual-color selected label cutout (`black` outside `TOP_<ENTRY>_W`, crimson `red` inside).
- Authentic structural layers, entrance choreography (`DT_CampParamTop`), cursor bounce/scale (`UIM_UI_Camp_Cursor_*`), top-left Live Status Badge, bottom-right `COMMAND` + description + KeyHelp, and initial Camp-open `suiteki` water splash.

## 2. Implemented Changes

### 2.1 Pure Root VFX & Animation Logic (`crates/p3r-ui/src/root.rs`, `lib.rs`, `tests/root.rs`)
- Added `ROOT_CRISP_SPRITES` mapping all 9 `RootEntry` variants to `SPR_UI_Camp` indices `15..=23` on `T_UI_Camp_00_texture`, plus `ROOT_CMD_FG_SPRITE = 28`, `ROOT_LINE_FG_SPRITE = 26`, and `ROOT_SUITEKI_START = 140` / `ROOT_SUITEKI_FRAMES = 10` (`140..=149` across `T_UI_Camp_03/04/05_texture`).
- Added `ease_curve_up2`, `evaluate_anim_frames`, `RootAnimClock` (`RootAnimClock::steady()` for `MotionMode::Reduced` and subscreen return), and `RootCursorAnim` (`UIM_UI_Camp_Cursor_In_Bounce`, `UIM_UI_Camp_Cursor_On`, `UIM_UI_Camp_Txt_Cursor_On`).
- Added `root_vfx_scene` emitting:
  - `pre_hero_shapes`: `left_white_strip`, sliding `left_white_wedge` (`siroIta`), `TitleLogo_MAIN` (`[267, 253]`, scale `1.0`), `Top_Num_0` (`[238, -145]`, scale `1.12`), and active `Top_Num_{1..9}` (`[245, 68]`, scale `1.12`).
  - `base_labels` (8 unselected cyan `[117, 230, 255, 255]` + selected black `[0, 0, 0, 255]`), `red_cursor` (`[249, 45, 180, 255]`), `white_cursor`, `selected_red_label` (`[252, 0, 0, 255]`), `badge_shapes`, `suiteki_sprite_index`, and shadowed HUD `TextRun`s.

### 2.2 Zero-Polling Status Badge Reader (`crates/p3r-actions/src/settings.rs`)
- Added `StatusBadgeSnapshot` and `read_status_badge(sysfs_root, runner)` reusing direct `/sys/class/power_supply` battery reading + `wpctl get-volume @DEFAULT_AUDIO_SINK@` + `date "+%a %m/%d  %H:%M"`.
- Sampled only on `Action::Show` and when returning from `Screen::Config` — zero per-frame or idle polling.

### 2.3 Depth Sandwich, Stencil Cutouts & Daemon Wiring (`crates/p3r-daemon/src/{screens.rs,app.rs}`, `examples/preview_offscreen.rs`)
- Split `push_m7_backdrop_and_hero` into `push_m7_backdrop` and `push_m7_hero` so Root renders in exact P3R depth order:
  `BackdropPass` → `pre_hero` (`siroIta` + `TitleLogo_MAIN` + `Top_Num_0X`) → `HeroPass` (Makoto 3D) → `base_labels` → `red_cursor` → `white_cursor` (`StencilMode::WriteRef(1)`) → `selected_red_label` (`StencilMode::TestEqual(1)`) → Status Badge → `COMMAND` + divider rule → `suiteki` splash (`initial_enter` first 20 frames) → `FontSet` text.
- Updated `app.rs` to load `RootVfxAssets`, track `root_initial_enter`, `root_last_selection`, `root_selected_at`, use `RootAnimClock::steady()` under `MotionMode::Reduced`, and keep legacy `build_root_items` intact for backwards-compatible tests.
- Extended `preview_offscreen.rs` with 1920x1080 M8 renders: `out/m8-root-skill.png`, `out/m8-root-system.png`, and `out/m8-root-enter.png`.

## 3. Visual Inspection & Fixes Caught
Direct `read_file` inspection of all three 1080p M8 renders caught and resolved two defects:
1. **True `suiteki` Texture Mapping:** Initial test mapped indices `95..116` (`T_UI_Camp_02_texture`), which contained `"Fortune"` arcana typography (`out/m8-root-enter.png` showed giant white text across the screen). Inspecting the `pack-dev` PNG atlases revealed the genuine cyan/cobalt P3R water droplet splash occupies sprites `140..=149` (`960x948` px each) across `T_UI_Camp_03_texture`, `T_UI_Camp_04_texture`, and `T_UI_Camp_05_texture`.
2. **Bottom-Right HUD Clearance:** Initial `COMMAND` and `root_hint` placement at `x = 1120` overlapped the right corner of `SYSTEM`'s white cursor wedge (`TOP_SYSTEM_W` reaches `x = 1271`, `_R` reaches `1275`). Repositioned `COMMAND`, divider rule, `root_hint`, and `root_controls` to `x >= 1300..1874`, yielding clean clearance on both `SKILL` and `SYSTEM` with zero truncation.

## 4. Verification Results
- `bash scripts/build-ui-shaders.sh`: exit `0`.
- `P3R_NO_AUDIO=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 cargo test --release --workspace -- --quiet`: **`505` passed across `51` test suites, `0` failed, `0` skipped/ignored, `0` warnings**.
- Visually inspected `out/m8-root-skill.png`, `out/m8-root-system.png`, and `out/m8-root-enter.png` via `read_file`: verified sharp `T_UI_Camp_00` labels, dual-color black/red stencil cutout on both `SKILL` and `SYSTEM`, Makoto depth sandwich, top-left Status Badge, clear bottom-right `Command`/hint/controls, and authentic cyan water splash in `m8-root-enter.png`.
- Nested Niri idle & GPU checks (`cargo build --release -p p3r-daemon`):
  - `bash scripts/measure-daemon.sh 10`: `frames_before_window = 3`, `frames_presented_delta = 0`, `cpu_ticks_delta = 0`, `drm_engine_render_ns_delta = 0`, `nvidia_device_fds = 0`.
  - Hidden check (3 s after startup): `f0 = 0, f1 = 0, delta = 0, nvidia_fds = 0`.

## 5. Code Review Fixes (`deep-thinker` Diff Audit)
- **Reduced Motion Pose (`screens.rs`, `app.rs`):** Added `CampStageAssets::steady_elapsed(screen)` so `MotionMode::Reduced` places Makoto directly in his steady loop pose instead of `t ≈ 0` of the entry clip before sleeping at 0 fps.
- **Stencil Black/Pink Cutout Order (`screens.rs`):** Moved the selected entry's black label pass after `white_cursor` (`StencilMode::WriteRef(1)`) with `StencilMode::TestNotEqual(1)`, eliminating the pink `_R` wedge slashing across the black upper strokes of `SYSTEM` / `SKILL`.
- **Error Banner Clearance (`root.rs`):** Gated `root_controls` / `root_controls_shadow` on `desktop_hint.is_some()` so an error banner at the bottom never overlaps bottom-right controls.
- **Minor Edge Cases (`app.rs`, `root.rs`):** Refreshed `status_badge` when returning from either `Config` or `System` (`matches!(last_screen, Screen::Config | Screen::System)`), delayed cursor-on bounce/scale until `white_cursor_wait` elapses on initial enter, and guarded `RootCursorAnim::uim_bounds_at` against empty vertex/anim slices.
