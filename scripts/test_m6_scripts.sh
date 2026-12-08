#!/usr/bin/env bash
# Automated shell tests for M6 scripts (install-assets space paths, session supervisor, installer).
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
W="$(mktemp -d)"
trap 'rm -rf "$W"' EXIT
fail=0

pass() { echo "PASS $1"; }
bad() { echo "FAIL $1"; fail=1; }

# 1. install-assets.sh handles spaces in repo path without word-splitting $ROOT
SPACE_ROOT="$W/repo with spaces"
mkdir -p "$SPACE_ROOT/scripts" "$SPACE_ROOT/data"
cp "$ROOT/scripts/install-assets.sh" "$SPACE_ROOT/scripts/install-assets.sh"
cp "$ROOT/data/pack-recipe.json" "$SPACE_ROOT/data/pack-recipe.json"
chmod +x "$SPACE_ROOT/scripts/install-assets.sh"

cat > "$W/ok-extract" <<'X'
#!/usr/bin/env bash
mkdir -p "$4"; exit 0
X
cat > "$W/ok-pack" <<'X'
#!/usr/bin/env bash
while [[ $# -gt 0 ]]; do [[ "$1" == --out ]] && out="$2"; shift; done
mkdir -p "$out"; exit 0
X
chmod +x "$W/ok-extract" "$W/ok-pack"

out=$(XDG_STATE_HOME="$W/state" P3R_AES_KEY="DUMMYKEY" P3R_EXTRACT_BIN="$W/ok-extract" P3R_PACK_BIN="$W/ok-pack" \
  "$SPACE_ROOT/scripts/install-assets.sh" --paks "$W" --pack "$W/pack-out" 2>&1); rc=$?
if [[ $rc -eq 0 && -d "$W/pack-out" ]]; then
  pass "install-assets handles spaces in ROOT"
else
  echo "$out"
  bad "install-assets handles spaces in ROOT"
fi

# Also check default extract_cmd/pack_cmd definition syntax when ROOT has spaces (bash -n + inspection).
if grep -q 'extract_cmd=(' "$ROOT/scripts/install-assets.sh" && grep -q 'pack_cmd=(' "$ROOT/scripts/install-assets.sh"; then
  pass "install-assets uses array cmds for spaces in ROOT"
else
  bad "install-assets uses array cmds for spaces in ROOT"
fi

# 2. p3r-niri-session.sh --supervise stops on clean exit 0 without invoking fallback
SESSION_SCRIPT="$ROOT/scripts/p3r-niri-session.sh"
if [[ -x "$SESSION_SCRIPT" ]]; then
  cat > "$W/daemon-ok" <<'X'
#!/usr/bin/env bash
exit 0
X
  cat > "$W/fb-marker" <<'X'
#!/usr/bin/env bash
echo "$*" > "${FB_LOG:?}"
exit 0
X
  chmod +x "$W/daemon-ok" "$W/fb-marker"
  FB_LOG="$W/fb1.log" P3R_DAEMON_BIN="$W/daemon-ok" P3R_FALLBACK_CMD="$W/fb-marker" P3R_BACKOFF_SCALE="0.01" \
    "$SESSION_SCRIPT" --supervise >/dev/null 2>&1; rc=$?
  if [[ $rc -eq 0 && ! -e "$W/fb1.log" ]]; then
    pass "supervisor exits cleanly on code 0"
  else
    bad "supervisor exits cleanly on code 0 (rc=$rc)"
  fi

  # 3. p3r-niri-session.sh --supervise triggers fallback after 3 rapid crashes (and immediately on missing pack)
  cat > "$W/daemon-fail" <<'X'
#!/usr/bin/env bash
count_file="${CRASH_COUNT:?}"
n=0
[[ -f "$count_file" ]] && n=$(cat "$count_file")
echo $(( n + 1 )) > "$count_file"
echo "vulkan: simulated crash $(( n + 1 ))" >&2
exit 1
X
  chmod +x "$W/daemon-fail"
  CRASH_COUNT="$W/crashes.txt" FB_LOG="$W/fb2.log" P3R_DAEMON_BIN="$W/daemon-fail" P3R_FALLBACK_CMD="$W/fb-marker" P3R_BACKOFF_SCALE="0.01" \
    "$SESSION_SCRIPT" --supervise >/dev/null 2>&1; rc=$?
  if [[ $rc -eq 0 && "$(cat "$W/crashes.txt")" == "3" && -s "$W/fb2.log" ]] && grep -q "simulated crash 3" "$W/fb2.log"; then
    pass "supervisor backs off and enters fallback after 3 fast crashes"
  else
    bad "supervisor backs off and enters fallback after 3 fast crashes (rc=$rc)"
  fi

  cat > "$W/daemon-nopack" <<'X'
#!/usr/bin/env bash
echo "p3r-daemon: pack asset P3R/Config/DefaultInput.ini: missing" >&2
exit 1
X
  chmod +x "$W/daemon-nopack"
  FB_LOG="$W/fb3.log" P3R_DAEMON_BIN="$W/daemon-nopack" P3R_FALLBACK_CMD="$W/fb-marker" P3R_BACKOFF_SCALE="0.01" \
    "$SESSION_SCRIPT" --supervise >/dev/null 2>&1; rc=$?
  if [[ $rc -eq 0 && -s "$W/fb3.log" ]] && grep -q "pack asset" "$W/fb3.log"; then
    pass "supervisor enters fallback immediately on missing pack asset"
  else
    bad "supervisor enters fallback immediately on missing pack asset (rc=$rc)"
  fi

  # 4. QuitSession exit code (11) calls niri msg action quit when NIRI_SOCKET is set
  mkdir -p "$W/stub-niri-bin"
  cat > "$W/stub-niri-bin/niri" <<'X'
#!/usr/bin/env bash
echo "$*" > "${NIRI_QUIT_LOG:?}"
exit 0
X
  cat > "$W/fb-quit" <<'X'
#!/usr/bin/env bash
exit 11
X
  chmod +x "$W/stub-niri-bin/niri" "$W/fb-quit"
  PATH="$W/stub-niri-bin:$PATH" NIRI_SOCKET="$W/fake-niri.sock" NIRI_QUIT_LOG="$W/niri-quit.log" \
    P3R_DAEMON_BIN="$W/daemon-nopack" P3R_FALLBACK_CMD="$W/fb-quit" P3R_BACKOFF_SCALE="0.01" \
    "$SESSION_SCRIPT" --supervise >/dev/null 2>&1; rc=$?
  if [[ $rc -eq 0 && -s "$W/niri-quit.log" ]] && grep -q "msg action quit --skip-confirmation" "$W/niri-quit.log"; then
    pass "fallback QuitSession (11) exits niri cleanly"
  else
    bad "fallback QuitSession (11) exits niri cleanly (rc=$rc)"
  fi
else
  bad "scripts/p3r-niri-session.sh missing or not executable"
fi

# 4. SDDM installer/uninstaller + SDDM theme + startup/safe mode checks
INSTALL_SCRIPT="$ROOT/scripts/install-session.sh"
UNINSTALL_SCRIPT="$ROOT/scripts/uninstall-session.sh"
KDL_FILE="$ROOT/session/p3r-niri.kdl"
DESKTOP_FILE="$ROOT/session/p3r-niri.desktop"
SAFE_DESKTOP_FILE="$ROOT/session/p3r-niri-safe.desktop"
SDDM_CONF_FILE="$ROOT/session/20-p3r-sddm.conf"
THEME_DIR="$ROOT/sddm/p3r-reload"

if [[ -f "$THEME_DIR/metadata.desktop" && -f "$THEME_DIR/theme.conf" && -f "$THEME_DIR/Main.qml" ]] \
  && grep -q '^QtVersion=6$' "$THEME_DIR/metadata.desktop" \
  && grep -q '^MainScript=Main.qml$' "$THEME_DIR/metadata.desktop"; then
  pass "sddm/p3r-reload metadata and theme files valid"
else
  bad "sddm/p3r-reload metadata and theme files valid"
fi

# 5. p3r-niri-session.sh --safe and --startup-init env/hook behavior
mkdir -p "$W/session-stub-bin"
cat > "$W/session-stub-bin/niri" <<'X'
#!/usr/bin/env bash
env > "${SAFE_ENV_LOG:?}"
echo "$*" > "${SAFE_ARGS_LOG:?}"
exit 0
X
cat > "$W/session-stub-bin/dbus-update-activation-environment" <<'X'
#!/usr/bin/env bash
echo "$*" > "${DBUS_SYNC_LOG:?}"
exit 0
X
cat > "$W/session-stub-bin/fcitx5" <<'X'
#!/usr/bin/env bash
echo "$*" > "${FCITX_LOG:?}"
exit 0
X
cat > "$W/user-startup-hook" <<'X'
#!/usr/bin/env bash
echo "hook-ran" > "${HOOK_RAN_LOG:?}"
X
cat > "$W/safe-term" <<'X'
#!/usr/bin/env bash
echo "safe-term-ran" > "${SAFE_TERM_LOG:?}"
X
chmod +x "$W/session-stub-bin/"* "$W/user-startup-hook" "$W/safe-term"

SAFE_ENV_LOG="$W/safe.env" SAFE_ARGS_LOG="$W/safe.args" P3R_NIRI_BIN="$W/session-stub-bin/niri" \
  "$SESSION_SCRIPT" --safe >/dev/null 2>&1; rc=$?
if [[ $rc -eq 0 ]] \
  && grep -q '^P3R_SAFE_MODE=1$' "$W/safe.env" \
  && grep -q '^P3R_NO_AUDIO=1$' "$W/safe.env" \
  && grep -q '^GTK_IM_MODULE=fcitx$' "$W/safe.env" \
  && grep -q '^QT_IM_MODULE=fcitx$' "$W/safe.env" \
  && grep -q '^XMODIFIERS=@im=fcitx$' "$W/safe.env"; then
  pass "p3r-niri-session --safe exports safe and IME env"
else
  bad "p3r-niri-session --safe exports safe and IME env (rc=$rc)"
fi

PATH="$W/session-stub-bin:$PATH" DBUS_SESSION_BUS_ADDRESS="unix:path=$W/dbus" \
  WAYLAND_DISPLAY="wayland-9" XDG_STATE_HOME="$W/state" \
  DBUS_SYNC_LOG="$W/dbus.log" FCT="" FCITX_LOG="$W/fcitx.log" \
  P3R_STARTUP_HOOK="$W/user-startup-hook" HOOK_RAN_LOG="$W/hook.log" \
  "$SESSION_SCRIPT" --startup-init >/dev/null 2>&1; rc=$?
sleep 0.2
if [[ $rc -eq 0 && -s "$W/dbus.log" && -s "$W/fcitx.log" && -s "$W/hook.log" ]]; then
  pass "p3r-niri-session --startup-init syncs env starts fcitx5 and runs user hook"
else
  bad "p3r-niri-session --startup-init syncs env starts fcitx5 and runs user hook (rc=$rc)"
fi

PATH="$W/session-stub-bin:$PATH" P3R_SAFE_MODE=1 WAYLAND_DISPLAY="wayland-9" \
  P3R_STARTUP_HOOK="$W/user-startup-hook" HOOK_RAN_LOG="$W/hook-safe.log" \
  P3R_SAFE_TERMINAL_CMD="$W/safe-term" SAFE_TERM_LOG="$W/safe-term.log" \
  "$SESSION_SCRIPT" --startup-init >/dev/null 2>&1; rc=$?
sleep 0.2
if [[ $rc -eq 0 && ! -e "$W/hook-safe.log" && -s "$W/safe-term.log" ]]; then
  pass "p3r-niri-session --startup-init skips hook and opens terminal in safe mode"
else
  bad "p3r-niri-session --startup-init skips hook and opens terminal in safe mode (rc=$rc)"
fi

if [[ -f "$KDL_FILE" ]] && niri validate -c "$KDL_FILE" >/dev/null 2>&1; then
  pass "session/p3r-niri.kdl validates with niri"
else
  bad "session/p3r-niri.kdl missing or invalid"
fi

if [[ -x "$INSTALL_SCRIPT" && -x "$UNINSTALL_SCRIPT" && -f "$DESKTOP_FILE" && -f "$SAFE_DESKTOP_FILE" && -f "$SDDM_CONF_FILE" ]]; then
  mkdir -p "$W/inst-bin" "$W/inst-ws" "$W/inst-share" "$W/inst-sddm-conf" "$W/inst-sddm-themes"
  printf '[Desktop Entry]\nName=Plasma\n' > "$W/inst-ws/plasma.desktop"
  printf '[Desktop Entry]\nName=Niri\n' > "$W/inst-ws/niri.desktop"
  printf '[Desktop Entry]\nName=Niri - Mizu\n' > "$W/inst-ws/p3r-niri-legacy.desktop"
  printf '[Autologin]\n\n[Theme]\nCurrent=breeze\n' > "$W/inst-sddm-conf/10-theme.conf"
  cat > "$W/fake-daemon" <<'X'
#!/usr/bin/env bash
exit 0
X
  printf 'fake-png-bytes' > "$W/custom-bg.png"
  chmod +x "$W/fake-daemon"

  before_hashes="$(sha256sum "$W/inst-ws/plasma.desktop" "$W/inst-ws/niri.desktop" "$W/inst-ws/p3r-niri-legacy.desktop" "$W/inst-sddm-conf/10-theme.conf")"

  if "$INSTALL_SCRIPT" --dry-run --daemon-bin "$W/fake-daemon" --bin-dir "$W/inst-bin" --wayland-sessions-dir "$W/inst-ws" --share-dir "$W/inst-share" --sddm-conf-dir "$W/inst-sddm-conf" --sddm-themes-dir "$W/inst-sddm-themes" >/dev/null 2>&1 \
    && [[ ! -e "$W/inst-ws/p3r-niri.desktop" && ! -e "$W/inst-ws/p3r-niri-safe.desktop" && ! -e "$W/inst-sddm-conf/20-p3r-sddm.conf" && ! -e "$W/inst-sddm-themes/p3r-reload" ]]; then
    pass "install-session --dry-run writes nothing"
  else
    bad "install-session --dry-run writes nothing"
  fi

  if "$INSTALL_SCRIPT" --daemon-bin "$W/fake-daemon" --bin-dir "$W/inst-bin" --wayland-sessions-dir "$W/inst-ws" --share-dir "$W/inst-share" --sddm-conf-dir "$W/inst-sddm-conf" --sddm-themes-dir "$W/inst-sddm-themes" --numlock off --background "$W/custom-bg.png" >/dev/null 2>&1 \
    && [[ -x "$W/inst-bin/p3r-daemon" && -x "$W/inst-bin/p3r-niri-session" && -f "$W/inst-share/p3r-niri.kdl" && -f "$W/inst-share/p3r-mako.conf" && -f "$W/inst-share/p3r-kitty.conf" && -f "$W/inst-share/wallpaper.png" && -f "$W/inst-share/p3r-shell/shell.qml" && -f "$W/inst-ws/p3r-niri.desktop" && ! -e "$W/inst-ws/p3r-niri-safe.desktop" && -f "$W/inst-sddm-conf/20-p3r-sddm.conf" && -f "$W/inst-sddm-themes/p3r-reload/Main.qml" && -f "$W/inst-sddm-themes/p3r-reload/background.png" ]] \
    && grep -q '^Numlock=off$' "$W/inst-sddm-conf/20-p3r-sddm.conf" \
    && grep -q '^Background=background.png$' "$W/inst-sddm-themes/p3r-reload/theme.conf"; then
    pass "install-session installs session + shell + wallpaper + sddm theme cleanly without safe mode by default"
  else
    bad "install-session installs session + shell + wallpaper + sddm theme cleanly without safe mode by default"
  fi

  if "$INSTALL_SCRIPT" --with-safe-mode --daemon-bin "$W/fake-daemon" --bin-dir "$W/inst-bin" --wayland-sessions-dir "$W/inst-ws" --share-dir "$W/inst-share" --sddm-conf-dir "$W/inst-sddm-conf" --sddm-themes-dir "$W/inst-sddm-themes" >/dev/null 2>&1 \
    && [[ -f "$W/inst-ws/p3r-niri-safe.desktop" ]]; then
    pass "install-session --with-safe-mode installs p3r-niri-safe.desktop"
  else
    bad "install-session --with-safe-mode installs p3r-niri-safe.desktop"
  fi

  if "$INSTALL_SCRIPT" --daemon-bin "$W/fake-daemon" --bin-dir "$W/inst-bin" --wayland-sessions-dir "$W/inst-ws" --share-dir "$W/inst-share" --sddm-conf-dir "$W/inst-sddm-conf" --sddm-themes-dir "$W/inst-sddm-themes" >/dev/null 2>&1 \
    && [[ -f "$W/inst-ws/p3r-niri.desktop" && ! -e "$W/inst-ws/p3r-niri-safe.desktop" ]]; then
    pass "install-session removes stale managed p3r-niri-safe.desktop when --with-safe-mode omitted"
  else
    bad "install-session removes stale managed p3r-niri-safe.desktop when --with-safe-mode omitted"
  fi

  printf '[Desktop Entry]\nName=ForeignSafe\n' > "$W/inst-ws/p3r-niri-safe.desktop"
  if "$INSTALL_SCRIPT" --daemon-bin "$W/fake-daemon" --bin-dir "$W/inst-bin" --wayland-sessions-dir "$W/inst-ws" --share-dir "$W/inst-share" --sddm-conf-dir "$W/inst-sddm-conf" --sddm-themes-dir "$W/inst-sddm-themes" >/dev/null 2>&1 \
    && grep -q '^Name=ForeignSafe$' "$W/inst-ws/p3r-niri-safe.desktop" \
    && ! "$INSTALL_SCRIPT" --with-safe-mode --daemon-bin "$W/fake-daemon" --bin-dir "$W/inst-bin" --wayland-sessions-dir "$W/inst-ws" --share-dir "$W/inst-share" --sddm-conf-dir "$W/inst-sddm-conf" --sddm-themes-dir "$W/inst-sddm-themes" >/dev/null 2>&1; then
    pass "install-session preserves foreign unmanaged p3r-niri-safe.desktop and refuses overwriting it"
  else
    bad "install-session preserves foreign unmanaged p3r-niri-safe.desktop and refuses overwriting it"
  fi
  rm -f "$W/inst-ws/p3r-niri-safe.desktop"

  "$INSTALL_SCRIPT" --with-safe-mode --daemon-bin "$W/fake-daemon" --bin-dir "$W/inst-bin" --wayland-sessions-dir "$W/inst-ws" --share-dir "$W/inst-share" --sddm-conf-dir "$W/inst-sddm-conf" --sddm-themes-dir "$W/inst-sddm-themes" >/dev/null 2>&1 || true

  after_install_hashes="$(sha256sum "$W/inst-ws/plasma.desktop" "$W/inst-ws/niri.desktop" "$W/inst-ws/p3r-niri-legacy.desktop" "$W/inst-sddm-conf/10-theme.conf")"
  if [[ "$before_hashes" == "$after_install_hashes" ]]; then
    pass "install-session preserves existing sessions and 10-theme.conf byte-for-byte"
  else
    bad "install-session preserves existing sessions and 10-theme.conf byte-for-byte"
  fi

  if "$UNINSTALL_SCRIPT" --bin-dir "$W/inst-bin" --wayland-sessions-dir "$W/inst-ws" --share-dir "$W/inst-share" --sddm-conf-dir "$W/inst-sddm-conf" --sddm-themes-dir "$W/inst-sddm-themes" >/dev/null 2>&1 \
    && [[ ! -e "$W/inst-bin/p3r-daemon" && ! -e "$W/inst-bin/p3r-niri-session" && ! -e "$W/inst-share/p3r-niri.kdl" && ! -e "$W/inst-share/p3r-mako.conf" && ! -e "$W/inst-share/p3r-kitty.conf" && ! -e "$W/inst-share/wallpaper.png" && ! -e "$W/inst-share/p3r-shell" && ! -e "$W/inst-ws/p3r-niri.desktop" && ! -e "$W/inst-ws/p3r-niri-safe.desktop" && ! -e "$W/inst-sddm-conf/20-p3r-sddm.conf" && ! -e "$W/inst-sddm-themes/p3r-reload" ]]; then
    pass "uninstall-session removes p3r-niri bundle, shell, and sddm theme cleanly"
  else
    bad "uninstall-session removes p3r-niri bundle, shell, and sddm theme cleanly"
  fi

  after_uninstall_hashes="$(sha256sum "$W/inst-ws/plasma.desktop" "$W/inst-ws/niri.desktop" "$W/inst-ws/p3r-niri-legacy.desktop" "$W/inst-sddm-conf/10-theme.conf")"
  if [[ "$before_hashes" == "$after_uninstall_hashes" ]]; then
    pass "uninstall-session preserves existing sessions and 10-theme.conf byte-for-byte"
  else
    bad "uninstall-session preserves existing sessions and 10-theme.conf byte-for-byte"
  fi

  printf '[Desktop Entry]\nName=Foreign\n' > "$W/inst-ws/p3r-niri.desktop"
  if ! "$INSTALL_SCRIPT" --daemon-bin "$W/fake-daemon" --bin-dir "$W/inst-bin" --wayland-sessions-dir "$W/inst-ws" --share-dir "$W/inst-share" --sddm-conf-dir "$W/inst-sddm-conf" --sddm-themes-dir "$W/inst-sddm-themes" >/dev/null 2>&1; then
    pass "install-session refuses overwriting foreign p3r-niri.desktop"
  else
    bad "install-session refuses overwriting foreign p3r-niri.desktop"
  fi
  rm -f "$W/inst-ws/p3r-niri.desktop"

  printf '[Theme]\nCurrent=custom\n' > "$W/inst-sddm-conf/20-p3r-sddm.conf"
  if ! "$INSTALL_SCRIPT" --daemon-bin "$W/fake-daemon" --bin-dir "$W/inst-bin" --wayland-sessions-dir "$W/inst-ws" --share-dir "$W/inst-share" --sddm-conf-dir "$W/inst-sddm-conf" --sddm-themes-dir "$W/inst-sddm-themes" >/dev/null 2>&1; then
    pass "install-session refuses overwriting foreign 20-p3r-sddm.conf"
  else
    bad "install-session refuses overwriting foreign 20-p3r-sddm.conf"
  fi
  rm -f "$W/inst-sddm-conf/20-p3r-sddm.conf"

  if "$INSTALL_SCRIPT" --no-sddm-theme --daemon-bin "$W/fake-daemon" --bin-dir "$W/inst-bin" --wayland-sessions-dir "$W/inst-ws" --share-dir "$W/inst-share" --sddm-conf-dir "$W/inst-sddm-conf" --sddm-themes-dir "$W/inst-sddm-themes" >/dev/null 2>&1 \
    && [[ -f "$W/inst-ws/p3r-niri.desktop" && ! -e "$W/inst-ws/p3r-niri-safe.desktop" && ! -e "$W/inst-sddm-conf/20-p3r-sddm.conf" && ! -e "$W/inst-sddm-themes/p3r-reload" ]]; then
    pass "install-session --no-sddm-theme installs session only"
  else
    bad "install-session --no-sddm-theme installs session only"
  fi
else
  bad "install-session.sh / uninstall-session.sh / session bundle files missing"
fi

# 6. New p3r-niri-session subcommands (--toggle, --terminal, --vol, --bright, --lock, --shell) & wallpaper smoke
mkdir -p "$W/helper-bin"
cat > "$W/helper-bin/wpctl" <<'X'
#!/usr/bin/env bash
echo "$*" >> "${WPCTL_LOG:?}"
X
cat > "$W/helper-bin/brightnessctl" <<'X'
#!/usr/bin/env bash
echo "$*" >> "${BRT_LOG:?}"
X
cat > "$W/helper-bin/notify-send" <<'X'
#!/usr/bin/env bash
echo "$*" > "${NOTIFY_LOG:?}"
X
cat > "$W/helper-bin/quickshell" <<'X'
#!/usr/bin/env bash
env > "${QS_ENV_LOG:?}"
echo "$*" > "${QS_ARGS_LOG:?}"
exit 0
X
cat > "$W/helper-bin/kitty" <<'X'
#!/usr/bin/env bash
echo "$*" > "${KITTY_LOG:?}"
exit 0
X
chmod +x "$W/helper-bin/"*

# --toggle when daemon fails notifies user with last daemon.log line
mkdir -p "$W/state-t/p3r-desktop"
echo "asset pack: missing pack-dev" > "$W/state-t/p3r-desktop/daemon.log"
if ! PATH="$W/helper-bin:$PATH" XDG_STATE_HOME="$W/state-t" P3R_DAEMON_BIN="$W/daemon-nopack" NOTIFY_LOG="$W/notify.log" \
  "$SESSION_SCRIPT" --toggle >/dev/null 2>&1 \
  && grep -q "missing pack-dev" "$W/notify.log"; then
  pass "p3r-niri-session --toggle notifies with daemon.log reason on failure"
else
  bad "p3r-niri-session --toggle notifies with daemon.log reason on failure"
fi

# --terminal passes isolated p3r-kitty.conf
if PATH="$W/helper-bin:$PATH" P3R_SHARE_DIR="$ROOT/session" KITTY_LOG="$W/kitty.log" \
  "$SESSION_SCRIPT" --terminal yazi >/dev/null 2>&1 \
  && grep -q -- "-c $ROOT/session/p3r-kitty.conf -e yazi" "$W/kitty.log"; then
  pass "p3r-niri-session --terminal launches kitty with isolated p3r-kitty.conf"
else
  bad "p3r-niri-session --terminal launches kitty with isolated p3r-kitty.conf"
fi

# --vol and --bright invoke wpctl / brightnessctl cleanly
if PATH="$W/helper-bin:$PATH" XDG_RUNTIME_DIR="$W/no-sock" WPCTL_LOG="$W/wpctl.log" BRT_LOG="$W/brt.log" \
  "$SESSION_SCRIPT" --vol +5% >/dev/null 2>&1 \
  && PATH="$W/helper-bin:$PATH" XDG_RUNTIME_DIR="$W/no-sock" WPCTL_LOG="$W/wpctl.log" BRT_LOG="$W/brt.log" \
  "$SESSION_SCRIPT" --vol mute >/dev/null 2>&1 \
  && PATH="$W/helper-bin:$PATH" XDG_RUNTIME_DIR="$W/no-sock" WPCTL_LOG="$W/wpctl.log" BRT_LOG="$W/brt.log" \
  "$SESSION_SCRIPT" --bright +5% >/dev/null 2>&1 \
  && grep -q "set-volume -l 1.5 @DEFAULT_AUDIO_SINK@ 5%+" "$W/wpctl.log" \
  && grep -q "set-mute @DEFAULT_AUDIO_SINK@ toggle" "$W/wpctl.log" \
  && grep -q "set 5%+" "$W/brt.log"; then
  pass "p3r-niri-session --vol and --bright dispatch wpctl and brightnessctl"
else
  bad "p3r-niri-session --vol and --bright dispatch wpctl and brightnessctl"
fi

# --shell restricts Quickshell to Mesa EGL + Intel ICD + P3R_WALLPAPER
if P3R_QUICKSHELL_BIN="$W/helper-bin/quickshell" P3R_SHELL_DIR="$ROOT/shell/p3r-shell" P3R_WALLPAPER="$ROOT/out/desktop-wallpaper-1080p.png" \
  XDG_STATE_HOME="$W/state-qs" XDG_RUNTIME_DIR="$W/rt-qs" QS_ENV_LOG="$W/qs.env" QS_ARGS_LOG="$W/qs.args" \
  "$SESSION_SCRIPT" --shell >/dev/null 2>&1 \
  && grep -q "__EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json" "$W/qs.env" \
  && grep -q "P3R_WALLPAPER=$ROOT/out/desktop-wallpaper-1080p.png" "$W/qs.env" \
  && grep -q -- "-p $ROOT/shell/p3r-shell" "$W/qs.args"; then
  pass "p3r-niri-session --shell isolates Quickshell GPU vendor and passes wallpaper"
else
  bad "p3r-niri-session --shell isolates Quickshell GPU vendor and passes wallpaper"
fi

# Desktop wallpaper generator produces valid 1920x1080 PNG
if python3 "$ROOT/scripts/render-desktop-wallpaper.py" --out "$W/wp-test.png" >/dev/null 2>&1 \
  && python3 -c "from PIL import Image; im=Image.open('$W/wp-test.png'); assert im.size==(1920,1080); ext=im.getextrema(); assert any(hi>lo+50 for lo,hi in ext)"; then
  pass "render-desktop-wallpaper.py generates valid 1920x1080 P3R PNG"
else
  bad "render-desktop-wallpaper.py generates valid 1920x1080 P3R PNG"
fi

exit $fail
