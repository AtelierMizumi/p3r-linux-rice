# Installing the `P3R Desktop (Niri)` SDDM Sessions & Theme

The repository never runs `sudo` or modifies your existing `KDE Plasma`, `Niri — Mizu` (`p3r-niri-legacy.desktop`), default `niri` (`niri.desktop`), `/etc/sddm.conf.d/10-theme.conf`, or `~/.config/niri`. Installing the SDDM bundle is an explicit owner-run step.

`scripts/setup.sh` does everything on this page for you, packages and build included (see the README). This page is about the single steps.

## What Gets Installed

- **Binary & session entrypoint:** `/usr/local/bin/p3r-daemon`, `/usr/local/bin/p3r-niri-session` (`scripts/p3r-niri-session.sh`)
- **Isolated desktop assets (`/usr/local/share/p3r-desktop/`):**
  - `p3r-niri.kdl` (`session/p3r-niri.kdl`) — isolated `niri` compositor config (layout, cyan focus ring, keybindings, spawn-at-startup)
  - `p3r-mako.conf` (`session/p3r-mako.conf`) & `p3r-kitty.conf` (`session/p3r-kitty.conf`) — isolated P3R-styled notifications and terminal
  - `wallpaper.png` — only with `--desktop-wallpaper PATH`; without a picture of yours the desktop shows the game's title scene (`scripts/build-title.py`)
  - `p3r-shell/` (`shell/p3r-shell/`) — Quickshell (`0.3.2`) desktop layer providing the wallpaper (`WallpaperLayer.qml`), top P3R HUD (`HudBar.qml`), volume/brightness OSD (`OsdOverlay.qml`), typing-language card (`ImeCard.qml`), PAM lock screen (`LockScreen.qml`), and the midnight and day-change scenes (`MidnightScene.qml`, `DayChangeScene.qml`)
- **Wayland login options (`/usr/share/wayland-sessions/`):**
  - `p3r-niri.desktop` → **`P3R Desktop (Niri)`** (starts `niri --session -c /usr/local/share/p3r-desktop/p3r-niri.kdl`: `fcitx5` + `polkit` + `mako`, IME/Wayland env sync to `dbus`/`systemd --user`, Intel-only `p3r-shell`, crash-loop `p3r-daemon` supervisor, and optional `~/.config/p3r-desktop/startup.sh` hook)
  - *(Optional, `--with-safe-mode`)* `p3r-niri-safe.desktop` → **`P3R Desktop (Niri — Safe Mode)`** (`--safe` recovery session: omitted by default to keep SDDM clean, and any previously managed `p3r-niri-safe.desktop` is removed automatically when installing without `--with-safe-mode`)
- **SDDM Qt6 theme (`p3r-reload`):** `/usr/share/sddm/themes/p3r-reload/` (`QtVersion=6`, pure QtQuick using measured P3R footage colours; zero idle 60fps loop). With the art of `scripts/build-login.py` it is the game's Load screen: sessions are the save slots, `Up`/`Down` choose one, `Enter` logs in, `F10` opens sleep, restart and shut down, `F2` changes the user if there are several. Without the art, or with a broken file, the plain screen stays
- **SDDM drop-in options:** `/etc/sddm.conf.d/20-p3r-sddm.conf` (`Current=p3r-reload`, `CursorTheme=breeze_cursors`, `Numlock=on`, `RememberLastUser=true`, `RememberLastSession=true`)

## Prerequisites & Local Visual Preview (No `sudo`)

1. Build the release daemon and pack your local assets (see [`docs/install-assets.md`](install-assets.md)):

```bash
cargo build --release -p p3r-daemon
# Optional game sounds: pass --audio-cues "$P3R_EXTRACT_DIR/audio/cues" to scripts/install-assets.sh. It packs the
# menu cues and puts the message sound in <pack>/../sounds/notify.wav. P3R_SFX_VOLUME (0 to 1) sets the menu level.
```

2. Verify the live desktop stack (wallpaper + HUD + Kitty + Camp Menu), headless nested tests, and SDDM greeter locally before installing:

```bash
scripts/preview-desktop.sh --interactive      # Interactive nested desktop (Mod = Alt)
scripts/preview-desktop.sh --capture-dir out  # Captures 6 PNGs & checks 0 NVIDIA fds / 0 QML errors
scripts/preview-nested.sh
scripts/off-screen.sh -- scripts/preview-sddm.sh out
```

`scripts/preview-sddm.sh` runs the real greeter inside a throw-away nested `niri` against `scripts/stub-sddm.py`, which plays the SDDM daemon and agrees only to the password `right`: PAM and your account are never involved. It fails on QML errors and writes `out/sddm-preview-1080p.png`; its options show many sessions, long names, a refused password or the screen without art.

## Startup Initialization, Logs & Custom User Hook

When `P3R Desktop (Niri)` starts:

