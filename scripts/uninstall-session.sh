#!/usr/bin/env bash
# Owner-run clean uninstaller for p3r-niri SDDM sessions, desktop shell, and the p3r-reload SDDM theme.
# Preserves plasma.desktop, niri.desktop, p3r-niri-legacy.desktop, 10-theme.conf, and ~/.config/niri.
set -euo pipefail

dry_run=0
bin_dir="/usr/local/bin"
ws_dir="/usr/share/wayland-sessions"
share_dir="/usr/local/share/p3r-desktop"
sddm_conf_dir="/etc/sddm.conf.d"
sddm_themes_dir="/usr/share/sddm/themes"

usage() {
  cat >&2 <<'EOF'
usage: uninstall-session.sh [--dry-run] [--bin-dir DIR] [--wayland-sessions-dir DIR]
                            [--share-dir DIR] [--sddm-conf-dir DIR] [--sddm-themes-dir DIR]
EOF
  exit 2
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --dry-run) dry_run=1; shift ;;
    --bin-dir) bin_dir="${2:-}"; shift 2 ;;
    --wayland-sessions-dir) ws_dir="${2:-}"; shift 2 ;;
    --share-dir) share_dir="${2:-}"; shift 2 ;;
    --sddm-conf-dir) sddm_conf_dir="${2:-}"; shift 2 ;;
    --sddm-themes-dir) sddm_themes_dir="${2:-}"; shift 2 ;;
    -h|--help) usage ;;
    *) usage ;;
  esac
done

remove_if_present() {
  local p="$1"
  if [[ -e "$p" || -L "$p" ]]; then
    if [[ "$dry_run" -eq 1 ]]; then
      printf '[dry-run] rm -f %s\n' "$p"
    else
      rm -f "$p"
    fi
  fi
}

remove_managed_file() {
  local target="$1"
  local fallback_grep="${2:-}"
  if [[ -e "$target" ]]; then
    if grep -q '^# p3r-desktop-fresh managed$' "$target" || { [[ -n "$fallback_grep" ]] && grep -q "$fallback_grep" "$target"; }; then
      remove_if_present "$target"
    else
      echo "warning: leaving unmanaged file untouched: $target" >&2
    fi
  fi
}

remove_managed_file "$ws_dir/p3r-niri.desktop" '^Exec=/usr/local/bin/p3r-niri-session$'
remove_managed_file "$ws_dir/p3r-niri-safe.desktop" '^Exec=/usr/local/bin/p3r-niri-session --safe$'
remove_managed_file "$sddm_conf_dir/20-p3r-sddm.conf"
# Written by setup.sh, or by hand after the guide. SDDM must not be left with a theme that is gone.
remove_managed_file "$sddm_conf_dir/40-p3r-login.conf" '^Current=p3r-reload$'

remove_if_present "$bin_dir/p3r-daemon"
remove_if_present "$bin_dir/p3r-niri-session"
remove_if_present "$share_dir/p3r-niri.kdl"
remove_if_present "$share_dir/p3r-mako.conf"
remove_if_present "$share_dir/p3r-kitty.conf"
remove_if_present "$share_dir/kitty/kitty.conf"
remove_if_present "$share_dir/kitty/panel.png"
[[ "$dry_run" -eq 1 || ! -d "$share_dir/kitty" ]] || rmdir --ignore-fail-on-non-empty "$share_dir/kitty"
remove_if_present "$share_dir/wallpaper.png"
remove_if_present "$share_dir/.p3r-desktop-fresh-managed"

if [[ -d "$share_dir/p3r-shell" ]]; then
  if [[ "$dry_run" -eq 1 ]]; then
    printf '[dry-run] remove the shell files in %s\n' "$share_dir/p3r-shell"
  else
    find "$share_dir/p3r-shell" -maxdepth 2 -type f \( -name '*.qml' -o -name '*.js' -o -name '*.wav' -o -name '*.qsb' -o -name 'clock.vert' -o -name 'clock.frag' \) -delete
    rmdir --ignore-fail-on-non-empty "$share_dir/p3r-shell/shaders" 2>/dev/null || true
    rmdir --ignore-fail-on-non-empty "$share_dir/p3r-shell" 2>/dev/null || true
  fi
fi

fonts="$(dirname "$share_dir")/fonts/p3r-desktop"
if [[ -d "$fonts" ]]; then
  if [[ "$dry_run" -eq 1 ]]; then
    printf '[dry-run] remove the fonts in %s\n' "$fonts"
  else
    find "$fonts" -mindepth 2 -maxdepth 2 -type f \( -name '*.ttf' -o -name 'OFL.txt' \) -delete
    find "$fonts" -maxdepth 1 -name .uuid -delete
    find "$fonts" -depth -type d -empty -delete
  fi
fi

if [[ -d "$share_dir" && "$dry_run" -eq 0 ]]; then
  rmdir --ignore-fail-on-non-empty "$share_dir" 2>/dev/null || true
fi

target_theme_dir="$sddm_themes_dir/p3r-reload"
if [[ -d "$target_theme_dir" ]]; then
  if [[ -f "$target_theme_dir/.p3r-desktop-fresh-managed" ]]; then
    if [[ "$dry_run" -eq 1 ]]; then
      printf '[dry-run] remove managed SDDM theme dir %s\n' "$target_theme_dir"
    else
      find "$target_theme_dir" -maxdepth 2 -type f -delete
      rmdir --ignore-fail-on-non-empty "$target_theme_dir/components" "$target_theme_dir/fonts" "$target_theme_dir/art" "$target_theme_dir" 2>/dev/null || true
    fi
  else
    echo "warning: leaving unmanaged SDDM theme untouched: $target_theme_dir" >&2
  fi
fi

echo "p3r-niri session & SDDM theme removed (KDE Plasma / Niri / 10-theme.conf preserved)."
