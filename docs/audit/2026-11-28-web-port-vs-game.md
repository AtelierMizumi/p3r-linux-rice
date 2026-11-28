# Audit: deployed `p3r-menu.minhthuan.dev` vs. original game (draft, round 1)

Status: **draft**. Evidence level is marked per item: `[LIVE]` = seen on the deployed page, `[CODE]` = read in the port's source, `[DOCS]` = stated in the port's own gate logs, `[USER]` = reported by the owner, not yet re-verified by me.

Sources used (all inside the allowlist): the deployed page; `p3r-reload-menu` (`docs/re/*`, `docs/reports/*`, `src/*`); `$P3R_EXTRACT_DIR` ground-truth frame `000200.png` and shader dump listing; the six game screenshots the owner supplied.

## 0. Headline finding

The port's own logs say it never matched the game. `docs/re/*-gate-log.md` record SSIM against footage of roughly 0.43 (Skill) and 0.54 (Root) against a 0.97 gate. Every screen is `FAILED-GATE`. The backdrop is documented as "pale cyan instead of royal cobalt". So the problems below are symptoms of a reconstruction that was tuned by hand, not a faithful port of the game's render pipeline.

## 1. Findings per issue the owner raised

| # | Owner's issue | Evidence | What I found |
|---|---|---|---|
| 1 | Water effect is self-made, not the game's | `[CODE][DOCS]` | The port does decompile the real `MM_UI_Camp_Wave` and `MB_UI_2D_Caustics_00` shaders, and loads `UIM_UI_Camp_Top_WaterLight_a/b_00..29`. But the pre-existing audit (`BUG-SHADE-01`) lists four defects: vertex colour and alpha dropped (`colors.fill(1)`), no `VeryWeak1` gaussian blur, no `NamiAlpha` blend, 30 frames hard-stepped every 5 frames. `[LIVE]` Root: the game shows bright caustic highlights across the upper right. The deployed page shows an almost flat wall there. |
| 2 | Root: no party members on the right | `[LIVE]` | Game frame 200 has dark party and student silhouettes at desks (x≈780–1050). Deployed page has almost none. `rg party` in `screens/root/index.ts` returns nothing, so no code path draws them. |
| 3 | Root: items only centred when a party member is present | `[USER]` | Not verified. Needs measuring against footage with and without silhouettes. |
| 4 | No "cannonball splash" on open | `[CODE]` | A `suiteki` sprite splash exists (20 frames, `isInitialEnter` only). The owner sees none, so either it never triggers or its sprites are wrong. Needs a frame-by-frame check against footage frames 138–160. |
| 5 | Selection moves with overshoot, game has none | `[CODE][DOCS]` | The cursor uses `UIM_UI_Camp_Cursor_In_Bounce`. The port's own log says footage shows a "bounce" at frame 8746. **This conflicts with the owner's claim.** Possible reconciliation: the game bounces the cursor wedge but not the text rows. Needs a frame-by-frame check of 8744–8752 before anyone changes it. |
| 6 | Skill: 4-streak crosshair wrong or missing, no 90° rotation on selection | `[CODE][LIVE]` | `src/screens/skill/` has **no reticle code at all**. The only "crosshair" fields are in Equip and are unrelated. `[LIVE]` No streaks visible on Skill. The owner's screenshot 1 shows four white diagonal streaks radiating from the Evoker. |
| 7 | Skill: icons and evoker colour | `[LIVE]` | Game evoker is dark grey with a white hand. Deployed hand is pale blue. Skill icons are smaller than in the game. |
| 8 | Item: Makoto should be a navy multiply that keeps face and outline, with no shading | `[DOCS]` | ADR 0008 chose "three flat cobalt tiers", and the Skill log added a hand-tuned "luminance-graded duotone pass". Both are approximations, not the game's material. The real chain is `CaRtOp` / `OlOpCamp` / `CaBaOp` sampling `RT_UI_Camp_Temp1`. |
| 9 | Hard shadow falls on transparent water instead of only on the white band | `[DOCS]` | `BUG-SHADE-02` says only `socialLink` implements a shadow offset. Other screens use ad-hoc ones. The fix is to find the real mask or stencil the game uses (`MM_UI_CampCustomStencil`, `MM_UI_OneMask`, `MM_UI_AllMask`), not to add more offsets. |
| 10 | Social Link: camera moved to the face, animation laggy | `[CODE]` | `sociallink/index.ts:685` adds `heroCameraOffsetY/Z` only when `isDetail`. That is exactly the camera shift the owner describes. List and detail should share one camera. Lag is unmeasured. |
| 11 | System > Config: Makoto wrong | `[DOCS]` | `gaps` in `MEMORY.md`: the Config screen still uses the `System` row of `DT_CampCharaLookAdjust` instead of the `Config` row. |

