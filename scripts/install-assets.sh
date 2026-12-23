#!/usr/bin/env bash
# Builds the asset pack from the owner's game paks. Run by the owner; needs the .NET SDK and cargo.
# usage: install-assets.sh --paks <dir> --pack <dir> [--audio-cues <dir>]   (key via environment: P3R_AES_KEY)
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
usage() { echo "usage: install-assets.sh --paks <dir> --pack <dir> [--audio-cues <dir>]   (requires P3R_AES_KEY in the environment)" >&2; exit 2; }

paks="" pack="" audio_cues="${P3R_AUDIO_CUES:-}"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --paks) paks="${2:-}"; shift 2 ;;
    --pack) pack="${2:-}"; shift 2 ;;
    --audio-cues) audio_cues="${2:-}"; shift 2 ;;
    *) usage ;;
  esac
done
[[ -n "$paks" && -n "$pack" ]] || usage
[[ -n "${P3R_AES_KEY:-}" ]] || { echo "error: P3R_AES_KEY is required in the environment" >&2; exit 2; }
[[ ! -e "$pack" ]] || { echo "error: pack dir already exists: $pack" >&2; exit 2; }

if [[ -n "${P3R_EXTRACT_BIN:-}" ]]; then
  read -r -a extract_cmd <<< "$P3R_EXTRACT_BIN"
else
  extract_cmd=(dotnet run -c Release --project "$ROOT/tools/p3r-extract/P3rExtract.csproj" --)
fi
if [[ -n "${P3R_PACK_BIN:-}" ]]; then
  read -r -a pack_cmd <<< "$P3R_PACK_BIN"
else
  pack_cmd=(cargo run -q --release --manifest-path "$ROOT/Cargo.toml" -p p3r-pack --)
fi

state="${XDG_STATE_HOME:-$HOME/.local/state}/p3r-desktop"
mkdir -p "$state"
work="$(mktemp -d "$state/extract.XXXXXX")"
trap 'rm -rf -- "$work"' EXIT   # extracted game assets must not outlive the run
recipe="$ROOT/data/pack-recipe.json"

jq -r '.entries[] | select(.source | startswith("P3R/")) | .source' "$recipe" > "$work/list.txt"
"${extract_cmd[@]}" --paks "$paks" --out "$work/out" --list "$work/list.txt" \
  || { echo "error: extract failed" >&2; exit 1; }

pack_recipe="$recipe"
if [[ -n "$audio_cues" ]]; then
  [[ -d "$audio_cues" ]] || { echo "error: audio cues dir does not exist: $audio_cues" >&2; exit 1; }
  mkdir -p "$work/out/audio/cues"
  while IFS= read -r cue_rel; do
    cue_file="$(basename "$cue_rel")"
    src_cue="$audio_cues/$cue_file"
    [[ -f "$src_cue" ]] || { echo "error: missing audio cue $src_cue" >&2; exit 1; }
    cp "$src_cue" "$work/out/$cue_rel"
  done < <(jq -r '.entries[] | select(.id | startswith("audio/cues/")) | .from' "$recipe")
else
  echo "note: --audio-cues not provided; packing without UI audio cues"
  jq '{schema, entries: [.entries[] | select(.id | startswith("audio/cues/") | not)]}' "$recipe" > "$work/recipe.json"
  pack_recipe="$work/recipe.json"
fi

"${pack_cmd[@]}" --extract "$work/out" --recipe "$pack_recipe" --out "$pack" \
  || { echo "error: pack failed" >&2; exit 1; }

echo "pack ready: $pack"
echo "unknown values still open: $(jq 'length' "$ROOT/data/unknown.json") (see data/unknown.json)"

# The shell's notification sound stays beside the pack, so an older pack keeps working without it.
if [[ -n "$audio_cues" && -f "$audio_cues/0506_Sys_Mail_Open.wav" ]]; then
  mkdir -p "$(dirname "$pack")/sounds"
  cp "$audio_cues/0506_Sys_Mail_Open.wav" "$(dirname "$pack")/sounds/notify.wav"
fi
