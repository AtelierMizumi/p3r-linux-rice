#!/usr/bin/env bash
# Non-destructive nested niri preview & verification for the full p3r-desktop-fresh session.
# Never runs sudo and never touches KDE Plasma, Niri — Mizu, or ~/.config/niri.
#
# Usage:
#   scripts/preview-desktop.sh --interactive
#   dbus-run-session -- scripts/preview-desktop.sh --interactive   (so notify-send inside it reaches its own strip)
#   scripts/preview-desktop.sh --capture-dir out
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"

mode=""
capture_dir=""

usage() {
  cat >&2 <<'EOF'
usage: preview-desktop.sh [--interactive | --capture-dir DIR]
EOF
  exit 2
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --interactive) mode="interactive"; shift ;;
    --capture-dir) mode="capture"; capture_dir="${2:-}"; shift 2 ;;
    -h|--help) usage ;;
    *) usage ;;
  esac
done
[[ -n "$mode" ]] || mode="interactive"
if [[ "$mode" == "capture" && -z "$capture_dir" ]]; then
  usage
fi

daemon_bin="$ROOT/target/release/p3r-daemon"
keys_bin="$ROOT/target/release/examples/keys"
[[ -x "$daemon_bin" ]] || {
  echo "error: build release daemon first: cargo build --release -p p3r-daemon --example keys" >&2
  exit 1
}
if [[ "$mode" == "capture" && ! -x "$keys_bin" ]]; then
  echo "error: build keys example first: cargo build --release -p p3r-daemon --example keys" >&2
  exit 1
fi

tmp="$(mktemp -d)"
niri_pid=""
cleanup() {
  if [[ -n "$niri_pid" ]] && kill -0 "$niri_pid" 2>/dev/null; then
    kill "$niri_pid" 2>/dev/null || true
    wait "$niri_pid" 2>/dev/null || true
  fi
  rm -rf "$tmp"
}
trap cleanup EXIT

mkdir -p "$tmp/state" "$tmp/runtime"
ready_file="$tmp/ready"
sock_file="$tmp/niri.sock"

# Build an isolated session wrapper pointing to local repo binaries/configs.
cat > "$tmp/session-wrapper.sh" <<EOS
#!/usr/bin/env bash
set -euo pipefail
export P3R_DAEMON_BIN="$daemon_bin"
export P3R_SHARE_DIR="$ROOT/session"
export P3R_SHELL_DIR="$ROOT/shell/p3r-shell"
export P3R_MAKO_CONFIG="$ROOT/session/p3r-mako.conf"
export P3R_KITTY_CONFIG="$ROOT/session/p3r-kitty.conf"
export P3R_SESSION_SELF="$tmp/session-wrapper.sh"
export XDG_STATE_HOME="$tmp/state"
export P3R_SKIP_FCITX5="\${P3R_SKIP_FCITX5:-0}"
export P3R_SKIP_POLKIT=1
export P3R_STARTUP_HOOK=/dev/null # never the owner's real autostart
export P3R_SKIP_CLIPHIST=1
export P3R_NO_AUDIO="\${P3R_NO_AUDIO:-0}"
exec "$ROOT/scripts/p3r-niri-session.sh" "\$@"
EOS
chmod +x "$tmp/session-wrapper.sh"

# Adapt session/p3r-niri.kdl to invoke our local session-wrapper.sh and report readiness.
adapted_kdl="$tmp/p3r-niri.kdl"
sed "s|/usr/local/bin/p3r-niri-session|$tmp/session-wrapper.sh|g" "$ROOT/session/p3r-niri.kdl" > "$adapted_kdl"
cat >> "$adapted_kdl" <<EOS

spawn-at-startup "sh" "-c" "printf '%s\n' \"\$WAYLAND_DISPLAY\" > '$ready_file.tmp' && mv '$ready_file.tmp' '$ready_file'; printf '%s\n' \"\${NIRI_SOCKET:-}\" > '$sock_file.tmp' && mv '$sock_file.tmp' '$sock_file'"
EOS

niri validate -c "$adapted_kdl" >/dev/null

if [[ "$mode" == "interactive" ]]; then
  cat <<'EOF'
=== P3R Desktop Nested Interactive Preview ===
Nested niri Mod key = Alt (real SDDM session Mod key = Super):
  Alt+Space           Camp menu (type to search)
  Alt+D               Search apps, windows and pages
  Alt+S               Sound, Bluetooth, brightness
  Alt+N / Alt+Shift+N Messages / Quiet
  Alt+Return / Alt+T  Open P3R-themed Kitty terminal
  Alt+Tab / Alt+O     Floors of Tartarus / Workspace Overview
  Alt+Shift+/         Show Hotkey Overlay
  Alt+Shift+E         Quit nested preview
==============================================
EOF
  exec env -u NIRI_SOCKET XDG_STATE_HOME="$tmp/state" niri -c "$adapted_kdl"
