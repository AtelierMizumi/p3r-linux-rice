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

# 4. SDDM installer/uninstaller + SDDM theme + startup checks
INSTALL_SCRIPT="$ROOT/scripts/install-session.sh"
UNINSTALL_SCRIPT="$ROOT/scripts/uninstall-session.sh"
KDL_FILE="$ROOT/session/p3r-niri.kdl"
DESKTOP_FILE="$ROOT/session/p3r-niri.desktop"
SDDM_CONF_FILE="$ROOT/session/20-p3r-sddm.conf"
THEME_DIR="$ROOT/sddm/p3r-reload"

if [[ -f "$THEME_DIR/metadata.desktop" && -f "$THEME_DIR/theme.conf" && -f "$THEME_DIR/Main.qml" ]] \
  && grep -q '^QtVersion=6$' "$THEME_DIR/metadata.desktop" \
  && grep -q '^MainScript=Main.qml$' "$THEME_DIR/metadata.desktop"; then
  pass "sddm/p3r-reload metadata and theme files valid"
else
  bad "sddm/p3r-reload metadata and theme files valid"
fi

# 5. p3r-niri-session.sh login and --startup-init env/hook behavior
mkdir -p "$W/session-stub-bin"
cat > "$W/session-stub-bin/niri" <<'X'
#!/usr/bin/env bash
env > "${NIRI_ENV_LOG:?}"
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
cat > "$W/session-stub-bin/systemctl" <<'X'
#!/usr/bin/env bash
[[ -z "${SYSTEMCTL_LOG:-}" ]] || echo "$*" >> "$SYSTEMCTL_LOG"
exit 0
X
cat > "$W/user-startup-hook" <<'X'
#!/usr/bin/env bash
echo "hook-ran" > "${HOOK_RAN_LOG:?}"
X
chmod +x "$W/session-stub-bin/"* "$W/user-startup-hook"

# GTK_IM_MODULE comes in from /etc/environment, which Plasma shares. Under niri GTK must use the Wayland input method.
GTK_IM_MODULE=fcitx NIRI_ENV_LOG="$W/niri.env" P3R_NIRI_BIN="$W/session-stub-bin/niri" \
  "$SESSION_SCRIPT" >/dev/null 2>&1; rc=$?
if [[ $rc -eq 0 ]] \
  && ! grep -q '^GTK_IM_MODULE=' "$W/niri.env" \
  && grep -q '^QT_IM_MODULE=fcitx$' "$W/niri.env" \
  && grep -q '^XMODIFIERS=@im=fcitx$' "$W/niri.env"; then
  pass "p3r-niri-session exports the IME env to niri"
else
  bad "p3r-niri-session exports the IME env to niri (rc=$rc)"
fi

