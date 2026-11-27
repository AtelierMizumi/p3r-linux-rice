# Design Draft: Persona 3 Reload Aesthetic × osu!lazer Closed-Loop Desktop Ecosystem

- **Status:** Draft Ready for User Review (Prototype v3 Verified)
- **Authoritative Visual Contract:** [data/p3r-ui-contract.json](../../data/p3r-ui-contract.json) (`schema: "p3r.ui-contract/1"`)
- **Primary Research Baseline:** [2026-11-28-p3r-ui-architecture-and-craft.md](../research/2026-11-28-p3r-ui-architecture-and-craft.md)
- **Hardware & Compositor Constraints:** [phase2-shell.md](phase2-shell.md), [ADR-0006](../adr/0006-hardware-portability-and-low-spec-tiers.md)

---

## 1. Visual Aesthetic Philosophy: Persona 3 Reload Meets osu!lazer

Traditional Wayland rices bolt together five separate programs (`Waybar`, `Rofi`, `SwayNC`, `wob`, `Eww`). Each speaks a different font, animation curve, and state model, and forces a persistent top/bottom bar that steals 36–120 px of vertical screen space—catastrophic on a `1366×768` laptop such as a ThinkPad X280—while still clashing visually with any game-themed menu.

This design unifies two complementary strengths into **one single Wayland shell (`p3r-shell`)** backed by one reactive state bus:
1. **Atlus *Persona 3 Reload* Visual Grammar:** High-tension asymmetric diagonals (`leftWhiteWedge`, `BlueBoard`, `-11.45°` Status cards, `-14°..-18°` skews), stark Light/Dark stencil polarity (`#FFFFFF` / `#000000` inversion inside cursors), electric cyan (`#75E6FF`, `#00FFFF`), piercing crimson active accents (`#FC0000`), magenta shadow triangles (`#F92DB4`), and authentic vector contours extracted from game UI assets (`FOT-SkipPro-E.otf` + `Amrys-Medium.otf`). Every protagonist palette (`Makoto Blue` ↔ `Kirijo Crimson`) shifts ocean/scarlet values while keeping cursor and focus legibility constant.
2. **osu!lazer Closed-Loop Desktop Ergonomics:** When focusing on code, reading, or fullscreen apps, the screen returns **100% vertical workspace (`0 px` exclusive zone)**—just like osu!lazer gameplay or P3R Field exploration. Yet **every single desktop essential** (workpaces, clock/battery, `fcitx5` IME status, multi-channel volume OSD, `Now Playing`, notification history, System Tray, quick toggles, and settings search) stays one pointer flick or one hotkey away via non-reflowing sliding overlays that preserve visual context.

### Typography, Contrast & Zero-Wrap Policy
- **Canonical `1920×1080` Sizes:** `56 px` fanned Root items, `31 px` App/Item rows, `32 px` Equip/Config rows, `27 px` info descriptions & pinned cards (`38 px` line height), `22 px` metadata badges & keyhelp, `72 px` `L/R` bumper glyphs.
- **Scaling Floor (`768p → 4K`):** Interactive shells scale by `s = min(W / 1920, H / 1080)` with a hard readable clamp `font_px = max(14.0, base_px * s)`.
- **Strict `single_line_hover_marquee`:** Menu rows, tray items, workspace titles, and setting values never wrap onto two vertical lines. Overflowing labels rest with a soft horizontal right-edge alpha fade cue and scroll smoothly leftward at `64 px/s` after a `550 ms` pause whenever hovered or keyboard-selected.

---

## 2. Four-Layer Closed-Loop Desktop Ecosystem (Layer 0 → Layer 3)

