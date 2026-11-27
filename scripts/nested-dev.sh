#!/usr/bin/env bash
# Isolated nested Niri dev harness for p3r-linux-rice.
#
#   nested-dev.sh start [cmd...]   start nested Niri (optionally spawn cmd with P3R_RICE=1 + Intel ICD)
#   nested-dev.sh stop             stop nested Niri cleanly
#   nested-dev.sh status           print running/stopped (exit 0 running, 1 stopped)
#   nested-dev.sh env              print nested NIRI_SOCKET and WAYLAND_DISPLAY
#   nested-dev.sh run <cmd...>     spawn a command inside the nested session
#   nested-dev.sh shot <name>      capture nested screen PNG to <state>/shots/<name>.png
#   nested-dev.sh log [lines]      tail nested Niri log (default 40)
#   nested-dev.sh gpu-check        verify Intel Vulkan ICD and DRM 0x8086 vs NVIDIA 0x10de nodes
#
# State lives in P3R_DEV_STATE (default ~/.cache/p3r-dev). Exit codes: 0 ok, 1 stopped/check-fail, 2 error, 64 usage.
set -uo pipefail

HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(cd "$HERE/.." && pwd)
CACHE_HOME=${XDG_CACHE_HOME:-$HOME/.cache}
STATE=${P3R_DEV_STATE:-$CACHE_HOME/p3r-dev}
CONFIG=${P3R_NESTED_CONFIG:-$REPO_ROOT/rice/niri/nested-dev.kdl}
INTEL_ICD=${P3R_INTEL_ICD:-/usr/share/vulkan/icd.d/intel_icd.json}
DRM_SYSFS=${P3R_DRM_SYSFS:-/sys/class/drm}
BAKED_DIR=${P3R_BAKED_DIR:-$CACHE_HOME/p3r-rice/baked}
EXTRACT_DIR=${P3R_EXTRACT_DIR:-$HOME/.local/state/agent-artifacts/p3r-re/2026-11/r2}
MESA_CACHE_DIR=${MESA_SHADER_CACHE_DIR:-$BAKED_DIR/mesa-cache}

usage() {
  echo "usage: nested-dev.sh start [cmd...] | stop | status | env | run <cmd...> | shot <name> | log [lines] | gpu-check" >&2
  exit 64
}

die() {
  echo "nested-dev.sh: $*" >&2
  exit 2
}

nested_socket() {
  sed -n '1p' "$STATE/env" 2>/dev/null || true
}

nested_display() {
  sed -n '2p' "$STATE/env" 2>/dev/null || true
}

is_running() {
  local pid
  pid=$(cat "$STATE/niri.pid" 2>/dev/null) || return 1
  [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null
}

require_session() {
  local socket
  is_running || die "nested session is not running (start with: nested-dev.sh start)"
  socket=$(nested_socket)
  [[ -n "$socket" ]] || die "nested session has not published its socket yet"
  [[ "$socket" != "${NIRI_SOCKET:-}" ]] || die "refusing to drive outer NIRI_SOCKET: $socket"
  printf '%s\n' "$socket"
}

prepare_sandbox() {
  local sandbox="$STATE/sandbox-home"
  mkdir -p "$sandbox/.config" "$sandbox/.local/state" "$sandbox/.local/share" "$sandbox/.cache" "$STATE/runtime"
  printf '%s\n' "$sandbox"
}

spawn_in_nested() {
  local socket="$1"
  shift
  local sandbox
  sandbox=$(prepare_sandbox)
  mkdir -p "$MESA_CACHE_DIR" 2>/dev/null || true
  NIRI_SOCKET="$socket" niri msg action spawn -- \
    env \
    HOME="$sandbox" \
    XDG_CONFIG_HOME="$sandbox/.config" \
    XDG_STATE_HOME="$sandbox/.local/state" \
    XDG_DATA_HOME="$sandbox/.local/share" \
    XDG_CACHE_HOME="$sandbox/.cache" \
    XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}" \
    MESA_SHADER_CACHE_DIR="$MESA_CACHE_DIR" \
    P3R_RICE=1 \
    VK_DRIVER_FILES="$INTEL_ICD" \
    P3R_BAKED_DIR="$BAKED_DIR" \
    P3R_EXTRACT_DIR="$EXTRACT_DIR" \
    "$@" >/dev/null || die "failed to spawn command in nested session: $*"
}

