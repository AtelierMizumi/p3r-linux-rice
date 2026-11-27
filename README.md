<div align="center">

# `p3r-linux-rice` — Persona 3 Reload 3D Wayland Desktop Shell

**A native Rust + `wgpu` (Vulkan) 3D Wayland shell & total-system Arch Linux + Niri rice — `35.66 ms` cold start, `0%` GPU idle, and one-shot frozen desktop cutout menus.**

[![Rust](https://img.shields.io/badge/Rust-1.85%2B-00E5FF?style=flat-square&logo=rust&logoColor=white&labelColor=051633)](Cargo.toml)
[![wgpu Vulkan](https://img.shields.io/badge/GPU-wgpu%20Vulkan-008CFF?style=flat-square&labelColor=051633)](crates/p3r-shell/src/gpu.rs)
[![Wayland Niri](https://img.shields.io/badge/Compositor-Niri%2026.04%2B-3DF2D8?style=flat-square&labelColor=051633)](rice/niri/p3r-session.kdl)
[![Arch Linux](https://img.shields.io/badge/Target-Arch%20Linux-56B4FF?style=flat-square&logo=archlinux&logoColor=white&labelColor=051633)](rice/README.md)
[![License: MIT](https://img.shields.io/badge/License-MIT-F2C94C?style=flat-square&labelColor=051633)](LICENSE)

<br/>

![Persona 3 Reload Wayland Shell Showcase](docs/showcase/hero-demo.webp)

*Headless `niri` + `p3r-shell` real compositor capture — Makoto Blue (`PC0051`) v1 · Zero bars · Frozen desktop cutout shader*

</div>

---

## Why This Isn't Just Another Config Dump

Most anime desktops glue static wallpapers onto `waybar` and `rofi`. `p3r-linux-rice` replaces traditional panels with a **compiled 3-layer Rust + `wgpu` desktop shell** engineered directly around Persona 3 Reload's Camp Menu feel:

- **Zero-Bar Field Desktop:** `0 px` taskbar noise while coding or reading. Only an unobstructed WaterLight caustic backdrop (`Layer::Background`) and a diagonal top-right date/moon/status HUD (`Layer::Top`).
- **One-Shot Freeze Capture + 3D Cel Cutout (`Layer::Overlay`):** Tapping `Super+Tab` captures your live tiled Niri workspace via `zwlr_screencopy_manager_v1` in `6.56 ms`, desaturates it into frozen deep-blue SEES ink, and dives Makoto's rigged 3D Camp skeleton (`CaRtOp` mask + `OlOpCamp` ink outline) right in front of your frozen windows.
- **Idle-Zero Power Governor:** The overlay surface consumes `0.0` frame callbacks/sec when dismissed (`60 FPS` on AC, `30 FPS` on battery, `0 FPS` when hidden or occluded) and binds strictly to your integrated GPU (`0` discrete NVIDIA DRM nodes opened on hybrid laptops).
- **Zero-Leakage 3-Session Coexistence:** Installs cleanly as **`Niri — P3R`** inside SDDM alongside `KDE Plasma` and an existing Niri profile without mutating `~/.config` symlinks or overwriting upstream defaults.

---

## Measured Performance (Intel Iris Xe iGPU · 60 Hz Niri Gate)

Verified via [`scripts/perf-gate.sh`](scripts/perf-gate.sh) inside a live 60 Hz headless compositor environment:

| Metric | Measured | Target Budget | Guarantee |
| :--- | :---: | :---: | :--- |
| **Cold Start** (`.p3rbin` + `KTX2/BC7`) | **`35.66 ms`** | `< 40 ms` | Pre-baked GPU pipeline & zero-copy mesh buffers |
| **Active Frame Time (p95)** | **`0.57 ms`** | `< 16.67 ms` | Locked 60 FPS cel-shaded rig + 2D diagonal overlay |
| **One-Shot Screencopy Capture** | **`6.56 ms`** | `< 16 ms` | Single-frame `zwlr_screencopy_manager_v1` freeze |
| **Hidden Overlay Callbacks** | **`0.0 / sec`** | `0 / sec` | Unmapped overlay surface = `0%` hidden GPU wakeups |
| **Resident Memory (RSS)** | **`61.8 MiB`** | `< 80 MiB` | Single native daemon (`p3r-shell`) |
| **GPU Texture / Mesh VRAM** | **`27.8 MiB`** | `< 64 MiB` | BC7 block-compressed `KTX2` textures |
| **Hybrid GPU Leakage** | **`0 nodes`** | `0 dGPU` | Locked to `0x8086` iGPU via adapter + ICD check |

---

## Showcase Gallery

All screenshots below are **unretouched compositor captures** (`niri msg action screenshot-screen`) running the real Rust binary inside `niri`:

| **Camp Menu Root (`Super+Tab`)** | **Busy Scrollable Workspace** |
| :---: | :---: |
| ![Camp Menu Root](docs/showcase/03-camp-menu-root.png) | ![Busy Workspace](docs/showcase/02-busy-workspace.png) |
| *3D `CAMP` cel cutout over live frozen workspace (`SEES FIELD TELEMETRY`)* | *40/60 scrollable tiling (`Ghostty` + `fastfetch` + `nvim` + `btop`) + top-right HUD* |

| **Skill App Launcher (`/` Filter + Evoker Reticle)** | **Status & Workspace Control** |
| :---: | :---: |
| ![Camp Skill Menu](docs/showcase/04-camp-menu-skill.png) | ![Camp Status Menu](docs/showcase/05-camp-menu-status.png) |
| *`.desktop` launcher with single-line marquee & CW Evoker crosshair* | *`-11.45°` SEES status telemetry card + Makoto portrait + Niri workspaces* |

<details>
<summary><strong>Field Desktop (Idle State — <code>01-field-desktop.png</code>)</strong></summary>

![Clean Field Desktop](docs/showcase/01-field-desktop.png)

</details>

---

## Architecture & Workspace Layout

```text
p3r-linux-rice/
├── crates/
│   ├── p3r-shell/      # 3-layer Wayland shell daemon + WGSL CaRtOp/OlOpCamp + Camp UI + PipeWire SFX
│   ├── p3r-baker/      # Offline pure-Rust compiler: raw P3R GLBs + AnmUI clips -> .p3rbin + KTX2/BC7
│   └── p3r-theme/      # Single-source TOML -> 12 native app targets compiled in < 2 ms
├── themes/
│   └── p3r-theme.toml  # Authoritative Makoto Blue (+ extensible schema) palette & typography tokens
├── rice/
│   ├── niri/           # Production SDDM (p3r-session.kdl) + nested dev (nested-dev.kdl) configs
│   ├── sddm/           # Non-invasive Niri — P3R desktop entry
│   └── README.md       # Per-app isolation guide (Zero-Leakage contract)
├── scripts/            # BYO-Assets Steam extractor, asset packager, SDDM installer, perf gate
├── data/               # Shared UI layout/VFX contract (p3r-ui-contract.json)
└── docs/               # ADRs, design specs, research notes, r/unixporn posting kit
```

### 12-Target Single-Source Theme Compiler (`p3r-theme`)

Every color token in `themes/p3r-theme.toml` compiles deterministically into `~/.cache/p3r-rice/generated/` in under `2 ms`:

- **Compositor & Shell:** `Niri` (`colors.kdl`), `p3r-shell` (`p3r-shell-theme.toml`), `mako` (`config`)
- **Terminal & CLI Stack:** `Ghostty` (`theme`), `Fish` (`p3r-theme.fish`), `btop` (`p3r.theme`), `fastfetch` (`config.jsonc`), `Yazi` (`theme.toml`)
- **Toolkits & Editors / Browser:** `GTK 3 & GTK 4` (`P3R-Reload`), `Neovim` (`p3r-palette.lua`), `VS Code` (`p3r-color-theme.json`), `Zen Browser` (`p3r-tokens.css`)

### Keyboard Navigation (`Camp Menu`)

- `Super+Tab` (or `Super+Space`): Toggle 3D Camp Menu Root
- `1`–`6`: Jump straight to `SKILL` (Apps) · `ITEM` (MPRIS / Clipboard) · `EQUIP` (Audio / Brightness / Wi-Fi) · `PERSONA` (Rig & GPU Tier) · `STATUS` (Metrics & Workspaces) · `SYSTEM` (Power & Display Config)
- `/` or typing in `SKILL`: Live instant `.desktop` app filter (`zwp_text_input_v3` / `fcitx5` ready)
- `Up` / `Down` · `Enter` · `Backspace` · `Esc`: Menu navigation & dismissal

---

## Hardware Portability

| Profile | GPU Class | Target Behavior |
| :--- | :--- | :--- |
| **`Full`** | Intel Iris Xe, AMD RDNA2+, NVIDIA (`VK_ICD_FILENAMES` / adapter auto-select) | `1.0x` native scale, full `WaterLight` + `OlOpCamp` + 60 FPS Camp animations |
| **`Balanced`** | Mid-tier iGPUs (Intel UHD / Vega) | Reduced background caustic cost on battery (`30 FPS`) |
| **`Lite`** | Older Intel Gen8–Gen10 (`hasvk` e.g. ThinkPad X280) | Simplified outline pass & cached backdrop cadence |

`scripts/detect-gpu-env.sh` automatically selects the host Vulkan iGPU ICD without hardcoding mutable `/dev/dri/renderD*` indices.

---

## Quick Start (Makoto Blue v1)

> **Important Asset Notice:** Zero copyrighted Persona 3 Reload assets are stored in this repository. Before running `p3r-shell`, prepare Makoto (`PC0051`) assets using **either** your Steam installation of Persona 3 Reload (**Option A**) or a verified Makoto Asset Pack (**Option B**). Running `p3r-shell` without baked assets exits cleanly with setup instructions rather than rendering synthetic fallback geometry.

### 1. System Prerequisites (Arch Linux)

```bash
paru -S --needed rustup niri ghostty mako yazi btop fastfetch libnotify pipewire-pulse
rustup default stable
```

Optional runtime conveniences supported by `Camp Menu` tabs: `wpctl` (`wireplumber`), `brightnessctl`, `nmcli` (`NetworkManager`), `cliphist` (`wl-clipboard`), and `playerctl` (`MPRIS`).

### 2. Build Release Binaries

```bash
git clone https://github.com/AtelierMizumi/p3r-linux-rice.git
cd p3r-linux-rice
cargo build --release --workspace
```

### 3. Prepare Makoto (`PC0051`) Assets

**Option A — Extract directly from your Steam copy of Persona 3 Reload (`AppID 2161700`):**

```bash
# 1. Verify Steam library detection (and validate P3R Pak files)
bash scripts/extract-p3r-steam.sh --detect

# 2. Validate extracted raw files, bake PC0051.p3rbin + KTX2/BC7 textures, and install fonts & SFX
bash scripts/extract-p3r-steam.sh
```

*(If your raw Unreal exports live in a custom directory, pass `--extract-dir /path/to/r2`.)*

**Option B — Verify & install a pre-baked Makoto Asset Pack archive (`p3r-makoto-assets-v1.tar.zst`):**

```bash
# Verifies SHA256SUMS and installs PC0051.p3rbin, KTX2 textures, display font, and UI SFX cues
bash scripts/install-asset-pack.sh /path/to/p3r-makoto-assets-v1.tar.zst
```

*(You can also package your own backup archive after extraction via `bash scripts/package-asset-pack.sh --out-dir ./dist`.)*

### 4. Preview Safely in a Nested Window (Zero Root / Zero Host Changes)

```bash
# Validate generated config without launching
bash scripts/try-session.sh --dry-run

# Launch an interactive Niri — P3R preview window inside your current desktop
bash scripts/try-session.sh
```

### 5. Install as Selectable SDDM Session (`Niri — P3R`)

```bash
# Inspect exact actions first
bash scripts/install-sddm.sh --dry-run

# Install binaries, rice session assets, and /usr/share/wayland-sessions/p3r-niri.desktop
sudo bash scripts/install-sddm.sh
```

Verify installation at any time with `bash scripts/install-sddm.sh --check`, or remove cleanly with `sudo bash scripts/install-sddm.sh --uninstall`.

---

## Verification & Quality Gates

```bash
# Unit & crate tests
cargo test --workspace

# Repository hygiene, schema, SDDM installer, and asset-script suites
bash tests/run-all.sh

# Host environment & Niri config validation
bash scripts/perf-gate.sh --check-env
niri validate -c rice/niri/p3r-session.kdl
```

---

## Further Documentation

- [`GLOSSARY.md`](GLOSSARY.md) — Canonical architecture vocabulary (`CaRtOp Cutout`, `OlOpCamp Outline`, `One-Shot Freeze Capture`, `Power Governor`, `Live Hot-Switch`)
- [`rice/README.md`](rice/README.md) — Complete 3-session isolation matrix
- [`docs/adr/`](docs/adr/) — Architectural Decision Records (`ADR-0001` through [`ADR-0007`](docs/adr/0007-makoto-v1-release-and-asset-distribution.md))
- [`docs/SHOWCASE-R-UNIXPORN.md`](docs/SHOWCASE-R-UNIXPORN.md) — `r/unixporn` posting checklist & showcase notes

---

## Legal & Non-Affiliation Disclaimer

- All source code, WGSL shaders, scripts, Niri configs, and documentation in this repository are licensed under the [**MIT License**](LICENSE).
- *Persona 3 Reload*, its characters, 3D models, UI art, fonts, and audio cues are the intellectual property of **ATLUS / SEGA**. This project is an unofficial fan-made desktop environment with no affiliation or endorsement from ATLUS or SEGA.
- No copyrighted game binaries, textures, meshes, proprietary fonts, or audio files are included in or distributed via this repository. Users must supply legitimately owned assets locally via the scripts above.