### Layer 0 — Field Mode (`0 px` Exclusive Zone, `0%` GPU Idle)
- **Field Calendar HUD (Top-Right Corner, anchored like Persona's Field Date/Moon display):**
  - Displays Date (`11/28`), Weekday (`SAT`), Time-of-Day pill (`Evening` / `Dark Hour`), Clock, Moon Phase glyph, and Battery / `LIMIT` percentage inside a slanted P3R badge.
  - Sits in the top-right corner with **`exclusive_zone = 0`**: tiling windows never shrink vertically.
  - **Smart Auto-Hide:** Visible cleanly over empty wallpaper and Niri Overview (`Super+O`), automatically fading out (`CurveDown2`, `140 ms`) when a fullscreen window covers the output (or toggled anytime via `Super+H` Peek). On desktop workstations without `/sys/class/power_supply/BAT*`, the battery readout hides automatically rather than showing a false value.
- **Persistent Critical Alert Pills (Always-Visible Safety Net):**
  - Subtle high-contrast pills tucked safely at top-right remain visible only while an active hazard or privacy condition exists:
    - `● REC` (active PipeWire/OBS screen recording)
    - `● MIC` (live microphone capture stream)
    - `● VPN` (active tunnel when marked critical in config)
    - `● BAT < 20%` (critical low battery warning in crimson)
    - `● OFFLINE` (disconnected uplink amber notice)

### Layer 1 — Edge-Reveal P3R Toolbar (osu!lazer `Toolbar` Pattern)
- **Zero-Cost Footnote at Rest:** Occupies `0 px` during normal work.
- **Activation & Dwell Guard:** Moving the cursor against an invisible `16 px` strip along the top screen edge holds a **`180 ms` dwell timer** before sliding down a **`42 px` slanted P3R toolbar** (`CurveUp2`, `160 ms`) **floating above** active windows with zero layout reflow. This prevents accidental triggers when aiming in fullscreen games or scrubbing video timelines. Keyboard users can summon it immediately via `Super+H` (Peek), and large-monitor users (`1440p`/`4K`) can pin it permanently inside `SYSTEM CONFIG` (`Edge Toolbar Mode = Pinned Top`).
- **Contents (Left → Right):**
  1. `[SUPER · CAMP]` direct mouse entry into `00 ROOT` (single-hand mouse usability).
  2. Niri Workspace switcher pills (`01 CODE`, `02 WEB`, `03 SHELL`, `04 MEDIA`) + single-line marquee active window title.
  3. `[♫ Track]` quick trigger for the floating `Now Playing` card.
  4. `[fcitx5 IME]` live indicator (`EN`, `VI · TELEX`, `JP · MOZC`).
  5. `[TRAY]` pill with badge count for `StatusNotifierItem` background apps.
  6. `[🔔 Notifications]` bell with unread counter opening `TODAY'S New Message`.
  7. `[⚙ Config]` direct shortcut to `05B SYSTEM CONFIG`.
  8. Date/Time & Battery pill.

### Layer 2 — Edge Drawers & Peripheral Transient OSDs (osu!lazer `OverlayContainer` & `VolumeOverlay`)
1. **`TODAY'S New Message` + System Tray Drawer (`Super+N`, Left Slanted Edge):**
   - Echoes Persona 3 Reload's iconic angled classroom inbox frame: slides from the left edge (`520 px` logical width, `CurveUp2`, `200 ms`) with crisp black panel fill, cyan accent borders, and tilted typography.
   - Top header `TODAY'S New Message` + `[Clear All]` button (`Enter` or click).
   - **Notification Stack:** Groups app alerts (`Cargo`, PipeWire, Niri, download progress bars) in reverse-chronological slanted cards (`B` dismiss / action buttons; switches to clean empty state when zero notifications exist).
   - **Integrated System Tray (`StatusNotifierItem`):** Lists active background applets (`OBS Studio ● REC`, `Vesktop`, `Tailscale VPN`, `fcitx5`) so users can left-click/context-toggle them cleanly without keeping a permanent top bar.
2. **Floating `Now Playing` MPRIS Card (`Super+M`, Bottom-Right Corner):**
   - Compact `440 px` P3R card for instant playback control without entering Camp Menu: play/pause, previous/next track, interactive slanted progress scrubber, player badge, and marquee title. Shows a calm idle state when no MPRIS player is running.
3. **Peripheral Transient OSDs (`1,350 ms` auto-fade, non-focus-stealing):**
   - **Volume / Brightness OSD (Right Edge):** Styled as a slanted multi-channel bar mirroring osu!lazer's `VolumeOverlay` (`MASTER`, `MUSIC`, `ACTIVE APP` / `BRIGHTNESS`), switching instantaneously to a stark crimson `MUTED` banner when muted.
   - **Workspace Tag OSD (Top-Left Edge):** Briefly flashes `[02 WEB · Zen Browser]` for `1.2 s` on Niri workspace transitions.
   - **IME Switch Toast (`fcitx5`):** Appears for `1.2 s` near bottom-center when toggling `EN` ↔ `VI · TELEX` ↔ `JP · MOZC`.

### Layer 3 — Full Camp Menu (`Super`, `< 40 ms` One-Shot Freeze Capture)
Pressing `Super` (or clicking `[SUPER · CAMP]`) freezes the live desktop via normalized `wl_shm` screencopy (`wl_output::Transform` corrected), applies the 6-pass Camp ocean pipeline (`Balanced`/`Full`) or static wave-free gradient (`Lite`), and reveals the full Persona 3 Reload 6-screen hierarchy:

- **`00 ROOT` (Main Hub):**
  - Full-height left white edge (`0..225`) + diagonal `leftWhiteWedge` (`0,0 → 952,0 → 260,1080 → 0,1080`), vector `01 MAIN`, slanted host telemetry card `(168, 56)`, upside-down diving Makoto silhouette (`CampTopLoop`), and 5 tilted command items (`SKILL`, `EQUIP`, `ITEM`, `STATUS`, `SYSTEM`) inside the pink+white stencil triangle cursor (selected glyphs invert Crimson inside the white triangle, Black outside).
  - **Instant-Type Shortcut:** Pressing any alphanumeric key (`A–Z`, `0–9`) while on `00 ROOT` immediately cancels any remaining entrance animation and transitions in `180 ms` (`CurveUp2`) into `01 SKILL` with the typed character preserved inside the search buffer.
- **`01 SKILL` (App Launcher + `fcitx5` + Evoker Crosshair):**
  - Adopts P3R's wide `Item`-layout header (`0..1920 × 203` white bar) with `L/R` category filter tabs (`ALL`, `TERM`, `WEB`, `DEV`), high-contrast slanted Search box, and dedicated `fcitx5` preedit + candidate strip pinned safely below the input.
  - Left stacked full-bleed dark/white+red-bevel Pinned App bars (`Alt+1..5` instant launch).
  - Right slanted scrollable list (`1058..1920`, `-9 px/row`, white+red-border cursor, `-40 px` skewed scrollbar) + bottom `[COMMAND]` detail box + diagonal white `Guide` wedge.
  - **Evoker-Centered Crosshair VFX (`skill_evoker_crosshair`):** Centered strictly on Makoto's inverted Evoker trigger pivot `(948, 256)` — four long razor-tapered white beams (`-132°`, `-38°`, `+48°`, `+140°`; lengths `520/620/740/260 px`) breathe continuously along `UIM_UI_Camp_Skill_Gun_Loop` (`201` frames) and snap clockwise `+18°` (`CurveUp2`, `12 frames`) on selection/tab change.
- **`02 EQUIP` (Quick Settings):**
  - Exact diagonal navy/white polygon layering (`partyListSiroIta`, `slotAoIta`, `slotSiroIta`) controlling PipeWire Output, Display Brightness, Wi-Fi Link, Bluetooth Codec, and Hardware Tier with interactive `← →` adjustments and marquee values.
- **`03 ITEM` (MPRIS Queue & `cliphist` Clipboard):**
  - Dual `L/R` wide tabs (`NOW PLAYING` / `CLIPBOARD`), left featured active card, right `-9 px/row` slanted list, and bottom `[PREVIEW]` inspection card.
- **`04 STATUS` (Dual Sub-Views: `04A CHECK STATUS` & `04B HOST DETAIL -11.45°`):**
  - **`04A CHECK STATUS`:** Slanted left workspace + hardware bars paired with the periwinkle `< L Check Status R >` angled banner, rotating `Status_OutsideCircle` / `Status_STATUS` rings, crystal shards, and frosted glass character cutout.
  - **`04B HOST DETAIL`:** Pressing `Enter` or `Tab` slides into the `-11.45°` card (`leftWhiteCardPolygon`, thin red top hairline, upper & lower black telemetry strips, giant index digit, `< L ••◎••• R >` pager, `ZL`/`ZR` workspace tabs, `LEADER` role tag, and full HD protagonist portrait + blue offset shadow).
- **`05 SYSTEM` (Three Sub-Levels: `05A SYSTEM TOP` → `05B CONFIG` → `05C CONFIG DETAIL`):**
  - **`05A SYSTEM TOP`:** Sweeping curved `white` + `topBlueArc` navy arcs, `Top_Num_9` backdrop watermark, curved `SYSTEM` vector title, and fanned commands (`CONFIG`, `THEME`, `HARDWARE`, `KEYBINDS`, `RELOAD NIRI`, `LOCK`, `SUSPEND`).
  - **`05B CONFIG`:** Deep navy `BlueBoard` + white `WhiteBoard` band (`y=850..1080`) + huge `CONFIG` watermark + cyan `[Info]` strip + `MP3` cyan glow beside reclining character silhouette. Active category bar shoots from `x=0..686` with rounded right edge and `6 px` red top border.
  - **`05C CONFIG DETAIL` (with Live Search):** Extends active bar to `1190 px`, hosting skewed sliders (`220 px`) and live toggles (`Protagonist Theme`, `Hardware Tier`, `Edge Toolbar Mode`, `Lite 2D Cut-out`, `Overflow Marquee`, Volumes) filterable via an osu!lazer-style live settings search bar at top.

---

## 3. Animation Choreography & Timing Matrix

| Transition / VFX | Curve | 60 FPS Frames (Duration) | 30 FPS Lite | Spatial Mechanics |
|---|---|---|---:|---|
| `00 ROOT` Full Entrance | `CurveUp2` | `18 f` (`300 ms`), `2 f` stagger | `9 f` (`300 ms`) | `leftWhiteWedge` wipe + hero slide (`heroOffsetX/Y`) + `8 f / 10 f` white-before-pink cursor delay |
| `00 ROOT` → `01 SKILL` (Type Jump) | `CurveUp2` | `11 f` (`180 ms`) | `6 f` (`200 ms`) | Cancels remaining Root wipe; slides `topWhiteWedge` down while preserving typed keystroke |
| Evoker Crosshair Idle Shimmer | `UIM_UI_Camp_Skill_Gun_Loop` | `201 f` (`3.35 s` loop) | `100 f` | Gentle breathing offset on `(948, 256)` beam anchor |
| Evoker Crosshair Switch Impulse | `CurveUp2` | `12 f` (`200 ms`) | `6 f` (`200 ms`) | Accumulates `+18° CW` around `(948, 256)` with `1.0 → 1.14 → 1.0` radial pulse |
| `02 EQUIP` Row Stagger | `CurveUp2` | `1 f` interval, `-90 px` slide | `1 f` | Left-to-right staggered slide matching `equip-layout.json` |
| Layer 1 Edge Toolbar Reveal / Hide | `CurveUp2` / `CurveDown2` | `10 f` (`160 ms`) | `5 f` | Vertical translation `-44 px → 0 px` after `180 ms` top-edge hover dwell |
| Layer 2 `TODAY'S New Message` Drawer | `CurveUp2` / `CurveDown2` | `12 f` (`200 ms`) | `6 f` | Left-edge slide `-540 px → 0 px` + dim scrim `0 → 0.35` |
| Peripheral OSDs (Vol / IME / WS) | `CurveUp2` + linear hold | `9 f` in + `1,350 ms` hold + `10 f` out | `5 f` / `5 f` | Timer resets smoothly on repeated key presses without re-entering from offscreen |
| Overflow Title Marquee Loop | Linear | `550 ms` delay, `64 px/s` | `64 px/s` | Duplicated span tracks `- (width + 48 px)`; stops & resets cleanly when unhovered |

**Interruptibility Guarantee:** Every Layer 1–3 animation computes state from monotonic `t_elapsed` and retargets cleanly from its **current interpolated position** whenever cancelled mid-flight (`Esc`, switching tabs quickly, or rapid typing). No input lockouts block closing the overlay.

---

## 4. Comprehensive Edge-Case Matrix (8 Categories)

1. **Rapid Input & Mid-Animation Interruption:**
   - *Case:* User taps `Super` and immediately types `"firefox"` within `30 ms` (before `Root` 300 ms reveal ends), or holds `Esc` twice quickly.
   - *Rule:* Character input immediately routes to `01 SKILL` search buffer without dropping the first glyph; Evoker crosshair impulses re-anchor target angle smoothly (`cur_angle + 18°`) without snapping backwards; `Esc` dismisses Layer 2 drawer first, then `05B/05C` sub-level, then returns `Root` / closes Camp cleanly.
2. **Text Overflow, `fcitx5` Diacritics & Glyph Fallback:**
   - *Case:* Long `.desktop` app names, song titles, or Vietnamese Telex/Japanese IM preedit near edges.
   - *Rule:* Every list/dock/tray label uses strict single-line clamping + marquee (`64 px/s` on hover/select); `fcitx5` candidate strip aligns inside `topWhiteWedge` safe margins with explicit pill padding so composing diacritics (`tiế...`) never clip or collide with the search border. Multi-script font fallback appends `Be Vietnam Pro` & `Noto Sans CJK JP` cleanly after `FOT-SkipPro-E.otf`.
3. **Multi-Monitor & Non-16:9 Scaling (`768p` → `21:9` Ultrawide):**
   - *Case:* ThinkPad X280 `1366×768` (`s = 0.711`), `1920×1200` `16:10` (`y + 60` vertical centering), `3440×1440` `21:9` (`x + 440` center stage while backdrop waves & edge wedges bleed full-width).
   - *Rule:* Backdrop & edge-anchored wedges cover full physical output edges (zero black letterboxing); typography clamps `>= 14.0 px`; secondary monitors show lightweight solid surface while `Layer::Overlay` summons solely on the `Focused Output`.
4. **Fullscreen Games, Video Players & Screen Recording (`OBS`):**
   - *Case:* User watches fullscreen video or plays a game and moves mouse near top of screen, or hits `PrtSc`/`OBS`.
   - *Rule:* Fullscreen occlusion auto-hides Layer 0 Field Calendar HUD (`0 FPS` background governor); Edge Toolbar requires `180 ms` continuous dwell at `y <= 2 px` before dropping down (preventing accidental triggers); sensitive overlays declare `block-out-from "screen-capture"` when configured while `● REC` critical alert remains clearly visible at top-right.
5. **Empty, Offline, Desktop-No-Battery & Muted States:**
   - *Case:* Fresh session (`cliphist` empty, 0 notifications, no MPRIS player), desktop PC without battery, audio muted, Wi-Fi offline.
   - *Rule:* Drawers & lists render explicit empty-state P3R prompt cards (`No recent notifications — All clear`, `No active media player`); Field Calendar HUD omits battery/limit meter on battery-less desktops instead of showing `0%`; Mute flips Volume OSD & Toolbar icon to bright crimson `MUTED`; Offline surfaces a clean amber `● OFFLINE` pill.
6. **Pointer vs. Keyboard Focus Arbitration:**
   - *Case:* Cursor sits stationary over row 3 while user navigates with `ArrowUp`/`ArrowDown`, or user hovers `02 EQUIP` then scrolls away.
   - *Rule:* Keyboard navigation suppresses stale hover highlight until real pointer motion (`pointer_motion` delta > `2 px`) occurs; clicking outside a Layer 2 drawer dismisses only that drawer cleanly without closing underlying windows.
7. **Hardware Tier Degradation (`Full` / `Balanced` / `Lite X280`):**
   - *Case:* ThinkPad X280 Gen 9.5 UHD 620 (`hasvk`) running on battery vs desktop Iris Xe / AMD / NVIDIA.
   - *Rule:* `Lite` keeps 3D overlay alive at `30 FPS`, omits heavy `camp_wave` ripple passes, uses Analytic SDF AA rather than `4× MSAA`, locks idle Field background to `0 FPS`, and exposes `Lite 2D Cut-out Override` in `05C` for maximum battery endurance.
8. **Persistent Critical Alert Lifecycle (`● REC`, `● MIC`, `● BAT < 20%`):**
   - *Case:* User closes OBS, finishes a call, or plugs in AC charger.
   - *Rule:* Event listeners clear the corresponding pill immediately upon state transition (`REC` stop, `Mic` release, AC online / battery > 22% hysteresis), avoiding flickering notifications around the 20% threshold.
