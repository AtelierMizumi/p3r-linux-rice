# Niri Autostart & Window Layout Notes

Notes to carry over when wiring app autostart and window placement into the P3R Niri session (`session/p3r-niri.kdl`).

## Autostart Apps
- **Zalo client**: use `zalux` (window `app-id`: `^zalux-r$`) instead of the deprecated `ctdozlite`.
  - Workspace: `browser` (`default-column-width { proportion 0.6; }`).
  - Note: the Zalux-R AppImage rewrites `~/.local/share/applications/zalux-r.desktop` on launch with a temporary `/tmp/.mount_...` `Exec=` path. Keep a fixed `~/.local/share/applications/zalux.desktop` pointing to `~/.local/bin/zalux` with `Icon=zalux-r` and `StartupWMClass=zalux-r`.
- **Claude Desktop**: launch `claude-desktop` (window `app-id`: `^com\.anthropic\.Claude$`).
  - Workspace: `games` (alongside `antigravity`, `antigravity-app`, `com.microsoft.VSCode`, `zcode`).
- **Antigravity**: include both `^antigravity$` and `^antigravity-app$` in the `games` workspace rule.

## Multi-Window Zen Browser (`main` vs `Alas`)
- Do **not** rely on a single generic `app-id="^zen$"` rule or naive first-match fallback by `app_id`.
- Always emit / define the generic rule first, then the specific `Alas` rule:
  - `match app-id=r#"^zen$"#` → `open-on-workspace "coding"` (external monitor).
  - `match app-id=r#"^zen$"# title=r#"^Alas"#` → `open-on-workspace "monitor"` (laptop panel).
- In layout-restore scripts, when falling back from exact title match to `app_id` match for multi-window apps, guard `Alas` titles separately so an `Alas` window is never matched to the main Zen row (and vice versa).

## Session-Wrapper Configs
- If the P3R session generates a derived Niri config (similar to `oneplus.kdl` being regenerated from `~/.config/niri/config.kdl` at login), make all rule/autostart edits in the **source** config (`~/.config/niri/config.kdl` or the P3R session's own source file), never only in the generated file.