## 1b. Frame-by-frame results (round 2)

Method: contact sheets built with `ffmpeg` from `ground-truth/4d6x1CIgLSc/frames`, read-only. Deployed page captured at 1280x720.

- **Selection (frames 8743–8754) `[FOOTAGE]`:** the highlight **snaps** to the new row in a single frame (Calendar → Social Link at 8746, Social Link → Quest at ~8751). It does not slide between rows. Only the red wedge and its label then do a short scale pop: grows over ~2 frames, settles over ~2 more. The unselected rows do not move. So the owner's "no overshoot" is right about position: no slide, no spring. The wedge does pop, which is what the port's `Cursor_In_Bounce` asset models. The port's own docs agree a bounce exists at 8746, so the earlier "conflict" is resolved: **snap + scale pop, no positional overshoot.** What the port does on the page is still unmeasured; it needs a replay capture, not a screenshot.
- **Open splash (frames 134–162) `[FOOTAGE]`:** the game starts on the 3D classroom field, not on the menu. A cyan foam burst with many bubble particles covers the world, columns of water sweep down across the whole screen, then Makoto slides in from the left over the underwater backdrop. It is a full-screen transition of about 28 frames. The deployed page already shows the idle Root by the time a screenshot returns, so I could not tell whether any splash plays. `[CODE]` says a 20-frame sprite wipe exists but only on initial enter. Unresolved: needs the port's replay harness.
- **Social Link list `[LIVE]`:** close to the game. Camera at chest, tarot card in hand, grey "SOCIAL LINK" text. Hand tint is pale blue where the game is white.
- **Social Link detail `[LIVE]` vs game screenshot 5:** **confirmed wrong.** Game keeps the chest-height camera with the card held mid-frame. The deployed page moves the camera up to the hair: the torso is gone and the card sits cut off at the bottom edge. This is the `heroCameraOffsetY/Z` code at `sociallink/index.ts:685`.

## 2. Not verified yet (honest gaps)

- I have not captured Item, Equip, Config or Stats on the deployed page. Items 8, 9 and 11 rest on code and docs, not on my own screenshots. Social Link (item 10) is now confirmed on screen.
- Splash behaviour on the deployed page (item 4) and the port's selection motion (item 5) still need a replay capture.
- Nothing here has been checked against the real UE blueprints or materials. The extracted JSON and shaders exist and should be the next source.

## 2b. Extraction gap: the Astrea content tree (round 3)

The pak has two content trees, `Xrd777` and `Astrea`. The earlier extraction took the camp parameter tables from `Xrd777` and only `DT_CampCharaLookAdjust` from `Astrea`. I extracted 37 camp assets from `Astrea` (0 errors) plus 13 of 15 material shader maps into `$XDG_STATE_HOME/agent-artifacts/p3r-desktop-fresh/extract/`, then diffed the tables field by field against their `Xrd777` twins.

