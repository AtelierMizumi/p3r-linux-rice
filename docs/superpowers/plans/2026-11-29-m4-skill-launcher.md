# M4 SKILL Launcher Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use subagent-driven-development (recommended) or executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Pressing Enter on SKILL in the Root overlay opens an application launcher: a list of the user's desktop applications in the game's Skill-screen style, a four-streak crosshair that rotates 90° on selection change, selection snap, truncated or marquee labels, launching an app on Enter, and a keyboard path that survives fcitx5.

**Architecture:** A new `p3r-actions` crate (no graphics) reads freedesktop `.desktop` entries, keeps recents and launches apps. `p3r-data` gains the Skill tables. `p3r-ui` gains the Skill state machine and scene. `p3r-render` gains a text pass (game fonts through cosmic-text, glyph atlas, drawn as UI quads). `p3r-daemon` switches between Root and Skill and shows launch failures in the menu.

**Tech Stack:** Rust; cosmic-text 0.19, swash 0.2, fontdb 0.23 (all already in the cargo registry); `wayland-protocols-misc` (virtual keyboard, text-input) for the input test; Python 3 scripts.

**Spec:** `docs/superpowers/specs/2026-11-28-p3r-desktop-design.md` (section 6 SKILL row, section 7 M4, section 4.5, section 10). Earlier work: `docs/reports/m3-daemon.md`, `docs/reports/m2-root.md`, `data/unknown.json`, mockup `Skill.dc.html` (owner approved the layout).

## Findings that shape this plan

- Assets present for the Skill screen: `DT_CampParamSkill` (one row: silhouette, title, list and party in-animations; crosshair `GunRefPos` (120, 15), `GunRefOffset` 150, `GunRefRotAnimType` EaseInOut, `GunRefInFrame` 8, `GunRefInWait` 8, `GunRefNextFrame` 5), `DT_UILayout_CampSkill` (11 rows: help line at (1536, 932), name/detail text columns, none-text), `DT_UILayout_CampSkill2` (cost at (547, -59), info, detail row offset), `DT_UILayout_PartyPanel`, and three animated-geometry assets `UIM_UI_Camp_Skill_Gun_S_In`, `_L_In`, `_Loop` (201 frames, 4 vertices, 2 triangles each: the streaks). The existing `Uim` reader already parses them.
- Not in any asset: which polygons or sprites draw the list rows and the category panel (`PLG_UI_Camp` has no Skill-screen list shapes; `SPR_UI_Camp_PartyPanel` exists for the party panel), where the crosshair sits on screen (Makoto and the Evoker are not drawn, `daemon.makoto_absent`), what `EOneAnimType` curves compute, text size and colours, and which font each element uses.
- Game fonts exist in the owner's extract: `Amrys-Medium`, `FOT-SkipPro-E`, `Font_FOT-SkipStd-E` (`.otf`). Their Vietnamese and Japanese coverage is not known; anything they lack must fall back to a system font and be reported, not hidden.
- Footage `4d6x1CIgLSc` shows the Skill screen in frames 300 to 500 (bounds good to 50 frames, `reference.skill_screen.frames`): the crosshair centre, the 90° rotation timing and the wedge pop can be measured there.
- M3 left two debts this milestone settles: key input was never tested end to end (`daemon.keys_end_to_end`), and the daemon sets `VK_DRIVER_FILES=intel` for its own process, which every launched app would inherit.

## Global Constraints

- Nothing is built by eye. Values come from game assets or labelled footage measurements under `data/measured/`; anything else goes to `data/unknown.json` and is asked about. Footage-derived images stay outside the repository.
- Intel iGPU only; the discrete GPU is never woken; launched apps must not inherit the daemon's driver restriction. No `sudo`. No commits (the owner has not authorised any). The AES key is never read or searched for.
- Test-first (each new test seen failing for the stated reason). GPU tests skip unless `P3R_REQUIRE_GPU=1`; Wayland tests only run under `scripts/in-nested-niri.sh` with `P3R_REQUIRE_WAYLAND=1`. Nothing is launched on the real session by a test: tests launch a stub script from a temp directory.
- Error handling per spec 10: a failed launch shows a message in the menu and never closes it silently; no apps found shows an empty state, not a crash.
- Text must handle EN, VI and JP; long labels truncate on grapheme boundaries or marquee, never overflow the panel.
- Idle rule from M3 holds: frames only while something changes; a marquee owns a timer only while the selected row overflows.

