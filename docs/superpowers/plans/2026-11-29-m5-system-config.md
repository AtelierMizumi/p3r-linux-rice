# M5 SYSTEM and Config Screens Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Selecting SYSTEM from Root opens the 7-slot SYSTEM screen driven by the game's layout, cursor, and polygon assets (with mandatory confirmation for Lock/Sleep/Restart/Log Out) and its functional Config screen (Audio, Display, Network, Power, Input) that applies real desktop settings on Arch/niri and reports failures in-menu without ever closing silently.

**Architecture:** `p3r-actions` gains pure-OS system power actions and settings backends (`wpctl`, `brightnessctl`, `niri`, `nmcli`, sysfs power/backlight) behind an injectable `CmdRunner` trait so tests never touch host state. `p3r-data` gains `CampParamSystem` and packs `L10N/en` System/Config tables (`DT_UILayout_CampSystem`, `DT_UILayout_CampConfig`, `DT_UITriangularCursor_CampSystem`, `DT_CampParamSystem`). `p3r-ui` gains `SystemState`/`system_scene` and `ConfigState`/`config_scene` using real `PLG_UI_Camp` polygons (`SYSTEM`, `white`, `blue`, `CONFIG`, `WhiteBoard`, `BlueBoard`) plus `TextRun` overlays. `p3r-daemon` wires `Screen::System` and `Screen::Config` into `Controller` and `app.rs` (splitting screen rendering helpers into `screens.rs` to keep `app.rs` focused).

**Tech Stack:** Rust (`p3r-data`, `p3r-actions`, `p3r-ui`, `p3r-render`, `p3r-daemon`); existing `cosmic-text` text pass and Vulkan `ui_pass`; host CLIs (`wpctl`, `nmcli`, `brightnessctl`, `niri`, `loginctl`, `systemctl`); Python 3 + Pillow/NumPy for asset audits and footage checks.

**Spec:** `docs/superpowers/specs/2026-11-28-p3r-desktop-design.md` (section 6 SYSTEM row, section 7 M5, section 10 error handling). Earlier work: `docs/reports/m4-skill.md`, `data/unknown.json`, `data/measured/reference-frames.json`.

## Findings that shape this plan

- **L10N/en tables are authoritative (critical asset finding):**
  - `Xrd777/UI/Camp/Layout/DT_UITriangularCursor_CampSystem.json` has a game-asset typo `SYSTEM_CONIG_W`/`SYSTEM_CONIG_R` (missing `F`), whereas `L10N/en/Xrd777/UI/Camp/Layout/DT_UITriangularCursor_CampSystem.json` fixes it to `SYSTEM_CONFIG_W`/`SYSTEM_CONFIG_R` and adjusts `SYSTEM_ROLLBACK_W`/`_R` for English.
  - `L10N/en/Xrd777/UI/Camp/Layout/DT_UILayout_CampSystem.json` adjusts the 7 `SYSTEM_HELP_*` X positions (`1449..1626`, all `Y = 933.0`) for English strings while keeping all 14 `SYSTEM_ITEM_ON_*`/`SYSTEM_ITEM_OFF_*` rows identical to base (ON scales `1.0`; OFF scales `0.60..0.70`; exact `(X, Y, Angle)` offsets for all 7 slots).
  - `DT_UILayout_CampConfig.json` is identical in base and `L10N/en` (6 rows: `PLAYLIST_POS` `(-234, -90)`, `INFO_POS` `(-54, 16)`, `SET_POS`/`INFO_TEXT_POS`/`BUTTON_TEXT_POS`/`AUDIO_DEVICE_BASELINE` all `(0, 0)`).
  - `L10N/en/Xrd777/UI/Camp/Layout/DT_UILayout_CampConfigTextCollision.json` provides English bounding boxes (`DETAIL_TEXT_COLLISION` 890×110, `ITEM_TEXT_COLLISION` 450×50, `BUTTON_TEXT_COLLISION` 150×40, `CHOICE_TEXT_COLLISION` 325×40) that are zero in base.
  - `DT_CampParamSystem.json` (`NewRow`) provides `SystemTopInAoItaAnimType` / `SystemTopInTitleAnimType` (`EOneAnimType::CurveUp2`, 12 frames, wait 0) plus per-slot `Edit_CursorOn_<Slot>_Text_Scale`, `Cursor_Scale`, and `Cursor_Angle` (`5.0°..12.5°`).
- **Real game polygons for SYSTEM and CONFIG already exist in `PLG_UI_Camp` (already packed):**
  - Slot 130 `SYSTEM` (848 verts, curved giant word), slot 131 `white` (302 verts, curved white cutout outside the blue circle), slot 132 `blue` (694 verts, curved navy rim/arc).
  - Slot 142 `WhiteBoard` (8 verts, bottom white strip), slot 143 `CONFIG` (1314 verts, giant word), slot 144 `BlueBoard` (49 verts, tilted dark navy left panel).