| Table | Fields | Differing (excluding package path) |
|---|---|---|
| `DT_CampParamSkill` | 38 | 2: `GunRefPos` is `(120, 15)` in `Xrd777` and `(0, 95)` in `Astrea` |
| `DT_CampParamCommon` | 498 | 22: `Edit_*_FillColor` (Skill, Item, Config, Status), `Edit_*_Near/Far` (Skill, Item, Equip, Quest) |
| `DT_CampParamSystem` | 96 | 1: `SystemTopInMenuDist` is `-50` vs `-0` |
| `DT_CampHologramTable` | 429 | 34 (e.g. `Equip.TexA_EndRot`) |
| `DT_CampCameraTable`, `…Equip`, `…Item`, `…Persona`, `…Status`, `…Top`, `…Holog` | – | 0 (path only) |

Facts: the port's `src/generated/params.ts` carries `GunRefPos = (120, 15)`, the `Xrd777` value, so the port mixes the two trees. `GunRefPos` is the Evoker reference for the Skill screen, the very point the owner wants the 4-streak reticle centred on.

**Not yet known:** which tree the shipped game actually loads for each table. The `Astrea` values look like overrides, but that is an inference. The deciding evidence has to come from the `Astrea` `BP_CampCharaModel` bytecode, the `Astrea` materials, or a footage measurement. Until then neither tree is declared the truth.

### 2c. Bytecode, material and config check (round 4)

- **`BP_CampCharaModel` (both trees):** identical structure, 17 exports, only `UserConstructionScript`, `ReceiveBeginPlay` and a small ubergraph. No camera logic. The only difference is the bound character: `Xrd777` binds `PC0051` (`ABP_PC0051`, `SK_PC0051_C002`), `Astrea` binds `PC0062` (`ABP_PC0062`, `SK_PC0062_C202`).
- **`PC0062`:** Astrea holds 44 assets for it, including a full camp animation set `A_PC0062_UIA0001…0026` (CampTop, Skill, Item, Equip, Status, Quest, Commu, System, Config). So `Astrea` carries a second complete camp-menu character. Who `PC0062` is, and whether `Astrea` is a DLC layer or the Reload-specific layer, is **not established by the pak**. Config hints cut both ways: `/Game/Astrea_Editor` is excluded from cooking and `Astrea_*` collision profiles exist, which suggests a first-class project folder, not simply an add-on.
- **Community lead on `Astrea` (GameBanana mod 501844, "Unreal Atlus Script" by RyoTune, read via its public API; a Lead, not ground truth):** its documentation says that for **Episode Aigis** "many scripts were duplicated in the Astrea folder for the DLC". So the community treats `Astrea` as the DLC content folder, at least for BF/BMD scripts. The page says nothing about the camp menu, `PC0062` or `PC0051`. If `Astrea` is the Episode Aigis layer, `PC0062` is probably the DLC protagonist and the `Astrea` camp tables serve that menu. That would favour `Xrd777` for Makoto, but it does not explain why `DT_CampCharaLookAdjust` exists only in `Astrea`, and it is still a single sentence from a third party.
- **Cross-references:** none. No extracted JSON references another tree's camp tables, and `DefaultGame/Engine/Windows*.ini` (extracted, 7 files) contain no camp or `PC00xx` references. The tree choice is made in compiled C++ and cannot be recovered from pak data.
- **`MM_CH_Camp_OpMk`:** the `Astrea` JSON is 43.6 KB against 24.5 KB for `Xrd777`, so the materials differ substantially. A parameter-level diff was not possible with this JSON; it needs the decompiled shaders (13 Astrea shader maps are extracted).
- **Footage measurement (one data point):** in ground-truth frame 310 the Evoker's dominant colour is `(85, 103, 143)`. `Edit_Skill_FillColor` is `(80, 90, 112)` in `Xrd777` and `(165, 184, 255)` in `Astrea`. The observation is far closer to `Xrd777`, but a blue grade is applied afterwards, so this is weak evidence, not proof.

### 2d. Shader decompile and comparison (round 5)

