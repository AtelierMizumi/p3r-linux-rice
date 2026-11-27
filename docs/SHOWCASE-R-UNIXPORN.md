# `r/unixporn` Showcase Strategy & Posting Kit

> Synthesized from `r/unixporn` top-performing Wayland/Niri/Rust showcases and posting rules.

## What Drives 1k+ Upvotes & 500+★ GitHub Stars

1. **Real Architecture Flex (Custom Code > Copy-Pasted Configs):**
   - `r/unixporn` heavily rewards original compiled shells written from scratch (Rust + `wgpu`, custom shaders, sub-40 ms startup, `0%` GPU idle) over stock `waybar` + `rofi` tweaks.
2. **Cohesive Midnight Ink + Accent Palette Across Every Window:**
   - A single authoritative theme manifest compiling `niri`, `ghostty`, `yazi`, `btop`, `fastfetch`, `mako`, `nvim`, `gtk`, and `zen-browser` prevents clashes between clean shell chrome and actual work windows.
3. **The Mandatory "Busy Screenshot" Alongside the Eye-Candy Shell:**
   - Showcases must prove daily-driver usability: scrollable tiled windows (`Ghostty` + `fastfetch` + `btop` + `yazi` + `nvim`) + notification toast + clean Field Mode (`0px` bar) + full 3D `Overlay Surface`.
4. **Honest Documentation & Easy Try-Out:**
   - High-star repos make onboarding effortless: hardware/GPU portability notes (Intel Iris Xe / Gen8–11 `hasvk` / AMD / NVIDIA, ThinkPad X280 `Lite` tier), clean screenshots, non-sudo preview (`scripts/try-session.sh`), and one-command SDDM setup (`sudo bash scripts/install-sddm.sh`).

---

## Pre-Flight Checklist Before Posting

1. Run `bash scripts/install-sddm.sh` locally if you want to test logging in from SDDM first.
2. Upload your local asset archive (`$P3R_ARTIFACTS_DIR/p3r-makoto-assets-v1.tar.zst` + `.sha256`) to Google Drive / file host and replace `<YOUR_ASSET_PACK_LINK>` in `README.md` if sharing a pre-baked bundle for Steam P3R owners (optional — Steam owners can also run `scripts/extract-p3r-steam.sh`).
3. Flip repository visibility to **Public** on GitHub (`gh repo edit AtelierMizumi/p3r-linux-rice --visibility public`).
4. Edit `README.md` on GitHub web UI and drag-and-drop `$P3R_ARTIFACTS_DIR/p3r-linux-rice-showcase-1080p.mp4` into the hero video slot (GitHub hosts inline MP4 playback automatically when uploaded in Issues/PRs/README editor).
5. Post to `r/unixporn` during peak US/EU morning-afternoon UTC (`14:00–17:00 UTC`), attaching either the showcase MP4 directly as a Reddit Video post OR the verified PNG gallery (`03-camp-menu-root.png`, `02-busy-workspace.png`, `01-field-desktop.png`, `04-camp-menu-skill.png`, `05-camp-menu-status.png`), then immediately post the `[Details]` comment below.

---

## Recommended Post Titles (`[Niri]`)

- **Option 1 (Technical + Eye-Candy Hook — Recommended):**
  `[Niri] I built a real-time 3D Persona 3 Reload Wayland shell in Rust + wgpu (35.7ms cold start, 0% GPU idle, frozen desktop cutout shader)`
- **Option 2 (Short Aesthetic Hook):**
  `[Niri] Persona 3 Reload — Custom Rust/wgpu 3D Wayland Shell & Full Midnight Ink Rice`

---

## Ready-to-Paste `[Details]` Comment

```markdown
- **Distro:** Arch Linux (Kernel + `niri 26.04`)
- **Compositor:** Niri (scrollable tiling Wayland compositor)
- **Custom 3D Shell:** [`p3r-shell`](https://github.com/AtelierMizumi/p3r-linux-rice) — written from scratch in **Rust + `wgpu` (Vulkan)** with `zwlr_layer_shell_v1` + `zwlr_screencopy_manager_v1` One-Shot Freeze Capture
- **Terminal & Shell:** `ghostty` + `fish` + `fastfetch` + `btop` + `yazi` + `nvim` (compiled from a single `themes/p3r-theme.toml` source via `p3r-theme`)
- **Notifications:** `mako`
- **Fonts:** `FOT-SkipPro-E` / `Amrys-Medium` (display, user-supplied), `Be Vietnam Pro` (UI), `JetBrains Mono` (monospace)
- **Performance & Hardware Support:**
  - `35.66 ms` cold start (`<40 ms` target) from baked `.p3rbin` + `KTX2/BC7` GPU textures
  - `0%` overlay GPU callbacks when hidden; smart Power Governor (`60 FPS AC / 30 FPS Bat / 0 FPS occluded`)
  - Hybrid iGPU isolation (`Intel Iris Xe` / `AMD APU` / `ThinkPad X280 Lite tier`)
- **Zero copyrighted game assets distributed in git:** Bring-Your-Own-Assets script for Steam P3R owners included (`scripts/extract-p3r-steam.sh`).
- **Dotfiles & Source:** https://github.com/AtelierMizumi/p3r-linux-rice
```