- **Footage `4d6x1CIgLSc` verified spans (visually inspected):**
  - SYSTEM screen: frames ~7100–7450 (TUTORIAL selected, Makoto small moving figure visible ~7300–7450), plus ~7800–7850 (CONFIG), ~8100 (DICTIONARY), ~8350 (LOAD DATA), ~8400 (SAVE DATA), ~8650 (REWIND). Reference frame candidate: `7200`.
  - CONFIG screen: frames ~7900–8050 (top info bar `"Change the game's basic settings"`, 5 rows on upper-left: `Game System Settings`, `Sound Settings`, `Graphics Settings`, `Display Settings`, `Key Configuration Settings`, giant `CONFIG` bottom-left, Makoto lower-right). Reference frame candidate: `7950`.
  - Config sub-screens are NOT in footage `4d6x1CIgLSc`: sub-screen layouts are labelled proposals (`config.subscreen_layout`) and must be approved by the owner before drawing custom shapes.
- **Host desktop tools probed on this Arch/niri machine:**
  - Installed: `wpctl`, `pactl`, `nmcli`, `brightnessctl`, `niri`, `loginctl`, `systemctl`; `/sys/firmware/acpi/platform_profile` (`low-power quiet balanced balanced-performance performance`); `/sys/class/backlight/nvidia_wmi_ec_backlight`.
  - Not installed: `powerprofilesctl`, `swaylock`, `hyprlock`, `gtklock` (Lock uses `loginctl lock-session` and reports error cleanly if no locker handles it).
- **Proposals vs game data (pending owner lock-in from Stage 0):**
  - The 7 SYSTEM labels (`SHORTCUTS`, `CONFIG`, `NETWORK`, `LOCK`, `SLEEP`, `RESTART`, `LOG OUT`) and 5 Config groups (`Audio`, `Display`, `Network`, `Power`, `Input`) are desktop proposals mapped 1:1 to the game's 7 System slots and 5 Config rows.
  - Anchor `(1410, 164)` for SYSTEM rows is a coarse visual reading (`ui.root_anchor`), not an asset value.
  - Makoto 3D System/Config poses cannot be composited yet because the Camp camera/compose chain is unrecovered (`camp.compose_pass`, `camera.projection`); Task 1 verifies the animation clips against footage and records the placeholder flag.
  - Root currently draws 5/9 labels; if the owner confirms bundling the 4 missing Root labels from `L10N/en/SPR_UI_Camp`, Task 3 & Task 6 add `L10N/en/SPR_UI_Camp.json` and bind at least `SYSTEM` on Root.

## Global Constraints

- Nothing is built by eye. Every value comes from game assets or labelled footage measurements under `data/measured/`; anything else is recorded in `data/unknown.json` and flagged as a placeholder/proposal. Footage-derived images stay outside the repository.
- Intel iGPU only (`Policy::intel_igpu()`); never wake the discrete RTX 3050; spawned system commands must not inherit `P3R_*` daemon vars or `P3R_DRIVER_RESTRICTED`.
- Never run `sudo`, never commit or push without explicit owner authorization, never read/search `P3R_AES_KEY` or quarantined directories in `ACCESS-POLICY.md`.
- Test-first (TDD): every new test seen failing (RED) before implementation (GREEN). GPU tests skip unless `P3R_REQUIRE_GPU=1`; asset tests skip unless `P3R_REQUIRE_ASSETS=1`; Wayland tests run ONLY inside `scripts/in-nested-niri.sh` with `P3R_REQUIRE_WAYLAND=1`.
- Destructive power/session actions (`LOCK`, `SLEEP`, `RESTART`, `LOG OUT`) MUST require an explicit confirmation step with default focus on Cancel; never execute silently, and tests MUST never invoke real lock/suspend/reboot/quit on the host.
- Error handling (spec §10): any failed setting or action displays a visible in-menu banner and keeps the menu open; never close silently.
- Idle policy holds: 0 frames/s, 0% CPU, 0 GPU engine time, 0 NVIDIA fds when steady on Root, SYSTEM, or Config.

## Review Focus