# The typing programs are optional. An input method that is not there must not be named to every Qt and X11 program.
mkdir -p "$W/bin-without-fcitx" "$W/plain-home"
ln -s /usr/bin/* "$W/bin-without-fcitx/"; rm -f "$W/bin-without-fcitx/"fcitx5*
env -u QT_IM_MODULE -u XMODIFIERS -u SDL_IM_MODULE HOME="$W/plain-home" PATH="$W/bin-without-fcitx" \
  NIRI_ENV_LOG="$W/niri-plain.env" P3R_NIRI_BIN="$W/session-stub-bin/niri" "$SESSION_SCRIPT" >/dev/null 2>&1; rc=$?
if [[ $rc -eq 0 && -s "$W/niri-plain.env" ]] && ! grep -qE '^(QT_IM_MODULE|XMODIFIERS|SDL_IM_MODULE)=' "$W/niri-plain.env"; then
  pass "p3r-niri-session names no input method where fcitx5 is not installed"
else
  bad "p3r-niri-session names no input method where fcitx5 is not installed (rc=$rc)"
fi

NIRI_ENV_LOG="$W/niri-safe.env" P3R_NIRI_BIN="$W/session-stub-bin/niri" "$SESSION_SCRIPT" --safe >/dev/null 2>&1; rc=$?
if [[ $rc -eq 2 && ! -e "$W/niri-safe.env" ]]; then
  pass "p3r-niri-session has no safe mode"
else
  bad "p3r-niri-session has no safe mode (rc=$rc)"
fi

PATH="$W/session-stub-bin:$PATH" DBUS_SESSION_BUS_ADDRESS="unix:path=$W/dbus" \
  WAYLAND_DISPLAY="wayland-9" XDG_STATE_HOME="$W/state" \
  GTK_IM_MODULE=fcitx SYSTEMCTL_LOG="$W/systemctl.log" \
  DBUS_SYNC_LOG="$W/dbus.log" FCT="" FCITX_LOG="$W/fcitx.log" \
  P3R_STARTUP_HOOK="$W/user-startup-hook" HOOK_RAN_LOG="$W/hook.log" \
  "$SESSION_SCRIPT" --startup-init >/dev/null 2>&1; rc=$?
sleep 0.2
if [[ $rc -eq 0 && -s "$W/dbus.log" && -s "$W/fcitx.log" && -s "$W/hook.log" ]]; then
  pass "p3r-niri-session --startup-init syncs env starts fcitx5 and runs user hook"
else
  bad "p3r-niri-session --startup-init syncs env starts fcitx5 and runs user hook (rc=$rc)"
fi

# fcitx5 warns at every login when the variable is set, and systemd's autostart takes it from the user manager.
if ! grep -q 'GTK_IM_MODULE' "$W/dbus.log" && grep -qx -- '--user set-environment GTK_IM_MODULE=' "$W/systemctl.log" \
  && ! grep 'import-environment' "$W/systemctl.log" | grep -q 'GTK_IM_MODULE'; then
  pass "p3r-niri-session --startup-init takes GTK_IM_MODULE out of the user manager"
else
  bad "p3r-niri-session --startup-init takes GTK_IM_MODULE out of the user manager"
fi

# systemd's autostart starts an fcitx5 of its own at the same login. With --replace the two overlap, niri takes the
# input method away from both, and no text field gets one.
if [[ -s "$W/fcitx.log" ]] && ! grep -q -- '--replace\|-r' "$W/fcitx.log"; then
  pass "p3r-niri-session --startup-init never replaces an fcitx5 that is already running"
else
  bad "p3r-niri-session --startup-init never replaces an fcitx5 that is already running"
fi

if [[ -f "$KDL_FILE" ]] && niri validate -c "$KDL_FILE" >/dev/null 2>&1; then
  pass "session/p3r-niri.kdl validates with niri"
else
  bad "session/p3r-niri.kdl missing or invalid"
fi

if [[ -x "$INSTALL_SCRIPT" && -x "$UNINSTALL_SCRIPT" && -f "$DESKTOP_FILE" && -f "$SDDM_CONF_FILE" ]]; then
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
    && [[ -x "$W/inst-bin/p3r-daemon" && -x "$W/inst-bin/p3r-niri-session" && -f "$W/inst-share/p3r-niri.kdl" && -f "$W/inst-share/p3r-mako.conf" && -f "$W/inst-share/p3r-kitty.conf" && -f "$W/inst-share/kitty/kitty.conf" && -f "$W/inst-share/kitty/panel.png" && ! -e "$W/inst-share/wallpaper.png" && -f "$W/inst-share/p3r-shell/shell.qml" && -f "$W/inst-ws/p3r-niri.desktop" && ! -e "$W/inst-ws/p3r-niri-safe.desktop" && -f "$W/inst-sddm-conf/20-p3r-sddm.conf" && -f "$W/inst-sddm-themes/p3r-reload/Main.qml" && -f "$W/inst-sddm-themes/p3r-reload/background.png" ]] \
    && grep -q '^Numlock=off$' "$W/inst-sddm-conf/20-p3r-sddm.conf" \
    && grep -q '^Background=background.png$' "$W/inst-sddm-themes/p3r-reload/theme.conf"; then
    pass "install-session installs session + shell + sddm theme and no wallpaper cleanly"
  else
    bad "install-session installs session + shell + sddm theme and no wallpaper cleanly"
  fi

  # On another machine the interface has only the fonts that come with it.
  has_fonts() {
    local f names; names="$(fc-scan --format '%{family}\n' "$W"/fonts/p3r-desktop/*/*.ttf)"
    for f in "Be Vietnam Pro" "Barlow Condensed" "JetBrains Mono"; do grep -q "^$f" <<< "$names" || return 1; done
  }
  if diff -r "$ROOT/fonts" "$W/fonts/p3r-desktop" && has_fonts; then
    pass "install-session installs the fonts of the interface"
  else
    bad "install-session installs the fonts of the interface"
  fi

  # Everything the shell loads at run time is installed: a missing script or shader is a blank desktop.
  if diff -r "$ROOT/shell/p3r-shell" "$W/inst-share/p3r-shell" -x '*.frag' -x '*.sh' >"$W/shell.diff" 2>&1; then
    pass "install-session installs every file of the shell"
  else
    cat "$W/shell.diff"
    bad "install-session installs every file of the shell"
  fi

  if ! "$INSTALL_SCRIPT" --with-safe-mode --daemon-bin "$W/fake-daemon" --bin-dir "$W/inst-bin" --wayland-sessions-dir "$W/inst-ws" --share-dir "$W/inst-share" --sddm-conf-dir "$W/inst-sddm-conf" --sddm-themes-dir "$W/inst-sddm-themes" >/dev/null 2>&1 \
    && [[ ! -e "$W/inst-ws/p3r-niri-safe.desktop" ]]; then
    pass "install-session has no safe mode"
  else
    bad "install-session has no safe mode"
  fi

  # Earlier versions could add a Safe Mode entry. It would start a mode that is gone.
  old_safe_entry() { printf '# p3r-desktop-fresh managed\n[Desktop Entry]\nExec=/usr/local/bin/p3r-niri-session --safe\n' > "$W/inst-ws/p3r-niri-safe.desktop"; }
  old_safe_entry
  if "$INSTALL_SCRIPT" --daemon-bin "$W/fake-daemon" --bin-dir "$W/inst-bin" --wayland-sessions-dir "$W/inst-ws" --share-dir "$W/inst-share" --sddm-conf-dir "$W/inst-sddm-conf" --sddm-themes-dir "$W/inst-sddm-themes" >/dev/null 2>&1 \
    && [[ -f "$W/inst-ws/p3r-niri.desktop" && ! -e "$W/inst-ws/p3r-niri-safe.desktop" ]]; then
    pass "install-session removes the Safe Mode entry of an earlier version"
  else
    bad "install-session removes the Safe Mode entry of an earlier version"
  fi

  printf '[Desktop Entry]\nName=ForeignSafe\n' > "$W/inst-ws/p3r-niri-safe.desktop"
  if "$INSTALL_SCRIPT" --daemon-bin "$W/fake-daemon" --bin-dir "$W/inst-bin" --wayland-sessions-dir "$W/inst-ws" --share-dir "$W/inst-share" --sddm-conf-dir "$W/inst-sddm-conf" --sddm-themes-dir "$W/inst-sddm-themes" >/dev/null 2>&1 \
    && grep -q '^Name=ForeignSafe$' "$W/inst-ws/p3r-niri-safe.desktop"; then
    pass "install-session preserves a foreign p3r-niri-safe.desktop"
  else
    bad "install-session preserves a foreign p3r-niri-safe.desktop"
  fi
  # For the uninstaller below: what an earlier version and setup.sh left behind.
  old_safe_entry
  printf '[Theme]\nCurrent=p3r-reload\n' > "$W/inst-sddm-conf/40-p3r-login.conf"

  after_install_hashes="$(sha256sum "$W/inst-ws/plasma.desktop" "$W/inst-ws/niri.desktop" "$W/inst-ws/p3r-niri-legacy.desktop" "$W/inst-sddm-conf/10-theme.conf")"
  if [[ "$before_hashes" == "$after_install_hashes" ]]; then
    pass "install-session preserves existing sessions and 10-theme.conf byte-for-byte"
  else
    bad "install-session preserves existing sessions and 10-theme.conf byte-for-byte"
  fi

  if "$UNINSTALL_SCRIPT" --bin-dir "$W/inst-bin" --wayland-sessions-dir "$W/inst-ws" --share-dir "$W/inst-share" --sddm-conf-dir "$W/inst-sddm-conf" --sddm-themes-dir "$W/inst-sddm-themes" >/dev/null 2>&1 \
    && [[ ! -e "$W/inst-bin/p3r-daemon" && ! -e "$W/inst-bin/p3r-niri-session" && ! -e "$W/inst-share/p3r-niri.kdl" && ! -e "$W/inst-share/p3r-mako.conf" && ! -e "$W/inst-share/p3r-kitty.conf" && ! -e "$W/inst-share/kitty" && ! -e "$W/inst-share/wallpaper.png" && ! -e "$W/inst-share/p3r-shell" && ! -e "$W/fonts/p3r-desktop" && ! -e "$W/inst-ws/p3r-niri.desktop" && ! -e "$W/inst-ws/p3r-niri-safe.desktop" && ! -e "$W/inst-sddm-conf/20-p3r-sddm.conf" && ! -e "$W/inst-sddm-conf/40-p3r-login.conf" && ! -e "$W/inst-sddm-themes/p3r-reload" ]]; then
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

  printf '[Theme]\nCurrent=other\n' > "$W/inst-sddm-conf/40-p3r-login.conf"
  "$UNINSTALL_SCRIPT" --bin-dir "$W/inst-bin" --wayland-sessions-dir "$W/inst-ws" --share-dir "$W/inst-share" --sddm-conf-dir "$W/inst-sddm-conf" --sddm-themes-dir "$W/inst-sddm-themes" >/dev/null 2>&1
  if grep -q '^Current=other$' "$W/inst-sddm-conf/40-p3r-login.conf"; then
    pass "uninstall-session keeps a 40-p3r-login.conf that names another theme"
  else
    bad "uninstall-session keeps a 40-p3r-login.conf that names another theme"
  fi
  rm -f "$W/inst-sddm-conf/40-p3r-login.conf"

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

# Notifications: the shell shows them, mako only where there is no shell
mkdir -p "$W/mako-bin"
printf '#!/usr/bin/env bash\necho ran > "${MAKO_LOG:?}"\n' > "$W/mako-bin/mako"
printf '#!/usr/bin/env bash\nexit 1\n' > "$W/mako-bin/quickshell-dies"
printf '#!/usr/bin/env bash\nexit 1\n' > "$W/mako-bin/niri"
chmod +x "$W/mako-bin/"*
startup() { PATH="$W/mako-bin:$W/session-stub-bin:$PATH" P3R_SKIP_FCITX5=1 P3R_SKIP_POLKIT=1 P3R_SKIP_CLIPHIST=1 P3R_STARTUP_HOOK=/nonexistent \
  XDG_STATE_HOME="$W/state-mako" DBUS_SESSION_BUS_ADDRESS="" DBUS_SYNC_LOG="$W/dbus2.log" "$@" >/dev/null 2>&1; sleep 0.2; }
MAKO_LOG="$W/mako1" P3R_QUICKSHELL_BIN=/bin/true P3R_SHELL_DIR="$ROOT/shell/p3r-shell" startup "$SESSION_SCRIPT" --startup-init
MAKO_LOG="$W/mako2" P3R_QUICKSHELL_BIN=/nonexistent startup "$SESSION_SCRIPT" --startup-init
MAKO_LOG="$W/mako3" P3R_QUICKSHELL_BIN="$W/mako-bin/quickshell-dies" P3R_SHELL_DIR="$ROOT/shell/p3r-shell" P3R_BACKOFF_SCALE=0.01 \
  XDG_RUNTIME_DIR="$W/no-rt" startup "$SESSION_SCRIPT" --shell
if [[ ! -e "$W/mako1" && -e "$W/mako2" && -e "$W/mako3" ]]; then
  pass "mako speaks only without a shell or after the shell gave up"
else
  bad "mako speaks only without a shell or after the shell gave up"
fi