- Prepends `/usr/local/bin` and `~/.local/bin` to `PATH`, exports `XDG_CURRENT_DESKTOP=niri`, `XDG_SESSION_TYPE=wayland`, `QT_IM_MODULE=fcitx`, `XMODIFIERS=@im=fcitx`, `SDL_IM_MODULE=fcitx` (and unsets `GTK_IM_MODULE`: GTK uses the Wayland input method), `QT_QPA_PLATFORM="wayland;xcb"`, `QT_WAYLAND_DISABLE_WINDOWDECORATION=1`, and `ELECTRON_OZONE_PLATFORM_HINT=auto`.
- Runs `niri --session` on real TTY/SDDM login so portal and systemd user services track the session cleanly.
- Runs `p3r-niri-session --startup-init` to import these variables into `dbus-update-activation-environment --systemd` and `systemctl --user import-environment`, launch `polkit-kde-authentication-agent-1`, `fcitx5 -d --replace`, isolated `mako -c .../p3r-mako.conf`, and optional `${XDG_CONFIG_HOME:-$HOME/.config}/p3r-desktop/startup.sh`.
- Runs `p3r-niri-session --shell` (on a machine with an Intel card: Intel Vulkan ICD + Mesa EGL isolation so `quickshell` touches `0` NVIDIA devices) and `p3r-niri-session --supervise` (`p3r-daemon`), persisting logs under `${XDG_STATE_HOME:-$HOME/.local/state}/p3r-desktop/` (`startup.log`, `shell.log`, `daemon.log`). If `p3r-niri-session --toggle` fails to open the overlay, it sends a visible `notify-send` / `mako` alert pointing to `daemon.log`.

## Lock Screen & Day Change

- **Lock (`Super+Escape`, sleep, `loginctl lock-session`):** the game's title screen. The classroom window by day (06:00 to 16:59), the moon otherwise. The first letter opens the field and is already part of the password; `Enter` or a click on the words opens it empty; `Escape`, or 20 s without a key, goes back. PAM's own messages are shown. The password is checked by the PAM service `system-auth`, or `common-auth` where the distribution calls it that. The scene rests 10 s after the last key and hardly moves on battery.
- **Day change:** plays at the first unlock of a new day, about 4.7 s; any key or click ends it. It is skipped for the day when a window is on a visible workspace, and waits for the next unlock during the Dark Hour. The first unlock after installing only stores the date (`${XDG_STATE_HOME:-$HOME/.local/state}/p3r-desktop/day-shown`). `p3r-niri-session --day-change` plays it at any time.
- **Pictures:** `scripts/build-title.py` and `scripts/build-day-change.py`, see [`docs/extracting-assets.md`](extracting-assets.md). Without them the lock shows the same words and field on plain blue, and the day change does not play.
- **A failing scene never keeps the session locked:** the lock leaves after 300 ms at the latest once the password was right. If the shell dies while locked, the next one locks again.
- **Check without a real password:** `scripts/off-screen.sh -- scripts/test-lock.sh out/lock` (needs `target/release/p3r-daemon` and `cargo build --release -p p3r-daemon --example keys`).
- A new version is used after the next login: a running shell does not reload, so that a standing lock is never dropped.

## Install (Owner-Run)

Inspect the exact actions first with `--dry-run`:

```bash
scripts/install-session.sh --dry-run
```

Then install everything:

```bash
sudo scripts/install-session.sh
```

Optional installer flags:

- `--no-sddm-theme` — install only the `P3R Desktop (Niri)` Wayland session without touching `/etc/sddm.conf.d/` or `/usr/share/sddm/themes/`
- `--with-safe-mode` — also install `P3R Desktop (Niri — Safe Mode)` (`p3r-niri-safe.desktop`) into `/usr/share/wayland-sessions/` (omitted by default to keep SDDM clean)
- `--numlock off` — set `Numlock=off` in `20-p3r-sddm.conf` (default: `on`)
- `--background /path/to/wallpaper.png` — copy a custom wallpaper into the installed `p3r-reload` theme and set `Background=` in the installed `theme.conf`
- `--font-dir /path/to/fonts` — copy `.ttf`/`.otf` fonts into the installed `p3r-reload/fonts/`
- `--login-art DIR` — art of the Load-style login screen, copied to `p3r-reload/art/`. Default: `~/.local/share/p3r-desktop/login` of the user who called `sudo`, made by `scripts/build-login.py`. All five files or none; links are refused

SDDM reads `/etc/sddm.conf.d/` in the order of the names and the last `Current=` wins. If another theme has a later file (such as `30-mizu.conf`), choose this one with a file of its own, and delete that file to go back:

```bash
printf '[Theme]\nCurrent=p3r-reload\n' | sudo tee /etc/sddm.conf.d/40-p3r-login.conf
```

The uninstaller does not know this file: delete it first.

Notes for `fish` shell users: all scripts start with `#!/usr/bin/env bash` and run directly via `sudo scripts/install-session.sh`.

## Recovery & Hybrid GPU / NVIDIA Suspend Check

- `p3r-niri-session --supervise` restarts `p3r-daemon` with bounded exponential backoff (`1s`, `2s`, `4s`). If the asset pack is missing/corrupt or the daemon crashes 3 times within `15s`, it opens `p3r-daemon fallback` (Retry / Open Terminal / Exit Session).
- If a custom `~/.config/p3r-desktop/startup.sh` breaks login, run `p3r-niri-session --safe` from a TTY (or reinstall with `--with-safe-mode` to restore **`P3R Desktop (Niri — Safe Mode)`** in SDDM).
- During an active `P3R Desktop (Niri)` session, verify GPU isolation:

```bash
scripts/check-nvidia-suspend.sh
```

## Rollback / Uninstall (Owner-Run)

Instant fallback to the greeter chosen by your other files (delete `40-p3r-login.conf` too, if you made it) without removing sessions:

```bash
sudo rm -f /etc/sddm.conf.d/20-p3r-sddm.conf
```

- Remove every `p3r-desktop-fresh` managed file cleanly (preserves `plasma.desktop`, `niri.desktop`, `p3r-niri-legacy.desktop`, `10-theme.conf`, and `~/.config`):

```bash
sudo scripts/uninstall-session.sh
```

For customizing the **Limine 12 boot menu** to match SDDM, see [`docs/install-limine.md`](install-limine.md).
