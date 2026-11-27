# Primary-Source Research: Persona 3 Reload UI Architecture, Root-Cause Bug Audit, and Graphics Craft

- **Date:** 2026-11-28
- **Status:** Accepted Baseline for Phase 2 UI Spec & Prototype
- **Target Repo:** `p3r-linux-rice` (`crates/p3r-shell`)
- **Primary Reference Repo:** sibling `../p3r-reload-menu` (`data/measurements/*.json`, `src/screens/*`, `src/render/*`, `src/generated/*`)
- **Extracted Game Assets Root:** `$P3R_EXTRACT_DIR`

---

## 1. Authentic Persona 3 Reload Visual Anatomy (`1920x1080` Logical Space)

Measurements pulled directly from `../p3r-reload-menu/data/measurements/` (`root-layout.json`, `skill-layout.json`, `equip-layout.json`, `item-layout.json`, `stats-layout.json`, `system-layout.json`) and `../p3r-reload-menu/src/generated/` establish exact pixel geometry rather than visual guesswork:

### 1.1 Shared 6-Pass Camp Backdrop Pipeline (`src/screens/shared/backdrop.ts`)
Rendered back-to-front before the 3D hero and UI layers:
1. `backdrop-monochrome` (`MI_UI_P_Monochrome`): `u_InputScale = 0.36`, `u_Contrast = 0.0`, `CA_UI_CampColorCurve` row 0 (`0.5 / curveH`).
2. `backdrop-grad-a`: vertical normal-blended gradient `#FFFFFF` (`A=0`) → `#0067F0` (`A=255`).
3. `backdrop-grad-b`: additive vertical gradient `#0CC9FF` (`A=128`) → `#808080` (`A=0`).
4. `backdrop-water-b` + `backdrop-water-a`: 30-frame animated `WaterLight` caustics (`UIM_UI_Camp_<Screen>_WaterLight_{a,b}_00..29`) stepped at `NamiOneFrame = 5`, blurred with separable Gaussian `waterBlurRadiusPx = 7.0`, additive composited with `waterLightOpacityScale = 2.5`.
5. `backdrop-wave`: additive `MM_UI_Camp_Wave` (`waveColorScale = 0.1`, `waveOpacity = 0.12`) warping `T_UI_Field_Day_Wave_Warp_{00,01}` and `T_UI_Camp_Caustics_00`.
6. `backdrop-hologram-blit`: `MI_UI_P_CampHologram` (`hologramAlpha = 0.35`, masks `T_UI_HologramMask_{A..D}_00_Alp.png`) into `BACKDROP_FINAL_TARGET`, which is also bound into the 3D character shader for `CaRtOp` cutouts.

### 1.2 Real Extracted Typography (`$P3R_EXTRACT_DIR/raw/fonts/Xrd777/Font/`)
- **Primary UI Font:** `FOT-SkipPro-E.otf` (`legacyFontSize: 28`), paired with `Font_FOT-SkipStd-E.otf` and geometric display font `Amrys-Medium.otf` (`legacyFontSize: 27`). Loaded natively into `cosmic-text`.
- **Canonical Sizes (`1920x1080`):**
  - Primary list / menu rows: **`31–32 px`** (`rowPitchY = 56 px`, `rowHeight = 58 px` in `Skill`/`Item`; `rowPitchY = 100 px`, `rowHeight = 88 px` in `Equip`)
  - Party strip / tab titles: **`27–31 px`** (`partyPanel.startY = 114`, `rowPitchY = 90`, `barRightTopX = 838`, `barRightBotX = 824`)
  - Info / description copy: **`26–28 px`**, line height **`34–38 px`**
  - Sub-labels / metadata: **`22 px`**
  - Bumper giant outline glyphs (`L`/`R`): **`72 px`**
  - Diagonal row cascade slant: `rowPitchX = -8 px` (`Skill`) and `slantStepX = -9 px` (`Item`), with scrollbar `skewX = -40 px`.

### 1.3 Core Structural Polygons & Contrast Grammar (`1920x1080`)
- **Root Screen (`root-layout.json`):**
  - Full-height left white edge & diagonal wedge: `leftWhiteStrip = [0, 0, 225, 0, 225, 1080, 0, 1080]`, `leftWhiteWedge = [0, 0, 952, 0, 260, 1080, 0, 1080]`.
  - Top-left telemetry card: `(168, 56)`, `254x99`, white fill with `2px` black border.
  - Fanned display menu (`menuGroupOrigin = (898, 396)`): individually tilted & staggered rows (`-28°` to `+10°`), **stencil-split active cursor** (white triangle over pink `#F92DB4` shadow triangle; text outside the white triangle renders Black `#000000` while pixels inside invert cleanly to Selected Red `#FC0000`).