# A shell that keeps crashing is tried again while the compositor lives, and mako steps aside for it
printf '#!/usr/bin/env bash\nn=$(( $(cat "$COUNT" 2>/dev/null || echo 0) + 1 )); echo "$n" > "$COUNT"; [[ $n -ge 5 ]]\n' > "$W/mako-bin/quickshell-recovers"
printf '#!/usr/bin/env bash\nexit 0\n' > "$W/mako-bin/niri"
chmod +x "$W/mako-bin/quickshell-recovers" "$W/mako-bin/niri"
COUNT="$W/qs-count" MAKO_LOG="$W/mako4" P3R_QUICKSHELL_BIN="$W/mako-bin/quickshell-recovers" P3R_SHELL_DIR="$ROOT/shell/p3r-shell" \
  P3R_BACKOFF_SCALE=0.001 XDG_RUNTIME_DIR="$W/no-rt" startup "$SESSION_SCRIPT" --shell
if [[ "$(cat "$W/qs-count")" == 5 ]]; then
  pass "a crashed shell is tried again while niri runs"
else
  bad "a crashed shell is tried again while niri runs ($(cat "$W/qs-count") starts)"
fi
# Stubs only: the real loginctl would lock the session these tests run in.
mkdir -p "$W/lock-bin"
printf '#!/usr/bin/env bash\necho "$(basename "$0") $*" >> "${LOCK_CALLS:?}"\n' | tee "$W/lock-bin/loginctl" > "$W/lock-bin/notify-send"
chmod +x "$W/lock-bin/"*
if LOCK_CALLS="$W/lock-calls" PATH="$W/lock-bin:$PATH" XDG_RUNTIME_DIR="$W/no-rt" "$SESSION_SCRIPT" --lock >/dev/null 2>"$W/lock.err"; then
  bad "locking without a shell is reported"
elif grep -q "may not be locked" "$W/lock.err" && grep -q "^loginctl lock-session" "$W/lock-calls" && grep -q "^notify-send -u critical" "$W/lock-calls"; then
  pass "locking without a shell is reported"
else
  bad "locking without a shell is reported"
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

# --toggle [screen] opens one daily screen directly; an unknown name never reaches the daemon
cat > "$W/daemon-log" <<'X'
#!/usr/bin/env bash
echo "$*" > "${DAEMON_LOG:?}"
X
chmod +x "$W/daemon-log"
DAEMON_LOG="$W/toggle-item.log" P3R_DAEMON_BIN="$W/daemon-log" "$SESSION_SCRIPT" --toggle item >/dev/null 2>&1
DAEMON_LOG="$W/toggle-bare.log" P3R_DAEMON_BIN="$W/daemon-log" "$SESSION_SCRIPT" --toggle >/dev/null 2>&1
if [[ "$(cat "$W/toggle-item.log" 2>/dev/null)" == "toggle item" && "$(cat "$W/toggle-bare.log" 2>/dev/null)" == "toggle" ]]; then
  pass "p3r-niri-session --toggle passes the screen name"
else
  bad "p3r-niri-session --toggle passes the screen name"
fi
DAEMON_LOG="$W/toggle-bad.log" P3R_DAEMON_BIN="$W/daemon-log" "$SESSION_SCRIPT" --toggle nosuch >/dev/null 2>&1; rc=$?
if [[ $rc -eq 64 && ! -e "$W/toggle-bad.log" ]]; then
  pass "p3r-niri-session --toggle refuses an unknown screen"
else
  bad "p3r-niri-session --toggle refuses an unknown screen (rc=$rc)"
fi

# Daily keys, same as the owner's Mizu session wherever it has one
while IFS='|' read -r key want; do
  line="$(grep -E "^[[:space:]]*${key//+/\\+}([[:space:]]+[a-z-]+=(\"[^\"]*\"|true|false))*[[:space:]]+\{" "$KDL_FILE")"
  if [[ "$(grep -c . <<< "$line")" == 1 && "$line" == *"$want"* ]]; then
    pass "key $key runs $want"
  else
    bad "key $key runs $want (got: $line)"
  fi
done <<'X'
Mod+Space|"--toggle" "root"
XF86MenuKB|"--toggle" "root"
Mod+D|"--toggle" "skill"
Mod+S|"--toggle" "equip"
Mod+Shift+V|"--toggle" "item"
Mod+Alt+S|"--toggle" "config"
Mod+Escape|"--lock"
Mod+Alt+V|switch-focus-between-floating-and-tiling
Mod+Shift+H|move-column-left
Mod+Shift+L|move-column-right
Mod+Shift+WheelScrollDown|focus-column-right
Mod+Shift+WheelScrollUp|focus-column-left
Mod+BackSpace|"--ime" "next"
Mod+Alt+Space|"--ime" "vi"
Mod+Shift+Space|"--ime" "ja"
Mod+P|"--display" "menu"
Mod+Slash|"--toggle" "shortcuts"
X

# --ime goes through the languages of the owner's own fcitx5 profile, in its order
mkdir -p "$W/ime/fcitx5"
printf '%s\n' '[Groups/0]' 'Name=Default' '[Groups/0/Items/0]' 'Name=keyboard-us' '[Groups/0/Items/1]' 'Name=lotus' \
  '[Groups/0/Items/2]' 'Name=anthy' '[GroupOrder]' '0=Default' > "$W/ime/fcitx5/profile"
cat > "$W/helper-bin/fcitx5-remote" <<'X'
#!/usr/bin/env bash
case "$1" in
  -n) cat "${IME_NOW:?}" ;;
  -s) printf '%s\n' "$2" > "${IME_NOW:?}" ;;
esac
X
chmod +x "$W/helper-bin/fcitx5-remote"
ime() {
  PATH="$W/helper-bin:$PATH" XDG_CONFIG_HOME="$W/ime" XDG_RUNTIME_DIR="$W/no-sock" IME_NOW="$W/ime/now" "$SESSION_SCRIPT" --ime "$1" >/dev/null 2>&1
}
echo keyboard-us > "$W/ime/now"
got=""
for step in next next next ja vi en; do ime "$step"; got+="$(cat "$W/ime/now") "; done
if [[ "$got" == "lotus anthy keyboard-us anthy lotus keyboard-us " ]]; then
  pass "p3r-niri-session --ime switches English, Vietnamese and Japanese"
else
  bad "p3r-niri-session --ime switches English, Vietnamese and Japanese (got: $got)"
fi
ime klingon; rc=$?
if [[ $rc -eq 2 ]]; then pass "p3r-niri-session --ime refuses an unknown language"; else bad "p3r-niri-session --ime refuses an unknown language (rc=$rc)"; fi

# --display: the laptop stays at 0,0 and every other screen stands to its right, tops level
cat > "$W/helper-bin/niri" <<'X'
#!/usr/bin/env bash
if [[ "$*" == "msg --json outputs" ]]; then cat "${OUTPUTS:?}"; else echo "$*" >> "${NIRI_LOG:?}"; fi
X
cat > "$W/helper-bin/wl-mirror" <<'X'
#!/usr/bin/env bash
echo "wl-mirror $*" >> "${NIRI_LOG:?}"
X
chmod +x "$W/helper-bin/niri" "$W/helper-bin/wl-mirror"
echo '{"DP-2":{"logical":{"width":2560}},"HDMI-A-1":{"logical":{"width":1920}},"eDP-1":{"logical":{"width":1600}}}' > "$W/three.json"
echo '{"eDP-1":{"logical":{"width":1600}}}' > "$W/one.json"
display() {
  : > "$W/niri.log"
  mkdir -p "$W/rt-display"
  PATH="$W/helper-bin:$PATH" OUTPUTS="$1" NIRI_LOG="$W/niri.log" NOTIFY_LOG="$W/notify-display.log" P3R_DISPLAY_WATCH=0 \
    XDG_RUNTIME_DIR="$W/rt-display" "$SESSION_SCRIPT" --display "$2" >/dev/null 2>&1
}
has() { local l; for l in "$@"; do grep -qxF -- "$l" "$W/niri.log" || return 1; done; }
if display "$W/three.json" extend && has "msg output eDP-1 on" "msg output eDP-1 position set 0 0" \
  "msg output DP-2 on" "msg output DP-2 position set 1600 0" "msg output HDMI-A-1 position set 4160 0"; then
  pass "p3r-niri-session --display extend puts screens to the right"
else
  bad "p3r-niri-session --display extend puts screens to the right"
fi
if display "$W/three.json" pc && has "msg output eDP-1 on" "msg output DP-2 off" "msg output HDMI-A-1 off"; then
  pass "p3r-niri-session --display pc leaves only the laptop on"
