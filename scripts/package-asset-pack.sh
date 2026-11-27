#!/usr/bin/env bash
# Package the minimal Makoto (PC0051) v1 runtime asset pack outside git for personal backup/file-host sharing.
# Output defaults to ~/.local/state/agent-artifacts/p3r-linux-rice/2026-11/p3r-makoto-assets-v1.tar.zst (+ .sha256).
set -euo pipefail

HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(cd "$HERE/.." && pwd)

BAKED_DIR=${P3R_BAKED_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/p3r-rice/baked}
EXTRACT_DIR=${P3R_EXTRACT_DIR:-$HOME/.local/state/agent-artifacts/p3r-re/2026-11/r2}
OUT_ARCHIVE=${1:-$HOME/.local/state/agent-artifacts/p3r-linux-rice/2026-11/p3r-makoto-assets-v1.tar.zst}
DRY_RUN=0

if [[ "${1:-}" == "--dry-run" ]]; then
  DRY_RUN=1
  OUT_ARCHIVE="$HOME/.local/state/agent-artifacts/p3r-linux-rice/2026-11/p3r-makoto-assets-v1.tar.zst"
elif [[ "${2:-}" == "--dry-run" ]]; then
  DRY_RUN=1
fi

for req in "$BAKED_DIR/PC0051.p3rbin" "$BAKED_DIR/manifest.json" "$EXTRACT_DIR/raw/fonts/Xrd777/Font/FOT-SkipPro-E.otf"; do
  [[ -f "$req" ]] || {
    echo "package-asset-pack.sh: missing required source asset $req" >&2
    exit 1
  }
done

if [[ "$DRY_RUN" -eq 1 ]]; then
  echo "[dry-run] Would package $BAKED_DIR + fonts + portrait + audio cues -> $OUT_ARCHIVE"
  exit 0
fi

STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
ROOT_PACK="$STAGE/p3r-makoto-assets-v1"
mkdir -p "$ROOT_PACK/baked/textures" "$ROOT_PACK/fonts" "$ROOT_PACK/audio" "$ROOT_PACK/portraits"

cp -f "$BAKED_DIR/PC0051.p3rbin" "$BAKED_DIR/manifest.json" "$ROOT_PACK/baked/"
cp -f "$BAKED_DIR"/textures/*.ktx2 "$ROOT_PACK/baked/textures/"
cp -f "$EXTRACT_DIR"/raw/fonts/Xrd777/Font/*.otf "$ROOT_PACK/fonts/"

for cue in 0000_Sys_Cursor.wav 0001_ok_1.wav 0002_cancel.wav 0003_camp_open.wav 0004_camp_close.wav 0005_page.wav 0008_error.wav; do
  if [[ -f "$EXTRACT_DIR/audio/cues/$cue" ]]; then
    cp -f "$EXTRACT_DIR/audio/cues/$cue" "$ROOT_PACK/audio/$cue"
  fi
done

portrait="$EXTRACT_DIR/raw/textures/Xrd777/UI/Camp/Status/Textures/T_UI_Camp_Status_Character_0001.png"
if [[ -f "$portrait" ]]; then
  cp -f "$portrait" "$ROOT_PACK/portraits/T_UI_Camp_Status_Character_0001.png"
fi

cp -f "$REPO_ROOT/scripts/install-asset-pack.sh" "$ROOT_PACK/install-pack.sh"
chmod 0755 "$ROOT_PACK/install-pack.sh"

(
  cd "$ROOT_PACK"
  find baked fonts audio portraits -type f | sort | xargs sha256sum >SHA256SUMS
)

mkdir -p "$(dirname "$OUT_ARCHIVE")"
if [[ "$OUT_ARCHIVE" == *.tar.zst ]]; then
  tar -C "$STAGE" -cf - p3r-makoto-assets-v1 | zstd -T0 -15 -q -o "$OUT_ARCHIVE"
else
  tar -C "$STAGE" -czf "$OUT_ARCHIVE" p3r-makoto-assets-v1
fi

sha256sum "$OUT_ARCHIVE" >"${OUT_ARCHIVE}.sha256"
ls -lh "$OUT_ARCHIVE" "${OUT_ARCHIVE}.sha256"
