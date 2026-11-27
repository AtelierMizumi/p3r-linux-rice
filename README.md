# Persona 3 Reload 3D Linux Rice (`p3r-linux-rice`)

A native Wayland desktop shell and total-system visual environment inspired by **Persona 3 Reload**, built in **Rust + `wgpu` (Vulkan) + Wayland Layer-Shell** for Arch Linux + Niri (`26.04+`), with strict **3-session zero-leakage isolation** alongside `Niri — Mizu` and `KDE Plasma`.

## Architecture Overview

1. **`crates/p3r-shell`** — Single-binary 3-layer Wayland Layer-Shell daemon (`Layer::Background`, `Layer::Top` HUD, `Layer::Overlay` `Super` menu) forced onto Intel Iris Xe iGPU (`0x8086`, zero NVIDIA dGPU wakeups).
2. **`crates/p3r-baker`** — Offline pure-Rust asset compiler that merges extracted 4-part P3R GLBs + `AnmUI` clips into `.p3rbin` and encodes `KTX2/BC7` textures into `~/.cache/p3r-rice/baked/`.
3. **`crates/p3r-theme`** — Single-source theme compiler reading [`themes/p3r-theme.toml`](themes/p3r-theme.toml) to emit `~/.cache/p3r-rice/generated/` artifacts and drive `< 300 ms` live character hot-switching (`Makoto Blue` <-> `Kirijo Crimson`).
4. **`rice/` & `scripts/`** — Native visual-isolation configs (`Niri`, `GTK3/4`, `Ghostty`, `mako`, `yazi`, `fish`, `nvim`, `VS Code`, `Zen Browser`), nested Niri dev harness, and quantitative performance gate.

## Documentation

- Domain vocabulary: [`GLOSSARY.md`](GLOSSARY.md)
- Architecture Decision Records: [`docs/adr/`](docs/adr/)
- Theme single source of truth: [`themes/p3r-theme.toml`](themes/p3r-theme.toml)
- Visual isolation map: [`rice/README.md`](rice/README.md)

## Package Budget (v1)

Exactly three new Arch packages are required beyond the existing host tools:

```bash
paru -S --needed rustup mako yazi
rustup default stable
rustup component add rust-analyzer
```

## Quickstart (Phase 0 & Phase 1 Verification)

```bash
# Check host GPU, Wayland protocols, Niri, and extracted asset readiness
bash scripts/perf-gate.sh --check-env

# Run all Phase 0 hygiene, config, schema, and harness tests
bash tests/run-all.sh

# Start / inspect / stop an isolated nested Niri dev session
bash scripts/nested-dev.sh gpu-check
bash scripts/nested-dev.sh start
bash scripts/nested-dev.sh stop
```

## Roadmap

- **Phase 0 (Current):** Monorepo scaffold, `GLOSSARY.md`, 5 foundational ADRs, `themes/p3r-theme.toml`, `scripts/nested-dev.sh`, `scripts/perf-gate.sh`, automated test suite.
- **Phase 1 (Prototype Spike):** Prove `Layer::Overlay` on Intel Iris Xe (`wgpu` Vulkan) + `SK_PC0051` `.p3rbin`/`KTX2` + WGSL ADR-0008 `CaRtOp`/`OlOpCamp` at 60 FPS, `0%` hidden GPU, `< 16 ms` 1-Shot Freeze Capture, and suspend/resume swapchain recovery.
- **Phase 2 (Full `p3r-shell`):** Complete 3-layer shell, `zwp_text_input_v3` (`fcitx5` EN/VI/JP), multi-monitor `Primary Output` + `Focused Output`, Power Governor, Niri IPC, and PipeWire SFX.
- **Phase 3 (Total-System Theme Engine & 3rd Session):** Complete 12-target `p3r-theme` compiler, `< 300 ms` live hot-switch, and SDDM `Niri — P3R` session with verified zero-leakage to `Mizu` and `KDE Plasma`.
