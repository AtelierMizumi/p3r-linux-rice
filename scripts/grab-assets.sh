#!/usr/bin/env bash
# Copy every raw asset the project may need out of the owner's game, once, then convert it. Run by the owner.
# Only the first step needs the key. Run it again at any time: finished files are kept.
# usage: grab-assets.sh [--dry-run] [--store DIR] [--paks DIR] [SET...]      (default: every set in data/asset-sets)
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
sets_dir="$ROOT/data/asset-sets"
store="${XDG_STATE_HOME:-$HOME/.local/state}/agent-artifacts/p3r-desktop-fresh/extract"
paks="${P3R_PAKS_DIR:-/mnt/Baracuda/SteamLibrary/steamapps/common/P3R/P3R/Content/Paks}"
history_file="${P3R_KEY_HISTORY:-$HOME/.local/share/fish/fish_history}"
dry_run=0 sets=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --dry-run) dry_run=1; shift ;;
    --store) store="${2:?--store needs a value}"; shift 2 ;;
    --paks) paks="${2:?--paks needs a value}"; shift 2 ;;
    -*) echo "usage: grab-assets.sh [--dry-run] [--store DIR] [--paks DIR] [SET...]" >&2; exit 2 ;;
    *) sets+=("$1"); shift ;;
  esac
done
if [[ ${#sets[@]} -eq 0 ]]; then
  for f in "$sets_dir"/*.txt; do sets+=("$(basename "$f" .txt)"); done
fi
lists=(--list "$sets_dir/common.txt")
for s in "${sets[@]}"; do
  [[ "$s" != common ]] || continue
  [[ -f "$sets_dir/$s.txt" ]] || { echo "error: no asset set named $s in $sets_dir" >&2; exit 2; }
  lists+=(--list "$sets_dir/$s.txt")
done
[[ -d "$paks" ]] || { echo "error: pak directory not found: $paks (is the disk mounted?)" >&2; exit 1; }

if [[ -z "${P3R_AES_KEY:-}" && -r "$history_file" ]]; then
  # The owner's own shell history may still hold it; it is never printed.
  P3R_AES_KEY="$(sed -nE "s/^- cmd: set -x P3R_AES_KEY [\"']?(0x[0-9A-Fa-f]{64})[\"']?[[:space:]]*$/\1/p" "$history_file" | tail -1)"
  [[ -z "$P3R_AES_KEY" ]] || echo "key: found in fish history"
fi
if [[ -z "${P3R_AES_KEY:-}" ]]; then
  read -rsp "P3R_AES_KEY (hidden): " P3R_AES_KEY; echo
fi
export P3R_AES_KEY

if [[ -n "${P3R_EXTRACT_BIN:-}" ]]; then
  read -r -a tool <<< "$P3R_EXTRACT_BIN"
else
  dotnet build -c Release -v quiet --nologo "$ROOT/tools/p3r-extract/P3rExtract.csproj" -clp:ErrorsOnly
  tool=(dotnet "$ROOT/tools/p3r-extract/bin/Release/net10.0/p3r-extract.dll")
fi

if [[ "$dry_run" -eq 1 ]]; then
  exec "${tool[@]}" grab --dry-run --paks "$paks" --store "$store" "${lists[@]}"
fi
rc=0
"${tool[@]}" grab --paks "$paks" --store "$store" "${lists[@]}" || rc=$?
[[ "$rc" -le 1 ]] || exit "$rc"   # 1: some files failed, the rest can still be converted
unset P3R_AES_KEY
echo "converting (no key needed)"
"${tool[@]}" convert --store "$store" --force || rc=1
exit "$rc"