else
  bad "p3r-niri-session --display pc leaves only the laptop on"
fi
if display "$W/three.json" second && has "msg output DP-2 on" "msg output DP-2 position set 0 0" "msg output eDP-1 off" \
  && [[ "$(tail -n1 "$W/niri.log")" == "msg output eDP-1 off" ]]; then
  pass "p3r-niri-session --display second turns the laptop off last"
else
  bad "p3r-niri-session --display second turns the laptop off last"
fi
display "$W/three.json" mirror; sleep 0.3
if has "msg output DP-2 on" "wl-mirror --fullscreen-output DP-2 eDP-1"; then
  pass "p3r-niri-session --display mirror shows the laptop on the other screen"
else
  bad "p3r-niri-session --display mirror shows the laptop on the other screen"
fi
if ! display "$W/one.json" second && ! has "msg output eDP-1 off" && grep -q "No other screen" "$W/notify-display.log"; then
  pass "p3r-niri-session --display second never leaves a lone laptop dark"
else
  bad "p3r-niri-session --display second never leaves a lone laptop dark"
fi
rm -f "$W/helper-bin/niri" "$W/helper-bin/fcitx5-remote" "$W/helper-bin/wl-mirror"
if grep -Pzoq 'output "eDP-1" \{\n\s*position x=0 y=0\n\}' "$KDL_FILE"; then
  pass "the laptop is pinned at 0,0, so niri places a new screen to its right"
else
  bad "the laptop is pinned at 0,0, so niri places a new screen to its right"
fi
if grep -q '^include optional=true "~/.config/p3r-desktop/niri.kdl"$' "$KDL_FILE"; then
  pass "the owner's own workspaces and window places are included"
else
  bad "the owner's own workspaces and window places are included"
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
  P3R_DAEMON_BIN=/nonexistent "$SESSION_SCRIPT" --bright +5% >/dev/null 2>&1 \
  && grep -q "set-volume -l 1.5 @DEFAULT_AUDIO_SINK@ 5%+" "$W/wpctl.log" \
  && grep -q "set-mute @DEFAULT_AUDIO_SINK@ toggle" "$W/wpctl.log" \
  && grep -q "set 5%+" "$W/brt.log"; then
  pass "p3r-niri-session --vol and --bright dispatch wpctl and brightnessctl"
else
  bad "p3r-niri-session --vol and --bright dispatch wpctl and brightnessctl"
fi

# The brightness keys go to p3r-daemon, which knows all screens; the shell is told the number it answers.
mkdir -p "$W/rt-bright"
cat > "$W/bright-daemon" <<'X'
#!/usr/bin/env bash
echo "$*" >> "${BRIGHT_LOG:?}"
echo 45
X
chmod +x "$W/bright-daemon"
python3 - "$W/rt-bright/p3r-shell.sock" "$W/bright.told" <<'PY' &
import socket, sys
s = socket.socket(socket.AF_UNIX)
s.bind(sys.argv[1]); s.listen(1); s.settimeout(10)
open(sys.argv[2], "wb").write(s.accept()[0].recv(100))
PY
listener=$!
for _ in $(seq 50); do [[ -S "$W/rt-bright/p3r-shell.sock" ]] && break; sleep 0.1; done
: > "$W/brt2.log"
if PATH="$W/helper-bin:$PATH" P3R_DAEMON_BIN="$W/bright-daemon" BRIGHT_LOG="$W/bright.log" BRT_LOG="$W/brt2.log" \
  XDG_RUNTIME_DIR="$W/rt-bright" "$SESSION_SCRIPT" --bright -5% && wait "$listener" \
  && grep -qx 'bright -5%' "$W/bright.log" && grep -qx 'osd-bright 45' "$W/bright.told" && [[ ! -s "$W/brt2.log" ]]; then
  pass "the brightness keys dim all screens through p3r-daemon and show its number"
else
  bad "the brightness keys dim all screens through p3r-daemon and show its number"
fi

# The keys go as far as Config says; without a readable choice, 5 percent.
mkdir -p "$W/step-cfg/p3r-desktop"
steps() {
  : > "$W/bright.log"; : > "$W/wpctl.log"
  for op in up down; do
    PATH="$W/helper-bin:$PATH" P3R_DAEMON_BIN="$W/bright-daemon" BRIGHT_LOG="$W/bright.log" WPCTL_LOG="$W/wpctl.log" \
      XDG_CONFIG_HOME="$W/step-cfg" XDG_RUNTIME_DIR="$W/no-sock" "$SESSION_SCRIPT" --vol "$op" >/dev/null 2>&1 || true
    PATH="$W/helper-bin:$PATH" P3R_DAEMON_BIN="$W/bright-daemon" BRIGHT_LOG="$W/bright.log" WPCTL_LOG="$W/wpctl.log" \
      XDG_CONFIG_HOME="$W/step-cfg" XDG_RUNTIME_DIR="$W/no-sock" "$SESSION_SCRIPT" --bright "$op" >/dev/null 2>&1 || true
  done
  echo "$(grep -o 'set-volume.*' "$W/wpctl.log" | grep -oE '[0-9]+%[+-]$' | tr '\n' ' ')$(cut -d' ' -f2 "$W/bright.log" | tr '\n' ' ')"
}
unset_steps="$(steps)"
echo '{"volume_step": 2, "bright_step": 10}' > "$W/step-cfg/p3r-desktop/settings.json"; chosen_steps="$(steps)"
echo '{"volume_step": "9; reboot", "bright_step": 400}' > "$W/step-cfg/p3r-desktop/settings.json"; bad_steps="$(steps)"
if [[ "$unset_steps" == "5%+ 5%- +5% -5% " && "$chosen_steps" == "2%+ 2%- +10% -10% " && "$bad_steps" == "$unset_steps" ]] \
  && grep -q '"--vol" "up"' "$ROOT/session/p3r-niri.kdl" && grep -q '"--bright" "down"' "$ROOT/session/p3r-niri.kdl"; then
  pass "the volume and brightness keys go as far as Config says"
else
  bad "the volume and brightness keys go as far as Config says ($unset_steps| $chosen_steps| $bad_steps)"
fi

# The microphone key and the media keys tell the shell, which shows a card for each.
mkdir -p "$W/rt-media" "$W/mic-bin"
cat > "$W/mic-bin/wpctl" <<'X'
#!/usr/bin/env bash
[[ "$1" != get-volume ]] || echo "Volume: 0.87 [MUTED]"
X
chmod +x "$W/mic-bin/wpctl"
python3 - "$W/rt-media/p3r-shell.sock" "$W/media.told" <<'PY' &
import socket, sys
s = socket.socket(socket.AF_UNIX)
s.bind(sys.argv[1]); s.listen(2); s.settimeout(10)
open(sys.argv[2], "wb").write(b"".join(s.accept()[0].recv(100) for _ in range(2)))
PY
listener=$!
for _ in $(seq 50); do [[ -S "$W/rt-media/p3r-shell.sock" ]] && break; sleep 0.1; done
if PATH="$W/mic-bin:$PATH" XDG_RUNTIME_DIR="$W/rt-media" "$SESSION_SCRIPT" --vol mic-mute \
  && XDG_RUNTIME_DIR="$W/rt-media" "$SESSION_SCRIPT" --media next && wait "$listener" \
  && grep -qx 'osd-mic off 87' "$W/media.told" && grep -qx 'media next' "$W/media.told" \
  && ! XDG_RUNTIME_DIR="$W/rt-media" "$SESSION_SCRIPT" --media louder 2>/dev/null; then
  pass "the microphone key and the media keys tell the shell"
else
  bad "the microphone key and the media keys tell the shell"
fi

# A plugged-in drive: mounted and opened, let go only when nothing on it is in use.
mkdir -p "$W/drive-bin"
cat > "$W/drive-bin/lsblk" <<'X'
#!/usr/bin/env bash
case "$*" in
  *PKNAME*) echo sdz ;;
  *"/dev/sdz") cat "$DRV/at" "$DRV/other" 2>/dev/null ;;
  *) cat "$DRV/at" 2>/dev/null ;;