Method: all 538 vertex and pixel shaders of the 13 Astrea camp materials (`.dxil`) decompiled with the already-built `dxil-spirv` and `SPIRV-Cross` into `$XDG_STATE_HOME/agent-artifacts/p3r-desktop-fresh/extract/glsl/`. 141 came out as ES 3.00; 397 use `demote`, which ES 3.00 rejects, so they were emitted as Vulkan GLSL 450 (readable, not drop-in for WebGL). 0 failures. These are decompiler outputs with anonymous constant buffers (`_m0[n]`), so parameter names are not recovered.

`MM_CH_Camp_OpMk` pixel shader, Xrd777 `res0_shader10` versus Astrea `res0_shader6`:

| | Xrd777 | Astrea |
|---|---|---|
| Lines in `main` | 146 | 185 |
| Texture samples | 1 (`TEXCOORD` UV) | **2**: the second is sampled at a computed UV, not `TEXCOORD` |
| `dot()` calls | 8 | 11 |
| Float literals | 4 | 6: all 4 of Xrd777's, plus `0.0174532…` (degrees→radians) and `10.0` |

So the two trees are **different shading recipes**, not a copy with other parameters. Astrea shares the base two-band toon maths and adds an angle-driven term, a distance term and a second texture lookup. By its shape (computed UV, no `TEXCOORD`) that lookup is probably a screen-space render-target read of the backdrop, which would be the "multiply over the navy backdrop while keeping face detail" the owner describes on Item. **That is an inference from code shape, not confirmed.** By name, only 1 of Xrd777's 6 `MM_CH_Camp_OpMk` shaders has an Astrea counterpart, so permutation indices are not comparable across trees.

Still undecided: which recipe the shipped game uses for Makoto. It is now testable: render one frame with each recipe's maths and compare against ground-truth frames, per region.

### 2e. Named parameters: DT → MPC → material chain (round 6)

The shader maps carry named material parameters, which the decompiled GLSL does not. Comparing them:

- `MM_CH_Camp_OpMk` (Xrd777): 13 scalars, 6 colours.
- `MM_CH_Camp_OpMk_Astrea`: 25 scalars, 8 colours. Astrea-only scalars: `AngleAligne`, `Bias`, `Hardness`, `LightMax`, `LightMin`, `Max`, `Min`, `Radius` (340.37), `X` (960), `Y` (643.37), `isFace`, `isHair`. Astrea-only colours: `Param`, `Param_1`, `RimOffsetLightPosition`. Xrd777-only: `FillColor`.
- `MPC_CampCharaLookAdjust` (a Material Parameter Collection, exists only in Astrea) has exactly 20 parameters: `LightPosition`, `LightPositionAdjust(Rim)`, `AngleAligned(Power)`, `GradationColorA/B`, `GradationOFF`, `SphereColor`, `SpherePosX/Y`, `SpherePower`, `SphereRadius`, `ShpereHardness`, `SphereReverse`, `RimLightColor`, `RimLightWidthMin/Max`, `RTShadowColor(_Blend)`.
- `DT_CampCharaLookAdjust` (also Astrea only) has the same 21 families, each repeated per screen with suffixes `Top, Skill, Item, Equip, Status, Quest, System, Config`.

Fact: the table's fields, the collection's parameters and the Astrea-only material parameters line up one to one (`SphereRadius`↔`Radius`, `SpherePosX/Y`↔`X`/`Y`, `ShpereHardness`↔`Hardness`, `AngleAligned`↔`AngleAligne`, `LightPosition`↔`LightMin/Max`-style light terms). So the per-screen look system is `DT_CampCharaLookAdjust` row → `MPC_CampCharaLookAdjust` → `MM_CH_Camp_OpMk_Astrea`. The Xrd777 material has no slot for the sphere, hardness or angle terms.

Consequence for the port, from what I read: it applies `DT_CampCharaLookAdjust` values while rendering with the Xrd777 shader, which cannot express them. That is a structural mismatch, independent of how well any single value was tuned. The screens the table names (Skill, Item, Equip, Status, Quest, System, Config) are main-menu screens, so it is not an Episode-Aigis-only feature.

