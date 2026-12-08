# Milestone 10 Report — All 9 Root Camp Screens for Daily-Driver Use

## 1. Overview
Milestone 10 (M10) delivers dedicated, native Persona 3 Reload sub-screens for all 7 remaining Camp Root entries (`ITEM`, `EQUIP`, `PERSONA`, `STATUS`, `QUEST`, `COMMU` / Social Link, and `CALENDAR`), complementing `SKILL` and `SYSTEM` so every single Root menu entry launches a complete daily-driver Linux desktop module built solely on existing `pack-dev` assets (zero new game extractions).

## 2. Implemented Changes

### 2.1 Event-Driven Desktop Backends (`crates/p3r-actions/src/camp.rs`, `settings.rs`, `lib.rs`, `tests/camp.rs`)
- **Zero NVIDIA / zero shell / zero background polling**: All readers invoke discrete `argv` binaries via `CmdRunner` or read safe `/proc`, `/sys/class/power_supply`, `/sys/class/thermal`, and `/sys/firmware/acpi` nodes only on screen open or user `Refresh` (`r`/`F5`).
- **`ITEM`**: `cliphist list` (with `wl-paste --no-newline` fallback) + XDG `recently-used.xbel` (with `~/Downloads` and `~/Documents` fallback), piped `cliphist decode | wl-copy`, and non-blocking `xdg-open`.
- **`EQUIP`**: `wpctl status` sink enumeration & default sink switching (`wpctl set-default`), volume/mute/brightness/MotionMode controls, and `bluetoothctl devices` connect/disconnect.
- **`PERSONA`**: Live `niri msg --json windows` and `workspaces`, direct `focus-window --id`, `focus-workspace`, and `toggle-overview`.
- **`STATUS`**: Pure `/proc/{meminfo,loadavg,uptime,cpuinfo,osrelease}`, `/etc/os-release`, `df -B1`, `thermal_zone*/temp`, battery state, ACPI `platform_profile` cycling, and Intel Iris Xe isolation status.
- **`QUEST`**: Interactive JSON task checklist (`~/.config/p3r-desktop/quests.json`), `systemctl --user` unit inspection & restart, and local `pacman` package count + last upgrade timestamp.
- **`COMMU`**: `nmcli` Wi-Fi radio toggle, saved connection activation (`up`/`down`), and deduplicated Wi-Fi AP scanning.
- **`CALENDAR`**: Pure Howard Hinnant Gregorian date math (`weekday_mon0`, `shift_month`, `shift_days`), synodic Moon Phase + Dark Hour Full Moon countdown (`moon_phase_for`), and local agenda notes (`~/.config/p3r-desktop/calendar.json`).

### 2.2 Native P3R Camp Scenes (`crates/p3r-ui/src/camp.rs`, `lib.rs`, `tests/camp.rs`)
- Added `CampScreenKind`, `CampSnapshot`, `CampEvent`, `CampCommand`, `CampOutcome`, `CampState`, `pub mod layout`, and `camp_scene`.
- Reused authentic `PLG_UI_Camp` polygons (`WhiteBoard`, `Item`, `Equip`, `PersonaList_PERSONA`, `Status_STATUS` watermark, `QUEST`, `COMMU`, `CALENDAR1`..`CALENDAR12`) alongside tabbed single-line lists, 10-pip Social Link Wi-Fi signal meters (`COMMU`), 5 system vitals bars + hardware card (`STATUS`), and a 7×6 monthly calendar grid + Moon Phase badge (`CALENDAR`).

### 2.3 Daemon Integration (`crates/p3r-daemon`)
- `ipc.rs` / `main.rs` / `tests/ipc.rs`: Extended `DeepLinkTarget` and CLI (`show|toggle`) with `item`, `equip`, `persona`, `status` (alias `stats`), `quest`, `commu` (aliases `social`, `social-link`), and `calendar`.
- `input.rs`: Added `Intent::Refresh` bound to `r` (`DesktopErgonomic` only) and `F5`.
- `policy.rs` / `ime.rs` / `pointer.rs` / `app.rs` / `tests/{policy.rs,skill_flow.rs,system_flow.rs}`:
  - Routed all 9 Root entries via `Screen::Camp(CampScreenKind)` and `Action::OpenCamp` / `Action::RunCamp`.
  - Added `hit_test_camp`, `hover_camp`, `click_camp`, and calendar month scrolling while suppressing redundant hover redraws and disabling `zwp_text_input_v3` IME outside `Skill`.
- `screens.rs`: Added `CampStageAssets` loading `A_PC0051_UIA0005_BASE_CampItemStart.glb` & `CampItemLoop.glb` and mapped each M10 screen to its matching `DT_CampCameraTable` camera and look-adjust entry (`Item`, `Equip`, `Persona`, `Status`, `Quest`, `Commu`, `Calender`).
- Updated [docs/keybindings.md](file:///home/thuanc177/Projects/Apps/p3r-desktop-fresh/docs/keybindings.md) for all 9 Root entries, `r`/`F5` refresh, and M10 deep-links.

## 3. Offscreen Visual Inspection & Polish
Rendered 1920x1080 offscreen PNGs via `preview_offscreen` and inspected every file with `read_file`:
- `out/m10-item.png`, `out/m10-equip.png`, `out/m10-persona.png`, `out/m10-status.png`, `out/m10-quest.png`, `out/m10-commu.png`, `out/m10-calendar.png`.
- **Visual Fix Caught:** In the first `m10-status.png`, `BATTERY 88% · Charging (AC)` rendered in crimson because `pct >= 85` marked every high percentage as warning. Updated `emit_status_panel` in `crates/p3r-ui/src/camp.rs` so `BATTERY` only highlights red when low (`pct <= 20`) and stays healthy cyan above `20%`, then re-rendered and verified `out/m10-status.png`.

## 4. Verification Results
- **Full release workspace test suite (post-final edit):**
  `P3R_NO_AUDIO=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 cargo test --release --workspace -- --quiet`
  → **`527` passed (`41` `p3r-actions`, `113` `p3r-daemon`, `147` `p3r-data`, `86` `p3r-golden`, `9` `p3r-pack`, `79` `p3r-render`, `52` `p3r-ui`), `0` failed, `0` ignored, `0` warnings**.
- **Release daemon build (post-final edit):**
  `cargo build --release -p p3r-daemon` → exit `0`, `0` warnings.
- **Nested Niri idle / GPU / NVIDIA FD check:**
  `bash scripts/measure-daemon.sh 10` → `seconds = 10.037`, `frames_before_window = 91`, `frames_presented_delta = 0`, `cpu_ticks_delta = 2`, `drm_engine_render_ns_delta = 0`, `nvidia_device_fds = 0`.
- **Live nested Niri M10 IPC deep-link smoke checks:**
  - Verified `p3r-daemon show item` (`screen: "item", frames_presented: 31`), `show status` (`screen: "status", frames_presented: 55`), `toggle persona` open (`screen: "persona", frames_presented: 81`) and close (`visible: false`).
  - Verified `p3r-daemon show equip` (`frames_presented: 42`), `show quest` (`frames_presented: 83`), `show commu` (`frames_presented: 120`), and `show calendar` (`frames_presented: 167`) with `nvidia_fds = 0` on Intel Iris Xe (`ADL GT2`).