## Review Focus

- A `.desktop` file with quoted arguments, `%f %U %i %c %%` field codes, a missing `TryExec`, `NoDisplay`, `Hidden`, `OnlyShowIn` of another desktop, or a localized `Name[vi]` must list, hide or launch exactly as the Desktop Entry spec says (Task 2).
- Zero entries, one entry, and thousands of entries: empty state, no wrap bug, selection and scroll stay in range (Tasks 2, 4).
- A launch that fails (missing binary, non-zero immediate exit) must leave the menu open with a visible message, and the launched process must not inherit `VK_DRIVER_FILES` or the daemon's Wayland socket choice (Tasks 2, 6).
- Labels with combining marks (Vietnamese), CJK and emoji must never be cut inside a grapheme and must stay inside the panel width (Task 5).
- Up, Down, Enter and Escape must still reach the menu while fcitx5 has a composition open in the search field (Task 6).

---

### Task 1: Skill-screen audit, footage measurements and unknowns

**Files:**
- Create: `scripts/audit-skill-screen.py`, `scripts/test_audit_skill_screen.py`, `data/skill-screen-audit.json`
- Modify: `data/measured/reference-frames.json`, `data/unknown.json`, `scripts/check-reference-frames.py` (only if it needs the new keys)

**Interfaces:**
- Produces: `data/skill-screen-audit.json` with, per drawable named in the mockup (list rows, category panel, COST header, crosshair, party panel, help line, wedge), the asset that supplies it or `null` plus the reason; refined `reference.skill_screen.frames` with `referenceFrame`; measured entries `measured.skill.crosshair_centre` (px on the 1280x720 footage) and `measured.skill.rotation` (frames from selection change to rest, direction), each with frame range, method and tool version; unknown entries `skill.list_shapes`, `skill.crosshair_anchor`, `skill.fonts`, `skill.colours`, `skill.icons`, `ui.anim_curves`.

- [ ] **Step 1: Write the failing test** `test_audit_skill_screen.py`: the audit JSON lists every drawable above, each has `source` (string or null) and a `reason` when null; the script exits 1 when a drawable is missing. Run. Expected: FAIL, file missing.
- [ ] **Step 2: Implement** the audit script over the dev extract (`PLG_UI_Camp` names, SPR names, table rows); run it; Expected: PASS.
- [ ] **Step 3: Refine the frames** with a contact sheet of frames 300 to 500 every 5th: pick `referenceFrame` (selection steady, crosshair visible) and the frames around one selection change; label as identification only. Update `check-reference-frames.py` if needed. Expected: it passes.
- [ ] **Step 4: Measure** the crosshair centre (mean of the four streak-tip positions read by an edge-tip detector over three steady frames, error bar from their spread) and the rotation duration (frame of the selection change to the first frame whose crosshair streak angle is within 2° of rest) over at least three selection changes. Record method and spread. Expected: values with spread below 1.5 px and 2 frames, otherwise record the spread as the finding and stop that measurement.
- [ ] **Step 5: Add the unknown entries**, each with the question and a recommendation (for `skill.fonts`: use the game fonts, fall back to a named system font where a glyph is missing, and report it).

### Task 2: `p3r-actions` — desktop entries, recents, launching

**Files:**
- Create: `crates/p3r-actions/Cargo.toml`, `src/lib.rs`, `src/desktop.rs`, `src/exec.rs`, `src/recents.rs`, `src/launch.rs`, `tests/desktop.rs`, `tests/launch.rs`
- Modify: `Cargo.toml` (workspace member)

