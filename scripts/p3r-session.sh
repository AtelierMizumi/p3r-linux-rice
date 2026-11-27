#!/usr/bin/env bash
# Session wrapper for SDDM / display manager entry `Niri — P3R`.
# Preserves XDG_CONFIG_HOME (~/.config) and applies session-scoped visual isolation (P3R_RICE=1).
set -euo pipefail

resolve_share_dir() {
  local cand
  for cand in \
    "${P3R_SHARE_DIR:-}" \
    "/usr/local/share/p3r-linux-rice" \
    "$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"; do
    if [[ -n "$cand" && -f "$cand/themes/p3r-theme.toml" ]]; then
      printf '%s\n' "$cand"
      return 0
    fi
  done
  return 1
}

SHARE_DIR=$(resolve_share_dir) || {
  echo "p3r-session: cannot locate themes/p3r-theme.toml" >&2
  exit 1
}

CACHE_HOME=${XDG_CACHE_HOME:-$HOME/.cache}
DATA_HOME=${XDG_DATA_HOME:-$HOME/.local/share}
BAKED_DIR=${P3R_BAKED_DIR:-$CACHE_HOME/p3r-rice/baked}
GEN_DIR="$CACHE_HOME/p3r-rice/generated"
YAZI_ISO_DIR="$CACHE_HOME/p3r-rice/yazi-config"
NIRI_CONF=${P3R_SESSION_CONFIG:-$SHARE_DIR/rice/niri/p3r-session.kdl}
THEME_FILE=${P3R_THEME_FILE:-$SHARE_DIR/themes/p3r-theme.toml}

export P3R_RICE=1
export P3R_BAKED_DIR="$BAKED_DIR"
export P3R_THEME_FILE="$THEME_FILE"
export MESA_SHADER_CACHE_DIR="${MESA_SHADER_CACHE_DIR:-$BAKED_DIR/mesa-cache}"
export GTK_THEME="P3R-Reload"
mkdir -p "$BAKED_DIR" "$MESA_SHADER_CACHE_DIR" "$GEN_DIR" "$YAZI_ISO_DIR"

# Export GPU Vulkan ICD isolation without waking inactive discrete GPUs.
if [[ -x "$SHARE_DIR/scripts/detect-gpu-env.sh" ]]; then
  while IFS= read -r kv; do
    [[ "$kv" == *=* ]] && export "$kv"
  done < <("$SHARE_DIR/scripts/detect-gpu-env.sh" --print-env)
fi

# Compile single-source Makoto Blue artifacts (<5 ms).
if command -v p3r-theme >/dev/null 2>&1; then
  p3r-theme compile --theme "$THEME_FILE" --character makoto --out-dir "$GEN_DIR" || true
fi

# Link Yazi theme cleanly into isolated YAZI_CONFIG_HOME (user keymap stays shared if desired).
if [[ -f "$GEN_DIR/yazi/theme.toml" ]]; then
  ln -sfn "$GEN_DIR/yazi/theme.toml" "$YAZI_ISO_DIR/theme.toml"
  export YAZI_CONFIG_HOME="$YAZI_ISO_DIR"
fi

# Link GTK P3R-Reload theme into ~/.local/share/themes without modifying KDE/Mizu defaults.
if [[ -d "$GEN_DIR/gtk/P3R-Reload" ]]; then
  mkdir -p "$DATA_HOME/themes"
  ln -sfn "$GEN_DIR/gtk/P3R-Reload" "$DATA_HOME/themes/P3R-Reload"
fi

if [[ ! -f "$BAKED_DIR/PC0051.p3rbin" ]]; then
  echo "p3r-session: missing $BAKED_DIR/PC0051.p3rbin — run extract-p3r-steam.sh or install-asset-pack.sh first" >&2
fi

if [[ "${P3R_SESSION_DRY_RUN:-0}" == "1" ]]; then
  echo "DRY-RUN P3R_RICE=$P3R_RICE NIRI_CONF=$NIRI_CONF GEN_DIR=$GEN_DIR BAKED_DIR=$BAKED_DIR"
  exit 0
fi

# Sync runtime Niri session config to generated colors before exec.
mkdir -p "$CACHE_HOME/p3r-rice/niri"
if [[ -f "$NIRI_CONF" ]]; then
  sed "s|\"~/.cache/p3r-rice/generated/niri/colors.kdl\"|\"$GEN_DIR/niri/colors.kdl\"|g" "$NIRI_CONF" >"$CACHE_HOME/p3r-rice/niri/session.kdl"
  NIRI_CONF="$CACHE_HOME/p3r-rice/niri/session.kdl"
fi

exec niri -c "$NIRI_CONF"
