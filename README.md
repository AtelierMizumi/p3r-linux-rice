# p3r-linux-rice

A Persona 3 Reload–inspired Linux desktop menu, rebuilt from the game's own data.
Rust + Vulkan (Intel iGPU), running as a layer-shell overlay on [niri](https://github.com/YaLTeR/niri), with a selectable SDDM Wayland session planned (`p3r-niri`).

> **Status: work in progress (milestones M0–M5 done, M6 pending).**
> Unofficial fan project. Not affiliated with, endorsed by, or sponsored by ATLUS, SEGA or Microsoft.
> *Persona 3 Reload* and all related assets are the property of their owners.

## Rule of the project

Nothing is built by eye. Every value comes from the game's own assets (layout tables, UI models, shaders, fonts) or from labelled footage measurements under `data/measured/`. Anything not recoverable is recorded in `data/unknown.json` and asked about instead of guessed.

## Bring your own assets

This repository contains **no game assets** (no models, textures, fonts, audio, shaders or keys). You need a legitimate copy of Persona 3 Reload and extract the assets locally; see [`docs/install-assets.md`](docs/install-assets.md) and [`ASSET-GUIDE.md`](ASSET-GUIDE.md). The extraction key is entered by you in your own shell and is never stored or derived by this project.

## What works today

| Milestone | Content |
|---|---|
| M0–M1 | Offscreen Vulkan core, Makoto skinned pose, game SPIR-V toon shaders, camp composition audit |
| M2 | Root menu screen from the game's UI layout/PLG/UIM data |
| M3 | niri layer-shell overlay daemon, screencopy backdrop, unix-socket IPC, Intel-only Vulkan policy |
| M4 | Skill screen as app launcher: desktop entries, launch + recents, game-font text with marquee |
| M5 | SYSTEM and Config screens (power actions with confirmation gate, Audio/Display/Network/Power/Input controls, full Root sprite labels) |
| M6 (next) | SDDM session, PipeWire cues, key bindings, crash restart, IME (fcitx5), HiDPI |

Reports with the measurements and open unknowns are in [`docs/reports/`](docs/reports/); the design spec is in [`docs/superpowers/specs/`](docs/superpowers/specs/).

## Screenshots (work in progress)

Captures from the throw-away nested niri used for testing, not showcase frames: the window on the left is a stand-in client, Makoto is not composed into the scene yet (camera recovery is an open unknown), and some elements are placeholders listed in `data/unknown.json`. Real showcase captures and a demo video come after M5–M6.

| Root | Skill (app launcher) |
|---|---|
| ![Root screen](docs/screenshots/root-nested.png) | ![Skill screen](docs/screenshots/skill-nested.png) |

Note: these frames show game UI sprites and fonts rendered from locally extracted assets.

## Layout

```
crates/
  p3r-data     readers for game UI/layout/model formats
  p3r-pack     builds the local asset pack from your extract
  p3r-render   Vulkan renderer (ash), text pass, present target
  p3r-ui       screen scenes and state machines
  p3r-actions  desktop entries, launching, recents
  p3r-daemon   niri overlay daemon (layer-shell, IPC, input)
  p3r-golden   golden-image and footage comparison tools
data/          measured values and the list of unknowns
scripts/       audits, nested-niri preview and measurement helpers
tools/         extraction helper (needs your own key)
```

## Build and test

Requires Rust, an Intel GPU with Vulkan, and (for daemon tests) niri.

```bash
P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 cargo test --release --workspace
```

Daemon tests never touch your real session; they run in a throw-away nested niri:

```bash
P3R_REQUIRE_WAYLAND=1 scripts/in-nested-niri.sh --client "kitty -e sh -c 'sleep 300'" -- \
  cargo test --release -p p3r-daemon -- --test-threads=1
```

Last run: 438 workspace tests and 60 nested daemon tests (3 consecutive runs) pass.

## Coexistence

The project does not modify KDE Plasma or an existing niri configuration. Installing the SDDM session (when M6 lands) is an explicit, owner-run step.

## License

The code in this repository is licensed under the MIT License; see [LICENSE](LICENSE).

Extracted Persona 3 Reload game assets are not included and remain the property of their respective owners (ATLUS / SEGA / Microsoft).
