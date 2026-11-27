#!/usr/bin/env bash
# Launch an interactive nested Niri — P3R preview window inside an existing session (no sudo required).
set -euo pipefail

HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(cd "$HERE/.." && pwd)
CACHE_HOME=${XDG_CACHE_HOME:-$HOME/.cache}
PREVIEW_DIR="$CACHE_HOME/p3r-preview"
BAKED_DIR=${P3R_BAKED_DIR:-$CACHE_HOME/p3r-rice/baked}
GEN_DIR="$CACHE_HOME/p3r-rice/generated"

[[ -x "$REPO_ROOT/target/release/p3r-shell" ]] || {
  echo "try-session.sh: build release binaries first: cargo build --release --workspace" >&2
  exit 1
}
[[ -f "$BAKED_DIR/PC0051.p3rbin" ]] || {
  echo "try-session.sh: missing $BAKED_DIR/PC0051.p3rbin — run scripts/extract-p3r-steam.sh or scripts/install-asset-pack.sh" >&2
  exit 1
}

export PATH="$REPO_ROOT/target/release:$PATH"
export P3R_RICE=1
export P3R_BAKED_DIR="$BAKED_DIR"
export P3R_EXTRACT_DIR="${P3R_EXTRACT_DIR:-$HOME/.local/state/agent-artifacts/p3r-re/2026-11/r2}"
export MESA_SHADER_CACHE_DIR="$BAKED_DIR/mesa-cache"
mkdir -p "$PREVIEW_DIR" "$GEN_DIR" "$MESA_SHADER_CACHE_DIR"

while IFS= read -r kv; do
  [[ "$kv" == *=* ]] && export "$kv"
done < <("$REPO_ROOT/scripts/detect-gpu-env.sh" --print-env)
p3r-theme compile --theme "$REPO_ROOT/themes/p3r-theme.toml" --character makoto --out-dir "$GEN_DIR"

sed \
  -e "s|/usr/local/share/p3r-linux-rice/themes/p3r-theme.toml|$REPO_ROOT/themes/p3r-theme.toml|g" \
  "$REPO_ROOT/rice/niri/p3r-session.kdl" >"$PREVIEW_DIR/session.kdl"

if [[ "${1:-}" == "--dry-run" ]]; then
  niri validate -c "$PREVIEW_DIR/session.kdl" >/dev/null
  echo "DRY-RUN try-session ready: $PREVIEW_DIR/session.kdl"
  exit 0
fi

exec env -u NIRI_SOCKET niri -c "$PREVIEW_DIR/session.kdl"
