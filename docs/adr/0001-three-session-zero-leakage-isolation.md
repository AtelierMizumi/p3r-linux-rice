# 0001 — Three-Session Zero-Leakage Isolation

- **Status:** accepted

## Context

The workstation already runs two daily-driver desktop sessions: `KDE Plasma` and `Niri — Mizu` (Project Sekai). Adding a Persona 3 Reload desktop environment must neither overwrite existing Plasma/Mizu visuals nor force the user into an isolated `XDG_CONFIG_HOME` where browser bookmarks, shell history, SSH/git state, and `fcitx5` EN/VI/JP profiles disappear.

## Decision

Introduce a third independent SDDM Wayland session (`Niri — P3R`, exporting `P3R_RICE=1`) that keeps `XDG_CONFIG_HOME=~/.config` intact and isolates only the visual layer via each application's native mechanism:

- `Niri`: launched explicitly with `niri -c ~/.config/p3r-rice/niri/config.kdl`.
- `GTK3/GTK4` (`nautilus`): `GTK_THEME=P3R-Reload` located in `~/.local/share/themes/P3R-Reload/` (never touching `~/.config/gtk-4.0/gtk.css`).
- `Ghostty`, `mako`, `yazi`: CLI config flags or `YAZI_CONFIG_HOME`.
- `Fish` & `Neovim`: guarded runtime branch on `P3R_RICE=1` inside existing user configs.
- `VS Code` / `Antigravity`: local extension `rice/vscode-theme/` + `--profile "P3R"`.
- `Zen Browser`: dedicated profile `zen-browser -P P3R` with `userChrome.css` / `userContent.css`.

Shared non-visual infrastructure (`niri-render-gpu`, `niri-portals.conf`, `niri-mimeapps.list`, `fcitx5-cycle`, `pipewire-clean-voice-mic`, `xwayland-satellite`, `prime-run`) is inherited cleanly from `~/Projects/Tools/dotfiles`. Emergency recovery binds (`Mod+Return` for Ghostty and `Mod+Shift+E` to quit Niri) stay owned directly by Niri so a crash in `p3r-shell` never locks the user out.

## Considered Options

1. **Override `XDG_CONFIG_HOME=~/.config/p3r-rice`** — rejected because it fractures bookmarks, editor extensions, history, and `fcitx5` state across sessions.
2. **Swap symlinks under `~/.config` at login** — rejected because race conditions or an interrupted logout can leak P3R styling into `Mizu` or `KDE Plasma`.

## Consequences

- `KDE Plasma` and `Niri — Mizu` remain byte-for-byte untouched by P3R logins.
- Application state stays unified while all visual artifacts live under `~/.cache/p3r-rice/generated/` and `~/.config/p3r-rice/`.
