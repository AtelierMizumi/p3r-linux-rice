#!/usr/bin/env bash
# test-lock.sh must refuse to run outside the nested session. Everything here is fake: no session can be reached.
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/bin" "$tmp/run"; fails=0
printf '#!/bin/sh\ntouch %q\nexit 1\n' "$tmp/ran" > "$tmp/bin/qs"
printf '#!/bin/sh\necho "$FAKE_OUTPUTS"\n' > "$tmp/bin/niri"
chmod +x "$tmp/bin/"*
echo fake-0 > "$tmp/ready"; echo other-0 > "$tmp/other"
try() { # NAME READY OUTPUTS
  rm -f "$tmp/ran"
  env -u NIRI_SOCKET PATH="$tmp/bin:$PATH" XDG_RUNTIME_DIR="$tmp/run" WAYLAND_DISPLAY=fake-0 P3R_NESTED_READY="$2" FAKE_OUTPUTS="$3" \
    timeout 30 "$ROOT/scripts/test-lock.sh" --inside "$tmp/out" none >/dev/null 2>"$tmp/err"; local rc=$?
  if [[ $rc == 77 && ! -e "$tmp/ran" ]] && grep -q refusing "$tmp/err"; then echo "PASS $1"; else echo "FAIL $1 (rc $rc)"; fails=1; fi
}
try "refuses without the nested mark" "" '{"winit":{}}'
try "refuses another display" "$tmp/other" '{"winit":{}}'
try "refuses real screens" "$tmp/ready" '{"eDP-1":{}}'
try "refuses a real screen beside the nested one" "$tmp/ready" '{"eDP-1":{},"winit":{}}'
# With everything right it goes on, and stops at the unknown check.
env -u NIRI_SOCKET PATH="$tmp/bin:$PATH" XDG_RUNTIME_DIR="$tmp/run" WAYLAND_DISPLAY=fake-0 P3R_NESTED_READY="$tmp/ready" FAKE_OUTPUTS='{"winit":{}}' \
  timeout 30 "$ROOT/scripts/test-lock.sh" --inside "$tmp/out" none >/dev/null 2>&1; [[ $? == 64 ]] && echo "PASS runs in the nested session" || { echo "FAIL runs in the nested session"; fails=1; }
exit $fails
