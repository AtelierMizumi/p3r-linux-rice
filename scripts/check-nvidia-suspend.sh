#!/usr/bin/env bash
# Read-only hardware check: verifies Intel-only Vulkan selection, zero open /dev/nvidia* fds on p3r-daemon,
# and NVIDIA dGPU PCI runtime_status before and after a quiet window.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"
wait_secs="${1:-5}"

daemon_bin="p3r-daemon"
if ! command -v p3r-daemon >/dev/null 2>&1 && [[ -x "$ROOT/target/release/p3r-daemon" ]]; then
  daemon_bin="$ROOT/target/release/p3r-daemon"
fi

echo "=== Vulkan Intel-only GPU policy ==="
"$daemon_bin" gpu || true

echo "=== p3r-daemon open /dev/nvidia* fds ==="
pids="$(pgrep -x p3r-daemon || true)"
if [[ -z "$pids" ]]; then
  echo "p3r-daemon is not currently running (0 fds)"
else
  for p in $pids; do
    nv_fds=$(ls -l "/proc/$p/fd" 2>/dev/null | grep -c '/dev/nvidia' || true)
    echo "pid=$p nvidia_device_fds=$nv_fds"
  done
fi

report_nvidia_pci() {
  local label="$1"
  local found=0
  for dev in /sys/bus/pci/devices/*; do
    [[ -r "$dev/vendor" ]] || continue
    if [[ "$(cat "$dev/vendor")" == "0x10de" ]]; then
      found=1
      local slot
      slot="$(basename "$dev")"
      local status="unknown"
      [[ -r "$dev/power/runtime_status" ]] && status="$(cat "$dev/power/runtime_status")"
      echo "$label pci=$slot runtime_status=$status"
    fi
  done
  [[ "$found" -eq 1 ]] || echo "$label no 0x10de PCI device present"
}

echo "=== NVIDIA PCI runtime_status ==="
report_nvidia_pci "before"
sleep "$wait_secs"
report_nvidia_pci "after_${wait_secs}s"
