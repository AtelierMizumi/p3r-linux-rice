<div align="center">

![P3R Linux Desktop Banner](docs/screenshots/hero-strip.png)

# p3r-linux-rice (`p3r-desktop-fresh`)

**Persona 3 Reload–inspired Arch Linux desktop stack — from Limine 12 boot menu and Qt6 SDDM greeter to a Rust + Vulkan (`niri` Wayland) Camp overlay rebuilt from game data.**

`Rust + ash Vulkan (Intel iGPU)` · `niri Layer-Shell` · `SDDM Qt6 (p3r-reload)` · `Limine 12` · `fcitx5 IME` · `MIT License`

</div>

> [!NOTE]
> **Unofficial fan project.** Not affiliated with, endorsed by, or sponsored by ATLUS, SEGA, or Microsoft. *Persona 3 Reload* and all related game assets remain the property of their respective owners.  
> This repository ships **zero copyrighted game assets** (no models, textures, fonts, audio, shaders, or decryption keys). See [Bring your own assets](#bring-your-own-assets).

---

> [!NOTE]
> The menu, wallpaper and top bar have since been rebuilt on [`feat/daily-desktop`](https://github.com/AtelierMizumi/p3r-linux-rice/tree/feat/daily-desktop), not merged yet. The pictures below show the earlier version.

## Highlights

- **Cohesive P3R Visual Language (Boot → Login → Desktop):** Styled uniformly using footage-measured P3R colours ([`data/measured/reference-frames.json`](data/measured/reference-frames.json)): deep navy `#091230`–`#0E2464`, crisp white `#FFFFFF` active bars/wedges, crimson `#FA1D49` outer rims, red `#FE0000` selected labels, and cyan `#6AF8FD`.
- **Data-Driven Rendering Core:** Reads extracted UI layouts (`DT_UILayout_*`), cursor triangles (`DT_UITriangularCursor_*`), polygon meshes (`PLG_UI_Camp`), UIM animations, fonts, and `DefaultInput.ini` bindings rather than guessing UI geometry by eye. Open gaps live explicitly in [`data/unknown.json`](data/unknown.json).
- **Zero-Wasted-Power Architecture:** On-demand damage scheduling + Intel iGPU-only Vulkan selection guarantees **`0` frames, `0` CPU ticks, `0` GPU render ns, and `0` `/dev/nvidia*` fds** over 30s idle windows — keeping hybrid laptops cool.
- **Full Wayland Desktop Shell (`P3R Desktop (Niri)` + `p3r-shell`):** Complete isolated session featuring procedural `1920x1080` Tartarus/crescent wallpaper, `Quickshell` P3R HUD bar (Camp button, workspace pills, Volume/Brightness, `IME`, clock), Volume/Brightness OSD, `WlSessionLock` PAM lock screen, isolated `mako` (`p3r-mako.conf`) & `kitty` (`p3r-kitty.conf`), full `p3r-niri.kdl` keybinds, all 9 Root Camp actions wired, `wl_shm` screencopy fallback backdrop, and `scripts/preview-desktop.sh --interactive`.
- **Full Desktop Utility:** App launcher (`Skill`) with `fcitx5` Vietnamese/Japanese `zwp_text_input_v3` IME preedit, live `Audio`/`Display`/`Network`/`Power`/`Input` controls (`Config`), confirmation-gated `SYSTEM` power menu, `PipeWire` UI audio cues, crash-loop supervisor + persistent logs + `TTY/whiptail` fallback, and a `Safe Mode` login option.
- **Safe Coexistence:** Never modifies `KDE Plasma`, `Niri — Mizu`, default `niri`, `/etc/sddm.conf.d/10-theme.conf`, or `~/.config/niri`. Every system/boot install is explicit, owner-run, `--dry-run` previewable, and cleanly reversible.

---

## Showcase

> Full visual walkthrough and reproduction commands: **[`docs/SHOWCASE.md`](docs/SHOWCASE.md)**

| 01 · Limine 12 Boot Menu | 02 · SDDM Qt6 Greeter (`p3r-reload`) |
|---|---|
| ![Limine 12 Boot Menu](docs/screenshots/limine-boot.png) | ![SDDM Qt6 Greeter](docs/screenshots/sddm-greeter.png) |
| **03 · Live Desktop (Wallpaper + Top HUD)** | **04 · Active Terminal (`kitty` + `fastfetch`)** |
| ![Live Desktop Clean](docs/screenshots/desktop-clean.png) | ![Live Desktop Busy](docs/screenshots/desktop-busy.png) |
| **05 · Root Camp Menu** | **06 · Skill Launcher + `fcitx5` IME** |
| ![Root Camp Menu](docs/screenshots/root-camp.png) | ![Skill Launcher with IME](docs/screenshots/skill-launcher-ime.png) |
| **07 · `SYSTEM` Menu & Power Modal** | **08 · `CONFIG` Hardware Controls** |
| ![SYSTEM Menu](docs/screenshots/system-menu.png) | ![CONFIG Settings](docs/screenshots/config-settings.png) |

---

## Rule of the Project

**Nothing is built by eye.** Every measurable value comes from extracted game tables/polygons or deterministic footage scripts under `scripts/` and [`data/measured/`](data/measured/reference-frames.json). Anything not recoverable from the extract (e.g., native C++ Camp camera composition for the 3D Makoto overlay in the live daemon) stays documented cleanly in [`data/unknown.json`](data/unknown.json).

---

## Status & Verified Metrics

| Layer / Component | Status | Verification Proof |
|---|---|---|
| **M0–M1** Vulkan & Makoto Core | Complete | Offscreen skinned Makoto pose + SPIR-V toon shaders + footage comparison tools (`p3r-render`, `p3r-golden`) |
| **M2–M3** Root Camp & Layer-Shell Daemon | Complete | `zwlr_screencopy` backdrop, private `0o700`/`0o600` Unix IPC, Intel-only Vulkan policy (`0` `/dev/nvidia*` fds) |
| **M4** `Skill` App Launcher | Complete | Freedesktop `.desktop` launcher, recents, game fonts + fallback reporting, `O(log N)` truncation & marquee |
| **M5** `SYSTEM` & `CONFIG` | Complete | Mandatory modal confirmation for `Lock`/`Sleep`/`Restart`/`Log Out`; live `wpctl`/`brightnessctl`/`nmcli`/`fcitx5` |
| **M6 + Perf** Session, IME & Polish | Complete | `zwp_text_input_v3` IME, `DefaultInput.ini` + JSON keymap, HiDPI 2x, `ui_pass` pipeline & atlas/backdrop caching (`-41.1%` mean / `-60.0%` p95 frame time in `bench_ui`) |
| **SDDM + Startup + Limine 12** | Ready (Install via Owner `sudo`) | `p3r-reload` Qt6 greeter (`0` QML errors in nested `niri`), `P3R Desktop (Niri)` + `Safe Mode`, Limine 12 P3R header rice |

**Latest verified test runs:**
- **Rust workspace (`--release`):** **`488` passed**, `0` failed across all workspace test targets (`P3R_NO_AUDIO=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 cargo test --release --workspace`)
- **Nested `niri` Wayland integration (`p3r-daemon`):** **`100` passed**, `0` failed inside isolated nested `niri` (`scripts/in-nested-niri.sh`)
- **Shell & visual suites:** `24/24` SDDM/desktop/session checks ([`scripts/test_m6_scripts.sh`](scripts/test_m6_scripts.sh)), `9/9` asset pack checks ([`scripts/tests/install-assets.test.sh`](scripts/tests/install-assets.test.sh)), `5/5` Limine boot safety checks ([`scripts/test_limine_theme.sh`](scripts/test_limine_theme.sh)), plus `scripts/preview-desktop.sh --capture-dir out` (`0` `/dev/nvidia*` fds, `0` QML errors)
- **Idle proof (30s):** `0` frames presented, `0` CPU ticks, `0` DRM render ns, `0` `/dev/nvidia*` fds

*(Real hardware DRM exclusive-keyboard focus, live `fcitx5` composition, SDDM login, and NVIDIA suspend/resume remain for the owner to verify in a live session.)*

---

## Bring Your Own Assets

1. Extract assets from your legal copy of *Persona 3 Reload* in your own shell (`P3R_AES_KEY` is read strictly from environment memory and never stored):
   - See **[`docs/install-assets.md`](docs/install-assets.md)** and **[`ASSET-GUIDE.md`](ASSET-GUIDE.md)**.
2. Build the workspace:
   ```bash
   cargo build --release -p p3r-daemon
   ```

---

## Installation Guides (Safe & Coexistent)

All system installers support `--dry-run`, refuse to overwrite foreign unmanaged files, and include matching uninstall scripts:

- **Wayland Sessions & SDDM Qt6 Theme (`p3r-reload`):** see **[`docs/install-session.md`](docs/install-session.md)**
  ```bash
  scripts/preview-sddm.sh
  scripts/install-session.sh --dry-run
  sudo scripts/install-session.sh
  ```
- **Limine 12 Boot Menu Rice:** see **[`docs/install-limine.md`](docs/install-limine.md)**
  ```bash
  scripts/install-limine-theme.sh --dry-run
  sudo scripts/install-limine-theme.sh
  ```
- **Keybindings & Custom Overrides (`~/.config/p3r-desktop/keybindings.json`):** see **[`docs/keybindings.md`](docs/keybindings.md)**

---

## Repository Layout

```text
crates/
  p3r-data       Readers for extracted game UI, PLG, UIM, shader, and input assets
  p3r-pack       Local binary asset pack builder and recipe validator
  p3r-render     Vulkan renderer (ash), cached UI pass, text atlas, swapchain target
  p3r-ui         Pure screen scenes & state machines (Root, Skill, System, Config, Shortcuts)
  p3r-actions    Desktop entries, app launch/recents, wpctl/brightnessctl/nmcli/power backends
  p3r-daemon     Wayland layer-shell overlay daemon, IPC, IME, audio cues, recovery fallback
  p3r-golden     Offscreen camera/edge/SSIM footage comparison and measurement tools
sddm/p3r-reload/ Pure Qt6 SDDM theme matching measured P3R palette (zero KDE dependencies)
shell/p3r-shell/ Quickshell wallpaper, top P3R HUD bar, OSD overlay, and PAM WlSessionLock
limine/          Limine 12 boot menu config template
session/         Isolated niri/mako/kitty configs, P3R Desktop + Safe Mode entries, SDDM drop-in
data/            Measured footage values (data/measured/) and explicit open unknowns (data/unknown.json)
docs/            Guides (install-*.md), SHOWCASE.md, screenshots/, milestone reports, specs & ADRs
scripts/         Installers/uninstallers, nested-niri test harness, wallpaper & showcase builders
tools/           Local extraction helper (requires owner P3R_AES_KEY in env)
```

---

## Build and Test

Requires Rust, an Intel GPU with Vulkan, `niri`, Python 3 (`Pillow`, `numpy`), and Qt6 (`sddm-greeter-qt6` for SDDM preview):

```bash
# Full release workspace suite
P3R_NO_AUDIO=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 cargo test --release --workspace

# Interactive nested desktop preview (Mod = Alt; no sudo)
scripts/preview-desktop.sh --interactive

# Live compositor integration suite inside an isolated nested niri
P3R_NO_AUDIO=1 P3R_REQUIRE_WAYLAND=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 \
  scripts/in-nested-niri.sh --client "kitty -e sh -c 'echo hi; sleep 300'" -- \
  cargo test --release -p p3r-daemon -- --test-threads=1

# Session, SDDM, Asset Pack, and Limine installers
bash scripts/test_m6_scripts.sh
bash scripts/test_limine_theme.sh
bash scripts/tests/install-assets.test.sh
```

---

## License

Code in this repository is licensed under the MIT License; see [`LICENSE`](LICENSE).  
Extracted *Persona 3 Reload* game assets are not included and remain the property of their respective owners (ATLUS / SEGA / Microsoft).