- Double-tapping `Enter` on `LOCK`, `SLEEP`, `RESTART`, or `LOG OUT` must open the confirmation prompt with Cancel focused and return to SYSTEM (never execute the power action unless the user explicitly moves focus to Confirm and presses Enter) (Tasks 4, 6).
- Missing host binaries (`wpctl`, `brightnessctl`, `nmcli`, `loginctl`), non-zero exit codes, or `EACCES` writing `/sys/firmware/acpi/platform_profile` must return an `ActionError` shown as a banner in-menu while keeping the menu open (Tasks 2, 6).
- Packing base `Xrd777` instead of `L10N/en` for `DT_UITriangularCursor_CampSystem` or `DT_UILayout_CampSystem` breaks `SYSTEM_CONFIG_W`/`_R` (`SYSTEM_CONIG` typo in base) and English help X positions; asset tests must pin exact `L10N/en` keys and values (Task 3).
- Malformed or edge-case CLI output (`wpctl` muted/empty, `brightnessctl max == 0`, `nmcli` with no Wi-Fi device or colon/UTF-8 in SSID) must never divide by zero, panic, or slice inside a UTF-8 character (Task 2).
- Navigating `Root -> System -> Config -> sub-panel -> Back -> Back -> Back` (including canceling a power dialog or clearing a failed-setting banner) must leave no stale confirm state, no stale banner, and return to 0 idle frames/s (Tasks 4, 5, 6, 7).

---

### Task 1: System & Config screen audit, footage measurements, Makoto pose check, and unknowns

**Files:**
- Create: `scripts/audit-system-screen.py`, `scripts/test_audit_system_screen.py`, `data/system-screen-audit.json`
- Modify: `data/measured/reference-frames.json`, `scripts/check-reference-frames.py`, `data/unknown.json`

**Interfaces:**
- Produces: `data/system-screen-audit.json` accounting for every drawable on SYSTEM (`title_system`, `circle_blue`, `circle_white`, `entry_column`, `cursor_wedge`, `help_line`, `makoto_system`, `confirm_dialog`) and Config (`title_config`, `blue_board`, `white_board`, `info_bar`, `category_rows`, `selected_row_bar`, `help_line`, `makoto_config`, `subscreen_controls`), each with `source` (asset path or `null`), `position_source`, and `reason` when `null`.
- Produces: `data/measured/reference-frames.json` entries `reference.system_screen.frames` (`first`, `last`, `referenceFrame: 7200`, `toleranceFrames`), `reference.config_screen.frames` (`first`, `last`, `referenceFrame: 7950`, `toleranceFrames`), `measured.config.row_bounds` (5 row Y centres and heights measured on 1280×720 frame 7950 scaled to 1920×1080 with method and spread), and `reference.system_config.makoto_clips` (identifying which `A_PC0051_UIA*` animation clips correspond to System/Config poses or recording why unverified).
- Produces: `data/unknown.json` entries `system.labels_proposal`, `system.plg_transforms`, `system.colours`, `config.rows_proposal`, `config.subscreen_layout`, `config.makoto_pose`, `render.chosen_constants.m5`.

- [ ] **Step 1: Write the failing test** `scripts/test_audit_system_screen.py`: asserts `data/system-screen-audit.json` contains every SYSTEM and Config drawable listed above, every entry has `source` (string or `null`) and `reason` when `null`, verifies `PLG_UI_Camp` slots `SYSTEM`, `white`, `blue`, `CONFIG`, `WhiteBoard`, `BlueBoard` are accounted for, and asserts the script exits non-zero when a required extract JSON is missing. Run: `python3 -m unittest scripts/test_audit_system_screen.py`. Expected: FAIL (file missing).
- [ ] **Step 2: Implement `scripts/audit-system-screen.py`** following `scripts/audit-skill-screen.py` (inspecting `L10N/en` `DT_UILayout_CampSystem`, `DT_UITriangularCursor_CampSystem`, `DT_UILayout_CampConfig`, `DT_UILayout_CampConfigTextCollision`, `DT_CampParamSystem`, `PLG_UI_Camp`, `BMD_CampSystem`). Run script and unit test. Expected: PASS, `data/system-screen-audit.json` written.
- [ ] **Step 3: Refine footage spans & measure Config 5-row positions** from `4d6x1CIgLSc/frames/` (7100–8700 every 10th for System, 7880–8060 every 5th for Config; verify white selected-row bar & cyan text row Y positions on frame 7950 with a repeatable Python measurement script; check Makoto `A_PC0051_UIA*` clip names/durations against frames 7300–7450 and 7950). Update `data/measured/reference-frames.json` and add `reference.system_screen.frames` + `reference.config_screen.frames` to `REQUIRED` in `scripts/check-reference-frames.py`. Run: `P3R_REQUIRE_ASSETS=1 python3 scripts/check-reference-frames.py`. Expected: `ok`.
- [ ] **Step 4: Record all M5 unknowns** in `data/unknown.json` (each with `id`, `question`, `blocks`, `recommendation`). Verify JSON validity and `crates/p3r-daemon/tests/unknowns.rs`: `cargo test --release -p p3r-daemon --test unknowns`. Expected: PASS.

