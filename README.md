# P3R Linux rice

A Linux desktop that looks and moves like the *Persona 3 Reload* Camp Menu, from the boot screen to the app launcher. Written in Rust and Vulkan for [niri](https://github.com/YaLTeR/niri).

![The Camp Menu over a live desktop wallpaper](docs/screenshots/2026-12-menu.jpg)

[Install](#install) · [Keybindings](docs/keybindings.md) · [Tiếng Việt](README.vi.md) · Just want to see the menu? [Play the web version](https://p3r-menu.minhthuan.dev/)

> [!NOTE]
> Unofficial fan project, not affiliated with ATLUS, SEGA or Microsoft. The repository contains **no game assets**: you extract them from your own copy of the game.

| ![Desktop at night: the hero at the classroom window in front of the moon](docs/screenshots/2026-12-desktop.jpg) | ![The same desktop in green during the Dark Hour](docs/screenshots/2026-12-dark-hour.jpg) |
|---|---|
| **Desktop.** The game's title screen, with drifting clouds | **Dark Hour.** From midnight to one, the desktop turns green |
| ![The same window by day with the cherry tree](docs/screenshots/2026-12-day.jpg) | ![Lock screen with the words PRESS ANY BUTTON](docs/screenshots/2026-12-lock.jpg) |
| **By day.** From six to five the cherry tree stands outside | **Lock.** The same scene; any key opens the password |
| ![System menu with lock, sleep, log out, restart and shut down](docs/screenshots/2026-12-system.jpg) | ![Config screen with audio, display, network, power and input](docs/screenshots/2026-12-config.jpg) |
| **System.** Power actions ask before they run | **Config.** Audio, display, network, power and input |

## What you get

- **The whole path is themed:** Limine boot menu, SDDM login, wallpaper, top bar, notifications, lock screen and menu.
- **The menu does real work.** `Skill` starts apps, with Vietnamese and Japanese typing through fcitx5. `Config` changes sound, brightness and network. `System` locks, sleeps and shuts down.
- **Built from the game's data.** Layouts, polygons, fonts and animation are read from extracted files. What the files don't say is measured from footage and recorded in [`data/measured/`](data/measured/reference-frames.json).
- **Quiet when idle.** Frames are drawn only when something changes, and only on the Intel GPU, so a hybrid laptop's NVIDIA card can sleep.
- **Lives beside your current desktop.** It is a separate login session. Installers have `--dry-run` and a matching uninstall script, and leave Plasma and `~/.config/niri` alone.

## Status

The menu, launcher, settings and session work in a nested niri, where the tests run. SDDM, Limine and the full session are installed by you with `sudo`. It has been developed on one laptop with Intel Iris Xe graphics; other GPUs are untested. Known gaps are listed in [`data/unknown.json`](data/unknown.json).

## Bring your own assets

1. Extract assets from your legal copy of *Persona 3 Reload* in your own shell (`P3R_AES_KEY` is read strictly from environment memory and never stored):
   - See **[`docs/install-assets.md`](docs/install-assets.md)** and **[`ASSET-GUIDE.md`](ASSET-GUIDE.md)**.
2. Build the workspace:
   ```bash
   cargo build --release -p p3r-daemon
   ```

## Install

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

## Repository layout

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

## Build and test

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

## License

Code in this repository is licensed under the MIT License; see [`LICENSE`](LICENSE).  
Extracted *Persona 3 Reload* game assets are not included and remain the property of their respective owners (ATLUS / SEGA / Microsoft).
