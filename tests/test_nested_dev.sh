#!/usr/bin/env bash
# Tests for scripts/nested-dev.sh (CLI guards, GPU check, outer-socket protection, and live nested smoke test).
set -uo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
HARNESS="$ROOT/scripts/nested-dev.sh"

passed=0
failed=0
skipped=0

fail() {
  echo "    assertion failed: $*" >&2
  exit 1
}

run_test() {
  local name="$1"
  if ("$name"); then
    echo "PASS ${name#t_}"
    passed=$((passed + 1))
  else
    echo "FAIL ${name#t_}"
    failed=$((failed + 1))
  fi
}

t_usage_and_stopped_status() {
  local tmp code out
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' RETURN

  P3R_DEV_STATE="$tmp" bash "$HARNESS" >/dev/null 2>&1
  code=$?
  [[ $code -eq 64 ]] || fail "expected exit 64 on empty args, got $code"

  out=$(P3R_DEV_STATE="$tmp" bash "$HARNESS" status 2>&1)
  code=$?
  [[ $code -eq 1 ]] || fail "expected exit 1 on stopped status, got $code"
  [[ "$out" == "stopped" ]] || fail "unexpected status output: $out"
}

t_gpu_check_detects_intel_with_vendor_id() {
  local tmp out code
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' RETURN

  mkdir -p "$tmp/sys/renderD128/device" "$tmp/sys/renderD129/device/power"
  printf '0x8086\n' >"$tmp/sys/renderD128/device/vendor"
  printf '0x10de\n' >"$tmp/sys/renderD129/device/vendor"
  printf 'suspended\n' >"$tmp/sys/renderD129/device/power/runtime_status"
  printf '{}\n' >"$tmp/intel_icd.json"

  out=$(P3R_DRM_SYSFS="$tmp/sys" P3R_INTEL_ICD="$tmp/intel_icd.json" bash "$HARNESS" gpu-check 2>&1)
  code=$?
  [[ $code -eq 0 ]] || fail "gpu-check failed ($code): $out"
  grep -q 'intel_gpu=/dev/dri/renderD128 vendor=0x8086' <<<"$out" || fail "missing Intel output: $out"
  grep -q 'nvidia_gpu=/dev/dri/renderD129 vendor=0x10de runtime_status=suspended' <<<"$out" || fail "missing NVIDIA info: $out"

  # Fail if Intel node is absent
  rm -rf "$tmp/sys/renderD128"
  if P3R_DRM_SYSFS="$tmp/sys" P3R_INTEL_ICD="$tmp/intel_icd.json" bash "$HARNESS" gpu-check >/dev/null 2>&1; then
    fail "gpu-check must fail when Intel 0x8086 node is missing"
  fi
}

t_refuses_outer_niri_socket() {
  local tmp out code
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' RETURN

  sleep 30 &
  local bg_pid=$!
  trap 'kill "$bg_pid" 2>/dev/null || true; rm -rf "$tmp"' RETURN
  echo "$bg_pid" >"$tmp/niri.pid"
  printf '/run/user/1000/outer.sock\nwayland-1\n' >"$tmp/env"

  out=$(NIRI_SOCKET=/run/user/1000/outer.sock P3R_DEV_STATE="$tmp" bash "$HARNESS" shot test 2>&1)
  code=$?
  [[ $code -eq 2 ]] || fail "expected exit 2 refusing outer socket, got $code ($out)"
  grep -q 'refusing to drive outer NIRI_SOCKET' <<<"$out" || fail "unexpected refusal msg: $out"
}

t_live_nested_smoke_start_shot_stop() {
  if [[ -z "${WAYLAND_DISPLAY:-}" ]] || ! command -v niri >/dev/null 2>&1; then
    echo "SKIP live_nested_smoke_start_shot_stop (no WAYLAND_DISPLAY or niri)"
    skipped=$((skipped + 1))
    return 0
  fi

  local tmp out shot_path
  tmp=$(mktemp -d)
  trap 'P3R_DEV_STATE="$tmp" bash "$HARNESS" stop >/dev/null 2>&1 || true; rm -rf "$tmp"' RETURN

  out=$(P3R_DEV_STATE="$tmp" bash "$HARNESS" start 2>&1) || fail "start failed: $out"
  P3R_DEV_STATE="$tmp" bash "$HARNESS" status >/dev/null || fail "status did not report running"
  P3R_DEV_STATE="$tmp" bash "$HARNESS" env | grep -q 'P3R_RICE=1' || fail "env missing P3R_RICE=1"
  P3R_DEV_STATE="$tmp" bash "$HARNESS" env | grep -q 'VK_DRIVER_FILES=' || fail "env missing VK_DRIVER_FILES"
  P3R_DEV_STATE="$tmp" bash "$HARNESS" env | grep -q 'P3R_BAKED_DIR=' || fail "env missing P3R_BAKED_DIR"
  P3R_DEV_STATE="$tmp" bash "$HARNESS" env | grep -q 'P3R_EXTRACT_DIR=' || fail "env missing P3R_EXTRACT_DIR"
  shot_path=$(P3R_DEV_STATE="$tmp" bash "$HARNESS" shot smoke 2>&1) || fail "shot failed: $shot_path"
  [[ -s "$shot_path" ]] || fail "screenshot missing or empty: $shot_path"
  P3R_DEV_STATE="$tmp" bash "$HARNESS" stop || fail "stop failed"
  if P3R_DEV_STATE="$tmp" bash "$HARNESS" status >/dev/null 2>&1; then
    fail "nested session still running after stop"
  fi
}

run_test t_usage_and_stopped_status
run_test t_gpu_check_detects_intel_with_vendor_id
run_test t_refuses_outer_niri_socket
if t_live_nested_smoke_start_shot_stop; then
  if [[ $skipped -eq 0 ]]; then
    echo "PASS live_nested_smoke_start_shot_stop"
    passed=$((passed + 1))
  fi
else
  echo "FAIL live_nested_smoke_start_shot_stop"
  failed=$((failed + 1))
fi

echo "RESULT passed=$passed failed=$failed skipped=$skipped"
[[ $failed -eq 0 ]]
