# P3R Linux rice

A Linux desktop that looks and moves like the *Persona 3 Reload* Camp Menu, from the boot screen to the app launcher. Written in Rust and Vulkan for [niri](https://github.com/YaLTeR/niri).

[![Login, lock screen, menu and Dark Hour, one after the other](docs/screenshots/showcase.webp)](docs/videos/showcase.mp4)

[Watch the whole tour](docs/videos/showcase.mp4) (1080p, no sound)

[Install](#install) · [User guide](docs/GUIDE.md) · [Keybindings](docs/keybindings.md) · [Tiếng Việt](README.vi.md) · Just want to see the menu? [Play the web version](https://p3r-menu.minhthuan.dev/)

> [!NOTE]
> Unofficial fan project, not affiliated with ATLUS, SEGA or Microsoft. The repository contains **no game assets**: you extract them from your own copy of the game.

| ![Desktop at night: the hero at the classroom window in front of the moon](docs/screenshots/2026-12-desktop.jpg) | ![The same desktop in green during the Dark Hour](docs/screenshots/2026-12-dark-hour.jpg) |
|---|---|
| **Desktop.** The game's title screen, with drifting clouds | **Dark Hour.** From midnight to one, the desktop turns green |
| ![The same window by day with the cherry tree](docs/screenshots/2026-12-day.jpg) | ![Lock screen with the words PRESS ANY BUTTON](docs/screenshots/2026-12-lock.jpg) |
| **By day.** From six to five the cherry tree stands outside | **Lock.** The same scene; any key opens the password |
| ![Login screen in the style of the game's Load screen: every session is a save slot](docs/screenshots/2026-12-login.jpg) | ![The app launcher with Makoto upside down beside the list](docs/screenshots/2026-12-skill.jpg) |
| **Login.** Sessions are the save slots of the Load screen | **Skill.** Starts apps; just type to search |
| ![Messages in the style of the game's TODAY'S MAIL screen](docs/screenshots/2026-12-mail.jpg) | ![The Camp Menu over the desktop](docs/screenshots/2026-12-menu.jpg) |
| **Mail.** Notifications, on Super+N | **Camp Menu.** On a tap of Super |
| ![Sound outputs and their volume on the Equip page](docs/screenshots/2026-12-equip.jpg) | ![Brightness, refresh rate, resolution, scaling and night light of two screens](docs/screenshots/2026-12-displays.jpg) |
| **Equip.** Sound, displays and Bluetooth | **Displays.** Refresh rate, resolution, scaling, night light, and one brightness for all screens |
| ![A Persona stands for the program of the chosen window](docs/screenshots/2026-12-persona.jpg) | ![Calendar with the moon phases and appointments](docs/screenshots/2026-12-calendar.jpg) |
| **Persona.** Windows and workspaces; every program has its own Persona | **Calendar.** Appointments and moon phases |
| ![System menu with lock, sleep, log out, restart and shut down](docs/screenshots/2026-12-system.jpg) | ![Config screen with audio, display, network, power and input](docs/screenshots/2026-12-config.jpg) |
| **System.** Power actions ask before they run | **Config.** Audio, display, network, power and input |
| ![Choosing a workspace as a floor of Tartarus, with a window that calls](docs/screenshots/2026-12-space.jpg) | ![The top floor of the tower in front of the moon](docs/screenshots/2026-12-space-top.jpg) |
| **Floors.** Every workspace is a floor of Tartarus, on Super+Tab | **The top floor.** The view climbs the tower with you |

## What you get

- **The whole path is themed:** Limine boot menu, SDDM login, wallpaper, top bar, notifications, lock screen and menu.
- **The menu does real work.** `Skill` starts apps, with Vietnamese and Japanese typing through fcitx5. `Equip` sets the sound and every screen: refresh rate, resolution, scaling, night light and brightness. `Config` changes network, power and typing. `System` locks, sleeps and shuts down.
- **Built from the game's data.** Layouts, polygons, fonts and animation are read from extracted files. What the files don't say is measured from footage and recorded in [`data/measured/`](data/measured/reference-frames.json).
- **As smooth as the screen, quiet when idle.** The open menu follows the screen's refresh rate where the card keeps up: 60 frames a second on a 60 Hz screen with Intel Iris Xe. A closed menu draws nothing. It runs on the Intel or AMD GPU if there is one, so a hybrid laptop's NVIDIA card can sleep.
- **Lives beside your current desktop.** It is a separate login session. Installers have `--dry-run` and a matching uninstall script, and leave Plasma and `~/.config/niri` alone.

## Status

The menu, launcher, settings and session work in a nested niri, where the tests run. SDDM, Limine and the full session are installed by you with `sudo`. It is used daily on one laptop with Intel Iris Xe graphics. It also runs on AMD and NVIDIA cards and on screens of other shapes; the [guide](docs/GUIDE.md#10-graphics-cards) says how far each was tried. Containers have no login screen, so a real login has only been done on CachyOS. Known gaps are listed in [`data/unknown.json`](data/unknown.json).

## Install

You need assets built from your own copy of the game; none are in this repository.

**On a new machine, when the desktop already runs on another one of yours:**

```bash
# on the machine that has it
scripts/setup.sh --export-assets ~/p3r-assets.tar.gz

# on the new one, with that file copied over
git clone https://github.com/AtelierMizumi/p3r-linux-rice
cd p3r-linux-rice
scripts/setup.sh --assets ~/p3r-assets.tar.gz
```

The file holds parts of the game: keep it to yourself.

**For the first time:** build the assets from the game with [`docs/install-assets.md`](docs/install-assets.md), then run `scripts/setup.sh`.

`setup.sh` installs the packages, builds the daemon, adds **P3R Desktop (Niri)** to the login screen and puts the P3R theme on it (`--no-login-theme` leaves the screen as it is). `--boot-menu` also themes the Limine boot menu. It asks before it starts and calls `sudo` only for packages and the session. `--dry-run` prints every command and `--check` says what is missing.

| Distribution | State |
|---|---|
| Arch, CachyOS and other relatives | Tested from an empty container; used daily on CachyOS |
| Fedora | Tested from an empty container (Fedora 45), menu and desktop drawn there without a graphics card |
| openSUSE Tumbleweed | Tested from an empty container, the same way |
| Debian testing, Ubuntu | `niri` is not in the repositories: install it first, then run the setup |
| Others | Install the programs yourself and use `--no-packages` |

Systems with a read-only `/usr`, such as Fedora Silverblue, are not supported.

**Update:** `scripts/setup.sh --update`, then log out and in.
**Remove:** `sudo scripts/uninstall-session.sh`.

More: [session and login screen](docs/install-session.md) · [Limine boot menu](docs/install-limine.md) · [keybindings](docs/keybindings.md)

## Repository layout

```text
crates/
  p3r-data       Readers for extracted game UI, PLG, UIM, shader, and input assets
  p3r-pack       Local binary asset pack builder and recipe validator
  p3r-render     Vulkan renderer (ash), cached UI pass, text atlas, swapchain target
  p3r-ui         Pure screen scenes & state machines (Root, Skill, System, Config, Shortcuts)
  p3r-actions    Desktop entries, app launch/recents, screens, wpctl/brightnessctl/ddcutil/nmcli/power backends
  p3r-daemon     Wayland layer-shell overlay daemon, IPC, IME, audio cues, recovery fallback
  p3r-golden     Offscreen camera/edge/SSIM footage comparison and measurement tools
sddm/p3r-reload/ Pure Qt6 SDDM theme matching measured P3R palette (zero KDE dependencies)
shell/p3r-shell/ Quickshell wallpaper, top P3R HUD bar, OSD overlay, and PAM WlSessionLock
limine/          Limine 12 boot menu config template
session/         Isolated niri/mako/kitty configs, P3R Desktop login entry, SDDM drop-in
data/            Measured footage values (data/measured/) and explicit open unknowns (data/unknown.json)
docs/            Guides (install-*.md), SHOWCASE.md, screenshots/, videos/, milestone reports, specs & ADRs
scripts/         Installers/uninstallers, nested-niri test harness, wallpaper & showcase builders
tools/           Local extraction helper (requires owner P3R_AES_KEY in env)
```

## Build and test

Requires Rust, an Intel GPU with Vulkan (the tests ask for one), `niri`, Python 3 (`Pillow`, `numpy`), and Qt6 (`sddm-greeter-qt6` for SDDM preview):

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
bash scripts/test_setup.sh
bash scripts/test_m6_scripts.sh
bash scripts/test_limine_theme.sh
python3 -m unittest scripts/test_build_boot.py
bash scripts/tests/install-assets.test.sh
```

## License

Code in this repository is licensed under the MIT License; see [`LICENSE`](LICENSE).  
Extracted *Persona 3 Reload* game assets are not included and remain the property of their respective owners (ATLUS / SEGA / Microsoft).
