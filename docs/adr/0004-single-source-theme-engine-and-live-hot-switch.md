# 0004 — Single-Source Theme Engine and < 300 ms Live Hot-Switch

- **Status:** accepted

## Context

Visual styling across a Wayland desktop normally drifts across disconnected configs (`niri`, terminal, editor, browser, file manager, notifications). At the same time, saturated Persona 3 Reload cyan/crimson shell chrome causes eye strain if applied indiscriminately to code editors and long-form reading surfaces.

## Decision

1. **Single authoritative source:** `themes/p3r-theme.toml` is the sole theme definition, compiled by `crates/p3r-theme` into `~/.cache/p3r-rice/generated/` for all 12 targets: `p3r-shell`, `niri` (`colors.kdl` + custom GLSL window open/close/resize shaders), `mako`, `ghostty`, `fish`, `btop`, `fastfetch`, `yazi`, `GTK3/GTK4 (P3R-Reload)`, `nvim`, `VS Code / Antigravity`, and `Zen Browser`.
2. **Three-tier typography & two-level saturation:**
   - Display/HUD: `FOT-SkipPro-E` / `Amrys-Medium` / `DFHSGothic`.
   - UI/Body: `Be Vietnam Pro` + `Noto Sans CJK JP` (clean Vietnamese + Japanese support).
   - Code: `JetBrains Mono` / `Maple Mono`.
   - High-energy saturated tokens (`#008CFF` / `#C8102E`) stay confined to shell chrome, HUD, and active highlights; code/reading surfaces use low-glare **Midnight Ink** palettes meeting APCA/WCAG legibility.
3. **Live Hot-Switch (`< 300 ms`):** Switching characters inside `SYSTEM` (`Makoto Blue` <-> `Kirijo Crimson`) runs `p3r-theme switch`, writes all generated artifacts atomically, and dispatches parallel soft reloads (`niri`, `makoctl reload`, Ghostty `SIGUSR2`, `nvim` RPC/signal, VS Code theme setting, `yazi`, and `p3r-shell` shader uniforms).

## Considered Options

1. **Hand-maintain separate theme files per app** — rejected because dual-character switching (`Makoto` <-> `Kirijo`) would constantly fall out of sync.
2. **Apply raw `#008CFF` / `#00E5FF` directly to editor/terminal backgrounds** — rejected for poor long-session readability.

## Consequences

- Adding a new character palette in `themes/p3r-theme.toml` propagates consistently across the entire OS without manual per-app edits.
