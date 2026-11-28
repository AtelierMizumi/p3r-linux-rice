#!/usr/bin/env bash
# Builds the asset pack from the owner's game paks. Run by the owner; needs the .NET SDK and cargo.
# usage: install-assets.sh --paks <dir> --pack <dir>      (key via environment: P3R_AES_KEY)
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
usage() { echo "usage: install-assets.sh --paks <dir> --pack <dir>   (requires P3R_AES_KEY in the environment)" >&2; exit 2; }

paks="" pack=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --paks) paks="${2:-}"; shift 2 ;;
    --pack) pack="${2:-}"; shift 2 ;;
    *) usage ;;
  esac
done
[[ -n "$paks" && -n "$pack" ]] || usage
[[ -n "${P3R_AES_KEY:-}" ]] || { echo "error: P3R_AES_KEY is required in the environment" >&2; exit 2; }
[[ ! -e "$pack" ]] || { echo "error: pack dir already exists: $pack" >&2; exit 2; }

read -r -a extract_cmd <<< "${P3R_EXTRACT_BIN:-dotnet run -c Release --project $ROOT/tools/p3r-extract/P3rExtract.csproj --}"
read -r -a pack_cmd <<< "${P3R_PACK_BIN:-cargo run -q --release --manifest-path $ROOT/Cargo.toml -p p3r-pack --}"

state="${XDG_STATE_HOME:-$HOME/.local/state}/p3r-desktop"
mkdir -p "$state"
work="$(mktemp -d "$state/extract.XXXXXX")"
trap 'rm -rf -- "$work"' EXIT   # extracted game assets must not outlive the run
recipe="$ROOT/data/pack-recipe.json"

jq -r '.entries[].source' "$recipe" > "$work/list.txt"
"${extract_cmd[@]}" --paks "$paks" --out "$work/out" --list "$work/list.txt" \
  || { echo "error: extract failed" >&2; exit 1; }
"${pack_cmd[@]}" --extract "$work/out" --recipe "$recipe" --out "$pack" \
  || { echo "error: pack failed" >&2; exit 1; }

echo "pack ready: $pack"
echo "unknown values still open: $(jq 'length' "$ROOT/data/unknown.json") (see data/unknown.json) — unknown values"
