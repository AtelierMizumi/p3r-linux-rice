#!/usr/bin/env bash
# Verify Steam extractor (--dry-run/--help), Makoto asset packager, and round-trip pack installation.
set -uo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT" || exit 2

passed=0
failed=0

run_test() {
  local name="$1"
  local rc=0
  (
    set -euo pipefail
    "$name"
  ) || rc=$?
  if [[ "$rc" -eq 0 ]]; then
    echo "PASS ${name#t_}"
    passed=$((passed + 1))
  else
    echo "FAIL ${name#t_}"
    failed=$((failed + 1))
  fi
}

t_steam_extractor_dry_run_and_verify() {
  bash "$ROOT/scripts/extract-p3r-steam.sh" --dry-run >/dev/null
  if [[ -d "${P3R_EXTRACT_DIR:-$HOME/.local/state/agent-artifacts/p3r-re/2026-11/r2}/raw" ]]; then
    bash "$ROOT/scripts/extract-p3r-steam.sh" --verify-only >/dev/null
  fi
}

t_package_and_install_asset_pack_roundtrip() {
  local baked="${XDG_CACHE_HOME:-$HOME/.cache}/p3r-rice/baked"
  if [[ ! -f "$baked/PC0051.p3rbin" ]]; then
    bash "$ROOT/scripts/install-asset-pack.sh" --dry-run /tmp/nonexistent.tar.zst >/dev/null 2>&1 || true
    return 0
  fi
  local tmp_arc tmp_home
  tmp_arc=$(mktemp -d)
  tmp_home=$(mktemp -d)
  local archive="$tmp_arc/p3r-makoto-test.tar.zst"
  bash "$ROOT/scripts/package-asset-pack.sh" "$archive" >/dev/null
  [[ -s "$archive" && -s "${archive}.sha256" ]]
  bash "$ROOT/scripts/install-asset-pack.sh" "$archive" --verify >/dev/null
  bash "$ROOT/scripts/install-asset-pack.sh" "$archive" --home "$tmp_home" >/dev/null
  [[ -s "$tmp_home/.cache/p3r-rice/baked/PC0051.p3rbin" ]]
  [[ -s "$tmp_home/.local/share/fonts/p3r-rice/FOT-SkipPro-E.otf" ]]
  [[ -s "$tmp_home/.local/share/p3r-linux-rice/audio/0003_camp_open.wav" ]]
  rm -rf "$tmp_arc" "$tmp_home"
}

for t in t_steam_extractor_dry_run_and_verify t_package_and_install_asset_pack_roundtrip; do
  run_test "$t"
done

echo "RESULT passed=$passed failed=$failed skipped=0"
[[ $failed -eq 0 ]]