Inference, not fact: the shipped build likely renders Camp characters with the Astrea material chain, and the Astrea folder is not only DLC content. Not yet verified by rendering. I did **not** build the render-and-compare experiment: it needs the UE view-uniform layout behind `_m0[327]`, which the extraction does not provide, so it is a multi-step reverse-engineering job, not a quick test.

### 2f. Uniform layout recovery (round 7)

The decompiled pixel shader reads four constant buffers in binding order: `View` (327 vec4), `Primitive` (37), `MaterialCollection0` (11), `Material` (13). Names come from the DXIL resource strings; sizes match the buffers in the GLSL.

- **`MaterialCollection0`: recovered** and stored in `data/uniform-layouts/MPC_CampCharaLookAdjust.json`. UE packs the 12 scalar parameters four per vec4 first (`[0..2]`), then 8 vector parameters (`[3..10]`), 11 vec4 in total. The alternative order also totals 11, so the count alone does not decide; the shader's own arithmetic does: `GradationOFF` appears as a lerp to 1.0, `AngleAligned` as `(x + 90) * pi/180` (asset default 90), `ShpereHardness` as `1 - x` (default 0.3), the light-position vectors never have `.w` read. The wrong order leaves three scalars entirely unread. This is verified by shader usage, not by running the game.
- **`Material` (13 vec4): not recovered.** Its packing comes from the material's uniform expression set. CUE4Parse has a parser for it (`FUniformExpressionSet`), but the existing extractor does not dump it, and there is no .NET SDK on this machine to rebuild the extractor. The `shadermap.json` gives parameter names and defaults but not their offsets.
- **`View` and `Primitive`: not recovered.** They are engine-defined structures with no layout in the extracted data.

### 2g. `Material` buffer recovered with the SDK (round 8)

With the .NET SDK installed (10.0.114), `tools/uniform-dump` links against the Extractor's already-built CUE4Parse and dumps each material's `FUniformExpressionSet`. Layout of the 13 vec4 `Material` buffer of `MM_CH_Camp_OpMk_Astrea` is stored in `data/uniform-layouts/MM_CH_Camp_OpMk_Astrea.material.json`. The engine is UE 4.27.

Facts from the dump:
- **The Astrea material reads the collection; the Xrd777 one does not.** `MM_CH_Camp_OpMk_Astrea` lists the parameter collection `EF6B0F6F-4C2B25BD-2ECD4691-E57F4536`, which equals the `StateId` of `MPC_CampCharaLookAdjust`. `MM_CH_Camp_OpMk` (Xrd777) lists no collection at all. This turns the earlier inference (2e) about the DT → MPC → material chain into a data fact for the material side.
- Packing: 8 vector preshaders then 19 scalar preshaders packed four per vec4 gives 8 + 5 = 13, equal to the cbuffer size. Opcode bytes decode directly (`04 NN 00` vector parameter, `03 NN 00` scalar parameter, `… 23 03 00 01 02 FF` an `(r, g, b, 0)` swizzle).
- All 12 scalar parameters and 4 vector parameters now have a slot. Seven scalar slots hold computed expressions that are not decoded yet.
- Cross-check against the shader: slots `[4]..[7]` are read only as `.xyz`; `isFace` is the most-read scalar; counts of reads fit the decoded meaning.

Still open: `View` and `Primitive` layouts (engine structures), decoding the 7 computed scalar slots, and the same dump for `MB_CH_OlOpCamp_Astrea` and `MB_CH_CaBaOp_Astrea`, which the tool already ran on but I have not analysed. Whether the shipped game uses this material for Makoto is still not proven by rendering, but nothing in the Xrd777 material could carry the LookAdjust values.

### 2h. Computed slots and the outline material (round 9)