### Task 2: `p3r-actions` — system power actions and desktop settings backends

**Files:**
- Create: `crates/p3r-actions/src/runner.rs`, `crates/p3r-actions/src/system.rs`, `crates/p3r-actions/src/settings.rs`, `crates/p3r-actions/tests/system_actions.rs`
- Modify: `crates/p3r-actions/src/lib.rs`, `crates/p3r-actions/src/launch.rs` (share `strip_daemon_env(&mut Command)` helper with `runner.rs` — DRY)

**Interfaces:**
- Produces:
  - `CmdOutput { status: Option<i32>, stdout: String, stderr: String }` and `trait CmdRunner { fn run(&self, program: &str, args: &[&str]) -> Result<CmdOutput, ActionError>; }` plus `OsRunner` (no shell, `Stdio::null()` stdin, strips `PRIVATE_ENV` and `P3R_DRIVER_RESTRICTED`/`VK_DRIVER_FILES` when daemon-set).
  - `ActionError` (`Spawn`, `Failed { program, code, stderr }`, `Parse(String)`, `Io(String)`, `Unavailable(String)`), implementing `Display`.
  - `PowerAction { Lock, Sleep, Restart, LogOut }` with `pub fn run_power_action(action: PowerAction, runner: &dyn CmdRunner) -> Result<(), ActionError>` mapping to `["loginctl", "lock-session"]`, `["systemctl", "suspend"]`, `["systemctl", "reboot"]`, `["niri", "msg", "action", "quit", "--skip-confirmation"]` (never calls `sudo`).
  - `AudioState { volume_pct: u8, muted: bool, sink_name: String }`: `read_audio(r)`, `set_volume(pct: u8, r)` (clamped `0..=150`, `wpctl set-volume @DEFAULT_AUDIO_SINK@ <pct>%`), `toggle_mute(r)` (`wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle`).
  - `DisplayState { brightness_pct: Option<u8>, outputs: Vec<String> }`: `read_display(r)` (`brightnessctl get` + `max`, `niri msg --json outputs`), `set_brightness(pct: u8, r)` (clamped `1..=100`, `brightnessctl set <pct>%`).
  - `NetworkState { wifi_enabled: Option<bool>, active_connections: Vec<String> }`: `read_network(r)` (`nmcli radio wifi`, `nmcli -t -f NAME,TYPE,DEVICE connection show --active`), `set_wifi(on: bool, r)` (`nmcli radio wifi on|off`).
  - `PowerState { profile: Option<String>, choices: Vec<String>, battery_summary: Option<String> }`: `read_power(sysfs_root: &Path)` and `set_power_profile(sysfs_root: &Path, profile: &str) -> Result<(), ActionError>` (validates `profile` is in `platform_profile_choices`, writes `platform_profile`, returns descriptive `ActionError` on `EACCES` without using `sudo`).
  - `InputState { ime_status: String, keyboard_layout: String }`: `read_input(r)` (best-effort `fcitx5-remote` + `niri msg --json keyboard-layouts`, never fails the whole Config screen if one tool is absent).
  - `SettingsSnapshot { audio: Result<AudioState, String>, display: Result<DisplayState, String>, network: Result<NetworkState, String>, power: Result<PowerState, String>, input: Result<InputState, String> }` and `read_all_settings(runner: &dyn CmdRunner, sysfs_root: &Path) -> SettingsSnapshot`.

- [ ] **Step 1: Write failing tests** in `crates/p3r-actions/tests/system_actions.rs` (using a `FakeRunner` and `tempfile::TempDir` for sysfs — zero real system calls):
  - `power_actions_invoke_expected_commands_and_report_failures` (all 4 variants + non-zero exit with stderr + missing binary).
  - `wpctl_parses_volume_and_muted_and_rejects_garbage` (`"Volume: 0.65"`, `"Volume: 0.42 [MUTED]"`, `""`, `"Volume: NaN"`).
  - `brightness_handles_zero_max_without_panicking_and_clamps_set`.
  - `nmcli_parses_wifi_and_escaped_colons_and_utf8_ssids`.
  - `power_profile_rejects_unknown_choice_and_surfaces_permission_error` (read-only temp file returns clear error message naming the path, never panics).
  - `os_runner_strips_daemon_vulkan_restriction_and_private_env` (runs a tiny stub script in temp dir asserting `VK_DRIVER_FILES` and `P3R_PACK` are stripped).
  Run: `cargo test --release -p p3r-actions --test system_actions`. Expected: FAIL (modules missing).