cmd_start() {
  [[ -f "$CONFIG" ]] || die "missing nested niri config: $CONFIG"
  [[ -n "${WAYLAND_DISPLAY:-}${DISPLAY:-}" ]] || die "no graphical display (WAYLAND_DISPLAY/DISPLAY) available"
  is_running && die "a nested session is already running (stop it first)"
  mkdir -p "$STATE/shots"
  mkdir -p "$MESA_CACHE_DIR" 2>/dev/null || true
  rm -f "$STATE/env" "$STATE/niri.log"
  prepare_sandbox >/dev/null

  P3R_DEV_STATE="$STATE" MESA_SHADER_CACHE_DIR="$MESA_CACHE_DIR" env -u NIRI_SOCKET setsid niri -c "$CONFIG" >"$STATE/niri.log" 2>&1 &
  echo $! >"$STATE/niri.pid"

  local _
  for _ in $(seq 60); do
    [[ -s "$STATE/env" ]] && break
    is_running || die "nested niri exited early: $(tail -n 3 "$STATE/niri.log" 2>/dev/null | tr '\n' ' ')"
    sleep 0.25
  done
  [[ -s "$STATE/env" ]] || die "nested niri did not publish its socket within 15s"

  local socket
  socket=$(require_session)
  for _ in $(seq 20); do
    if NIRI_SOCKET="$socket" niri msg outputs >/dev/null 2>&1; then
      break
    fi
    sleep 0.05
  done
  sleep 0.4
  if [[ $# -gt 0 ]]; then
    spawn_in_nested "$socket" "$@"
  fi
  echo "nested niri up (socket $socket); log: $STATE/niri.log"
}

cmd_stop() {
  local socket pid
  if is_running; then
    socket=$(nested_socket)
    if [[ -n "$socket" && "$socket" != "${NIRI_SOCKET:-}" ]]; then
      NIRI_SOCKET="$socket" niri msg action quit --skip-confirmation >/dev/null 2>&1 || true
      for _ in $(seq 20); do
        is_running || break
        sleep 0.1
      done
    fi
    pid=$(cat "$STATE/niri.pid" 2>/dev/null || true)
    if [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null; then
      kill "$pid" 2>/dev/null || true
    fi
  fi
  rm -f "$STATE/niri.pid" "$STATE/env"
  return 0
}

cmd_status() {
  if is_running; then
    echo "running (socket $(nested_socket))"
    return 0
  fi
  echo "stopped"
  return 1
}

cmd_env() {
  local socket display
  socket=$(require_session) || exit 2
  display=$(nested_display)
  printf 'NIRI_SOCKET=%s\nWAYLAND_DISPLAY=%s\nP3R_RICE=1\nVK_DRIVER_FILES=%s\nP3R_BAKED_DIR=%s\nP3R_EXTRACT_DIR=%s\n' \
    "$socket" "$display" "$INTEL_ICD" "$BAKED_DIR" "$EXTRACT_DIR"
}

cmd_run() {
  [[ $# -ge 1 ]] || usage
  local socket
  socket=$(require_session) || exit 2
  spawn_in_nested "$socket" "$@"
}

cmd_shot() {
  [[ $# -eq 1 ]] || usage
  local name="$1" socket out
  socket=$(require_session) || exit 2
  mkdir -p "$STATE/shots"
  out="$STATE/shots/$name.png"
  rm -f "$out"
  NIRI_SOCKET="$socket" niri msg action screenshot-screen --write-to-disk true --path "$out" >/dev/null ||
    die "screenshot-screen failed"
  local _
  for _ in $(seq 30); do
    [[ -s "$out" ]] && break
    sleep 0.1
  done
  [[ -s "$out" ]] || die "screenshot file was not written: $out"
  echo "$out"
}

cmd_log() {
  local lines="${1:-40}"
  [[ -f "$STATE/niri.log" ]] || die "no log at $STATE/niri.log"
  tail -n "$lines" "$STATE/niri.log"
}

cmd_gpu_check() {
  local intel_node="" nvidia_node="" vendor="" node="" pwr=""
  local ok=0

  if [[ -f "$INTEL_ICD" ]]; then
    echo "OK   intel_icd=$INTEL_ICD"
  else
    echo "FAIL intel_icd missing: $INTEL_ICD" >&2
    ok=1
  fi

  for r in "$DRM_SYSFS"/renderD*; do
    [[ -e "$r/device/vendor" ]] || continue
    vendor=$(tr -d '[:space:]' <"$r/device/vendor")
    node="/dev/dri/${r##*/}"
    case "$vendor" in
      0x8086)
        intel_node="$node"
        echo "OK   intel_gpu=$node vendor=$vendor"
        ;;
      0x10de)
        nvidia_node="$node"
        pwr="unknown"
        [[ -r "$r/device/power/runtime_status" ]] && pwr=$(tr -d '[:space:]' <"$r/device/power/runtime_status")
        echo "INFO nvidia_gpu=$node vendor=$vendor runtime_status=$pwr"
        ;;
      *)
        echo "INFO other_gpu=$node vendor=$vendor"
        ;;
    esac
  done

  if [[ -z "$intel_node" ]]; then
    echo "FAIL no Intel (0x8086) render node found under $DRM_SYSFS" >&2
    ok=1
  fi
  if [[ -n "$nvidia_node" ]]; then
    echo "INFO isolation_policy=VK_DRIVER_FILES blocks $nvidia_node from p3r-shell"
  fi
  return "$ok"
}

case "${1:-}" in
  start) shift; cmd_start "$@" ;;
  stop) shift; [[ $# -eq 0 ]] || usage; cmd_stop ;;
  status) shift; [[ $# -eq 0 ]] || usage; cmd_status ;;
  env) shift; [[ $# -eq 0 ]] || usage; cmd_env ;;
  run) shift; cmd_run "$@" ;;
  shot) shift; cmd_shot "$@" ;;
  log) shift; [[ $# -le 1 ]] || usage; cmd_log "${1:-40}" ;;
  gpu-check) shift; [[ $# -eq 0 ]] || usage; cmd_gpu_check ;;
  *) usage ;;
esac