fi

# Automated capture & verification mode
mkdir -p "$capture_dir"
apps_dir="$tmp/apps"
"$ROOT/scripts/stub-apps.sh" "$apps_dir" >/dev/null

# Use an isolated runtime dir inside the nested niri startup so daemon/shell sockets stay scoped.
iso_kdl="$tmp/p3r-niri-iso.kdl"
sed \
  -e "s|/usr/local/bin/p3r-niri-session|$tmp/session-wrapper-iso.sh|g" \
  "$ROOT/session/p3r-niri.kdl" > "$iso_kdl"
cat >> "$iso_kdl" <<EOS

spawn-at-startup "sh" "-c" "printf '%s\n' \"\$WAYLAND_DISPLAY\" > '$ready_file.tmp' && mv '$ready_file.tmp' '$ready_file'; printf '%s\n' \"\${NIRI_SOCKET:-}\" > '$sock_file.tmp' && mv '$sock_file.tmp' '$sock_file'"
EOS

cat > "$tmp/session-wrapper-iso.sh" <<EOS
#!/usr/bin/env bash
set -euo pipefail
export P3R_DAEMON_BIN="$tmp/daemon-with-stats.sh"
export P3R_SHARE_DIR="$ROOT/session"
export P3R_SHELL_DIR="$ROOT/shell/p3r-shell"
export P3R_MAKO_CONFIG="$ROOT/session/p3r-mako.conf"
export P3R_KITTY_CONFIG="$ROOT/session/p3r-kitty.conf"
export P3R_SESSION_SELF="$tmp/session-wrapper-iso.sh"
export XDG_STATE_HOME="$tmp/state"
export P3R_APPS_DIR="$apps_dir"
export P3R_RECENTS="$tmp/recents"
export P3R_SKIP_FCITX5=1
export P3R_SKIP_MAKO=1
export P3R_SKIP_POLKIT=1
export P3R_STARTUP_HOOK=/dev/null # never the owner's real autostart
export P3R_SKIP_CLIPHIST=1
export P3R_NO_AUDIO=1
export P3R_WALLPAPER_STYLE=living # the title scene, not the owner's wallpaper
real_rt="\${XDG_RUNTIME_DIR:-/run/user/\$(id -u)}"
export XDG_RUNTIME_DIR="$tmp/runtime"
if [[ -n "\${WAYLAND_DISPLAY:-}" && ! -e "\$XDG_RUNTIME_DIR/\$WAYLAND_DISPLAY" && -e "\$real_rt/\$WAYLAND_DISPLAY" ]]; then
  ln -sf "\$real_rt/\$WAYLAND_DISPLAY" "\$XDG_RUNTIME_DIR/\$WAYLAND_DISPLAY"
fi
if [[ -n "\${NIRI_SOCKET:-}" && ! -e "\$XDG_RUNTIME_DIR/\$(basename "\$NIRI_SOCKET")" && -e "\$NIRI_SOCKET" ]]; then
  ln -sf "\$NIRI_SOCKET" "\$XDG_RUNTIME_DIR/\$(basename "\$NIRI_SOCKET")"
fi
exec "$ROOT/scripts/p3r-niri-session.sh" "\$@"
EOS
cat > "$tmp/daemon-with-stats.sh" <<EOS
#!/usr/bin/env bash
if [[ "\${1:-}" == "run" ]]; then
  exec "$daemon_bin" "\$@" --stats-file "$tmp/stats.json"
fi
exec "$daemon_bin" "\$@"
EOS
chmod +x "$tmp/session-wrapper-iso.sh" "$tmp/daemon-with-stats.sh"

niri validate -c "$iso_kdl" >/dev/null
env -u NIRI_SOCKET niri -c "$iso_kdl" >"$tmp/niri.log" 2>&1 &
niri_pid=$!

for _ in $(seq 1 100); do
  [[ -s "$ready_file" && -s "$sock_file" ]] && break
  kill -0 "$niri_pid" 2>/dev/null || { echo "nested niri exited early:" >&2; tail -n 30 "$tmp/niri.log" >&2; exit 1; }
  sleep 0.1
done
[[ -s "$ready_file" && -s "$sock_file" ]] || { echo "nested niri never became ready" >&2; exit 1; }

nested_wd="$(cat "$ready_file")"
nested_sock="$(cat "$sock_file")"
real_rt="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
ln -sf "$real_rt/$nested_wd" "$tmp/runtime/$nested_wd"

export WAYLAND_DISPLAY="$nested_wd"
export NIRI_SOCKET="$nested_sock"
export XDG_RUNTIME_DIR="$tmp/runtime"
export P3R_NESTED_READY="$ready_file"

# Wait for both Quickshell (p3r-shell.sock) and p3r-daemon (p3r-daemon.sock)
for _ in $(seq 1 100); do
  [[ -S "$tmp/runtime/p3r-shell.sock" && -S "$tmp/runtime/p3r-daemon.sock" ]] && break
  sleep 0.1