- [ ] **Step 2: Implement `runner.rs`, `system.rs`, `settings.rs`** and export them from `crates/p3r-actions/src/lib.rs` (extracting shared env-stripping helper from `launch.rs`). Run: `cargo test --release -p p3r-actions`. Expected: PASS (all existing desktop/launch tests + new system/settings tests).

### Task 3: System & Config tables in `p3r-data` and the local asset pack

**Files:**
- Create: `crates/p3r-data/src/system_tables.rs`, `crates/p3r-data/tests/system_assets.rs`
- Modify: `crates/p3r-data/src/lib.rs`, `crates/p3r-data/src/ui_tables.rs` (add `AnimType::CurveUp2`), `scripts/build-root-recipe.py`, `scripts/test_build_root_recipe.py`, `data/pack-recipe.json`

**Interfaces:**
- Consumes: `UiLayout`, `TriangularCursor`, `AnimType` (`p3r-data`).
- Produces:
  - `SystemSlot` enum (`Tutorial`, `Config`, `Dictionary`, `DataLoad`, `DataSave`, `Rollback`, `BackToTitle`, ordered `ALL: [SystemSlot; 7]`) with methods `on_row()`, `off_row()`, `help_row()`, `cursor_prefix()` (`SYSTEM_TUTORIAL`, `SYSTEM_CONFIG`, ..., `SYSTEM_BACKTOTITLE`).
  - `CampParamSystem { in_menu_dist: f32, ao_ita_anim: AnimType, ao_ita_frame: u32, ao_ita_wait: u32, title_anim: AnimType, title_frame: u32, title_wait: u32, cursor_on_text_scale: [[f32; 2]; 7], cursor_on_cursor_scale: [[f32; 2]; 7], cursor_on_cursor_angle: [f32; 7] }` with `from_json(&[u8]) -> Result<CampParamSystem, UiDataError>`.
  - `scripts/build-root-recipe.py` extended with `L10N_PREFER_JSON_ASSETS` so `Layout/DT_UILayout_CampSystem`, `Layout/DT_UITriangularCursor_CampSystem`, `Layout/DT_UILayout_CampConfig`, `Layout/DT_UILayout_CampConfigTextCollision`, and `Param/DT_CampParamSystem` are packed (preferring `L10N/en/Xrd777/...` when present, recording the exact `P3R/Content/L10N/en/...` source path). If the owner confirms bundling Root missing-label sprites in Stage 0, also prefer `L10N/en` for `Root/Texture/SPR_UI_Camp`.

- [ ] **Step 1: Write failing tests**:
  - Unit tests in `crates/p3r-data/src/system_tables.rs`: `camp_param_system_parses_real_row`, `missing_field_is_error`, `unknown_anim_kept`.
  - Asset tests in `crates/p3r-data/tests/system_assets.rs` (skips unless `P3R_REQUIRE_ASSETS=1`): `system_layout_en_has_all_7_slots_and_help_y_933`, `system_cursor_en_has_system_config_without_typo` (explicitly asserts `SYSTEM_CONFIG_W`/`_R` exist and `SYSTEM_CONIG_W` does NOT — pinning the `L10N/en` rule), `config_layout_has_playlist_and_info_offsets`, `camp_param_system_matches_asset`, `plg_has_system_and_config_polygons` (`SYSTEM`, `white`, `blue`, `CONFIG`, `WhiteBoard`, `BlueBoard`).
  - Extend `scripts/test_build_root_recipe.py` to test `L10N/en` preference for JSON assets.
  Run: `P3R_REQUIRE_ASSETS=1 cargo test --release -p p3r-data --test system_assets` and `python3 -m unittest scripts/test_build_root_recipe.py`. Expected: FAIL.
- [ ] **Step 2: Implement `system_tables.rs`, add `AnimType::CurveUp2`, update `scripts/build-root-recipe.py`**, regenerate `data/pack-recipe.json`, back up `~/.local/share/p3r-desktop/pack-dev` to `pack-dev.before-m5`, and rebuild `pack-dev` via `p3r-pack`.
- [ ] **Step 3: Verify**: `P3R_REQUIRE_ASSETS=1 cargo test --release -p p3r-data` and `python3 -m unittest scripts/test_build_root_recipe.py`. Expected: PASS.

### Task 4: SYSTEM screen state machine, confirmation gate, and scene in `p3r-ui`

**Files:**
- Create: `crates/p3r-ui/src/system.rs`, `crates/p3r-ui/tests/system.rs`
- Modify: `crates/p3r-ui/src/lib.rs`

