# WGSL Shader Port Plan (ADR-0003 / ADR-0008 Parity)

Phase 1 ports the verified GLSL Camp Menu shaders from `p3r-reload-menu/src/render/shaders/` into WGSL modules here:

- `camp_monochrome.wgsl` — 2D monochrome & gradation backdrop pass (`u_InputScale`, character `gradA`/`gradB`)
- `camp_wave.wgsl` — animated Camp backdrop wave ribbon
- `water_light.wgsl` — `WaterLight_a/b` caustic overlay for `Layer::Background` on `Primary Output`
- `chara_cartop.wgsl` — `CaRtOp` (`MM_CH_Camp_OpMk`) screen-aligned backdrop cutout (`uBackdropTex`, zero Fresnel rim, zero directional `N·L`)
- `chara_caop.wgsl` — `CaBaOp` / `CaFiOp` / `CaEyOp` flat graphic & bleached skin/costume variants (`F_camp(PC000x)`)
- `chara_olop.wgsl` — `OlOpCamp` `BackSide` inward/outward normal outline (`uOutlineSign = +1`)
