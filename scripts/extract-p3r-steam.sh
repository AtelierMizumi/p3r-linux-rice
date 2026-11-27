#!/usr/bin/env bash
# Official Bring-Your-Own-Assets pipeline for Steam owners of Persona 3 Reload (AppID 2161700).
# Detects Steam libraries, locates Content/Paks or an extracted asset tree, validates required
# Makoto (PC0051) files, bakes PC0051.p3rbin + KTX2/BC7 textures, and installs fonts & SFX cues.
#
# Never embeds copyrighted keys or game files. Zero fallback simulation assets are ever generated.
set -euo pipefail

HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(cd "$HERE/.." && pwd)

PAKS_DIR=${P3R_STEAM_PAKS_DIR:-}
EXTRACT_DIR=${P3R_EXTRACT_DIR:-$HOME/.local/state/agent-artifacts/p3r-re/2026-11/r2}
OUT_BAKED_DIR=${P3R_BAKED_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/p3r-rice/baked}
DATA_DIR=${XDG_DATA_HOME:-$HOME/.local/share}/p3r-linux-rice
FONT_DIR=${XDG_DATA_HOME:-$HOME/.local/share}/fonts/p3r-rice
AES_KEY=${P3R_AES_KEY:-}
DRY_RUN=0
VERIFY_ONLY=0
DETECT_ONLY=0

usage() {
  cat >&2 <<'EOF'
usage: extract-p3r-steam.sh [--paks-dir DIR] [--extract-dir DIR] [--out-dir DIR] [--aes-key 0x...] [--detect] [--verify-only] [--dry-run]

Prepares Makoto (PC0051) runtime assets from a legitimate Steam copy of Persona 3 Reload (AppID 2161700).
Supports both automatic Steam library detection and already-extracted Unreal export trees (--extract-dir).
EOF
  exit 64
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --paks-dir) PAKS_DIR="${2:?missing paks dir}"; shift 2 ;;
    --extract-dir) EXTRACT_DIR="${2:?missing extract dir}"; shift 2 ;;
    --out-dir) OUT_BAKED_DIR="${2:?missing out dir}"; shift 2 ;;
    --aes-key) AES_KEY="${2:?missing aes key}"; shift 2 ;;
    --detect) DETECT_ONLY=1; shift ;;
    --verify-only) VERIFY_ONLY=1; shift ;;
    --dry-run) DRY_RUN=1; shift ;;
    -h|--help) usage ;;
    *) echo "extract-p3r-steam.sh: unknown option '$1'" >&2; usage ;;
  esac
done

detect_steam_p3r_paks() {
  local vdf_candidates=(
    "$HOME/.local/share/Steam/steamapps/libraryfolders.vdf"
    "$HOME/.steam/steam/steamapps/libraryfolders.vdf"
    "$HOME/.var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/libraryfolders.vdf"
  )
  local libs=() vdf path_line
  for vdf in "${vdf_candidates[@]}"; do
    [[ -f "$vdf" ]] || continue
    while IFS= read -r path_line; do
      libs+=("$path_line")
    done < <(python3 - "$vdf" <<'PY'
import re, sys, pathlib
txt = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8", errors="ignore")
for m in re.finditer(r'"path"\s+"([^"]+)"', txt):
    print(m.group(1))
PY
)
  done

  local lib candidate
  for lib in "${libs[@]}"; do
    candidate="$lib/steamapps/common/P3R/P3R/Content/Paks"
    if [[ -d "$candidate" && -f "$candidate/pakchunk0-WindowsNoEditor.pak" ]]; then
      printf '%s\n' "$candidate"
      return 0
    fi
  done
  return 1
}

if [[ -z "$PAKS_DIR" ]]; then
  PAKS_DIR=$(detect_steam_p3r_paks 2>/dev/null || true)
fi

if [[ "$DETECT_ONLY" -eq 1 ]]; then
  if [[ -n "$PAKS_DIR" ]]; then
    echo "FOUND Steam P3R Paks: $PAKS_DIR"
    exit 0
  fi
  echo "NOT FOUND Steam P3R Paks (pass --paks-dir DIR or --extract-dir DIR)" >&2
  exit 1
fi

