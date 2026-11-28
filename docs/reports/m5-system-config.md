# M5 report: SYSTEM and Config screens

Date: 2026-11-29. Outcome: Selecting `SYSTEM` on the Root overlay (all 9 Root labels now rendered) opens the 7-slot SYSTEM screen driven by `L10N/en` layout/cursor tables and `PLG_UI_Camp` polygons, with mandatory `Cancel`-default confirmation for `LOCK`/`SLEEP`/`RESTART`/`LOG OUT`, and opens the functional `Config` screen (`Audio`, `Display`, `Network`, `Power`, `Input`) and `Shortcuts` view. Verified end-to-end in nested niri with stubbed CLI binaries on `PATH` and visually inspected on both `1920x1080` offscreen renders and `942x1010` nested-niri captures. **Not** verified: live host `loginctl`/`systemctl`/`wpctl`/`nmcli`/`brightnessctl` execution (intentionally stubbed), Makoto 3D poses (`camp.compose_pass`), monochrome backdrop pass, IME composition (`skill.ime`), HiDPI, SDDM session (`M6`).

## What exists
- Licensing & hygiene (Stage 0): root `LICENSE` (MIT, `Copyright (c) 2026 AtelierMizumi`) and updated `README.md`.
- `p3r-actions`: `runner.rs` (`CmdRunner`, `OsRunner`, shared `strip_daemon_env` helper reused by `launch.rs`), `system.rs` (`PowerAction::{Lock, Sleep, Restart, LogOut}`, `run_power_action`), `settings.rs` (`AudioState`, `DisplayState`, `NetworkState`, `PowerState`, `InputState`, `SettingsSnapshot`, `read_all_settings` + `wpctl`/`brightnessctl`/`nmcli`/sysfs setters, `u128` overflow-safe brightness math, UTF-8-safe `nmcli -t` colon unescaping, explicit `EACCES` error reporting).
- `p3r-data`: `system_tables.rs` (`SystemSlot`, `CampParamSystem`, `ROOT_SPRITE_INDICES` / `root_label_sprite`), `AnimType::CurveUp2` in `ui_tables.rs`, `L10N/en` preference in `scripts/build-root-recipe.py` for System/Config tables + `SPR_UI_Camp.json`, `data/pack-recipe.json` updated (123 entries; local pack backed up to `pack-dev.before-m5` with 118 entries).
- `p3r-ui`: `system.rs` (`SYSTEM_ENTRIES`, `PendingConfirm` with `ConfirmChoice::Cancel` default, `SystemState`, `system_scene` with 1:1 `PLG_UI_Camp` `"blue"`/`"white"`/`"SYSTEM"` polygons, `_W`/`_R` wedges, `ON`/`OFF` slot offsets/scales, `SYSTEM_HELP_*` at `Y == 933.0`, and `system:help_bar`), `config.rs` (`ConfigGroup::{Audio, Display, Network, Power, Input}`, `ConfigState`, `config_scene` using `PLG_UI_Camp` `"BlueBoard"`/`"WhiteBoard"`/`"CONFIG"`, `INFO_POS`, and footage-measured 5-row bounds, plus `shortcuts_scene`).
- `p3r-daemon`: `screens.rs` (scene-to-`UiItem` conversion, `fit_viewport` switched to fit-height centred per Stage 0 `daemon.output_fit` decision, 4 missing Root labels `STATS` #1041 / `SOCIAL LINK` #1043 / `SYSTEM` #1044 / `CALENDAR` #1045 from `L10N/en/SPR_UI_Camp` + `T_UI_Camp_12_texture.png` at `texture_id: Some(2)`), `policy.rs` (`Screen::{System, Config, Shortcuts}`, `return_to_root` clearing stale animation timers, `return_to_system`, `finish_action` keeping menu open with banner on error), `app.rs` wiring `OsRunner` + `/sys` + stats fields, `examples/preview_offscreen.rs`, `tests/system_flow.rs`, `tests/nested_system.rs`.
- Scripts & audits: `scripts/audit-system-screen.py`, `scripts/test_audit_system_screen.py`, `data/system-screen-audit.json`, `scripts/preview-system.sh`, `scripts/measure-daemon.sh` (`MEASURE_SCREEN=system|config`).

## Footage & asset findings (`data/measured/reference-frames.json`, `data/system-screen-audit.json`)
- **`L10N/en` vs base tables:** Base `Xrd777/.../DT_UITriangularCursor_CampSystem.json` contains a typo `SYSTEM_CONIG_W`/`SYSTEM_CONIG_R`, whereas `L10N/en` fixes it to `SYSTEM_CONFIG_W`/`SYSTEM_CONFIG_R` and adjusts `SYSTEM_ROLLBACK_W`/`_R` for English. `L10N/en/.../DT_UILayout_CampSystem.json` adjusts the 7 `SYSTEM_HELP_*` X coordinates (`1449..1626`, all `Y = 933.0`), and `L10N/en/.../DT_UILayout_CampConfigTextCollision.json` provides non-zero English bounds.
- **Footage spans (`4d6x1CIgLSc`):** SYSTEM spans `7098..7464` (reference `7200`, plus subsequent revisit sub-spans through `8696`); Config spans `7863..8047` (reference `7950`, no selection changes in span, no Config sub-screens in footage).
- **Config 5-row measurement (`measured.config.row_bounds` on frame `7950` scaled x1.5 to `1920x1080`):** selected white bar `[0..685.5] x [201.0..271.5]` with red top stripe `[193.5..196.5]`; 5 rows at `yMidpoint` `237.75, 316.5, 393.75, 471.75, 549.75` (`cogMean = 78.01 ± 0.11` canvas px); sampled colours `[255,255,255]`, `[250,29,73]`, `[101,253,252]`, `[22,34,73]`.
- **Makoto clips (`reference.system_config.makoto_clips`):** Matched `A_PC0051_UIA0019..0026` metadata against frames `7300..7464` and `7950`; full 3D pose/camera rendering remains blocked by `camp.compose_pass`.

## Measured idle (30 s, nested niri with stubbed CLIs)
| Screen | Frames delta | CPU ticks delta | GPU render engine (ns) | NVIDIA device fds |
|---|---|---|---|---|
| `system` (`out/m5-idle-system.json`) | 0 | 0 | 0 | 0 |
| `config` (`out/m5-idle-config.json`) | 0 | 0 | 0 | 0 |

Note: `nvidia_runtime_status_before`/`after` were both `"active"` on this host session (same as `out/m3-idle.json` and `out/m4-idle-skill.json`), while `p3r-daemon` ran solely on Intel Iris Xe with `nvidia_device_fds: 0`.

## Visually inspected (`out/m5-full-*.png` at 1920x1080 & `out/m5-*.png` at 942x1010)
- `m5-full-root.png` / `m5-root-all-labels.png`: all 9 Root labels (`SKILL`, `ITEM`, `EQUIP`, `PERSONA`, `STATS`, `QUEST`, `SOCIAL LINK`, `CALENDAR`, `SYSTEM`) render cleanly at their `DT_UILayout_CampRoot` positions and angles; `SKILL` highlighted over white/red wedge.
- `m5-full-system.png` / `m5-system-steady.png`: dark-navy upper-right circle, curved `blue`/`white` cutouts and 1:1 dark-ink `SYSTEM` word, 7 staggered proposal items with `SHORTCUTS` selected, and `"View key bindings and session shortcuts"` inside `system:help_bar` at `y = 933`.
- `m5-full-system-confirm.png` / `m5-system-confirm.png`: `"Lock the current Wayland session?"` modal centred with crimson top stripe and `Cancel` highlighted in red by default.
- `m5-full-config.png` & `m5-full-config-audio.png` (and nested `942x1010` captures): `"Change the basic settings"` top bar, tilted `BlueBoard` with all 5 rows at measured spacing, `WhiteBoard` + `CONFIG` bottom-left, Audio slider/mute/sink panel on the right, and failure banner (`"Audio action failed: stub wpctl permission denied"`) in gold text over dark pill at `y = 980..1040`. Under the tiled `942x1010` nested-niri window, fit-height centred `fit_viewport` clips ~427 canvas px on left and right edges (expected for portrait-like aspect ratios).

## Review fix pass (`deep-thinker` whole-branch review + final fix wave)
Whole-branch review found 0 Critical and 1 Important issue: the error banner (`y = 948..1008`) overlapped the lower half of `system:help_bar` (`y = 927..969`) on SYSTEM. In the final fix wave (with TDD RED->GREEN unit test `banner_does_not_overlap_system_help_bar` and scoped re-review): moved the banner pill to `y = 980..1040` and text to `y = 992.0`, fixed `wpctl` stub `%` suffix stripping (`${3%\%}`), extracted `Controller::return_to_system`, removed unused `_offscreen` in `preview_offscreen.rs`, updated `render.chosen_constants.m5` in `data/unknown.json`, and re-verified regenerated screenshots.

## Verification (run after final edits)
- `P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 cargo test --release --workspace` -> **438 passed, 0 failed, 0 ignored** (45 test targets).
- `P3R_REQUIRE_WAYLAND=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 scripts/in-nested-niri.sh --client "kitty -e sh -c 'echo hi; sleep 300'" -- cargo test --release -p p3r-daemon -- --test-threads=1` -> **60 passed, 0 failed, 0 ignored (3/3 consecutive runs)**.
- Python checks: `test_build_root_recipe.py` (`ok`), `unittest` across `test_audit_camp_compose.py`, `test_audit_skill_screen.py`, `test_audit_system_screen.py` (`8/8 OK`), `P3R_REQUIRE_ASSETS=1 python3 scripts/check-reference-frames.py` (`ok`).

## Not done / placeholders (`data/unknown.json`)
`system.labels_proposal`, `system.plg_transforms`, `system.colours`, `config.rows_proposal`, `config.subscreen_layout`, `config.makoto_pose`, `render.chosen_constants.m5` remain labelled proposals/placeholders; Makoto 3D composition and monochrome desktop backdrop remain deferred to Stage 2; `skill.ime`, PipeWire cues, `DefaultInput.ini`, SDDM `p3r-niri`, HiDPI, and multi-output DRM selection belong to M6.