**Interfaces:**
- Consumes: `Plg`, `UiLayout`, `TriangularCursor`, `CampParamSystem`, `SystemSlot` (`p3r-data`), `PowerAction` (`p3r-actions`), `SceneItem`, `SceneVertex`, `SceneError`, `TextRun` (`p3r-ui`).
- Produces:
  - `SystemEntry { slot: SystemSlot, label: &'static str, help: &'static str, kind: SystemEntryKind }` where `SystemEntryKind` is `Shortcuts | OpenConfig | OpenNetwork | Power(PowerAction)` and `SYSTEM_ENTRIES: [SystemEntry; 7]` maps the 7 proposal slots (`SHORTCUTS`, `CONFIG`, `NETWORK`, `LOCK`, `SLEEP`, `RESTART`, `LOG OUT` — updated if owner changes them in Stage 0) 1:1 onto `SystemSlot::ALL`.
  - `ConfirmChoice { Cancel, Confirm }` (default `Cancel`) and `PendingConfirm { action: PowerAction, label: &'static str, prompt: String, choice: ConfirmChoice }`.
  - `SystemEvent { Up, Down, Left, Right, Confirm, Back }` and `SystemOutcome { None, Back, OpenConfig, OpenNetwork, OpenShortcuts, ExecutePower(PowerAction) }`.
  - `SystemState` (`new()`, `selected() -> usize`, `selected_entry() -> &SystemEntry`, `pending_confirm() -> Option<&PendingConfirm>`, `apply(&mut self, e: SystemEvent) -> SystemOutcome`).
  - `SystemParams { menu_anchor: [f32; 2], plg_unit_scale: f32, colour_order: ColourOrder, label_tint: [u8; 4], label_tint_selected: [u8; 4], wedge_white: [u8; 4], wedge_red: [u8; 4] }` and `SystemData { plg: Plg, layout: UiLayout, cursors: TriangularCursor, param: CampParamSystem }`.
  - `SystemScene { shapes: Vec<SceneItem>, texts: Vec<TextRun> }` and `system_scene(state: &SystemState, data: &SystemData, params: &SystemParams) -> Result<SystemScene, SceneError>` drawing `blue`/`white`/`SYSTEM` polygons from `PLG_UI_Camp`, selected-slot `_W`/`_R` wedges from `DT_UITriangularCursor_CampSystem`, all 7 slot labels positioned at `menu_anchor + ON/OFF (X, Y)` with exact table `Scale` (selected `1.0`, others `0.60..0.70`), help text at `SYSTEM_HELP_<SLOT>` `(X, 933)`, and confirmation overlay shapes + text when `pending_confirm` is `Some`.

- [ ] **Step 1: Write failing tests** in `crates/p3r-ui/tests/system.rs`:
  - `up_and_down_wrap_across_7_slots`
  - `confirm_on_config_and_network_and_shortcuts_returns_open_outcomes`
  - `power_actions_require_explicit_confirm_and_default_to_cancel` (Enter on LOCK opens `PendingConfirm` with `choice == Cancel`; a second Enter cancels without returning `ExecutePower`; Left/Right toggles to `Confirm`; Enter then returns `ExecutePower(PowerAction::Lock)` and clears dialog).
  - `escape_cancels_confirm_dialog_before_exiting_system_screen`
  - `system_scene_uses_table_on_off_offsets_wedges_and_help_y_933` (asserts selected slot uses `SYSTEM_ITEM_ON_*`, unselected uses `SYSTEM_ITEM_OFF_*`, wedge vertices match `DT_UITriangularCursor_CampSystem`, help `TextRun` Y is `933.0`, and `SYSTEM`/`blue`/`white` polygons are emitted).
  - `missing_table_row_returns_scene_error`
  Run: `cargo test --release -p p3r-ui --test system`. Expected: FAIL.
- [ ] **Step 2: Implement `crates/p3r-ui/src/system.rs`** and re-export in `crates/p3r-ui/src/lib.rs`. Run: `cargo test --release -p p3r-ui`. Expected: PASS.

### Task 5: Config screen & Shortcuts sub-view in `p3r-ui`

**Files:**
- Create: `crates/p3r-ui/src/config.rs`, `crates/p3r-ui/tests/config.rs`
- Modify: `crates/p3r-ui/src/lib.rs`

