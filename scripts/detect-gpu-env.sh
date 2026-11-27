#!/usr/bin/env bash
# Auto-detect GPU topology, non-waking Vulkan ICD, and hardware quality hint.
#
#   detect-gpu-env.sh [--print-env | --summary]
#
# Supports:
#   - Hybrid Intel + NVIDIA / AMD + NVIDIA / AMD + AMD (isolates to iGPU)
#   - Intel iGPU-only (Gen8-11 intel_hasvk_icd.json vs Gen12+ intel_icd.json)
#   - AMD APU iGPU-only (radeon_icd)
#   - Desktop NVIDIA-only or AMD dGPU-only
set -uo pipefail

DRM_SYSFS=${P3R_DRM_SYSFS:-/sys/class/drm}
ICD_DIR=${P3R_ICD_DIR:-/usr/share/vulkan/icd.d}
MODE="${1:---summary}"

if [[ "$MODE" != "--print-env" && "$MODE" != "--summary" ]]; then
  echo "usage: detect-gpu-env.sh [--print-env | --summary]" >&2
  exit 64
fi

read_mem_mb() {
  if [[ -n "${P3R_MEM_MB:-}" ]]; then
    printf '%s\n' "$P3R_MEM_MB"
    return
  fi
  if [[ -r /proc/meminfo ]]; then
    awk '/^MemTotal:/ { printf "%d\n", $2 / 1024; exit }' /proc/meminfo
  else
    printf '16384\n'
  fi
}

read_threads() {
  if [[ -n "${P3R_CPU_THREADS:-}" ]]; then
    printf '%s\n' "$P3R_CPU_THREADS"
  elif command -v nproc >/dev/null 2>&1; then
    nproc
  else
    printf '8\n'
  fi
}

pick_icd() {
  local name
  for name in "$@"; do
    if [[ -f "$ICD_DIR/$name" ]]; then
      printf '%s\n' "$ICD_DIR/$name"
      return 0
    fi
  done
  return 1
}

is_intel_hasvk_device() {
  local dev="${1,,}"
  case "$dev" in
    0x16*|0x19*|0x3e*|0x59*|0x5a*|0x8a*|0x9b*)
      return 0
      ;;
    *)
      return 1
      ;;
  esac
}

intel_nodes=0
amd_nodes=0
nvidia_nodes=0
intel_dev=""
amd_boot_vga=0

for r in "$DRM_SYSFS"/renderD*; do
  [[ -e "$r/device/vendor" ]] || continue
  vendor=$(tr -d '[:space:]' <"$r/device/vendor" | tr '[:upper:]' '[:lower:]')
  dev_id=""
  [[ -r "$r/device/device" ]] && dev_id=$(tr -d '[:space:]' <"$r/device/device" | tr '[:upper:]' '[:lower:]')
  boot_vga="0"
  [[ -r "$r/device/boot_vga" ]] && boot_vga=$(tr -d '[:space:]' <"$r/device/boot_vga")
  case "$vendor" in
    0x8086)
      intel_nodes=$((intel_nodes + 1))
      [[ -z "$intel_dev" ]] && intel_dev="$dev_id"
      ;;
    0x1002)
      amd_nodes=$((amd_nodes + 1))
      [[ "$boot_vga" == "1" ]] && amd_boot_vga=1
      ;;
    0x10de)
      nvidia_nodes=$((nvidia_nodes + 1))
      ;;
  esac
done

topology="unknown"
primary_vendor="unknown"
vk_icd=""
has_nvidia=0
[[ $nvidia_nodes -gt 0 ]] && has_nvidia=1

if [[ $intel_nodes -gt 0 && $nvidia_nodes -gt 0 ]]; then
  topology="hybrid-intel-nvidia"
  primary_vendor="0x8086"
elif [[ $amd_nodes -gt 0 && $nvidia_nodes -gt 0 ]]; then
  topology="hybrid-amd-nvidia"
  primary_vendor="0x1002"
elif [[ $amd_nodes -ge 2 ]]; then
  topology="hybrid-amd-dual"
  primary_vendor="0x1002"
elif [[ $intel_nodes -gt 0 ]]; then
  topology="intel-igpu-only"
  primary_vendor="0x8086"
elif [[ $amd_nodes -gt 0 ]]; then
  if [[ $amd_boot_vga -eq 1 ]]; then
    topology="amd-dgpu-only"
  else
    topology="amd-igpu-only"
  fi
  primary_vendor="0x1002"
elif [[ $nvidia_nodes -gt 0 ]]; then
  topology="nvidia-dgpu-only"
  primary_vendor="0x10de"
fi

case "$primary_vendor" in
  0x8086)
    if [[ -n "$intel_dev" ]] && is_intel_hasvk_device "$intel_dev"; then
      vk_icd=$(pick_icd "intel_hasvk_icd.json" "intel_icd.json" || true)
    else
      vk_icd=$(pick_icd "intel_icd.json" "intel_hasvk_icd.json" || true)
    fi
    ;;
  0x1002)
    vk_icd=$(pick_icd "radeon_icd.x86_64.json" "radeon_icd.json" || true)
    ;;
  0x10de)
    vk_icd=$(pick_icd "nvidia_icd.json" || true)
    ;;
esac

mem_mb=$(read_mem_mb)
threads=$(read_threads)
quality_hint="full"
if [[ "$primary_vendor" == "0x8086" ]] && is_intel_hasvk_device "$intel_dev"; then
  quality_hint="lite"
elif [[ "${mem_mb:-16384}" -le 8192 || "${threads:-8}" -le 4 ]]; then
  quality_hint="lite"
fi

if [[ "$MODE" == "--print-env" ]]; then
  printf 'P3R_GPU_TOPOLOGY=%s\n' "$topology"
  printf 'P3R_PRIMARY_VENDOR=%s\n' "$primary_vendor"
  printf 'P3R_VK_ICD=%s\n' "$vk_icd"
  printf 'P3R_HAS_NVIDIA=%s\n' "$has_nvidia"
  printf 'P3R_QUALITY_HINT=%s\n' "$quality_hint"
else
  printf 'topology=%s primary_vendor=%s vk_icd=%s has_nvidia=%s quality_hint=%s\n' \
    "$topology" "$primary_vendor" "${vk_icd:-none}" "$has_nvidia" "$quality_hint"
fi
