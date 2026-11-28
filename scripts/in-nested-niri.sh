#!/usr/bin/env bash
# Runs a command with WAYLAND_DISPLAY pointing at a throw-away nested niri window.
# Usage: scripts/in-nested-niri.sh [--client CMD] -- CMD ARGS...
# --client CMD starts CMD inside the nested niri first (gives the desktop snapshot some content).
# Touches nothing under ~/.config and nothing outside this run's temp directory.
set -euo pipefail

client=""
if [[ "${1:-}" == "--client" ]]; then client="$2"; shift 2; fi
[[ "${1:-}" == "--" ]] && shift
[[ $# -gt 0 ]] || { echo "usage: $0 [--client CMD] -- CMD ARGS..." >&2; exit 2; }

here="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"
export P3R_NESTED_READY="$tmp/ready"
niri_pid=""
cleanup() {
  [[ -n "${P3R_NIRI_LOG:-}" ]] && cp "$tmp/niri.log" "$P3R_NIRI_LOG" 2>/dev/null || true
  [[ -n "$niri_pid" ]] && kill "$niri_pid" 2>/dev/null && wait "$niri_pid" 2>/dev/null || true
  rm -rf "$tmp"
}
trap cleanup EXIT

cfg="$tmp/config.kdl"
cp "$here/p3r-nested-niri.kdl" "$cfg"
[[ -n "$client" ]] && printf 'spawn-at-startup "sh" "-c" "%s"\n' "$client" >> "$cfg"

niri -c "$cfg" >"$tmp/niri.log" 2>&1 &
niri_pid=$!
for _ in $(seq 1 100); do
  [[ -s "$P3R_NESTED_READY" ]] && break
  kill -0 "$niri_pid" 2>/dev/null || { echo "nested niri exited:" >&2; tail -20 "$tmp/niri.log" >&2; exit 1; }
  sleep 0.1
done
[[ -s "$P3R_NESTED_READY" ]] || { echo "nested niri never became ready" >&2; tail -20 "$tmp/niri.log" >&2; exit 1; }
sleep 0.5
WAYLAND_DISPLAY="$(cat "$P3R_NESTED_READY")" "$@"
