# Visual Isolation Map (`rice/`)

All visual overrides remain strictly scoped to the `Niri — P3R` session (`P3R_RICE=1`), preserving `XDG_CONFIG_HOME=~/.config` and leaving `Niri — Mizu` and `KDE Plasma` untouched.

| Target | Isolation Mechanism | Generated Input (`~/.cache/p3r-rice/generated/`) | Phase |
|---|---|---|---|
| `niri` | `niri -c ~/.config/p3r-rice/niri/config.kdl` | `niri/colors.kdl`, `niri/shaders/*.glsl` | Phase 0 (`nested-dev.kdl`) / Phase 3 |
| `p3r-shell` | `VK_DRIVER_FILES=.../intel_icd.json` | `p3r-shell-theme.toml` | Phase 1–2 |
| `gtk3/gtk4` (`nautilus`) | `GTK_THEME=P3R-Reload` (`~/.local/share/themes/P3R-Reload/`) | `gtk/P3R-Reload/gtk-4.0/gtk.css` | Phase 3 |
| `ghostty` | `--config-file=...` | `ghostty/theme` | Phase 3 |
| `mako` | `mako -c ...` | `mako/config` | Phase 3 |
| `yazi` | `YAZI_CONFIG_HOME=...` | `yazi/theme.toml` | Phase 3 |
| `fish` | `if set -q P3R_RICE` branch | `fish/p3r-theme.fish` | Phase 3 |
| `nvim` | `if vim.env.P3R_RICE == "1"` branch | `nvim/p3r-palette.lua` | Phase 3 |
| `btop` & `fastfetch` | CLI `--config` / `XDG` wrapper flags | `btop/p3r.theme`, `fastfetch/config.jsonc` | Phase 3 |
| `code` / `antigravity` | Local extension `rice/vscode-theme/` + `--profile "P3R"` | `vscode/p3r-color-theme.json` | Phase 3 |
| `zen-browser` | `zen-browser -P P3R` (`userChrome.css`, `userContent.css`) | `zen/chrome/p3r-tokens.css` | Phase 3 |
| `sddm` | `/usr/share/wayland-sessions/niri-p3r.desktop` (human `sudo`) | N/A | Phase 3 |
