#!/usr/bin/env bash
# Performance and GPU-isolation verification gate for p3r-linux-rice (Phase 0 & Phase 1 Spike).
#
#   perf-gate.sh --dry-run
#   perf-gate.sh --check-env
#   perf-gate.sh --evaluate-json <metrics.json>
#   perf-gate.sh --run <shell-bin> [args...]
#
# Exit codes: 0 pass, 1 gate failed, 2 runtime/env error, 64 usage.
set -uo pipefail

HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(cd "$HERE/.." && pwd)
NESTED="$HERE/nested-dev.sh"
INTEL_ICD=${P3R_INTEL_ICD:-/usr/share/vulkan/icd.d/intel_icd.json}
BAKED_DIR=${P3R_BAKED_DIR:-$HOME/.cache/p3r-rice/baked}
EXTRACT_DIR=${P3R_EXTRACT_DIR:-$HOME/.local/state/agent-artifacts/p3r-re/2026-11/r2}
REPORT_DIR=${P3R_REPORT_DIR:-$HOME/.local/state/agent-artifacts/p3r-linux-rice/2026-11}
TIMEOUT_SECS=${P3R_PERF_GATE_TIMEOUT_S:-45}

usage() {
  echo "usage: perf-gate.sh --dry-run | --check-env | --evaluate-json <metrics.json> | --run <shell-bin> [args...]" >&2
  exit 64
}

cmd_dry_run() {
  cat <<'EOF'
P3R Linux Rice — Phase 1 Spike Quantitative Gate Thresholds:
  [1] Cold-start first frame   : cold_start_ms < 40.0
  [2] Hidden overlay budget    : hidden_frame_callbacks_per_sec == 0, rss_mb < 80.0, vram_mb < 64.0
  [3] Active overlay + capture : active_frame_p95_ms < 16.67, capture_ms < 16.0
  [4] Intel iGPU isolation     : gpu_vendor == "0x8086", nvidia_nodes_opened == 0
  [5] Surface recovery         : surface_recovery_ok == true, recovery_rss_delta_mb <= 4.0
EOF
}

cmd_check_env() {
  local failures=0
  echo "== Host Readiness Check =="

  if bash "$NESTED" gpu-check; then
    true
  else
    failures=$((failures + 1))
  fi

  if command -v niri >/dev/null 2>&1; then
    echo "OK   niri=$(niri --version)"
  else
    echo "FAIL niri not found" >&2
    failures=$((failures + 1))
  fi

  if command -v wayland-info >/dev/null 2>&1; then
    local protocols
    protocols=$(wayland-info 2>/dev/null || true)
    for proto in zwlr_layer_shell_v1 zwlr_screencopy_manager_v1 zwp_text_input_manager_v3 zwp_linux_dmabuf_v1; do
      if grep -q "$proto" <<<"$protocols"; then
        echo "OK   wayland_protocol=$proto"
      else
        echo "FAIL wayland_protocol missing: $proto" >&2
        failures=$((failures + 1))
      fi
    done
  else
    echo "INFO wayland-info not installed (skipping live protocol probe)"
  fi

  if [[ -d "$EXTRACT_DIR" ]]; then
    echo "OK   extract_dir=$EXTRACT_DIR"
  else
    echo "FAIL extract_dir missing: $EXTRACT_DIR" >&2
    failures=$((failures + 1))
  fi

  echo "== v1 Package Budget (3 new packages) =="
  for pkg in rustup mako yazi; do
    if command -v "$pkg" >/dev/null 2>&1; then
      echo "OK   pkg=$pkg ($(command -v "$pkg"))"
    else
      echo "PENDING pkg=$pkg (install via: paru -S --needed rustup mako yazi)"
    fi
  done

  [[ $failures -eq 0 ]]
}

evaluate_json() {
  local json_path="$1"
  [[ -f "$json_path" ]] || {
    echo "perf-gate.sh: metrics file not found: $json_path" >&2
    return 2
  }
  python3 -I -B - "$json_path" <<'PY'
import json
import os
import sys

expected_vendor = os.environ.get("P3R_EXPECTED_GPU_VENDOR", "0x8086").lower()
allow_nvidia_only = os.environ.get("P3R_ALLOW_NVIDIA_ONLY", "0") == "1"

path = sys.argv[1]
try:
    with open(path, "r", encoding="utf-8") as fh:
        data = json.load(fh)
except Exception as exc:
    print(f"ERROR: invalid metrics JSON ({path}): {exc}", file=sys.stderr)
    sys.exit(2)

required = [
    "cold_start_ms",
    "hidden_frame_callbacks_per_sec",
    "rss_mb",
    "vram_mb",
    "active_frame_p95_ms",
    "capture_ms",
    "gpu_vendor",
    "nvidia_nodes_opened",
    "surface_recovery_ok",
    "recovery_rss_delta_mb",
]
missing = [k for k in required if k not in data]
if missing:
    print(f"FAIL missing telemetry keys: {', '.join(missing)}", file=sys.stderr)
    sys.exit(1)

checks = [
    ("gate1_cold_start", data["cold_start_ms"] < 40.0, f"cold_start_ms={data['cold_start_ms']} (< 40.0)"),
    (
        "gate2_hidden_callbacks",
        data["hidden_frame_callbacks_per_sec"] == 0,
        f"hidden_frame_callbacks_per_sec={data['hidden_frame_callbacks_per_sec']} (== 0)",
    ),
    ("gate2_rss", data["rss_mb"] < 80.0, f"rss_mb={data['rss_mb']} (< 80.0)"),
    ("gate2_vram", data["vram_mb"] < 64.0, f"vram_mb={data['vram_mb']} (< 64.0)"),
    ("gate3_frame_p95", data["active_frame_p95_ms"] < 16.67, f"active_frame_p95_ms={data['active_frame_p95_ms']} (< 16.67)"),
    ("gate3_capture", data["capture_ms"] < 16.0, f"capture_ms={data['capture_ms']} (< 16.0)"),
    ("gate4_gpu_vendor", str(data["gpu_vendor"]).lower() == expected_vendor, f"gpu_vendor={data['gpu_vendor']} (== {expected_vendor})"),
    ("gate4_no_nvidia", allow_nvidia_only or int(data["nvidia_nodes_opened"]) == 0, f"nvidia_nodes_opened={data['nvidia_nodes_opened']} (== 0)"),
    ("gate5_recovery", data["surface_recovery_ok"] is True, f"surface_recovery_ok={data['surface_recovery_ok']} (== true)"),
    (
        "gate5_rss_delta",
        data["recovery_rss_delta_mb"] <= 4.0,
        f"recovery_rss_delta_mb={data['recovery_rss_delta_mb']} (<= 4.0)",
    ),
]

failed = 0
for name, ok, detail in checks:
    status = "PASS" if ok else "FAIL"
    print(f"{status} {name}: {detail}")
    if not ok:
        failed += 1

sys.exit(0 if failed == 0 else 1)
PY
}