done
[[ -S "$tmp/runtime/p3r-shell.sock" ]] || {
  echo "error: p3r-shell.sock did not appear; shell.log:" >&2
  cat "$tmp/state/p3r-desktop/shell.log" 2>/dev/null >&2 || true
  exit 1
}
[[ -S "$tmp/runtime/p3r-daemon.sock" ]] || {
  echo "error: p3r-daemon.sock did not appear; daemon.log:" >&2
  cat "$tmp/state/p3r-desktop/daemon.log" 2>/dev/null >&2 || true
  exit 1
}
sleep 0.8

# Verify GPU isolation (0 /dev/nvidia* fds on both p3r-daemon and quickshell)
for pname in p3r-daemon quickshell; do
  pids="$(pgrep -x "$pname" || true)"
  for pid in $pids; do
    if ls -l "/proc/$pid/fd" 2>/dev/null | grep -qi nvidia; then
      echo "error: $pname (pid $pid) opened an NVIDIA device fd!" >&2
      ls -l "/proc/$pid/fd" | grep -i nvidia >&2
      exit 1
    fi
  done
done
echo "GPU isolation verified: 0 /dev/nvidia* fds on p3r-daemon & quickshell"

wait_stat() {
  local expr="$1"
  for _ in $(seq 1 300); do
    if python3 -c "import json,sys; d=json.load(open('$tmp/stats.json')); sys.exit(0 if ($expr) else 1)" 2>/dev/null; then
      return 0
    fi
    sleep 0.1
  done
  echo "error: timed out waiting for stat ($expr); stats=$(cat "$tmp/stats.json" 2>/dev/null || true)" >&2
  return 1
}

# 1. Clean desktop (wallpaper + top P3R HUD)
sleep 1.0
"$daemon_bin" capture "$capture_dir/desktop-clean.png"

# 2. Busy desktop (P3R-themed Kitty terminal + fastfetch)
"$tmp/session-wrapper-iso.sh" --terminal sh -c "command -v fastfetch >/dev/null && fastfetch -s OS:Kernel:WM:Terminal:CPU:Memory:Break:Colors || uname -sr; printf '\n[P3R Desktop (Niri)]  Mod+Space: Camp Menu   Mod+Return: Terminal\n'; sleep 120" >/dev/null 2>&1 &
term_pid=$!
for _ in $(seq 1 80); do
  niri msg --json windows 2>/dev/null | grep -qi 'kitty' && break
  sleep 0.1
done
sleep 1.2
"$daemon_bin" capture "$capture_dir/desktop-busy.png"

# 3. Root Camp Menu triggered via session --toggle over busy desktop
"$tmp/session-wrapper-iso.sh" --toggle
wait_stat "d.get('visible') is True and d.get('focus') is True and d.get('frames_presented', 0) >= 1"
sleep 0.3
"$daemon_bin" capture "$capture_dir/desktop-camp-root.png"

# 4. Skill app launcher
prev_frames="$(python3 -c "import json; print(json.load(open('$tmp/stats.json')).get('frames_presented', 0))")"
"$keys_bin" enter
wait_stat "d.get('screen') == 'skill' and d.get('skill_category') == 'All apps' and d.get('frames_presented', 0) > $prev_frames"
sleep 0.3
"$daemon_bin" capture "$capture_dir/desktop-camp-skill.png"

# 5. SYSTEM screen
prev_frames="$(python3 -c "import json; print(json.load(open('$tmp/stats.json')).get('frames_presented', 0))")"
"$keys_bin" esc up enter
wait_stat "d.get('screen') == 'system' and d.get('frames_presented', 0) > $prev_frames"
sleep 0.3
"$daemon_bin" capture "$capture_dir/desktop-camp-system.png"

# 6. Shortcuts screen
prev_frames="$(python3 -c "import json; print(json.load(open('$tmp/stats.json')).get('frames_presented', 0))")"
"$keys_bin" enter
wait_stat "d.get('screen') == 'shortcuts' and d.get('frames_presented', 0) > $prev_frames"
sleep 0.3
"$daemon_bin" capture "$capture_dir/desktop-camp-shortcuts.png"

"$daemon_bin" quit || true
kill "$term_pid" 2>/dev/null || true

# Check shell.log for QML runtime errors
shell_log="$tmp/state/p3r-desktop/shell.log"
if [[ -f "$shell_log" ]] && grep -E "(ReferenceError|TypeError|Unable to assign|is not a type|QQmlApplicationEngine failed|Error loading|ERROR:)" "$shell_log"; then
  echo "error: QML runtime errors found in $shell_log" >&2
  exit 1
fi
echo "QML verification passed: 0 errors in shell.log"
echo "Captured 6 desktop screenshots into $capture_dir"
