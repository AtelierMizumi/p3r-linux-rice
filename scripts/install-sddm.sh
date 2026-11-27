#!/usr/bin/env bash
# Idempotent SDDM Wayland session installer for `Niri — P3R`.
# Never invokes sudo internally; supports --dry-run, --check, --uninstall, and --prefix DIR.
set -euo pipefail

HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(cd "$HERE/.." && pwd)

PREFIX="/usr/local"
WAYLAND_SESSIONS_DIR="/usr/share/wayland-sessions"
DRY_RUN=0
CHECK_ONLY=0
UNINSTALL=0

usage() {
  cat >&2 <<'EOF'
usage: install-sddm.sh [--dry-run] [--check] [--uninstall] [--prefix DIR] [--sessions-dir DIR]
Install or remove the `Niri — P3R` SDDM Wayland session without touching existing niri or plasma sessions.
EOF
  exit 64
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --dry-run) DRY_RUN=1; shift ;;
    --check) CHECK_ONLY=1; shift ;;
    --uninstall) UNINSTALL=1; shift ;;
    --prefix) PREFIX="${2:?missing prefix}"; shift 2 ;;
    --sessions-dir) WAYLAND_SESSIONS_DIR="${2:?missing sessions dir}"; shift 2 ;;
    -h|--help) usage ;;
    *) echo "install-sddm.sh: unknown option '$1'" >&2; usage ;;
  esac
done

BIN_DIR="$PREFIX/bin"
SHARE_DIR="$PREFIX/share/p3r-linux-rice"
DESKTOP_DST="$WAYLAND_SESSIONS_DIR/p3r-niri.desktop"
RELEASE_DIR="$REPO_ROOT/target/release"

run_cmd() {
  if [[ "$DRY_RUN" -eq 1 ]]; then
    printf '[dry-run] %s\n' "$*"
  else
    "$@"
  fi
}

check_prereqs() {
  local missing=0
  for bin in p3r-shell p3r-baker p3r-theme; do
    if [[ ! -x "$RELEASE_DIR/$bin" ]]; then
      echo "MISSING release binary: $RELEASE_DIR/$bin (run: cargo build --release --workspace)" >&2
      missing=1
    fi
  done
  if ! command -v niri >/dev/null 2>&1; then
    echo "MISSING niri compositor in PATH" >&2
    missing=1
  else
    niri validate -c "$REPO_ROOT/rice/niri/p3r-session.kdl" >/dev/null
    echo "OK niri validate rice/niri/p3r-session.kdl"
  fi
  if [[ -f "$REPO_ROOT/rice/sddm/p3r-niri.desktop" ]]; then
    echo "OK desktop entry template present"
  else
    echo "MISSING rice/sddm/p3r-niri.desktop" >&2
    missing=1
  fi
  return "$missing"
}

if [[ "$CHECK_ONLY" -eq 1 ]]; then
  check_prereqs
  echo "OK install target: BIN_DIR=$BIN_DIR SHARE_DIR=$SHARE_DIR DESKTOP_DST=$DESKTOP_DST"
  exit 0
fi

if [[ "$UNINSTALL" -eq 1 ]]; then
  run_cmd rm -f "$BIN_DIR/p3r-shell" "$BIN_DIR/p3r-baker" "$BIN_DIR/p3r-theme" "$BIN_DIR/p3r-session"
  run_cmd rm -f "$DESKTOP_DST"
  run_cmd rm -rf "$SHARE_DIR"
  echo "Uninstalled Niri — P3R session cleanly (existing niri.desktop & plasma.desktop untouched)."
  exit 0
fi

check_writable_or_parent() {
  local p="$1"
  while [[ ! -e "$p" && "$p" != "/" ]]; do
    p=$(dirname "$p")
  done
  [[ -w "$p" ]]
}

check_prereqs
if [[ "$DRY_RUN" -eq 0 && "$EUID" -ne 0 ]] && ( ! check_writable_or_parent "$BIN_DIR" || ! check_writable_or_parent "$WAYLAND_SESSIONS_DIR" ); then
  echo "install-sddm.sh: write permission needed for $BIN_DIR and $WAYLAND_SESSIONS_DIR." >&2
  echo "Run manually as: sudo bash $0 $*" >&2
  exit 1
fi

run_cmd install -d "$BIN_DIR" "$SHARE_DIR/themes" "$SHARE_DIR/rice/niri" "$SHARE_DIR/rice/sddm" "$SHARE_DIR/scripts" "$WAYLAND_SESSIONS_DIR"

for bin in p3r-shell p3r-baker p3r-theme; do
  run_cmd install -m 0755 "$RELEASE_DIR/$bin" "$BIN_DIR/$bin"
done

run_cmd install -m 0755 "$REPO_ROOT/scripts/p3r-session.sh" "$BIN_DIR/p3r-session"
run_cmd install -m 0755 "$REPO_ROOT/scripts/detect-gpu-env.sh" "$SHARE_DIR/scripts/detect-gpu-env.sh"
run_cmd install -m 0644 "$REPO_ROOT/themes/p3r-theme.toml" "$SHARE_DIR/themes/p3r-theme.toml"
run_cmd install -m 0644 "$REPO_ROOT/rice/niri/p3r-session.kdl" "$SHARE_DIR/rice/niri/p3r-session.kdl"
run_cmd install -m 0644 "$REPO_ROOT/rice/sddm/p3r-niri.desktop" "$DESKTOP_DST"

if [[ "$DRY_RUN" -eq 0 ]]; then
  sed -i "s|Exec=/usr/local/bin/p3r-session|Exec=$BIN_DIR/p3r-session|g" "$DESKTOP_DST"
fi

echo "Installed Niri — P3R SDDM session -> $DESKTOP_DST"
echo "Select 'Niri — P3R' at your SDDM login screen to launch."
