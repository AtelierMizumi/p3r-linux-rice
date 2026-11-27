#!/usr/bin/env bash
# Verify and install a Makoto (PC0051) Asset Pack archive or extracted pack directory into user XDG caches/data.
set -euo pipefail

ARCHIVE=""
TARGET_HOME=${HOME}
DRY_RUN=0
VERIFY_ONLY=0

usage() {
  cat >&2 <<'EOF'
usage: install-asset-pack.sh <pack.tar.zst|pack.tar.gz|pack-dir> [--home DIR] [--verify] [--dry-run]
Verifies SHA256SUMS and installs baked PC0051 KTX2/p3rbin cache, P3R fonts, portrait, and UI audio cues.
EOF
  exit 64
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --home) TARGET_HOME="${2:?missing home dir}"; shift 2 ;;
    --verify) VERIFY_ONLY=1; shift ;;
    --dry-run) DRY_RUN=1; shift ;;
    -h|--help) usage ;;
    -*) echo "install-asset-pack.sh: unknown option '$1'" >&2; usage ;;
    *)
      if [[ -z "$ARCHIVE" ]]; then
        ARCHIVE="$1"
      else
        echo "install-asset-pack.sh: unexpected argument '$1'" >&2
        usage
      fi
      shift
      ;;
  esac
done

HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
if [[ -z "$ARCHIVE" && -f "$HERE/SHA256SUMS" && -d "$HERE/baked" ]]; then
  ARCHIVE="$HERE"
fi
[[ -n "$ARCHIVE" ]] || usage

TMP_WORK=""
cleanup() {
  [[ -n "$TMP_WORK" ]] && rm -rf "$TMP_WORK"
}
trap cleanup EXIT

PACK_DIR=""
if [[ -d "$ARCHIVE" ]]; then
  PACK_DIR="$ARCHIVE"
elif [[ -f "$ARCHIVE" ]]; then
  if [[ "$DRY_RUN" -eq 1 ]]; then
    echo "[dry-run] Would extract $ARCHIVE -> HOME=$TARGET_HOME"
    exit 0
  fi
  if [[ -f "${ARCHIVE}.sha256" ]]; then
    (cd "$(dirname "$ARCHIVE")" && sha256sum -c "$(basename "${ARCHIVE}.sha256")") >/dev/null
  fi
  TMP_WORK=$(mktemp -d)
  if [[ "$ARCHIVE" == *.tar.zst ]]; then
    zstd -dc "$ARCHIVE" | tar -C "$TMP_WORK" -xf -
  else
    tar -C "$TMP_WORK" -xzf "$ARCHIVE"
  fi
  if [[ -d "$TMP_WORK/p3r-makoto-assets-v1" ]]; then
    PACK_DIR="$TMP_WORK/p3r-makoto-assets-v1"
  else
    PACK_DIR="$TMP_WORK"
  fi
else
  echo "install-asset-pack.sh: archive/dir not found: $ARCHIVE" >&2
  exit 1
fi

if [[ -f "$PACK_DIR/SHA256SUMS" ]]; then
  (cd "$PACK_DIR" && sha256sum -c SHA256SUMS) >/dev/null
fi

if [[ "$VERIFY_ONLY" -eq 1 ]]; then
  echo "OK SHA256SUMS verified cleanly in $PACK_DIR"
  exit 0
fi

BAKED_DST="$TARGET_HOME/.cache/p3r-rice/baked"
DATA_DST="$TARGET_HOME/.local/share/p3r-linux-rice"
FONT_DST="$TARGET_HOME/.local/share/fonts/p3r-rice"

if [[ "$DRY_RUN" -eq 1 ]]; then
  echo "[dry-run] Would install $PACK_DIR -> $BAKED_DST, $DATA_DST, $FONT_DST"
  exit 0
fi

mkdir -p "$BAKED_DST/textures" "$DATA_DST/audio" "$FONT_DST"
cp -f "$PACK_DIR/baked/PC0051.p3rbin" "$PACK_DIR/baked/manifest.json" "$BAKED_DST/"
cp -f "$PACK_DIR"/baked/textures/*.ktx2 "$BAKED_DST/textures/"
cp -f "$PACK_DIR"/fonts/*.otf "$FONT_DST/"
cp -f "$PACK_DIR"/audio/*.wav "$DATA_DST/audio/" 2>/dev/null || true
cp -f "$PACK_DIR"/portraits/*.png "$DATA_DST/" 2>/dev/null || true

if [[ "$TARGET_HOME" == "$HOME" ]] && command -v fc-cache >/dev/null 2>&1; then
  fc-cache -f "$FONT_DST" >/dev/null 2>&1 || true
fi

echo "Installed Makoto v1 asset pack -> $BAKED_DST ($FONT_DST, $DATA_DST)"
