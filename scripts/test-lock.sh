#!/usr/bin/env bash
# Locks and unlocks a copy of the shell in a nested niri, with PAM stacks that always agree or always refuse. The owner's
# account and password are never involved. Usage: scripts/off-screen.sh -- scripts/test-lock.sh OUT [permit|deny|bare|broken|crash|rest|day|new-day|exits|hangs|busy|key|rehearse]...
# P3R_LOCK_SHELL names another shell folder to test. Pictures go to OUT.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if [[ "${1:-}" != --inside ]]; then
  [[ $# -ge 1 ]] || { sed -n 2,4p "$0" >&2; exit 64; }
  mkdir -p "$1"; out="$(cd "$1" && pwd)"; shift
  exec "$ROOT/scripts/in-nested-niri.sh" -- "$0" --inside "$out" "$@"
fi
shift; out="$1"; shift
[[ $# -gt 0 ]] || set -- permit deny bare broken crash rest day new-day exits hangs busy key rehearse
keys="$ROOT/target/release/examples/keys"; daemon="$ROOT/target/release/p3r-daemon"
title="${P3R_TITLE_DIR:-$HOME/.local/share/p3r-desktop/title}"
day="${P3R_DAY_DIR:-$HOME/.local/share/p3r-desktop/day-change}"
tmp="$(mktemp -d)"; qs_pid=""; fails=0
stop() { [[ -z "$qs_pid" ]] || { kill -9 "$qs_pid" 2>/dev/null; wait "$qs_pid" 2>/dev/null; } || true; qs_pid=""; }
trap 'stop; cp "$tmp/log" "$out/last.log" 2>/dev/null || true; rm -rf "$tmp"' EXIT
real="$XDG_RUNTIME_DIR"; mkdir -m 700 "$tmp/run"
ln -s "$real/$WAYLAND_DISPLAY" "$tmp/run/$WAYLAND_DISPLAY"
export XDG_RUNTIME_DIR="$tmp/run"

cp -r "${P3R_LOCK_SHELL:-$ROOT/shell/p3r-shell}" "$tmp/shell"
mkdir "$tmp/pam"
sed -i -e "s|config: \"system-auth\"|configDirectory: \"$tmp/pam\"; config: \"p3r-test\"|" \
  -e 's|^\( *\)readonly property bool secure: sessionLock.secure|&\n\1onSecureChanged: console.warn("TEST secure", secure)|' "$tmp/shell/LockScreen.qml"
! grep -q 'system-auth' "$tmp/shell/LockScreen.qml" && grep -q "$tmp/pam" "$tmp/shell/LockScreen.qml" || { echo "refusing: the copy still asks the real PAM stack" >&2; exit 1; }
# Nothing outside the nested session may lock or be held up by the copy.
sed -i -e 's|\["dbus-monitor".*|["sleep", "infinity"|' -e "/type='signal',interface='org.freedesktop.login1.Manager'/s|.*|]|" -e 's|\["systemd-inhibit".*"cat"\]|["cat"]|' "$tmp/shell/shell.qml"
! grep -qE 'command: \["(dbus-monitor|systemd-inhibit)' "$tmp/shell/shell.qml" || { echo "refusing: the copy still talks to logind" >&2; exit 1; }

pam() { printf 'auth required pam_%s.so\naccount required pam_permit.so\n' "$1" > "$tmp/pam/p3r-test"; }
start() { # DIR TIME
  : > "$tmp/log"; rm -f "$tmp/run/p3r-shell.sock"
  env QT_QPA_PLATFORM=wayland P3R_NO_AUDIO=1 XDG_STATE_HOME="$tmp/state" P3R_DAY_DIR="$day" P3R_TITLE_DIR="$1" P3R_FAKE_TIME="$2" QSG_INFO=0 \
    qs -p "$tmp/shell" --log-rules 'qt.scenegraph.time.renderloop.debug=true' >"$tmp/log" 2>&1 & qs_pid=$!
  for _ in $(seq 80); do [[ -S "$tmp/run/p3r-shell.sock" ]] && break; sleep .1; done
  sleep .8
}
# The last day shown was yesterday, seen from the times below.
yesterday() { mkdir -p "$tmp/state/p3r-desktop"; echo "$1" > "$tmp/state/p3r-desktop/day-shown"; }
shown() { cat "$tmp/state/p3r-desktop/day-shown" 2>/dev/null; }
scene() { pgrep -f "$tmp/shell/DayChangeScene.qml" >/dev/null; }
gone() { for _ in $(seq "$1"); do scene || return 0; sleep .1; done; return 1; }
say() { python3 -c 'import socket,sys; s=socket.socket(socket.AF_UNIX); s.connect(sys.argv[1]); s.sendall(sys.argv[2].encode()+b"\n")' "$tmp/run/p3r-shell.sock" "$1"; }
lock() { say lock; }
said() { grep -c "TEST secure $1" "$tmp/log" || true; }
await() { for _ in $(seq "$2"); do [[ "$(said "$1")" -gt 0 ]] && return 0; sleep .05; done; return 1; }
ok() { if "${@:2}"; then echo "PASS $1"; else echo "FAIL $1"; fails=$((fails + 1)); fi; }
not() { ! "$@"; }
marked() { [[ -n "$(ls "$tmp/run/" | grep '^p3r-locked-')" ]]; }
shot() { "$daemon" capture "$out/$1.png" >/dev/null 2>&1 || echo "note: no picture $1"; }
frames() { grep 'polishAndSync: start' "$tmp/log" | grep -oE 'window 0x[0-9a-f]+' | sort | uniq -c | sort -rn | awk 'NR == 1 { print $1 }'; }
clean() { ! grep -v 'scene ended with code\|not ready in time' "$tmp/log" | grep -E 'ReferenceError|TypeError|Unable to assign|is not a type|Error loading|Binding loop'; }
night=2026-12-26T23:47
for t in "$@"; do
  rm -f "$tmp/run/"p3r-locked-*
  case "$t" in
  permit) pam permit; start "$title" $night; lock; ok "covers the screen within a second" await true 20
    sleep 1; shot night-title
    "$keys" a b c; sleep .9; shot night-entry; "$keys" enter
    ok "the right password unlocks" await false 60; sleep .3; ok "the mark is gone" not marked ;;
  day) pam permit; start "$title" 2026-12-27T07:12; lock; await true 20 || true; sleep 1; shot day-title; "$keys" a b c d e; sleep .9; shot day-entry
    "$keys" enter; ok "unlocks by day" await false 60 ;;
  deny) pam deny; start "$title" $night; lock; await true 20 || true; KEYS_NO_WAIT=1 "$keys" a b enter; sleep 4; shot night-wrong
    ok "a wrong password stays locked" not await false 10; ok "the mark stays" marked
    pam permit; "$keys" x y enter; ok "a second try unlocks" await false 60 ;;
  bare) pam permit; start "" $night; lock; ok "covers without pictures" await true 20; sleep .5; shot bare-title; "$keys" a; sleep .8; shot bare-entry
    "$keys" enter; ok "unlocks without pictures" await false 60 ;;
  broken) pam permit; cp -r "$title" "$tmp/broken"; for f in "$tmp"/broken/night-*.png; do truncate -s 3000 "$f"; done
    start "$tmp/broken" $night; lock; ok "covers with broken pictures" await true 20; sleep .5; shot broken-title; "$keys" a enter; ok "unlocks with broken pictures" await false 60 ;;
  crash) pam permit; start "$title" $night; lock; await true 20 || true; sleep .5; stop; sleep .5
    start "$title" $night; ok "a new shell locks again" await true 40; sleep .5; "$keys" a b enter; ok "and can be unlocked" await false 60 ;;
  rest) pam permit; start "$title" $night; lock; await true 20 || true; "$keys" a; sleep 12
    # The lock is the window that drew most; the bar and the wallpaper behind it are paced by niri, once a second.
    a=$(frames); sleep 7; b=$(frames)
    echo "lock frames: $a after 12 s, $((b - a)) in the next 7 s"; ok "the scene moved" test "$a" -gt 60; ok "at rest nothing is drawn" test $((b - a)) -le 1 ;;
  new-day) pam permit; yesterday 2026-12-26; start "$title" 2026-12-27T07:12; lock; await true 20 || true; "$keys" a b; sleep 1.5
    ok "the scene waits behind the lock" scene; "$keys" enter; ok "unlocks" await false 20; sleep .3; shot new-day-0; sleep .7; shot new-day-1; sleep 1; shot new-day-2
    ok "the scene plays" scene; ok "and ends" gone 45; ok "the day is stored" test "$(shown)" = 2026-12-27
    lock; sleep .6; "$keys" a; sleep 1; ok "no second time" not scene; "$keys" enter; sleep .5; ok "unlocks again" test "$(said false)" = 2 ;;
  exits|hangs) pam permit; yesterday 2026-12-26; cp "$tmp/shell/DayChangeScene.qml" "$tmp/scene.qml"
    if [[ $t == exits ]]; then body='Timer { running: true; interval: 1; onTriggered: Qt.exit(1) }'; else body='Component.onCompleted: { while (true) {} }'; fi
    printf 'import Quickshell\nimport QtQuick\nShellRoot { %s }\n' "$body" > "$tmp/shell/DayChangeScene.qml"
    start "$title" 2026-12-27T07:12; lock; await true 20 || true; "$keys" a b; sleep 1; "$keys" enter; ok "a scene that $t never keeps the lock" await false 20
    ok "nothing is left of it" gone 10; cp "$tmp/scene.qml" "$tmp/shell/DayChangeScene.qml" ;;
  busy) pam permit; yesterday 2026-12-26; start "$title" 2026-12-27T07:12; kitty --config NONE sh -c 'sleep 30' >/dev/null 2>&1 & k=$!; sleep 2.5
    lock; await true 20 || true; "$keys" a; sleep 1; ok "no scene over work" not scene; "$keys" enter; ok "unlocks over work" await false 20; sleep .3
    ok "the day is stored all the same" test "$(shown)" = 2026-12-27; kill $k; wait $k 2>/dev/null || true ;;
  key) pam permit; yesterday 2026-12-26; start "$title" 2026-12-27T07:12; lock; await true 20 || true; "$keys" a; sleep 1.5; "$keys" enter; await false 20 || true
    sleep .8; ok "the scene runs" scene; "$keys" b; ok "a key ends it" gone 6 ;;
  rehearse) yesterday 2026-12-20; start "$title" 2026-12-27T07:12; say day-change; sleep 2; ok "plays on demand" scene; shot rehearse; ok "ends by itself" gone 50; ok "stores nothing" test "$(shown)" = 2026-12-20 ;;
  *) echo "unknown check: $t" >&2; exit 64 ;;
  esac
  cp "$tmp/log" "$out/$t.log"; ok "$t: no QML errors" clean
  if [[ "$t" == permit ]]; then ok "no NVIDIA device open" not sh -c "ls -l /proc/$qs_pid/fd | grep -qi nvidia"; fi
  # A shell killed while locked would leave the nested niri locked: the next check locks anyway.
  stop; pkill -9 -f "$tmp/shell/DayChangeScene.qml" || true; sleep .3
done
[[ $fails == 0 ]] || exit 1
