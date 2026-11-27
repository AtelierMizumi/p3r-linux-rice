# Visual Isolation Map (`rice/`)

All visual overrides remain strictly scoped to the `Niri — P3R` session (`P3R_RICE=1`), preserving `XDG_CONFIG_HOME=~/.config` (bookmarks, history, credentials, `fcitx5`) and leaving `Niri — Mizu` and `KDE Plasma` untouched.

| Target | Isolation Mechanism | Generated Artifact (`~/.cache/p3r-rice/generated/`) | Status |
|---|---|---|---|
| `niri` | `niri -c rice/niri/p3r-session.kdl` | `niri/colors.kdl` | Active (`Makoto Blue v1`) |
| `p3r-shell` | `VK_DRIVER_FILES` (`auto` / `intel_icd.json`) | `p3r-shell-theme.toml` | Active |
| `gtk3/gtk4` | `GTK_THEME=P3R-Reload` | `gtk/P3R-Reload/gtk-4.0/gtk.css` | Active |
| `ghostty` | `--config-file=.../ghostty/theme` | `ghostty/theme` | Active |
| `mako` | `mako -c .../mako/config` | `mako/config` | Active |
| `yazi` | `YAZI_CONFIG_HOME` / generated `theme.toml` | `yazi/theme.toml` | Active |
| `fish` | `if set -q P3R_RICE` branch | `fish/p3r-theme.fish` | Active |
| `btop` & `fastfetch` | Session CLI `--config` / generated configs | `btop/p3r.theme`, `fastfetch/config.jsonc` | Active |
| `nvim` | `if vim.env.P3R_RICE == "1"` palette require | `nvim/p3r-palette.lua` | Active |
| `vscode` | `vscode/p3r-color-theme.json` | `vscode/p3r-color-theme.json` | Generated |
| `zen-browser` | `zen-browser -P P3R` | `zen/chrome/p3r-tokens.css` | Generated |
| `sddm` | `/usr/share/wayland-sessions/p3r-niri.desktop` | Installed by `scripts/install-sddm.sh` | Manual `sudo` |