esac
exit 0
X
cat > "$W/drive-bin/udisksctl" <<'X'
#!/usr/bin/env bash
echo "$*" >> "$DRV/log"
case "$1" in
  mount) echo '/run/media/u/HOLIDAY\x20PICS' > "$DRV/at" ;;
  unmount) [[ ! -e "$DRV/busy" ]] || exit 1; rm "$DRV/at" ;;
esac
X
printf '#!/usr/bin/env bash\necho "$*" > "$DRV/opened"\n' > "$W/drive-bin/xdg-open"
chmod +x "$W/drive-bin"/*
drv() { mkdir -p "$W/drv"; env PATH="$W/drive-bin:$PATH" DRV="$W/drv" P3R_FAKE_DRIVE=1 "$SESSION_SCRIPT" --drive "$1" /dev/sdz1 >/dev/null 2>&1; }
drv open && for _ in $(seq 30); do [[ -s "$W/drv/opened" ]] && break; sleep 0.1; done
touch "$W/drv/busy"; drv eject; busy=$?; rm "$W/drv/busy"
echo /mnt/other > "$W/drv/other"; drv eject; other=$?
powered_early="$(grep -c power-off "$W/drv/log")"
rm "$W/drv/other"; drv eject; free=$?
if [[ "$(cat "$W/drv/opened")" == "/run/media/u/HOLIDAY PICS" && "$busy $other $free $powered_early" == "1 3 0 0" ]] \
  && grep -qx 'power-off -b /dev/sdz' "$W/drv/log" && ! "$SESSION_SCRIPT" --drive open '/dev/../etc' 2>/dev/null; then
  pass "a drive is opened, and let go only when nothing on it is in use"
else
  bad "a drive is opened, and let go only when nothing on it is in use"
fi

# Recording the screen: one key starts and ends it, and every end is told to the shell.
REC="$W/rec"; mkdir -p "$REC/bin" "$REC/rt" "$REC/My Videos"
cat > "$REC/bin/wf-recorder" <<'X'
#!/bin/bash
[[ "$1" != --help ]] || { echo "  --audio-backend  Specifies"; sleep 0.2; echo more; echo more; exit 0; }
printf '%s\n' "$@" > "$REC/args"; echo start >> "$REC/starts"
[[ ! -e "$REC/refuse" ]] || exit 1
while [[ $# -gt 0 ]]; do [[ "$1" != -f ]] || out="$2"; shift; done
draws() { cat "$REC/told" 2>/dev/null | wc -l; }
film() { echo film > "$out"; echo "Output #0, matroska" >&2; }
# As the real one: on a still screen there is no picture, and the signal is not heard, until something is drawn. Here
# that is when the shell is told something; the real one goes on drawing (RecordBeat.qml).
trap '[[ -e "$REC/still" ]] || exit 0; asked=1; cp "$REC/told" "$REC/at-stop"' TERM
[[ -e "$REC/still" ]] || film
for _ in $(seq 400); do
  [[ -s "$out" || "$(draws)" == 0 ]] || film
  [[ -z "${asked:-}" ]] || ! grep -q stopping "$REC/told" || exit 0
  [[ ! -e "$REC/die" ]] || exit 1
  sleep 0.05
done
X
cat > "$REC/bin/niri" <<'X'
#!/bin/bash
case "$*" in
  *focused-output*) echo '{"name":"DP-9"}' ;;
  *outputs*) [[ ! -e "$REC/gone" ]] || exit 1; echo '{"DP-9":{},'; sleep 0.1; echo '"DP-8":{}}'; echo ;;
esac
X
printf '#!/bin/bash\necho "$REC/My Videos"\n' > "$REC/bin/xdg-user-dir"
cat > "$REC/bin/pactl" <<'X'
#!/bin/bash
case "$*" in
  get-default-sink) echo speakers ;;
  "list short sources") printf '1\tmicrophone\tx\n'; [[ -e "$REC/nosound" ]] || { printf '2\tspeakers.monitor\tx\n'; sleep 0.1; printf '3\tmore\tx\n'; } ;;
esac
X
printf '#!/bin/bash\nexit 0\n' > "$REC/bin/notify-send"
chmod +x "$REC/bin"/*
cat > "$REC/listen.py" <<'PY'
import os, socket, sys
s = socket.socket(socket.AF_UNIX); s.bind(sys.argv[1]); s.listen(8)
while True:
    c = s.accept()[0]
    with open(sys.argv[2], "ab") as f: f.write(c.recv(400))
PY
python3 "$REC/listen.py" "$REC/rt/p3r-shell.sock" "$REC/told" & rec_listener=$!
rec() { /usr/bin/env REC="$REC" PATH="$REC/bin:$PATH" XDG_RUNTIME_DIR="$REC/rt" P3R_RECORD_LOOK=0.2 "$SESSION_SCRIPT" --record "$@"; }
rec_wait() { local _; for _ in $(seq 80); do grep -q "$1" "$REC/told" 2>/dev/null && return 0; sleep 0.1; done; return 1; }
rec_new() { rm -f "$REC"/{told,args,starts,still,at-stop,die,gone,nosound,refuse} "$REC/My Videos"/*; }
for _ in $(seq 50); do [[ -S "$REC/rt/p3r-shell.sock" ]] && break; sleep 0.1; done

rec_new; rec & rec; wait $!; rec_wait '^record on [0-9]*$'; sleep 1.2
since="$(rec status)"; rec; rec_wait '^record saved'; ended="$(rec status)"
if [[ "$(wc -l < "$REC/starts")" == 1 && "$since" =~ ^[0-9]+$ && -z "$ended" ]] \
  && grep -qx 'record stopping' "$REC/told" && grep -qE "^record saved [0-9]+ sound $REC/My Videos/P3R-[0-9_-]+\.mkv$" "$REC/told" \
  && grep -qx -- '--audio=speakers.monitor' "$REC/args" && grep -qx DP-9 "$REC/args" \
  && grep -qx -- '--audio-backend=pulse' "$REC/args" && grep -q 'out_range=pc:out_color_matrix=bt709' "$REC/args"; then
  pass "one key starts one recording with the sound of the speakers, and ends it"
else
  cat "$REC/told" "$REC/args"; bad "one key starts one recording with the sound of the speakers, and ends it"
fi
rec_new; touch "$REC/still" "$REC/nosound"; rec; rec_wait '^record on'; sleep 0.3; rec
if rec_wait '^record saved [0-9]* silent ' && ! grep -q audio "$REC/args"; then
  pass "a recording of a still screen ends too, and never takes the microphone instead of the speakers"
else
  bad "a recording of a still screen ends too, and never takes the microphone instead of the speakers"
fi
if grep -qx 'record stopping' "$REC/at-stop" && ! grep -qx -- -r "$REC/args"; then
  pass "the shell draws a last picture before the recorder is told to end"
else
  bad "the shell draws a last picture before the recorder is told to end"
fi
rec_new; rec; rec_wait '^record on'; sleep 1.1; touch "$REC/die"; rec_wait '^record cut [0-9]* sound '; died=$?
rec_new; rec; rec_wait '^record on'; sleep 1.1; touch "$REC/gone"; rec_wait '^record cut [0-9]* sound '; gone=$?
if [[ "$died $gone" == "0 0" && -z "$(rec status)" ]] && ! pgrep -f "$REC/bin/wf-recorder" >/dev/null; then
  pass "a recorder that ends by itself, or whose screen is gone, is told and leaves nothing running"
else
  bad "a recorder that ends by itself, or whose screen is gone, is told and leaves nothing running ($died $gone)"
fi
rec_new; sleep 60 & other=$!
printf '%s\n%s\n' "$other" 1 > "$REC/rt/p3r-recording"; stale="$(rec status)"; rec; rec_wait '^record on'; rec; rec_wait '^record saved'; kept=$?
kill -0 "$other" 2>/dev/null; alive=$?; kill "$other"
rec_new; touch "$REC/refuse"; rec; rec_wait '^record failed start'; refused=$?
mv "$REC/bin/wf-recorder" "$REC/wf-recorder"
mkdir "$REC/few"; for t in bash env cat dirname python3 sed setsid; do ln -s "$(command -v "$t")" "$REC/few/"; done
rec_new; PATH="$REC/few" rec; rec_wait '^record failed missing'; missing=$?
if [[ -z "$stale" && "$kept $alive $refused $missing" == "0 0 0 0" && -z "$(ls "$REC/My Videos")" ]]; then
  pass "an old note harms no other program; a recorder that fails or is not installed is told"
else
  bad "an old note harms no other program; a recorder that fails or is not installed is told ($stale $kept $alive $refused $missing)"
fi
kill "$rec_listener" 2>/dev/null

# --shell restricts Quickshell to Mesa EGL + Intel ICD + P3R_WALLPAPER
if P3R_QUICKSHELL_BIN="$W/helper-bin/quickshell" P3R_SHELL_DIR="$ROOT/shell/p3r-shell" P3R_WALLPAPER="$W/given.png" \
  XDG_STATE_HOME="$W/state-qs" XDG_RUNTIME_DIR="$W/rt-qs" QS_ENV_LOG="$W/qs.env" QS_ARGS_LOG="$W/qs.args" \
  "$SESSION_SCRIPT" --shell >/dev/null 2>&1 \
  && grep -q "__EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json" "$W/qs.env" \
  && grep -q "P3R_WALLPAPER=$W/given.png" "$W/qs.env" \
  && grep -q -- "-p $ROOT/shell/p3r-shell" "$W/qs.args"; then
  pass "p3r-niri-session --shell isolates Quickshell GPU vendor and passes wallpaper"
else
  bad "p3r-niri-session --shell isolates Quickshell GPU vendor and passes wallpaper"
fi

# Graphics cards and PAM services of other machines
machine_env() { # VENDORS PAM_DIRS
  rm -rf "$W/drm" "$W/qs.env"; local i=0 v
  for v in $1; do mkdir -p "$W/drm/card$i/device"; echo "$v" > "$W/drm/card$i/device/vendor"; i=$((i + 1)); done
  P3R_DRM_DIR="$W/drm" P3R_PAM_DIRS="$2" P3R_QUICKSHELL_BIN="$W/helper-bin/quickshell" P3R_SHELL_DIR="$ROOT/shell/p3r-shell" \
    XDG_STATE_HOME="$W/state-qs" XDG_RUNTIME_DIR="$W/rt-qs" QS_ENV_LOG="$W/qs.env" QS_ARGS_LOG="$W/qs.args" \
    env -u VK_DRIVER_FILES -u __EGL_VENDOR_LIBRARY_FILENAMES "$SESSION_SCRIPT" --shell >/dev/null 2>&1
}
mkdir -p "$W/pam-arch" "$W/pam-deb" "$W/pam-none"
: > "$W/pam-arch/system-auth"; : > "$W/pam-deb/common-auth"
if machine_env 0x10de "$W/pam-deb $W/pam-none" && ! grep -q "50_mesa\|^VK_DRIVER_FILES" "$W/qs.env" \
  && grep -qx "P3R_PAM_CONFIG=common-auth" "$W/qs.env" && grep -qx "P3R_PAM_DIR=$W/pam-deb" "$W/qs.env"; then
  pass "p3r-niri-session --shell keeps NVIDIA's own driver on an NVIDIA machine and finds common-auth"
else
  bad "p3r-niri-session --shell keeps NVIDIA's own driver on an NVIDIA machine and finds common-auth"
fi
if machine_env "0x1002" "$W/pam-none $W/pam-arch" && ! grep -q "^VK_DRIVER_FILES" "$W/qs.env" \
  && grep -qx "P3R_PAM_CONFIG=system-auth" "$W/qs.env"; then
  pass "p3r-niri-session --shell asks for no Intel driver on an AMD machine and finds system-auth"
else
  bad "p3r-niri-session --shell asks for no Intel driver on an AMD machine and finds system-auth"
fi

H="$W/hud-data/p3r-desktop/hud"; mkdir -p "$H"; echo '{}' > "$H/hud.json"
if XDG_DATA_HOME="$W/hud-data" machine_env "0x8086" "$W/pam-arch" && ! grep -q "^P3R_HUD_DIR=" "$W/qs.env" \
  && : > "$H/mail-chip.png" && XDG_DATA_HOME="$W/hud-data" machine_env "0x8086" "$W/pam-arch" && grep -qx "P3R_HUD_DIR=$H" "$W/qs.env"; then
  pass "p3r-niri-session --shell leaves out pictures of the bar that are from an older version"
else
  bad "p3r-niri-session --shell leaves out pictures of the bar that are from an older version"
fi
mkdir -p "$W/gpu-config/p3r-desktop"; echo nvidia > "$W/gpu-config/p3r-desktop/gpu"
if XDG_CONFIG_HOME="$W/gpu-config" machine_env "0x8086 0x10de" "$W/pam-arch" && grep -qx "P3R_GPU=nvidia" "$W/qs.env" && ! grep -q "50_mesa\|^VK_DRIVER_FILES" "$W/qs.env" \
  && { echo 'nvidia; rm -rf x' > "$W/gpu-config/p3r-desktop/gpu"; XDG_CONFIG_HOME="$W/gpu-config" machine_env "0x8086 0x10de" "$W/pam-arch"; } && ! grep -q "^P3R_GPU=" "$W/qs.env" && grep -q "50_mesa" "$W/qs.env"; then
  pass "p3r-niri-session takes the card named in ~/.config/p3r-desktop/gpu, and nothing else from that file"
else
  bad "p3r-niri-session takes the card named in ~/.config/p3r-desktop/gpu, and nothing else from that file"
fi
if machine_env "" "$W/pam-none" && [[ -s "$W/qs.env" ]]; then
  pass "p3r-niri-session --shell starts, lock included, where no card can be read and no PAM service is found"
else
  bad "p3r-niri-session --shell starts, lock included, where no card can be read and no PAM service is found"
fi

# What stands on the desktop: a picture given to the installer, else the title scene, else the wallpaper Mizu remembers.
mkdir -p "$W/cache/mizu/state" "$W/share-wp" "$W/data-wp/p3r-desktop/title"
: > "$W/mine.jpg"; : > "$W/data-wp/p3r-desktop/title/title.json"
printf '%s' "$W/mine.jpg" > "$W/cache/mizu/state/wallpaper"
own_shell() { # DATA_HOME [VAR=VALUE...]
  local data="$1"; shift
  rm -f "$W/qs.env"
  env -u P3R_WALLPAPER -u P3R_WALLPAPER_STYLE -u P3R_TITLE_DIR P3R_QUICKSHELL_BIN="$W/helper-bin/quickshell" P3R_SHELL_DIR="$ROOT/shell/p3r-shell" \
    P3R_SHARE_DIR="$W/share-wp" XDG_DATA_HOME="$data" XDG_CACHE_HOME="$W/cache" XDG_STATE_HOME="$W/state-qs" XDG_RUNTIME_DIR="$W/rt-qs" \
    QS_ENV_LOG="$W/qs.env" QS_ARGS_LOG="$W/qs.args" "$@" "$SESSION_SCRIPT" --shell >/dev/null 2>&1
}
shows() { grep -qx "P3R_WALLPAPER=$1" "$W/qs.env" && grep -qx "P3R_WALLPAPER_STYLE=picture" "$W/qs.env"; }
check_shell() { if "${@:2}"; then pass "p3r-niri-session --shell $1"; else bad "p3r-niri-session --shell $1"; fi; }
no_picture() { [[ -s "$W/qs.env" ]] && ! grep -q "^P3R_WALLPAPER_STYLE=picture" "$W/qs.env"; }
own_shell "$W/data-wp" || true; check_shell "shows the title scene ahead of the owner's Mizu wallpaper" no_picture
own_shell "$W/data-wp" P3R_WALLPAPER_STYLE=picture || true; check_shell "shows the owner's wallpaper when asked for a picture" shows "$W/mine.jpg"
own_shell "$W/no-data" || true; check_shell "shows the owner's wallpaper without the title scene" shows "$W/mine.jpg"
: > "$W/share-wp/wallpaper.png"
own_shell "$W/data-wp" || true; check_shell "shows a picture given to the installer first" shows "$W/share-wp/wallpaper.png"
rm "$W/share-wp/wallpaper.png"; printf '%s' "$W/gone.jpg" > "$W/cache/mizu/state/wallpaper"
own_shell "$W/no-data" || true; check_shell "shows no picture when the remembered one is gone" no_picture

# With the game's cues at hand, the notification sound lands beside the pack, outside the repository.
mkdir -p "$W/cues" "$W/inst"
for c in $(jq -r '.entries[] | select(.id | startswith("audio/cues/")) | .from' "$ROOT/data/pack-recipe.json"); do : > "$W/cues/$(basename "$c")"; done
printf 'mail' > "$W/cues/0506_Sys_Mail_Open.wav"
XDG_STATE_HOME="$W/state" P3R_AES_KEY="DUMMYKEY" P3R_EXTRACT_BIN="$W/ok-extract" P3R_PACK_BIN="$W/ok-pack" \
  "$SPACE_ROOT/scripts/install-assets.sh" --paks "$W" --pack "$W/inst/pack" --audio-cues "$W/cues" >/dev/null 2>&1
if [[ "$(cat "$W/inst/sounds/notify.wav" 2>/dev/null)" == mail ]]; then
  pass "install-assets puts the game's notification sound beside the pack"
else
  bad "install-assets puts the game's notification sound beside the pack"
fi

# The interactive preview is for trying the desktop by hand, so it plays the menu's sounds; a capture run does not.
PV="$W/pv"
mkdir -p "$PV/scripts" "$PV/session" "$PV/target/release" "$PV/out" "$PV/bin"
cp "$ROOT/scripts/preview-desktop.sh" "$PV/scripts/"
cp "$ROOT/session/p3r-niri.kdl" "$PV/session/"
printf '#!/usr/bin/env bash\nexit 0\n' > "$PV/target/release/p3r-daemon"
cat > "$PV/bin/niri" <<'X'
#!/usr/bin/env bash
[[ "$1" == validate ]] && exit 0
cp "$(dirname "$2")/session-wrapper.sh" "${PV_WRAPPER:?}"
X
chmod +x "$PV/target/release/p3r-daemon" "$PV/bin/niri"
preview_audio() {
  rm -f "$PV/wrapper.sh"
  env -u P3R_NO_AUDIO "$@" PATH="$PV/bin:$PATH" PV_WRAPPER="$PV/wrapper.sh" \
    "$PV/scripts/preview-desktop.sh" --interactive >/dev/null 2>&1 || return 1
  grep '^export P3R_NO_AUDIO=' "$PV/wrapper.sh"
}
if [[ "$(preview_audio)" == 'export P3R_NO_AUDIO="${P3R_NO_AUDIO:-0}"' ]]; then
  pass "preview-desktop --interactive plays sounds unless P3R_NO_AUDIO says otherwise"
else
  bad "preview-desktop --interactive plays sounds unless P3R_NO_AUDIO says otherwise"
fi

# The shell's notification sound is the owner's own file when there is one; without it the bundled chime stays.
mkdir -p "$W/data/p3r-desktop/sounds"
notify_shell() {
  rm -f "$W/qs.env"
  env -u P3R_NOTIFY_SOUND P3R_QUICKSHELL_BIN="$W/helper-bin/quickshell" P3R_SHELL_DIR="$ROOT/shell/p3r-shell" \
    XDG_DATA_HOME="$W/data" XDG_CACHE_HOME="$W/cache" XDG_STATE_HOME="$W/state-qs" XDG_RUNTIME_DIR="$W/rt-qs" \
    QS_ENV_LOG="$W/qs.env" QS_ARGS_LOG="$W/qs.args" "$SESSION_SCRIPT" --shell >/dev/null 2>&1
}
if notify_shell && ! grep -q '^P3R_NOTIFY_SOUND=' "$W/qs.env"; then
  pass "p3r-niri-session --shell keeps the bundled chime without an own sound"
else
  bad "p3r-niri-session --shell keeps the bundled chime without an own sound"
fi
: > "$W/data/p3r-desktop/sounds/notify.wav"
if notify_shell && grep -qx "P3R_NOTIFY_SOUND=$W/data/p3r-desktop/sounds/notify.wav" "$W/qs.env"; then
  pass "p3r-niri-session --shell hands the shell the owner's notification sound"
else
  bad "p3r-niri-session --shell hands the shell the owner's notification sound"
fi

# The midnight clocks are the owner's too: handed over only when built.
if ! grep -q '^P3R_MIDNIGHT_DIR=' "$W/qs.env"; then
  pass "p3r-niri-session --shell runs without the midnight clocks"
else
  bad "p3r-niri-session --shell runs without the midnight clocks"
fi
mkdir -p "$W/data/p3r-desktop/midnight"
: > "$W/data/p3r-desktop/midnight/clock.json"
if notify_shell && grep -qx "P3R_MIDNIGHT_DIR=$W/data/p3r-desktop/midnight" "$W/qs.env"; then
  pass "p3r-niri-session --shell hands the shell the midnight clocks"
else
  bad "p3r-niri-session --shell hands the shell the midnight clocks"
fi
# So is the HUD's art.
if ! grep -q '^P3R_HUD_DIR=' "$W/qs.env"; then
  pass "p3r-niri-session --shell runs without the HUD art"
else
  bad "p3r-niri-session --shell runs without the HUD art"
fi
mkdir -p "$W/data/p3r-desktop/hud"
: > "$W/data/p3r-desktop/hud/hud.json"
: > "$W/data/p3r-desktop/hud/mail-chip.png"
if notify_shell && grep -qx "P3R_HUD_DIR=$W/data/p3r-desktop/hud" "$W/qs.env"; then
  pass "p3r-niri-session --shell hands the shell the HUD art"
else
  bad "p3r-niri-session --shell hands the shell the HUD art"
fi
if ! grep -q '^P3R_TITLE_DIR=' "$W/qs.env"; then
  pass "p3r-niri-session --shell runs without the title pictures"
else
  bad "p3r-niri-session --shell runs without the title pictures"
fi
mkdir -p "$W/data/p3r-desktop/title"
: > "$W/data/p3r-desktop/title/title.json"
if notify_shell && grep -qx "P3R_TITLE_DIR=$W/data/p3r-desktop/title" "$W/qs.env"; then
  pass "p3r-niri-session --shell hands the lock the title pictures"
else
  bad "p3r-niri-session --shell hands the lock the title pictures"
fi
if ! grep -q '^P3R_DAY_DIR=' "$W/qs.env"; then
  pass "p3r-niri-session --shell runs without the day change"
else
  bad "p3r-niri-session --shell runs without the day change"
fi
mkdir -p "$W/data/p3r-desktop/day-change"
: > "$W/data/p3r-desktop/day-change/day.json"
if notify_shell && grep -qx "P3R_DAY_DIR=$W/data/p3r-desktop/day-change" "$W/qs.env"; then
  pass "p3r-niri-session --shell hands the shell the day change"
else
  bad "p3r-niri-session --shell hands the shell the day change"
fi
rm -rf "$W/day-rt"; mkdir -m 700 "$W/day-rt"
python3 - "$W/day-rt/p3r-shell.sock" > "$W/day-said" <<'PY' &
import socket, sys
s = socket.socket(socket.AF_UNIX); s.bind(sys.argv[1]); s.listen(1); s.settimeout(5)
print(s.accept()[0].recv(99).decode().strip())
PY
day_pid=$!
for _ in $(seq 40); do [[ -S "$W/day-rt/p3r-shell.sock" ]] && break; sleep 0.05; done
XDG_RUNTIME_DIR="$W/day-rt" "$ROOT/scripts/p3r-niri-session.sh" --day-change >/dev/null 2>&1 || true
wait "$day_pid" 2>/dev/null || true
if grep -qx day-change "$W/day-said"; then
  pass "p3r-niri-session --day-change asks the shell for the scene"
else
  bad "p3r-niri-session --day-change asks the shell for the scene"
fi
if ! grep -q '^P3R_SPACE_DIR=' "$W/qs.env"; then
  pass "p3r-niri-session --shell runs without the Space screen's art"
else
  bad "p3r-niri-session --shell runs without the Space screen's art"
fi
mkdir -p "$W/data/p3r-desktop/space"
: > "$W/data/p3r-desktop/space/space.json"
if notify_shell && grep -qx "P3R_SPACE_DIR=$W/data/p3r-desktop/space" "$W/qs.env"; then
  pass "p3r-niri-session --shell hands the shell the Space screen's art"
else
  bad "p3r-niri-session --shell hands the shell the Space screen's art"
fi
rm -rf "$W/space-rt"; mkdir -m 700 "$W/space-rt" "$W/space-bin"
printf '#!/bin/sh\necho "$@" >> "%s/space-niri"\n' "$W" > "$W/space-bin/niri"
printf '#!/bin/sh\necho "$@" >> "%s/space-daemon"\n' "$W" > "$W/space-bin/daemon"
chmod +x "$W/space-bin/niri" "$W/space-bin/daemon"
python3 - "$W/space-rt/p3r-shell.sock" > "$W/space-said" <<'PY' &
import socket, sys
s = socket.socket(socket.AF_UNIX); s.bind(sys.argv[1]); s.listen(1); s.settimeout(5)
print(s.accept()[0].recv(99).decode().strip())
PY
space_pid=$!
for _ in $(seq 40); do [[ -S "$W/space-rt/p3r-shell.sock" ]] && break; sleep 0.05; done
PATH="$W/space-bin:$PATH" P3R_DAEMON_BIN="$W/space-bin/daemon" XDG_RUNTIME_DIR="$W/space-rt" "$ROOT/scripts/p3r-niri-session.sh" --space >/dev/null 2>&1 || true
wait "$space_pid" 2>/dev/null || true
if grep -qx space "$W/space-said" && grep -qx hide "$W/space-daemon" && [[ ! -e "$W/space-niri" ]]; then
  pass "p3r-niri-session --space closes the menu and asks the shell for the floors"
else
  bad "p3r-niri-session --space closes the menu and asks the shell for the floors"
fi
mkdir -m 700 "$W/space-none"
PATH="$W/space-bin:$PATH" P3R_DAEMON_BIN="$W/space-bin/daemon" XDG_RUNTIME_DIR="$W/space-none" "$ROOT/scripts/p3r-niri-session.sh" --space >/dev/null 2>&1 || true
if grep -qx "msg action toggle-overview" "$W/space-niri" 2>/dev/null; then
  pass "p3r-niri-session --space opens niri's overview when no shell answers"
else
  bad "p3r-niri-session --space opens niri's overview when no shell answers"
fi
if grep -Eq '^ *Mod\+Tab +repeat=false .*"--space"' "$ROOT/session/p3r-niri.kdl" && grep -Eq '^ *Mod\+O .*toggle-overview' "$ROOT/session/p3r-niri.kdl"; then
  pass "Super+Tab opens the floors and Super+O keeps niri's overview"
else
  bad "Super+Tab opens the floors and Super+O keeps niri's overview"
fi
listed="$("$ROOT/scripts/install-session.sh" --dry-run --no-sddm-theme --daemon-bin "$W/ok-pack" 2>/dev/null || true)"
missing=""
for f in Midnight.js Midnight.qml MidnightScene.qml shaders/clock.vert shaders/clock.frag shaders/veil.frag.qsb shaders/night.frag.qsb GameDate.qml shaders/tide.frag.qsb Lock.js TitleLayout.js TitleScene.qml shaders/prompt.frag.qsb shaders/whip.frag.qsb DayChange.js DayChange.qml DayChangeScene.qml shaders/tint.frag.qsb shaders/wipe.frag.qsb Space.js SpaceScreen.qml SpaceScene.qml Programs.qml shaders/glow.frag.qsb shaders/tower.frag.qsb; do
  [[ "$listed" == *"/p3r-shell/$f"* ]] || missing+=" $f"
done
if [[ -z "$missing" ]]; then
  pass "install-session installs every file of the midnight scene and the HUD"
else
  bad "install-session installs every file of the midnight scene and the HUD (missing:$missing)"
fi

# The desktop shows the game's title scene; nothing of the drawn sea, moon and date is left.
if [[ "$listed" == *"/p3r-shell/TitleLayers.qml"* && "$listed" != *sea.frag* && ! "$listed" =~ install[^$'\n']*wallpaper\.png && ! -e "$ROOT/scripts/render-desktop-wallpaper.py" ]] \
  && ! grep -rqE 'sea\.frag|render-desktop-wallpaper|desktop-wallpaper-1080p' "$ROOT/scripts" "$ROOT/shell" --include=*.sh --include=*.qml --include=*.py --exclude=test_m6_scripts.sh; then
  pass "the drawn desktop is gone"
else
  bad "the drawn desktop is gone"
fi

# The login screen's art: five files, only from a complete folder, and only plain files (the installer runs as root).
if [[ -x "$W/fake-daemon" ]]; then
  ART_FILES=(background.png atlas0.png atlas2.png word.png Amrys-Medium.otf)
  L="$W/login-inst"; T="$L/themes/p3r-reload"
  mkdir -p "$W/login-home/.local/share/p3r-desktop/login" "$W/empty-home" "$L"
  for f in "${ART_FILES[@]}" extra.txt; do printf '%s\n' "$f" > "$W/login-home/.local/share/p3r-desktop/login/$f"; done
  chmod 0600 "$W/login-home/.local/share/p3r-desktop/login/"*
  cp -r "$W/login-home/.local/share/p3r-desktop/login" "$W/login-link"
  rm "$W/login-link/word.png"; ln -s "$W/login-home/.local/share/p3r-desktop/login/word.png" "$W/login-link/word.png"
  login_install() { # HOME ARGS...
    local home="$1"; shift
    env -u SUDO_USER HOME="$home" "$INSTALL_SCRIPT" --daemon-bin "$W/fake-daemon" --bin-dir "$L/bin" --wayland-sessions-dir "$L/ws" --share-dir "$L/share" --sddm-conf-dir "$L/conf" --sddm-themes-dir "$L/themes" "$@"
  }
  art_ok() {
    local f
    [[ "$(ls -A "$T/art" | wc -l)" -eq 5 ]] || return 1
    for f in "${ART_FILES[@]}"; do
      [[ "$(stat -c %a "$T/art/$f")" == 644 && "$(cat "$T/art/$f")" == "$f" ]] || return 1
    done
  }
  check_login() { if "${@:2}"; then pass "$1"; else bad "$1"; fi; }

  login_dry() { local o; o="$(login_install "$W/login-home" --dry-run 2>&1)" && [[ "$o" == *"/art/word.png"* && -z "$(ls -A "$L")" ]]; }
  check_login "install-session --dry-run names the login art and writes nothing" login_dry
  login_default() { login_install "$W/login-home" >/dev/null 2>&1 && art_ok; }
  check_login "install-session copies the login art of the calling user" login_default
  login_scripts() { diff -r "$ROOT/sddm/p3r-reload/components" "$T/components"; }
  check_login "install-session installs every component of the SDDM theme" login_scripts
  login_none() { login_install "$W/empty-home" >/dev/null 2>&1 && [[ -f "$T/Main.qml" && ! -e "$T/art" ]]; }
  check_login "install-session without login art succeeds and leaves no old art" login_none
  login_named() { login_install "$W/empty-home" --login-art "$W/login-home/.local/share/p3r-desktop/login" >/dev/null 2>&1 && art_ok; }
  check_login "install-session --login-art takes the named folder" login_named
  login_link() { local o; o="$(login_install "$W/empty-home" --login-art "$W/login-link" 2>&1)" && [[ "$o" == *"word.png"* && ! -e "$T/art" ]]; }
  check_login "install-session takes no incomplete or linked login art and says so" login_link
  login_missing() { ! login_install "$W/empty-home" --login-art "$W/nowhere" >/dev/null 2>&1; }
  check_login "install-session refuses a --login-art folder that is not there" login_missing
  login_gone() {
    login_install "$W/login-home" >/dev/null 2>&1 && art_ok \
      && "$UNINSTALL_SCRIPT" --bin-dir "$L/bin" --wayland-sessions-dir "$L/ws" --share-dir "$L/share" --sddm-conf-dir "$L/conf" --sddm-themes-dir "$L/themes" >/dev/null 2>&1 \
      && [[ ! -e "$T" ]]
  }
  check_login "uninstall-session removes the login art with the theme" login_gone
else
  bad "the login art tests need the installer tests above"
fi

exit $fail
