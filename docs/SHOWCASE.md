# Visual Showcase — Full Boot-to-Desktop Stack

Every image below comes directly from this repository's deterministic generators, offscreen Vulkan renderer (`preview_offscreen`), or nested `niri` captures — never hand-edited mockups.

## 01 · Limine 12 Boot Menu

Procedural 1920x1080 P3R wallpaper + global header palette applied above boot entries without touching LUKS parameters, kernel command lines, or `limine-snapper-sync` snapshots ([`docs/install-limine.md`](install-limine.md)).

![Limine 12 Boot Menu](screenshots/limine-boot.png)

## 02 · SDDM Qt6 Greeter (`p3r-reload`)

Pure Qt6 greeter theme (`sddm/p3r-reload/`) captured via `sddm-greeter-qt6 --test-mode` inside a nested `niri` Wayland compositor (`0` QML errors), with zero idle 60fps shader loop and clean session switching (`F2` / `Alt+S`).

![SDDM Qt6 Greeter](screenshots/sddm-greeter.png)

## 02b · Live Wayland Desktop (`P3R Desktop (Niri)` + `p3r-shell`)

Isolated `niri` Wayland compositor (`session/p3r-niri.kdl`) running `shell/p3r-shell/` (`Quickshell` P3R HUD bar, the game's title scene from `build-title.py` as the desktop, volume/brightness OSD, and `WlSessionLock` PAM lock screen), `mako` (`p3r-mako.conf`), and `kitty` (`p3r-kitty.conf` + `fastfetch`) with zero NVIDIA GPU wakeups (`0` `/dev/nvidia*` fds).

| Clean Desktop (Wallpaper + Top HUD) | Active Terminal (`kitty` + `fastfetch` + Focus Ring) |
|---|---|
| ![P3R Desktop Clean](screenshots/desktop-clean.png) | ![P3R Desktop Busy](screenshots/desktop-busy.png) |

## 03 · Root Camp Menu

Root menu driven directly by `PLG_UI_Camp`, `SPR_UI_Camp`, `DT_UILayout_CampRoot`, `DT_UITriangularCursor_CampRoot`, and measured footage colours from frame `543` (`white [255,255,255]` wedge over crimson `[250,29,73]` rim, `[254,0,0]` selected label, `[106,248,253]` unselected labels).

![Root Camp Menu](screenshots/root-camp.png)

## 04 · Skill Application Launcher & `fcitx5` IME

Freedesktop `.desktop` application launcher with game fonts + automatic system fallback (`Be Vietnam Pro`, `Noto Sans CJK`), grapheme-safe binary-search truncation/marquee, crosshair loop geometry, and live `zwp_text_input_v3` IME preedit composition (`Filter: app[あい]`).

![Skill Launcher with IME preedit](screenshots/skill-launcher-ime.png)

## 05 · `SYSTEM` Menu & Mandatory Confirmation Gate

Driven by `DT_UILayout_CampSystem`, `DT_UITriangularCursor_CampSystem`, and `PLG_UI_Camp` (`blue`, `white`, `SYSTEM`). Power actions (`Lock`, `Sleep`, `Restart`, `Log Out`) require an explicit modal confirmation defaulting to `Cancel`.

| `SYSTEM` Menu | Confirmation Modal (`LOCK`) |
|---|---|
| ![SYSTEM Menu](screenshots/system-menu.png) | ![SYSTEM Confirmation Modal](screenshots/system-confirm.png) |

## 06 · `CONFIG` Desktop Settings

Live Arch/Wayland hardware and input control screen (`Audio` via `wpctl`, `Display` via `brightnessctl`, `Network` via `nmcli`, `Power` via sysfs platform profile, `Input` via `fcitx5-remote` + `niri msg`) placed on the 5 measured row bounds from frame `7950`.

![CONFIG Desktop Settings](screenshots/config-settings.png)

---

## Engineering Honesty & Open Gaps

- **Backdrop in offscreen renders:** Previews `03`–`06` use a deterministic navy gradient backdrop from `preview_offscreen`; live `p3r-daemon` captures desktop pixels dynamically behind the overlay via `zwlr_screencopy_manager_v1`.
- **3D Makoto figure (`daemon.makoto_absent` / `camp.compose_pass`):** Offscreen Vulkan tests render posed Makoto with extracted SPIR-V toon shaders, while the live daemon ships without the 3D composition pass until the native C++ camera/compositing chain is recovered in `data/unknown.json`.
- **Measured vs chosen constants:** All footage-sampled colours, Limine palette values, and pixel coordinates are separated from placeholder constants in [`data/measured/reference-frames.json`](../data/measured/reference-frames.json) and [`data/unknown.json`](../data/unknown.json).

## Reproduce All Previews Locally (No `sudo`)

```bash
cargo build --release -p p3r-daemon --example preview_offscreen --example keys
python3 scripts/render-limine-wallpaper.py --out out/limine-wallpaper-1080p.png --mockup out/limine-preview-1080p.png
python3 scripts/build-title.py   # the owner's extracted title level, see docs/extracting-assets.md
bash scripts/preview-sddm.sh out
bash scripts/preview-desktop.sh --capture-dir out
bash scripts/preview-desktop.sh --interactive   # live nested session (Mod = Alt)
bash scripts/preview-m6.sh out
python3 scripts/build-showcase-assets.py
```