**Interfaces:**
- Consumes: `Plg`, `UiLayout` (`DT_UILayout_CampConfig`), `SettingsSnapshot` (`p3r-actions`), `SceneItem`, `SceneError`, `TextRun` (`p3r-ui`).
- Produces:
  - `ConfigGroup { Audio, Display, Network, Power, Input }` (`ALL: [ConfigGroup; 5]`, labels `"Audio"`, `"Display"`, `"Network"`, `"Power"`, `"Input"` — proposal mapped 1:1 to the game's 5 Config rows).
  - `ConfigEvent { Up, Down, Left, Right, Confirm, Back }` and `ConfigCommand { SetVolume(u8), ToggleMute, SetBrightness(u8), SetWifi(bool), SetPowerProfile(String), Refresh }` and `ConfigOutcome { None, Back, Run(ConfigCommand) }`.
  - `ConfigState` (`new(snapshot: SettingsSnapshot)`, `open_group(group: ConfigGroup)`, `update_snapshot(&mut self, s: SettingsSnapshot)`, `in_detail() -> bool`, `selected_group() -> ConfigGroup`, `apply(&mut self, e: ConfigEvent) -> ConfigOutcome`).
  - `ConfigData { plg: Plg, layout: UiLayout }` and `ConfigScene { shapes: Vec<SceneItem>, texts: Vec<TextRun> }` and `config_scene(state: &ConfigState, data: &ConfigData) -> Result<ConfigScene, SceneError>` drawing `BlueBoard`, `WhiteBoard`, `CONFIG` polygons from `PLG_UI_Camp`, top info line `"Change the basic settings"` anchored with `INFO_POS` `(-54, 16)`, 5 category rows at the footage-measured Y positions from Task 1 (selected white bar with dark text, unselected cyan text), and inline right-hand control panel for the focused group (with clear labelled placeholder note `config.subscreen_layout` for sub-screen controls, plus read-only Shortcuts overlay helper `shortcuts_scene`).

- [ ] **Step 1: Write failing tests** in `crates/p3r-ui/tests/config.rs`:
  - `group_navigation_wraps_across_5_groups_and_escape_returns_back`
  - `enter_opens_group_detail_and_escape_returns_to_group_list`
  - `audio_left_right_steps_volume_clamped_0_to_150_and_enter_toggles_mute`
  - `display_left_right_steps_brightness_clamped_1_to_100`
  - `network_enter_toggles_wifi`
  - `power_left_right_cycles_available_profiles_and_handles_empty_choices`
  - `config_scene_emits_config_polygons_info_line_and_5_rows` (verifies `CONFIG`, `WhiteBoard`, `BlueBoard`, `"Change the basic settings"`, and 5 row `TextRun`s; error strings in `SettingsSnapshot` render inline without panicking).
  Run: `cargo test --release -p p3r-ui --test config`. Expected: FAIL.
- [ ] **Step 2: Implement `crates/p3r-ui/src/config.rs`** and re-export in `crates/p3r-ui/src/lib.rs`. Run: `cargo test --release -p p3r-ui`. Expected: PASS.

### Task 6: Daemon integration (`Screen::System`, `Screen::Config`, `Screen::Shortcuts`) and nested-niri end-to-end tests

**Files:**
- Create: `crates/p3r-daemon/src/screens.rs`, `crates/p3r-daemon/tests/system_flow.rs`, `crates/p3r-daemon/tests/nested_system.rs`
- Modify: `crates/p3r-daemon/src/policy.rs`, `crates/p3r-daemon/src/app.rs`, `crates/p3r-daemon/src/lib.rs`

**Interfaces:**
- Consumes: Tasks 2–5.
- Produces:
  - `Screen` extended with `System`, `Config`, `Shortcuts`.
  - `Action` extended with `OpenSystem`, `OpenConfig(Option<ConfigGroup>)`, `OpenShortcuts`, `ExecutePower(PowerAction)`, `RunConfig(ConfigCommand)`.
  - `Controller` handles `Enter` on `RootEntry::System` -> `Action::OpenSystem`, routes `Up`/`Down`/`Left`/`Right`/`Confirm`/`Cancel` to `SystemState`/`ConfigState`, exposes `finish_action(Result<(), String>, now)` (errors set banner for `BANNER_SECONDS` and NEVER hide the menu; successful `ExecutePower` hides the overlay cleanly; `RunConfig` refreshes `SettingsSnapshot` and stays open), and clears stale animation deadlines when returning to `Root` (fixes the M4 deferred minor).
  - `app.rs` loads `SystemData` and `ConfigData` from the pack, delegates screen-to-`UiItem`/`TextSpec` conversion to `screens.rs`, uses `OsRunner` (respecting `PATH` so nested-niri tests use temp stub binaries for `wpctl`/`nmcli`/`brightnessctl`/`loginctl`/`systemctl` and NEVER touch host power or network), and publishes `screen`, `system_selected`, `system_confirm`, `config_group`, `config_detail` in the stats JSON.
  - Optional (if approved in Stage 0): bind missing Root labels (at minimum `SYSTEM`) from `L10N/en/SPR_UI_Camp` in `screens.rs`.

- [ ] **Step 1: Write failing pure unit tests** in `crates/p3r-daemon/tests/system_flow.rs`:
  - `enter_on_root_system_opens_system_and_escape_returns_to_root_idle` (asserts `policy.wants_frame` is false after one present on Root).
  - `power_action_requires_confirm_and_failure_keeps_menu_open_with_banner`
  - `config_command_failure_shows_banner_and_keeps_config_open`
  - `escape_walks_config_detail_to_list_to_system_to_root_to_hide`
  Run: `cargo test --release -p p3r-daemon --test system_flow`. Expected: FAIL.
- [ ] **Step 2: Write failing nested-niri tests** in `crates/p3r-daemon/tests/nested_system.rs` (skip unless `P3R_REQUIRE_WAYLAND=1`, using a temp dir prepended to `PATH` with stub `wpctl`, `brightnessctl`, `nmcli`, `loginctl`, `systemctl` scripts that log their argv to temp files — NEVER touching real host settings or power!):
  - `root_to_system_and_confirm_lock_invokes_stub_only_after_explicit_confirm` (navigates to `SYSTEM`, opens it, moves to `LOCK`, presses Enter twice -> stub NOT called; presses Enter, Right, Enter -> stub called with `lock-session`).
  - `system_to_config_changes_audio_and_reports_failing_setting_in_banner` (enters `CONFIG`, adjusts Audio -> stub `wpctl` called; triggers failing stub -> menu stays visible on `config` with banner set in stats).
  Run inside `scripts/in-nested-niri.sh`. Expected: FAIL.
- [ ] **Step 3: Implement** `screens.rs`, `policy.rs`, and `app.rs` changes. Run pure tests and nested-niri tests (3 consecutive runs to verify zero flake). Expected: PASS.

### Task 7: Visual proof, idle measurements, full regression suite, and M5 report

**Files:**
- Create: `scripts/preview-system.sh`, `docs/reports/m5-system-config.md`
- Modify: `scripts/measure-daemon.sh` (`MEASURE_SCREEN=system|config`)
- Artifact (outside repo): `~/.local/state/agent-artifacts/p3r-desktop-fresh/2026-11/ledger-m5.md`

**Interfaces:**
- Produces: `scripts/preview-system.sh [OUT_DIR]` capturing real nested-niri screenshots of: (1) `m5-system-steady.png` (SYSTEM screen), (2) `m5-system-confirm.png` (LOCK confirmation prompt), (3) `m5-config-main.png` (Config 5-group view), (4) `m5-config-audio.png` (Config Audio detail + failing-setting banner); all written under `out/` (gitignored).

- [ ] **Step 1: Write `scripts/preview-system.sh`**, run it with stubbed settings CLIs, and visually inspect every captured PNG (`m5-system-steady.png`, `m5-system-confirm.png`, `m5-config-main.png`, `m5-config-audio.png`). Verify text legibility, no clipping/overlap, real `SYSTEM`/`CONFIG` polygons visible, confirmation dialog clear, and banner readable.
- [ ] **Step 2: Measure idle** on SYSTEM and Config (30 s via `scripts/measure-daemon.sh`): confirm 0 frames, 0% CPU, 0 GPU render time, 0 NVIDIA open fds.
- [ ] **Step 3: Run independent review + 1 fix pass (RED->GREEN)** per project method.
- [ ] **Step 4: Run full verification suite**:
  - `P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 cargo test --release --workspace`
  - `P3R_REQUIRE_WAYLAND=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 scripts/in-nested-niri.sh --client "kitty -e sh -c 'echo hi; sleep 300'" -- cargo test --release -p p3r-daemon -- --test-threads=1` (3x)
  - `python3 -m unittest scripts/test_audit_camp_compose.py scripts/test_build_root_recipe.py scripts/test_audit_skill_screen.py scripts/test_audit_system_screen.py && P3R_REQUIRE_ASSETS=1 python3 scripts/check-reference-frames.py`
  Expected: all tests green.
- [ ] **Step 5: Write `docs/reports/m5-system-config.md` and `ledger-m5.md`** recording exact test counts, idle measurements, visually observed elements vs absent/placeholder items (Makoto 3D, monochrome backdrop, proposal labels/sub-screens), and any deferred minors.

## Out of scope for M5

SDDM `p3r-niri` session script, PipeWire audio cues, `DefaultInput.ini` bindings + PC alias layer, crash restart + text-menu fallback, fcitx5 `text-input-v3` (`skill.ime`), key repeat, HiDPI `buffer_scale`, multi-output DRM selection (all M6), `draw_ui` pipeline/backdrop/atlas caching optimization, and Makoto 3D Camp camera/compose recovery (Stage 2).
