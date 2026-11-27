# Repository Rules (`p3r-linux-rice`)

## 1. Clean-Room & Asset Hygiene
- Use only real extracted P3R assets from `$P3R_EXTRACT_DIR` (`~/.local/state/agent-artifacts/p3r-re/2026-11/r2`).
- Never read, search, or reference quarantined legacy directories or free VRM models.
- Never commit binary files (`*.p3rbin`, `*.ktx2`, `*.glb`, `*.png`, `*.wav`, `*.ogg`, `*.ttf`, `*.otf`, `*.vrm`) or generated output directories.
- Never leave unfinished-marker or fake-data tokens in code, data, or documentation (enforced by `tests/test_phase0_foundation.sh`).

## 2. Intel iGPU Isolation
- `p3r-shell` must run exclusively on Intel Iris Xe (`DeviceType::IntegratedGpu`, PCI vendor `0x8086`) via `VK_DRIVER_FILES=/usr/share/vulkan/icd.d/intel_icd.json` plus runtime adapter verification.
- Never hardcode `/dev/dri/renderD128` or `/dev/dri/renderD129` because DRM node numbering can change across boots.

## 3. Three-Session Zero-Leakage
- Keep `XDG_CONFIG_HOME=~/.config` intact so bookmarks, history, git credentials, and `fcitx5` remain shared.
- Isolate only the visual layer using per-app native mechanisms (`niri -c`, `GTK_THEME=P3R-Reload`, `YAZI_CONFIG_HOME`, `P3R_RICE=1` branches, `zen-browser -P P3R`, VS Code profile).
- Never modify `KDE Plasma` or `Niri — Mizu` defaults.

## 4. Verification & Shell Scripts
- Every script must begin with `#!/usr/bin/env bash`.
- Run `bash tests/run-all.sh` and `bash scripts/perf-gate.sh --check-env` after changes.
- Never run `git push`, force-push, or `sudo` automatically.