- **List Screens (`Skill` / `Item` desktop launcher layout):**
  - Top full-width header wedge `[0, 0, 1920, 0, 1920, 203, 0, 203]` hosting category switchers (`L/R`) and `zwp_text_input_v3` (`fcitx5`) search input.
  - Left pinned-app bars (`0..836` tapering `836 -> 822`) on full-bleed dark `#000000`/`#0C1F5B` strips.
  - Right overflowing list cursors (`cursorLeftX = 1058..1920`), pure white fill (`#FFFFFF`) with black text (`#000000`) and a **`4–6 px` red `#FC0000` top accent border**.
- **Measured Easing Curves (`data/measurements/anim-*.json`):**
  - `CurveUp2` (primary snap-in): Hermite spline with tangents `m0 = 2.2403`, `m1 = 0.4957`.
  - `CurveUp1`: power-out `1 - (1 - t)^1.155`.
  - `CurveUp3`: cubic Bezier (`p1 = 0.5381`, `p2 = 0.8162`).
  - Staggered reveals: `enterMaskFrames = 18` (`60 fps`), per-row `interval = 1–2 frames`.

---

## 2. Root-Cause Diagnosis of Prior `p3r-shell` Visual Defects

1. **Upside-Down Frozen Screencopy Backdrop:**
   - Verified in `wgpu-hal` (`src/vulkan/command.rs:859-866`) that Vulkan negative viewport height + `0.5 - y * 0.5` UVs in [camp_monochrome.wgsl](../../crates/p3r-shell/shaders/camp_monochrome.wgsl) and [blit_backdrop.wgsl](../../crates/p3r-shell/shaders/blit_backdrop.wgsl) are strictly Y-preserving.
   - Verified in upstream `niri 26.04` (`src/niri.rs:1741-1744, 5374, 5404`) that nested `"winit"` outputs publish `wl_output::Transform::Flipped180` while emitting `wlr-screencopy` with `Flags::empty()` (`y_invert = false`).
   - [capture.rs](../../crates/p3r-shell/src/capture.rs) ignored `wl_output::Transform`, writing inverted rows into GPU memory. **Fix:** compose `output_state.info(&out).transform` with `Flags::YInvert` inside `capture.rs` (never break bare-metal `Transform::Normal` by mutating shaders).
2. **`PC0051` Camera Framing & Pose Mismatch:**
   - Ground-truth `CampTopLoop` intentionally places Makoto diving head-down (`Root` `-90°` X + tilted center bone).
   - However, [gpu.rs](../../crates/p3r-shell/src/gpu.rs) derived `vfov` from raw window aspect (`0.93` on an un-proportioned nested tiling tile instead of `16:9`), inflating `VFOV` from `21.52°` to `39.83°` and shrinking Makoto to ~half vertical height without the white diagonal contrast wedge behind `CaRtOp`.
   - **Fix:** lock 3D `VFOV = 21.52°`, run headless tests at a true `16:9` viewport (`gamescope --backend headless -W 1920 -H 1080`), add `leftWhiteWedge` behind Makoto, and bake all 6 screen-specific `PC0051` poses (`CampTopLoop`, `CampSkillLoop`, `CampequipLoop`, `CampItemLoop`, `CampSTATUSLoop`, `SYSTEMTOPLOOP`) plus `camera.rows` matrices.

---

## 3. Low-Level GPU Rendering & Hardware Portability Stack

