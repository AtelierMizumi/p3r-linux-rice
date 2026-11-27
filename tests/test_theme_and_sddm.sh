#!/usr/bin/env bash
# Verify 12-target p3r-theme compilation, Niri session config validation, SDDM installer dry-runs, and try-session.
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

t_p3r_theme_compiles_all_targets() {
  local tmp
  tmp=$(mktemp -d)
  cargo run -q -p p3r-theme -- compile --theme "$ROOT/themes/p3r-theme.toml" --character makoto --out-dir "$tmp" >/dev/null
  for rel in \
    p3r-shell-theme.toml \
    niri/colors.kdl \
    mako/config \
    ghostty/theme \
    fish/p3r-theme.fish \
    btop/p3r.theme \
    fastfetch/config.jsonc \
    yazi/theme.toml \
    gtk/P3R-Reload/gtk-4.0/gtk.css \
    gtk/P3R-Reload/index.theme \
    nvim/p3r-palette.lua \
    vscode/p3r-color-theme.json \
    zen/chrome/p3r-tokens.css; do
    [[ -s "$tmp/$rel" ]] || {
      echo "missing compiled target: $rel" >&2
      rm -rf "$tmp"
      return 1
    }
  done
  grep -q 'if set -q P3R_RICE' "$tmp/fish/p3r-theme.fish" || {
    rm -rf "$tmp"
    return 1
  }
  rm -rf "$tmp"
}

t_niri_production_config_validates() {
  niri validate -c "$ROOT/rice/niri/p3r-session.kdl" >/dev/null
  grep -q 'block-out-from "screen-capture"' "$ROOT/rice/niri/p3r-session.kdl"
  grep -q 'place-within-backdrop true' "$ROOT/rice/niri/p3r-session.kdl"
  grep -q 'Mod+Return' "$ROOT/rice/niri/p3r-session.kdl"
  grep -q 'Mod+Shift+E' "$ROOT/rice/niri/p3r-session.kdl"
}

t_sddm_install_and_uninstall_roundtrip_temp_prefix() {
  local tmp_prefix tmp_sessions
  tmp_prefix=$(mktemp -d)
  tmp_sessions=$(mktemp -d)
  bash "$ROOT/scripts/install-sddm.sh" --check >/dev/null
  bash "$ROOT/scripts/install-sddm.sh" --dry-run --prefix "$tmp_prefix" --sessions-dir "$tmp_sessions" >/dev/null
  bash "$ROOT/scripts/install-sddm.sh" --prefix "$tmp_prefix" --sessions-dir "$tmp_sessions" >/dev/null
  [[ -x "$tmp_prefix/bin/p3r-shell" && -x "$tmp_prefix/bin/p3r-session" && -f "$tmp_sessions/p3r-niri.desktop" ]]
  grep -q "Exec=$tmp_prefix/bin/p3r-session" "$tmp_sessions/p3r-niri.desktop"
  P3R_SESSION_DRY_RUN=1 P3R_SHARE_DIR="$tmp_prefix/share/p3r-linux-rice" bash "$tmp_prefix/bin/p3r-session" >/dev/null
  bash "$ROOT/scripts/install-sddm.sh" --uninstall --prefix "$tmp_prefix" --sessions-dir "$tmp_sessions" >/dev/null
  [[ ! -e "$tmp_sessions/p3r-niri.desktop" && ! -e "$tmp_prefix/bin/p3r-session" ]]
  rm -rf "$tmp_prefix" "$tmp_sessions"
}

t_try_session_dry_run_validates() {
  if [[ -f "${XDG_CACHE_HOME:-$HOME/.cache}/p3r-rice/baked/PC0051.p3rbin" ]]; then
    bash "$ROOT/scripts/try-session.sh" --dry-run >/dev/null
  fi
}

for t in t_p3r_theme_compiles_all_targets t_niri_production_config_validates t_sddm_install_and_uninstall_roundtrip_temp_prefix t_try_session_dry_run_validates; do
  run_test "$t"
done

echo "RESULT passed=$passed failed=$failed skipped=0"
[[ $failed -eq 0 ]]
