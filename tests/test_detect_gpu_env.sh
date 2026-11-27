#!/usr/bin/env bash
# Tests for scripts/detect-gpu-env.sh covering 6 GPU topologies and ThinkPad X280 lite hint.
set -uo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
DETECT="$ROOT/scripts/detect-gpu-env.sh"

passed=0
failed=0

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

make_icds() {
  local dir="$1"
  shift
  mkdir -p "$dir"
  local f
  for f in "$@"; do
    printf '{}\n' >"$dir/$f"
  done
}

run_case() {
  local sysfs="$1" icds="$2" mem_mb="$3" threads="$4"
  P3R_DRM_SYSFS="$sysfs" \
    P3R_ICD_DIR="$icds" \
    P3R_MEM_MB="$mem_mb" \
    P3R_CPU_THREADS="$threads" \
    bash "$DETECT" --print-env
}

t_hybrid_intel_iris_xe_and_nvidia() {
  local tmp out
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' RETURN
  mkdir -p "$tmp/sys/renderD128/device" "$tmp/sys/renderD129/device"
  printf '0x8086\n' >"$tmp/sys/renderD128/device/vendor"
  printf '0x46a6\n' >"$tmp/sys/renderD128/device/device"
  printf '0x10de\n' >"$tmp/sys/renderD129/device/vendor"
  printf '0x25a2\n' >"$tmp/sys/renderD129/device/device"
  make_icds "$tmp/icd" intel_icd.json intel_hasvk_icd.json nvidia_icd.json

  out=$(run_case "$tmp/sys" "$tmp/icd" 16384 16) || fail "detect failed"
  grep -q '^P3R_GPU_TOPOLOGY=hybrid-intel-nvidia$' <<<"$out" || fail "$out"
  grep -q '^P3R_PRIMARY_VENDOR=0x8086$' <<<"$out" || fail "$out"
  grep -q '^P3R_VK_ICD=.*/intel_icd\.json$' <<<"$out" || fail "$out"
  grep -q '^P3R_HAS_NVIDIA=1$' <<<"$out" || fail "$out"
  grep -q '^P3R_QUALITY_HINT=full$' <<<"$out" || fail "$out"
}

t_thinkpad_x280_uhd620_hasvk_and_lite_hint() {
  local tmp out
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' RETURN
  mkdir -p "$tmp/sys/renderD128/device"
  printf '0x8086\n' >"$tmp/sys/renderD128/device/vendor"
  printf '0x5917\n' >"$tmp/sys/renderD128/device/device"
  make_icds "$tmp/icd" intel_icd.json intel_hasvk_icd.json

  out=$(run_case "$tmp/sys" "$tmp/icd" 8192 8) || fail "detect failed"
  grep -q '^P3R_GPU_TOPOLOGY=intel-igpu-only$' <<<"$out" || fail "$out"
  grep -q '^P3R_PRIMARY_VENDOR=0x8086$' <<<"$out" || fail "$out"
  grep -q '^P3R_VK_ICD=.*/intel_hasvk_icd\.json$' <<<"$out" || fail "$out"
  grep -q '^P3R_HAS_NVIDIA=0$' <<<"$out" || fail "$out"
  grep -q '^P3R_QUALITY_HINT=lite$' <<<"$out" || fail "$out"
}

t_hybrid_amd_apu_and_nvidia() {
  local tmp out
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' RETURN
  mkdir -p "$tmp/sys/renderD128/device" "$tmp/sys/renderD129/device"
  printf '0x1002\n' >"$tmp/sys/renderD128/device/vendor"
  printf '0x15bf\n' >"$tmp/sys/renderD128/device/device"
  printf '0x10de\n' >"$tmp/sys/renderD129/device/vendor"
  printf '0x28e0\n' >"$tmp/sys/renderD129/device/device"
  make_icds "$tmp/icd" radeon_icd.x86_64.json nvidia_icd.json

  out=$(run_case "$tmp/sys" "$tmp/icd" 16384 16) || fail "detect failed"
  grep -q '^P3R_GPU_TOPOLOGY=hybrid-amd-nvidia$' <<<"$out" || fail "$out"
  grep -q '^P3R_PRIMARY_VENDOR=0x1002$' <<<"$out" || fail "$out"
  grep -q '^P3R_VK_ICD=.*/radeon_icd\.x86_64\.json$' <<<"$out" || fail "$out"
  grep -q '^P3R_HAS_NVIDIA=1$' <<<"$out" || fail "$out"
}

t_amd_igpu_only_and_dual_amd() {
  local tmp out
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' RETURN
  mkdir -p "$tmp/sys/renderD128/device"
  printf '0x1002\n' >"$tmp/sys/renderD128/device/vendor"
  printf '0x1638\n' >"$tmp/sys/renderD128/device/device"
  make_icds "$tmp/icd" radeon_icd.x86_64.json

  out=$(run_case "$tmp/sys" "$tmp/icd" 16384 12) || fail "detect failed"
  grep -q '^P3R_GPU_TOPOLOGY=amd-igpu-only$' <<<"$out" || fail "$out"
  grep -q '^P3R_VK_ICD=.*/radeon_icd\.x86_64\.json$' <<<"$out" || fail "$out"

  mkdir -p "$tmp/sys/renderD129/device"
  printf '0x1002\n' >"$tmp/sys/renderD129/device/vendor"
  printf '0x744c\n' >"$tmp/sys/renderD129/device/device"
  out=$(run_case "$tmp/sys" "$tmp/icd" 32768 16) || fail "detect dual failed"
  grep -q '^P3R_GPU_TOPOLOGY=hybrid-amd-dual$' <<<"$out" || fail "$out"
}

t_desktop_single_nvidia_or_amd_dgpu() {
  local tmp out
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' RETURN
  mkdir -p "$tmp/nv/renderD128/device" "$tmp/amd/renderD128/device"
  printf '0x10de\n' >"$tmp/nv/renderD128/device/vendor"
  printf '0x2684\n' >"$tmp/nv/renderD128/device/device"
  make_icds "$tmp/icd" nvidia_icd.json radeon_icd.x86_64.json

  out=$(run_case "$tmp/nv" "$tmp/icd" 32768 16) || fail "nvidia only failed"
  grep -q '^P3R_GPU_TOPOLOGY=nvidia-dgpu-only$' <<<"$out" || fail "$out"
  grep -q '^P3R_VK_ICD=.*/nvidia_icd\.json$' <<<"$out" || fail "$out"

  printf '0x1002\n' >"$tmp/amd/renderD128/device/vendor"
  printf '0x744c\n' >"$tmp/amd/renderD128/device/device"
  printf '1\n' >"$tmp/amd/renderD128/device/boot_vga"
  out=$(run_case "$tmp/amd" "$tmp/icd" 32768 16) || fail "amd dgpu only failed"
  grep -q '^P3R_GPU_TOPOLOGY=amd-dgpu-only$' <<<"$out" || fail "$out"
  grep -q '^P3R_VK_ICD=.*/radeon_icd\.x86_64\.json$' <<<"$out" || fail "$out"
}

run_test t_hybrid_intel_iris_xe_and_nvidia
run_test t_thinkpad_x280_uhd620_hasvk_and_lite_hint
run_test t_hybrid_amd_apu_and_nvidia
run_test t_amd_igpu_only_and_dual_amd
run_test t_desktop_single_nvidia_or_amd_dgpu

echo "RESULT passed=$passed failed=$failed skipped=0"
[[ $failed -eq 0 ]]