**Interfaces:**
- Produces: `App { id: String, name: String, comment: Option<String>, icon: Option<String>, categories: Vec<String>, exec: String, try_exec: Option<String>, terminal: bool }`; `scan(dirs: &[PathBuf], desktop: &str, langs: &[String]) -> Vec<App>` (spec filtering, localized `Name`, de-duplicated by id with earlier directory winning, sorted by name); `xdg_app_dirs() -> Vec<PathBuf>`; `expand_exec(exec: &str, app: &App) -> Result<Vec<String>, ExecError>` (quoting and field codes per spec, no shell); `Recents::{load(path), record(&mut self, id, now), top(n) -> Vec<String>, save()}`; `launch(app: &App) -> Result<(), LaunchError>` (spawns detached with `setsid`, stdio null, removes `VK_DRIVER_FILES` and `VK_ICD_FILENAMES` from the child environment, reports a missing binary or an exit within 300 ms with a non-zero status as `LaunchError` carrying the stderr tail) and `LaunchError: Display`.

- [ ] **Step 1: Write failing tests** (temp directories only): `hidden_and_nodisplay_are_skipped`; `onlyshowin_other_desktop_is_skipped`; `missing_tryexec_is_skipped`; `localized_name_wins_for_vi`; `earlier_dir_shadows_later_same_id`; `exec_quotes_and_field_codes` (`"/opt/My App/run" --x %U %% %i %c` gives the argv per spec); `unbalanced_quote_is_an_error`; `recents_round_trip_and_cap`; `launch_runs_stub_and_strips_driver_env` (stub script writes its environment to a file; asserts `VK_DRIVER_FILES` absent while it was set in the parent); `launch_missing_binary_is_an_error`; `launch_fast_failure_reports_stderr`. Run. Expected: FAIL, crate missing.
- [ ] **Step 2: Implement** the modules; parse `.desktop` by hand (the `[Desktop Entry]` group only, spec escapes). Run. Expected: PASS.

### Task 3: Skill tables and assets in `p3r-data` and the pack

**Files:**
- Create: `crates/p3r-data/src/skill_tables.rs`, `crates/p3r-data/tests/skill_assets.rs`
- Modify: `crates/p3r-data/src/lib.rs`, `scripts/build-root-recipe.py` (or a sibling `build-skill-recipe.py`), `data/pack-recipe.json`, `data/extract-lists/` if assets must be extracted again (owner-run)

**Interfaces:**
- Produces: `CampParamSkill { gun_pos: [f32;2], gun_offset: f32, gun_rot_anim: AnimType, gun_in_frame: u32, gun_in_wait: u32, gun_next_frame: u32, list_frame: u32, … }` with `from_json(&[u8]) -> Result<_, UiDataError>`; `AnimType` as a string-backed enum that keeps unknown names (`Other(String)`) so no curve is guessed; the three Gun `Uim` assets and the Skill layout rows in the pack.

- [ ] **Step 1: Write failing tests**: pure `param_row_parses` against an inline JSON copy of the real row (values above); `missing_row_is_an_error`; asset test `skill_assets_load_from_pack` (skips unless `P3R_REQUIRE_ASSETS=1`) asserting the Gun loop has 201 frames, 4 vertices, and the pack lists `DT_CampParamSkill`, `DT_UILayout_CampSkill`, `DT_UILayout_CampSkill2` and the three Gun assets. Expected: FAIL.
- [ ] **Step 2: Implement** the reader; extend the recipe script and its test so the entries exist; rebuild the dev pack with `p3r-pack` (the old pack is kept as `pack-dev.before-m4`). Expected: PASS and the three Python checks still pass.

### Task 4: Skill state machine and scene in `p3r-ui`

**Files:**
- Create: `crates/p3r-ui/src/skill.rs`, `crates/p3r-ui/tests/skill.rs`
- Modify: `crates/p3r-ui/src/lib.rs`

