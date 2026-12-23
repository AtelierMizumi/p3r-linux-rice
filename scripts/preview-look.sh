#!/usr/bin/env bash
# Pictures of the desktop shell (strip, messages, wallpaper, window look) in a nested session of its own.
# Usage: scripts/off-screen.sh -- scripts/preview-look.sh OUT_DIR [SCENE...]
# Scenes: empty tiled note log busy dark day night. Default: all. Each scene starts the shell at a fixed moment.
# The shell gets a private D-Bus, state and runtime directory, so messages here never reach the owner's session.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="${1:?usage: preview-look.sh OUT_DIR [SCENE...]}"; shift
export LC_ALL=C.UTF-8 # names with accents reach notify-send intact
scenes=("$@"); [[ ${#scenes[@]} -gt 0 ]] || scenes=(empty tiled note log busy dark day night)
mkdir -p "$out"
daemon="$ROOT/target/release/p3r-daemon"
tmp="$(mktemp -d)"
niri_pid=""
cleanup() { [[ -z "$niri_pid" ]] || { kill "$niri_pid" 2>/dev/null; wait "$niri_pid" 2>/dev/null; } || true; rm -rf "$tmp"; }
trap cleanup EXIT
mkdir -p "$tmp/state" "$tmp/run"; chmod 700 "$tmp/run"

# The session's own config without its start-up programs: only the shell is wanted here.
sed -e '/^spawn-at-startup/d' -e "s|/usr/local/bin/p3r-niri-session|true|g" "$ROOT/session/p3r-niri.kdl" > "$tmp/niri.kdl"
echo "spawn-at-startup \"sh\" \"-c\" \"echo \$WAYLAND_DISPLAY \$NIRI_SOCKET > $tmp/ready\"" >> "$tmp/niri.kdl"
niri -c "$tmp/niri.kdl" > "$tmp/niri.log" 2>&1 & niri_pid=$!
for _ in $(seq 80); do [[ -s "$tmp/ready" ]] && break; sleep 0.1; done
read -r WAYLAND_DISPLAY NIRI_SOCKET < "$tmp/ready"
export WAYLAND_DISPLAY="/run/user/$(id -u)/$WAYLAND_DISPLAY" NIRI_SOCKET
export XDG_RUNTIME_DIR="$tmp/run" XDG_STATE_HOME="$tmp/state" P3R_NO_AUDIO="${P3R_NO_AUDIO:-1}" P3R_DAEMON_BIN="$daemon" \
  P3R_SHELL_DIR="$ROOT/shell/p3r-shell" P3R_SHARE_DIR="$ROOT/session" P3R_SESSION_SELF="$ROOT/scripts/p3r-niri-session.sh"
sleep 1
shell_pid=""
start_shell() { P3R_FAKE_TIME="$1" "$ROOT/scripts/p3r-niri-session.sh" --shell & shell_pid=$!; for _ in $(seq 60); do [[ -S "$tmp/run/p3r-shell.sock" ]] && break; sleep 0.1; done; sleep "${2:-2}"; }
# The wrapper restarts a shell that dies, so it goes first and its child after it.
stop_shell() { local kids; [[ -z "$shell_pid" ]] || { kids="$(pgrep -P "$shell_pid" || true)"; kill "$shell_pid" $kids 2>/dev/null; wait "$shell_pid" 2>/dev/null; } || true; rm -f "$tmp/run/p3r-shell.sock"; shell_pid=""; }
# Not niri's own screenshot: it announces itself with a notification, which would be in the next picture.
shot() { "$daemon" capture "$out/$1.png" >/dev/null; }
kitty_window() { kitty -c "$ROOT/session/p3r-kitty.conf" --class "$1" sh -c "$2; sleep 300" >/dev/null 2>&1 & }
windows() {
  kitty_window editor "printf 'fn ripple(at: Point, age: f32) {\n    let r = ease_out(age) * 96.0;\n    ring(at, r, 1.0 - age);\n}\n'"; sleep 0.7
  kitty_window kitty "printf '~/p3r cargo test\n\nrunning 41 tests\n41 passed\n'"; sleep 0.7
  niri msg action consume-or-expel-window-left >/dev/null; sleep 0.3
  kitty_window yazi "ls /usr"; sleep 0.7; niri msg action focus-column-left; sleep 0.6
}
close_windows() { for id in $(niri msg --json windows | jq '.[].id'); do niri msg action close-window --id "$id"; done; pkill -f "sleep 300" -P $$ 2>/dev/null || true; sleep 0.6; }

for scene in "${scenes[@]}"; do
  case "$scene" in
    empty) start_shell 2026-12-22T21:47; shot empty ;;
    tiled) start_shell 2026-12-22T21:47 1; windows; shot tiled; close_windows ;;
    note)
      start_shell 2026-12-22T21:47 1; windows
      notify-send -a Messenger "Minh" "Tối nay họp nhóm lúc mấy giờ?" &
      for f in 1 2 3; do sleep 0.12; shot "note-$f"; done; sleep 0.8; shot note-open; sleep 5; shot note-count
      notify-send -u critical -a "Battery" "Pin còn 5%" "Cắm sạc ngay"; sleep 1.2; shot note-urgent; close_windows ;;
    log)
      start_shell 2026-12-22T21:47 1; windows
      for m in "Messenger|Minh|Tối nay họp nhóm lúc mấy giờ?" "Discord|#rice|Ripple đẹp quá, gửi config đi" "Lịch|Nộp báo cáo|23:00 hôm nay"; do IFS='|' read -r a t b <<< "$m"; notify-send -a "$a" "$t" "$b"; sleep 0.2; done
      sleep 0.5; "$ROOT/scripts/p3r-niri-session.sh" --notes; sleep 0.8; shot log; close_windows ;;
    busy)
      start_shell 2026-12-22T21:47 5; load=(); for _ in $(seq "$(nproc)"); do timeout 9 nice -n 19 sh -c 'while :; do :; done' & load+=($!); done
      sleep 8.4; shot busy; wait "${load[@]}" 2>/dev/null || true; sleep 3; shot busy-after ;;
    dark) start_shell 2026-12-24T00:10; shot dark ;;
    day) start_shell 2026-12-26T10:20; shot day ;;
    night) start_shell 2027-01-13T23:05; shot night ;;
    *) echo "unknown scene $scene" >&2; exit 64 ;;
  esac
  stop_shell
done
cp "$tmp/state/p3r-desktop/shell.log" "$out/shell.log"
if grep -E "ReferenceError|TypeError|Unable to assign|is not a type|failed to load|Error" "$out/shell.log"; then exit 1; fi
