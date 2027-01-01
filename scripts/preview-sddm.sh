#!/usr/bin/env bash
# Shows sddm/p3r-reload in the real greeter inside a nested niri and takes a picture. A stub plays the SDDM daemon
# (scripts/stub-sddm.py, password "right"): no account, PAM or power action of this machine is involved.
# Usage: scripts/off-screen.sh [WxH] -- scripts/preview-sddm.sh [OUT] [options]
#   --name NAME       picture OUT/NAME.png and log OUT/NAME.log (default sddm-preview-1080p)
#   --sessions N      N made-up sessions instead of the installed ones; --long-name makes the first one's name 60 letters
#   --no-art          without the art of scripts/build-login.py: the plain screen
#   --user NAME       shown name; --time "2026-12-27T06:58" stops the clock
#   --words TEXT      what PAM says before it refuses a password
#   --keys "a b enter"  typed before the picture (target/release/examples/keys)
set -euo pipefail

here="$(cd "$(dirname "$0")/.." && pwd)"
if [[ "${1:-}" != --inside ]]; then
  command -v sddm-greeter-qt6 >/dev/null 2>&1 || { echo "error: sddm-greeter-qt6 not found on PATH" >&2; exit 1; }
  command -v bwrap >/dev/null 2>&1 || { echo "error: bwrap not found on PATH" >&2; exit 1; }
  [[ -x "$here/target/release/p3r-daemon" ]] || { echo "build first: cargo build --release -p p3r-daemon" >&2; exit 1; }
  outdir="$here/out"
  if [[ $# -gt 0 && "$1" != --* ]]; then outdir="$1"; shift; fi
  mkdir -p "$outdir"
  exec "$here/scripts/in-nested-niri.sh" -- "$0" --inside "$(cd "$outdir" && pwd)" "$@"
fi
# It types: only ever in the nested niri, whose one screen is called winit.
refuse() { echo "refusing: $1" >&2; exit 77; }
[[ -n "${WAYLAND_DISPLAY:-}" && -s "${P3R_NESTED_READY:-}" && "$(cat "$P3R_NESTED_READY")" == "$WAYLAND_DISPLAY" ]] || refuse "this is not the nested session"
screens="$(niri msg --json outputs | python3 -c 'import json, sys; print(*sorted(json.load(sys.stdin)))')" || refuse "no niri answers"
[[ "$screens" == winit ]] || refuse "the screens are '$screens'"

outdir="$2"; shift 2
name=sddm-preview-1080p sessions=0 long=0 art=1 user="" time="" words="" keys=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --name) name="$2"; shift 2 ;;
    --sessions) sessions="$2"; shift 2 ;;
    --long-name) long=1; shift ;;
    --no-art) art=0; shift ;;
    --user) user="$2"; shift 2 ;;
    --time) time="$2"; shift 2 ;;
    --words) words="$2"; shift 2 ;;
    --keys) keys="$2"; shift 2 ;;
    *) echo "unknown option $1" >&2; exit 64 ;;
  esac
done
tmp="$(mktemp -d)"; pids=()
trap 'for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done; rm -rf "$tmp"' EXIT

cp -rL "$here/sddm/p3r-reload" "$tmp/theme"
login="${XDG_DATA_HOME:-$HOME/.local/share}/p3r-desktop/login"
if [[ "$art" -eq 1 ]]; then
  [[ -d "$login" ]] || { echo "error: no art in $login (run scripts/build-login.py)" >&2; exit 1; }
  cp -r "$login" "$tmp/theme/art"
fi
[[ -z "$time" ]] || sed -i "s|new Date()|new Date(\"$time\")|g" "$tmp/theme/components/LoadScreen.qml"
[[ -z "$user" ]] || { u="$user" python3 - "$tmp/theme/Main.qml" <<'PY'
import json, os, sys
s = open(sys.argv[1]).read(); a = "root.userDisplayAt(root.currentUserIndex)\n        severalUsers"
assert a in s
open(sys.argv[1], "w").write(s.replace(a, json.dumps(os.environ["u"]) + "\n        severalUsers"))
PY
}
mkdir "$tmp/ws" "$tmp/home" "$tmp/none"
if [[ "$sessions" -gt 0 ]]; then
  for i in $(seq -w "$sessions"); do
    label="Session $i"
    [[ "$long" -eq 0 || "$((10#$i))" -ne 1 ]] || label="A session with a name that is far too long for its slot, sixty"
    printf '[Desktop Entry]\nName=%s\nExec=true\nType=Application\n' "$label" > "$tmp/ws/s$i.desktop"
  done
else
  cp /usr/share/wayland-sessions/*.desktop "$tmp/ws/"
fi
# Sessions installed by hand would join the made-up ones.
local_ws=/usr/local/share/wayland-sessions hide=""
[[ "$sessions" -eq 0 || ! -d "$local_ws" ]] || hide="--bind '$tmp/none' $local_ws"

python3 "$here/scripts/stub-sddm.py" "$tmp/sddm.sock" "$tmp/messages" "$words" & pids+=($!)
for _ in $(seq 50); do [[ -S "$tmp/sddm.sock" ]] && break; sleep .1; done
# The greeter runs as another user: without the owner's home, fonts included, the picture shows what it will find there.
# It writes its errors to the journal unless it has a terminal, so `script` gives it one.
script -qefc "exec bwrap --dev-bind / / --bind '$tmp/ws' /usr/share/wayland-sessions $hide \
  env -u XDG_DATA_HOME -u XDG_CONFIG_HOME HOME='$tmp/home' QT_QPA_PLATFORM=wayland \
  sddm-greeter-qt6 --socket '$tmp/sddm.sock' --theme '$tmp/theme'" "$tmp/log" >/dev/null 2>&1 </dev/null & pids+=($!)
for _ in $(seq 80); do
  niri msg --json windows 2>/dev/null | grep -q 'sddm-greeter' && break
  kill -0 "${pids[1]}" 2>/dev/null || { echo "sddm-greeter-qt6 exited early:" >&2; cat "$tmp/log" >&2; exit 1; }
  sleep .1
done

sleep 2
# shellcheck disable=SC2086
[[ -z "$keys" ]] || "$here/target/release/examples/keys" $keys
sleep .8
"$here/target/release/p3r-daemon" capture "$outdir/$name.png"
{ cat "$tmp/log"; echo "--- messages"; cat "$tmp/messages" 2>/dev/null || true; } > "$outdir/$name.log"
if grep -E "(ReferenceError|TypeError|Unable to assign|is not a type|QQmlApplicationEngine failed|Error loading|Syntax error|Binding loop|is not installed|unavailable|cannot be loaded|Cannot assign|Cannot override|embedded theme|non-existent)" "$tmp/log"; then
  echo "error: QML error in the greeter, see $outdir/$name.log" >&2
  exit 1
fi
echo "wrote $outdir/$name.png (0 QML errors)"