cmd_run() {
  [[ $# -ge 1 ]] || usage
  local shell_bin="$1"
  shift
  [[ -x "$shell_bin" ]] || {
    echo "perf-gate.sh: shell binary is not executable: $shell_bin" >&2
    return 2
  }
  [[ -f "$INTEL_ICD" ]] || {
    echo "perf-gate.sh: Intel Vulkan ICD missing: $INTEL_ICD" >&2
    return 2
  }

  local stamp report_json bin_name
  stamp=$(date +%Y%m%d-%H%M%S)
  P3R_GATE_STATE_DIR=$(mktemp -d "${TMPDIR:-/tmp}/p3r-perf-gate.XXXXXX")
  local state_dir="$P3R_GATE_STATE_DIR"
  mkdir -p "$REPORT_DIR"
  report_json="$REPORT_DIR/perf-$stamp.json"
  bin_name=$(basename "$shell_bin")

  cleanup() {
    if [[ -n "${P3R_GATE_STATE_DIR:-}" ]]; then
      P3R_DEV_STATE="$P3R_GATE_STATE_DIR" bash "$NESTED" stop >/dev/null 2>&1 || true
      rm -rf "$P3R_GATE_STATE_DIR"
      P3R_GATE_STATE_DIR=""
    fi
  }
  trap cleanup EXIT

  P3R_DEV_STATE="$state_dir" bash "$NESTED" start >/dev/null || return 2
  P3R_DEV_STATE="$state_dir" P3R_BAKED_DIR="$BAKED_DIR" P3R_EXTRACT_DIR="$EXTRACT_DIR" bash "$NESTED" run \
    env P3R_TELEMETRY_OUT="$report_json" P3R_BAKED_DIR="$BAKED_DIR" P3R_EXTRACT_DIR="$EXTRACT_DIR" VK_DRIVER_FILES="$INTEL_ICD" "$shell_bin" "$@" || return 2

  local pid="" nv_nodes="" leaked_nv=0 max_ticks=$((TIMEOUT_SECS * 4))
  for _ in $(seq "$max_ticks"); do
    pid=$(pgrep -n -x "$bin_name" || true)
    if [[ -z "$pid" ]]; then
      pid=$(pgrep -n -f "$shell_bin" || true)
    fi
    if [[ "$pid" == "$$" ]]; then
      pid=""
    fi
    if [[ -n "$pid" ]]; then
      while IFS= read -r r; do
        [[ -e "$r/device/vendor" ]] || continue
        if [[ "$(tr -d '[:space:]' <"$r/device/vendor")" == "0x10de" ]]; then
          nv_nodes+=" ${r##*/}"
        fi
      done < <(find /sys/class/drm -maxdepth 1 -name 'renderD*')
      for node in $nv_nodes; do
        if ls -l "/proc/$pid/fd" 2>/dev/null | grep -q "$node"; then
          leaked_nv=$((leaked_nv + 1))
        fi
      done
      if grep -qiE 'libGLX_nvidia|nvidia_icd' "/proc/$pid/maps" 2>/dev/null; then
        leaked_nv=$((leaked_nv + 1))
      fi
    fi
    [[ -s "$report_json" ]] && break
    sleep 0.25
  done

  if [[ ! -s "$report_json" ]]; then
    echo "perf-gate.sh: shell did not emit telemetry JSON at $report_json" >&2
    return 2
  fi
  if [[ $leaked_nv -gt 0 ]]; then
    echo "FAIL proc_probe: detected $leaked_nv NVIDIA fd/map references in PID $pid" >&2
    return 1
  fi

  evaluate_json "$report_json"
}

case "${1:-}" in
  --dry-run) shift; [[ $# -eq 0 ]] || usage; cmd_dry_run ;;
  --check-env) shift; [[ $# -eq 0 ]] || usage; cmd_check_env ;;
  --evaluate-json) shift; [[ $# -eq 1 ]] || usage; evaluate_json "$1" ;;
  --run) shift; cmd_run "$@" ;;
  *) usage ;;
esac