required_rel_files=(
  "raw/meshes/Xrd777/Characters/Player/PC0051/Models/SK_PC0051_BaseSkelton.glb"
  "raw/meshes/Xrd777/Characters/Player/PC0051/Models/SK_PC0051_C002.glb"
  "raw/meshes/Xrd777/Characters/Player/PC0051/Models/SK_PC0051_F000.glb"
  "raw/meshes/Xrd777/Characters/Player/PC0051/Models/SK_PC0051_H000.glb"
  "raw/anims/Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0002_BASE_CampTopLoop.glb"
  "raw/anims/Xrd777/Characters/Player/PC0051/AnmUI/A_PC0051_UIA0004_BASE_CampSkillLoop.glb"
  "raw/textures/Xrd777/Characters/Player/PC0051/Models/T_PC0051_C002_00_Col.png"
  "raw/textures/Xrd777/Characters/Player/PC0051/Models/T_PC0051_F000_00_Col.png"
  "raw/textures/Xrd777/Characters/Player/PC0051/Models/T_PC0051_E000_00_Col.png"
  "raw/textures/Xrd777/UI/Camp/Material/CA_UI_CampColorCurve.png"
  "raw/textures/Xrd777/UI/Camp/Root/Texture/T_UI_Camp_Caustics_00.png"
  "raw/textures/Xrd777/UI/Facility/DAY_WAVE/Texture/Wave/T_UI_Field_Day_Wave_Warp_00.png"
  "raw/textures/Xrd777/UI/Facility/DAY_WAVE/Texture/Wave/T_UI_Field_Day_Wave_Warp_01.png"
  "raw/fonts/Xrd777/Font/FOT-SkipPro-E.otf"
  "raw/fonts/Xrd777/Font/Amrys-Medium.otf"
  "audio/cues/0003_camp_open.wav"
  "audio/cues/0004_camp_close.wav"
)

if [[ "$DRY_RUN" -eq 1 ]]; then
  echo "[dry-run] Steam Paks: ${PAKS_DIR:-<not auto-detected>}"
  echo "[dry-run] Extract dir: $EXTRACT_DIR"
  echo "[dry-run] Baked output: $OUT_BAKED_DIR"
  echo "[dry-run] Fonts dir: $FONT_DIR"
  echo "[dry-run] Data dir: $DATA_DIR"
  [[ -n "$AES_KEY" ]] && echo "[dry-run] AES key provided (redacted)"
  exit 0
fi

missing_raw=0
for rel in "${required_rel_files[@]}"; do
  if [[ ! -f "$EXTRACT_DIR/$rel" ]]; then
    missing_raw=$((missing_raw + 1))
  fi
done

if [[ "$missing_raw" -gt 0 ]]; then
  if [[ -n "$PAKS_DIR" ]]; then
    echo "extract-p3r-steam.sh: detected Steam P3R Paks at: $PAKS_DIR" >&2
  fi
  echo "extract-p3r-steam.sh: $missing_raw required extracted assets missing under $EXTRACT_DIR" >&2
  echo "Hint: export P3RContent/Xrd777 meshes (.glb), textures (.png), fonts (.otf), and UI cues (.wav) via FModel / CUE4Parse (UE 4.27, USMAP + your AES key) into \$EXTRACT_DIR/raw/ & \$EXTRACT_DIR/audio/cues/, or install a pre-baked Makoto Asset Pack with scripts/install-asset-pack.sh." >&2
  exit 1
fi

if [[ "$VERIFY_ONLY" -eq 1 ]]; then
  echo "OK verified all ${#required_rel_files[@]} required Makoto PC0051 files in $EXTRACT_DIR"
  exit 0
fi

BAKER_BIN="$REPO_ROOT/target/release/p3r-baker"
if [[ ! -x "$BAKER_BIN" ]]; then
  if command -v p3r-baker >/dev/null 2>&1; then
    BAKER_BIN=$(command -v p3r-baker)
  else
    cargo build --release -p p3r-baker --manifest-path "$REPO_ROOT/Cargo.toml"
  fi
fi

"$BAKER_BIN" bake --character PC0051 --extract-dir "$EXTRACT_DIR" --out-dir "$OUT_BAKED_DIR"

mkdir -p "$FONT_DIR" "$DATA_DIR/audio"
cp -f "$EXTRACT_DIR"/raw/fonts/Xrd777/Font/*.otf "$FONT_DIR/"
if command -v fc-cache >/dev/null 2>&1; then
  fc-cache -f "$FONT_DIR" >/dev/null 2>&1 || true
fi

for cue in 0000_Sys_Cursor.wav 0001_ok_1.wav 0002_cancel.wav 0003_camp_open.wav 0004_camp_close.wav 0005_page.wav 0008_error.wav; do
  if [[ -f "$EXTRACT_DIR/audio/cues/$cue" ]]; then
    cp -f "$EXTRACT_DIR/audio/cues/$cue" "$DATA_DIR/audio/$cue"
  fi
done

portrait_src="$EXTRACT_DIR/raw/textures/Xrd777/UI/Camp/Status/Textures/T_UI_Camp_Status_Character_0001.png"
if [[ -f "$portrait_src" ]]; then
  cp -f "$portrait_src" "$DATA_DIR/T_UI_Camp_Status_Character_0001.png"
fi

echo "Done: baked PC0051 + installed P3R fonts ($FONT_DIR) + audio/portrait ($DATA_DIR)."