**Interfaces:**
- Consumes: `App` (Task 2), `CampParamSkill`, `Uim`, `UiLayout` (Task 3), measured rotation entry (Task 1).
- Produces: `SkillState { categories, selected_category, selected, scroll }` with `fn apply(&mut self, e: SkillEvent) -> SkillOutcome` (`SkillEvent`: `Up`, `Down`, `NextCategory`, `PrevCategory`, `Confirm`, `Back`, `Filter(String)`; `SkillOutcome`: `None`, `Launch(String id)`, `Back`); `categories_from(apps: &[App], recents: &[String]) -> Vec<Category>` (Favourites = recents then pinned, Recent, All apps, Games, Tools per the mockup, an empty category is kept and shows the empty state); `skill_scene(&SkillState, &SkillData, t: SkillTime) -> Result<SkillScene, SceneError>` with the crosshair streaks from the Gun `Uim` frame for `t`, rotated 90° per selection change over the measured duration, drawn at the measured centre (labelled `measured.skill.crosshair_centre`); text items are described as `TextRun { text, x, y, max_width, style }` for Task 5, not rasterised here.

- [ ] **Step 1: Write failing tests**: `down_wraps_within_category`; `empty_category_has_no_selection_and_confirm_is_none`; `filter_narrows_and_resets_selection`; `scroll_keeps_selection_visible_for_1000_apps`; `confirm_returns_launch_id`; `back_returns_back`; `rotation_advances_90_degrees_per_change_and_never_double_rotates` (two changes within the duration end at 180° after the second finishes, not 90°); `crosshair_vertices_match_uim_frame` (against the asset frame, no tolerance beyond f32 rounding); `unknown_anim_type_is_reported_not_guessed`. Expected: FAIL.
- [ ] **Step 2: Implement** `skill.rs`. The rotation easing is the unknown `ui.anim_curves`: use the curve measured from footage in Task 1 only if it was recorded, otherwise linear and labelled in `render.chosen_constants.m4`. Expected: PASS.

### Task 5: Text pass — game fonts, atlas, truncation, marquee

**Files:**
- Create: `crates/p3r-render/src/text.rs`, `crates/p3r-render/tests/text.rs`
- Modify: `crates/p3r-render/Cargo.toml`, `src/lib.rs`, `data/pack-recipe.json` (fonts from the extract), `data/unknown.json`

**Interfaces:**
- Produces: `FontSet::load(game: &[Vec<u8>], system_fallback: &[&str]) -> Result<FontSet, TextError>` (game fonts first, then named system families via fontdb); `FontSet::layout(&self, text: &str, px: f32) -> Laid` with `Laid::{width, glyphs, fallback_used: Vec<char>}`; pure `fit(laid_widths: &[f32], graphemes: &[usize], max_width: f32, ellipsis_width: f32) -> usize` (number of graphemes kept) and `marquee_offset(overflow: f32, t: f32) -> f32`; `GlyphAtlas` and `TextRun -> Vec<UiItem>` (alpha atlas, `Blend::Alpha`, atlas keyed in the UI cache namespace).

- [ ] **Step 1: Write failing tests** (no GPU): `fit_never_cuts_a_grapheme` (combining marks, CJK, ZWJ emoji, flag pairs); `fit_keeps_all_when_it_fits`; `fit_adds_ellipsis_width`; `fit_with_zero_width_keeps_none`; `marquee_offset_loops_and_is_zero_when_fits`; `layout_reports_fallback_characters` (a character no game font has, using fonts loaded from bytes in the test only when the extract exists, else skipped with a stated reason). Expected: FAIL.
- [ ] **Step 2: Implement** with cosmic-text shaping and swash rasterisation into a shelf-packed R8 atlas; the atlas grows by rebuild, never by overwrite. GPU test `text_draws_glyphs` (skips without `P3R_REQUIRE_GPU=1`) renders "Terminal Tiếng Việt 日本語" offscreen and asserts the covered pixel count is non-zero and every glyph box lies inside the target. Record font choices in `skill.fonts` once the owner answers; until then fonts are the three game fonts plus the system fallbacks named in the unknown. Expected: PASS.