- **GPU Glyph Atlas (`glyphon 0.12.0`):** Aligns directly with workspace `wgpu 30.0`, `cosmic-text 0.19`, and `etagere 0.3` ([docs.rs/glyphon](https://docs.rs/glyphon)). Once typed/menu glyphs are packed into the GPU atlas, list sliding and `CurveUp2` transforms incur zero CPU glyph re-rasterization per frame; newly entered CJK/Vietnamese characters via `zwp_text_input_v3` are shaped on CPU once on commit/preedit change.
- **Instanced UI Geometry + Analytic SDF Anti-Aliasing (`fwidth` + `smoothstep`):** Following the unit-quad instanced GPU architecture described by Zed GPUI ([zed.dev/blog/videogame](https://zed.dev/blog/videogame)), skewed ribbons, triangles, and `4–6 px` red borders render directly on GPU without per-frame CPU pixel loops. Analytic AA on 1× targets avoids MSAA 4× framebuffer resolve bandwidth overhead on shared-memory Gen 9.5 iGPUs such as ThinkPad X280's Intel UHD 620 ([Vulkan MSAA](https://docs.vulkan.org)).
- **Screencopy Path Decision:** While zero-copy `wlr-screencopy` DMA-BUF import via `VK_EXT_external_memory_dma_buf` ([Khronos spec](https://registry.khronos.org/vulkan/specs/latest/man/html/VK_EXT_external_memory_dma_buf.html)) + `wgpu-hal` ([docs.rs/wgpu-hal](https://docs.rs/wgpu-hal)) is standardized, its unsafe `DRM_FORMAT_MOD` + `sync_file` complexity across Iris Xe / Hasvk / RADV / NVIDIA is unnecessary for a 1-shot capture already benchmarked at **`7.32 ms`** via `wl_shm`. v1 standardizes `wl_shm` + `wl_output::Transform` normalization, keeping zero-copy DMA-BUF as an optional future optimization for 4K+.

---

## 4. Multi-Resolution Scaling Rules (`768p` → `4K`, Zero Letterboxing)

Full-bleed layers (monochrome backdrop, `WaterLight`, edge-anchored diagonal wedges) cover physical output dimensions `W × H` edge-to-edge; interactive UI panels and the 3D stage scale uniformly by `s = min(W / 1920, H / 1080)` with locked `VFOV = 21.52°` and a readable floor `font_px = max(14.0, base_px * s)`:

| Output | Aspect | Scale `s` | List (`31px`) | Desc (`27px`) | Safe Offset |
|---|---|---:|---:|---:|---|
| `1366×768` (ThinkPad X280) | `16:9` | `0.7111` | `22.0 px` | `19.2 px` | `(0, 0)` |
| `1920×1080` (Canonical) | `16:9` | `1.0000` | `31.0 px` | `27.0 px` | `(0, 0)` |
| `1920×1200` | `16:10` | `1.0000` | `31.0 px` | `27.0 px` | `(0, +60)` |
| `2560×1440` | `16:9` | `1.3333` | `41.3 px` | `36.0 px` | `(0, 0)` |
| `3440×1440` | `21:9` | `1.3333` | `41.3 px` | `36.0 px` | `(+440, 0)` |
| `3840×2160` | `16:9` | `2.0000` | `62.0 px` | `54.0 px` | `(0, 0)` |

---

## 5. Approved Desktop Design & Cross-Stack Visual Sync Architecture

1. **Q1 — `Super` Opens Root Menu (`000200.png`):** Pressing `Super` reveals full-bleed `01 MAIN`, Makoto `CampTopLoop`, and tilted 5-item menu (`SKILL / EQUIP / ITEM / STATUS / SYSTEM`); typing any character immediately transitions (`CurveUp2`, `180 ms`) into `SKILL` with the typed letter preserved in search/IME.
2. **Q2 — `SKILL` Uses `Item`-Style Wide Frame (`000650.png`) + Evoker Crosshair (`000320.png`):** Top `0..1920 × 203` white header (`L/R` category + `fcitx5` search), left pinned-app bars (`0..836`), inverted Makoto holding his Evoker at `(948, 256)` with 4 long razor-tapered diagonal white crosshair beams (`UIM_UI_Camp_Skill_Gun_Loop` subtle drift + `+18° CW` `CurveUp2` pulse on switch), right `-9 px/row` slanted list (`1058..1920`) with white/red-top-border cursor and `-40 px` skewed scrollbar. All menu rows obey strict single-line `single_line_hover_marquee` overflow scroll (`64 px/s` on hover/selection).
3. **Q3 — Full 5-Screen Desktop Mapping:** `SKILL` (Apps + `fcitx5`), `EQUIP` (Quick Settings: Audio/Display/Wi-Fi/BT/Hardware Tier), `ITEM` (`NOW PLAYING` MPRIS + `CLIPBOARD` `cliphist`), `STATUS` (`-11.45°` telemetry + Niri workspaces), `SYSTEM` (Character switch, Tier, Niri reload, Exit, Suspend).
4. **Q4/Q5 — 6 Poses & Low-Spec `Lite` Mode:** All 6 `PC0051` poses baked into one `PC0051.p3rbin` (`0 MB` extra VRAM); `Lite` (ThinkPad X280) renders background static (`0 FPS`) and keeps 3D overlay clean at `30 FPS` with Analytic AA (optional 2D static cut-out toggle).
5. **Cross-Stack Sync (`p3r-visual-sync` skill + `data/p3r-ui-contract.json`):** Any visual/VFX improvement made in `p3r-reload-menu` syncs declaratively into `data/p3r-ui-contract.json` (`scripts/sync-p3r-contract.py`) and is verified visually via `gamescope` `1920×1080` + `scripts/inspect-shot.py` 1:1 ROI crops and keyframe contact sheets.
