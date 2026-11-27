#!/usr/bin/env bash
# Tests for scripts/perf-gate.sh (dry-run, host env check, and quantitative gate evaluation).
set -uo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
GATE="$ROOT/scripts/perf-gate.sh"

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

t_dry_run_lists_all_five_gates() {
  local out
  out=$(bash "$GATE" --dry-run 2>&1) || fail "--dry-run failed: $out"
  for idx in "[1]" "[2]" "[3]" "[4]" "[5]"; do
    grep -qF "$idx" <<<"$out" || fail "--dry-run missing gate $idx"
  done
}

t_check_env_runs_cleanly_on_host() {
  local out
  out=$(bash "$GATE" --check-env 2>&1) || fail "--check-env failed: $out"
  grep -q 'intel_gpu=.*vendor=0x8086' <<<"$out" || fail "--check-env missing Intel 0x8086"
  grep -q 'niri=' <<<"$out" || fail "--check-env missing niri version"
  grep -q 'extract_dir=' <<<"$out" || fail "--check-env missing extract_dir"
}

t_evaluate_json_enforces_every_threshold() {
  local tmp pass_json bad_json
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' RETURN

  pass_json="$tmp/pass.json"
  cat >"$pass_json" <<'EOF'
{
  "cold_start_ms": 28.4,
  "hidden_frame_callbacks_per_sec": 0,
  "rss_mb": 54.2,
  "vram_mb": 41.0,
  "active_frame_p95_ms": 11.8,
  "capture_ms": 4.2,
  "gpu_vendor": "0x8086",
  "nvidia_nodes_opened": 0,
  "surface_recovery_ok": true,
  "recovery_rss_delta_mb": 0.5
}
EOF
  bash "$GATE" --evaluate-json "$pass_json" >/dev/null || fail "valid metrics JSON must pass"

  for override in \
    '"cold_start_ms": 45.0' \
    '"hidden_frame_callbacks_per_sec": 1' \
    '"rss_mb": 85.0' \
    '"vram_mb": 70.0' \
    '"active_frame_p95_ms": 18.5' \
    '"capture_ms": 20.0' \
    '"gpu_vendor": "0x10de"' \
    '"nvidia_nodes_opened": 1' \
    '"surface_recovery_ok": false' \
    '"recovery_rss_delta_mb": 6.0'; do
    bad_json="$tmp/bad.json"
    python3 -I -B - "$pass_json" "$bad_json" "{$override}" <<'PY'
import json, sys
src, dst, patch = sys.argv[1], sys.argv[2], json.loads(sys.argv[3])
data = json.loads(open(src).read())
data.update(patch)
open(dst, "w").write(json.dumps(data))
PY
    if bash "$GATE" --evaluate-json "$bad_json" >/dev/null 2>&1; then
      fail "gate unexpectedly passed with $override"
    fi
  done
}

run_test t_dry_run_lists_all_five_gates
run_test t_check_env_runs_cleanly_on_host
run_test t_evaluate_json_enforces_every_threshold

echo "RESULT passed=$passed failed=$failed skipped=0"
[[ $failed -eq 0 ]]