### Task 6: Daemon integration, input and launch

**Files:**
- Create: `crates/p3r-daemon/src/screens.rs`, `crates/p3r-daemon/src/vkbd.rs` (test-only virtual keyboard helper, `#[cfg(any(test, feature = "test-input"))]`), `crates/p3r-daemon/tests/skill_flow.rs`
- Modify: `crates/p3r-daemon/src/{app,policy,input,surface}.rs`, `Cargo.toml`

**Interfaces:**
- Consumes: Tasks 2 to 5.
- Produces: `Screen { Root, Skill }` in `Controller` (`Enter` on SKILL opens Skill, `Escape` on Skill returns to Root, `Escape` on Root hides); `Intent` gains `Confirm`, `NextCategory`, `PrevCategory`, `Text(String)`; launch runs on a worker thread so the loop never blocks; `Banner { text, until }` drawn in the menu on `LaunchError`; text-input-v3 enabled only while the Skill search field is focused; `vkbd::press(&mut Wl, keysym, state)` via `zwp_virtual_keyboard_v1`.

- [ ] **Step 1: Write failing tests**: pure `escape_walks_back_one_screen`; `enter_on_skill_opens_skill_and_marks_dirty`; `launch_failure_sets_banner_and_keeps_menu_open`; `banner_expires_and_stops_frames` (policy asks for no frame after `until`); `successful_launch_hides_menu`. Nested-niri tests (skip unless `P3R_REQUIRE_WAYLAND=1`): `keys_reach_menu_end_to_end` (virtual keyboard sends Down, Down, Escape; the controller's selection moved twice and the overlay hid; closes `daemon.keys_end_to_end`); `launch_stub_from_menu` (a stub app in a temp `applications/` dir writes a file; Enter creates it and the menu hides); `ime_composition_does_not_swallow_navigation` (a fcitx5 instance started inside the nested session with a test profile opens a composition in the search field, then Down changes the selection; if fcitx5 cannot be started headless here the test is skipped with that reason and the gap is written to the report). Expected: FAIL.
- [ ] **Step 2: Implement** screens and flows; `launch` strips the driver restriction (Task 2). Run the tests inside `scripts/in-nested-niri.sh`. Expected: PASS, or the IME test skipped with a stated reason.

### Task 7: Visual proof, measurements and report

**Files:**
- Create: `docs/reports/m4-skill.md`, `scripts/preview-skill.sh`
- Modify: `scripts/measure-daemon.sh` (a `--screen skill` option), `docs/superpowers/specs/2026-11-28-p3r-desktop-design.md` only if the owner changes the M4 line

**Interfaces:**
- Produces: `scripts/preview-skill.sh [OUT.png]` (nested niri, stub applications directory with a dozen entries including long, Vietnamese and Japanese names, daemon shown, virtual keyboard sends Enter on SKILL then two Downs, capture); report with the idle numbers on the Skill screen, an image of the steady state and of mid-rotation, what is measured, what is placeholder, and what could not be verified.

- [ ] **Step 1: Write the script**, run it, view the PNGs (steady and mid-rotation), and write in the report what is on screen and what is absent (Makoto, Evoker, party panel contents, monochrome pass).
- [ ] **Step 2: Measure** idle on the Skill screen (30 s, frames, CPU, engine time, NVIDIA fds, and with a long selected label the marquee frame rate). A miss is reported as a miss.
- [ ] **Step 3: Run the whole suite:** `P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 cargo test --release --workspace`, the Wayland tests under `scripts/in-nested-niri.sh` with `P3R_REQUIRE_WAYLAND=1`, and the Python checks. Expected: all earlier tests still pass.

## Out of scope for M4

SYSTEM and Config content (M5), the `p3r-niri` session script, crash restart, PipeWire cues and `DefaultInput.ini` bindings (M6), the other Root entries (v1.x), icon theme lookup and SVG icons (rows show the game's own list-row shape plus the app name; icons are a decision for the owner, recorded as `skill.icons`), Makoto's figure and the Evoker (no recoverable composition).