- **Computed slots of `MM_CH_Camp_OpMk_Astrea` decoded** (see `data/uniform-layouts/`): `[9].z = DownwardVectorOffset_SpN * 0.5`, `[10].y = ToonDarkness_TS * -1`, `[10].w = max(ToonSoftness_TS, 1e-4)`, `[11].y = ToonDarkness_TS - BaseSoftness_TS`, `[12].x = ToonThreshold_TS + Toon2Softness_TS`, `[12].y = max(Toon2Softness_TS, 1e-4)`, `[12].z = SelectionColor.a`.
  - Confirmed by shader use: both `max(…, 1e-4)` slots are divisors in `(x + slot) / softness`; `[10].y` enters the same expression as a negative darkness; `[12].z` is the lerp factor toward `SelectionColor.rgb`. The shader fetches `SelectionColor` as a mix colour, so `SelectionColor` is a tint, not a base colour.
  - **Inferred, not observed:** opcode names `05 = Add` and `06 = Sub`, placed from the 5..11 sequence whose members `07` (Mul) and `0B` (Max) are confirmed. `[11].y` and `[12].x` depend on them.
- **`MB_CH_CaBaOp_Astrea` is byte-identical** in parameters and preshaders to `MM_CH_Camp_OpMk_Astrea`, so the same layout applies.
- **`MB_CH_OlOpCamp_Astrea` (outline)**: 6 vector + 7 scalar preshaders = 8 vec4, again equal to the shader's buffer size, so the packing rule holds on a second material. It lists **two** parameter collections: `EF6B0F6F…` (the LookAdjust collection) and `B1ADECAC…` (unidentified). So the outline also reads the per-screen look data. Trap found: its scalar preshaders embed indices `0,1,2,4,3`, so `LineWidthFar` precedes `LineWidthNear` in the buffer; list order would swap them. I could not confirm the Near/Far assignment against shader use.
- Material difference worth keeping: the Xrd777 `MM_CH_Camp_OpMk` has the extra vector `LightVectorOffset` but no `isFace`, `isHair`, `Bias`, and no collection.

### 2i. View and Primitive buffers (round 10)

- **Full layout not recoverable from public sources.** Epic's API page for `FViewUniformShaderParameters` lists members alphabetically and shows the UE5 member set (`FMatrix44f`, Nanite, Water), not the 4.27 struct, so declaration order, which fixes offsets, is not available. The extracted data carries no member names for these engine buffers.
- **What can be done: roles of the slots the camp shaders read** (`data/uniform-layouts/View_and_Primitive_read_slots.json`, each graded by confidence). High confidence: `[44..47]` SV_Position to translated-world transform; `[129].xy` view rect minimum; `[130].zw` inverse view size; `[143].y` texture mip bias. Medium: `[24..27]` an affine 4x4 applied to the LookAdjust light position; `[70]` pre-view translation; `[67]` camera origin; `[135].y` pre-exposure. Unknown: `[140].x`, `[126]`. Primitive: `[5].xyz` object position (medium), `[19].xyz` a scale (low).
- **The second texture sample is now explained from code, not shape.** It is read at `(SV_Position.xy - ViewRectMin) * InvViewSize`, a screen-aligned UV. So the second sampler is a render target read in screen space, and `MM_CH_Camp_OpMk_Astrea` multiplies or blends Makoto against that backdrop target. That settles the earlier inference in 2d, and is the mechanism behind the owner's description of Item (navy over the water with face detail kept).
- **Correction to my own earlier wording (2f, 2g, 2h):** I wrote that a packed slot count "equals the shader's buffer size" as if that proved the layout. The decompiler trims each buffer's array to the highest slot read, so the equality is only a consistency check (the last slot happens to be read each time). The decoded opcode bytes and the shader-usage checks are the real evidence.

## 3. Method rule for the rebuild

Port nothing by eye. For each effect: identify the game's own material, parameter table or animation asset, then render it and compare with a frame. If no game source exists for a value, record it as unknown instead of tuning it.
