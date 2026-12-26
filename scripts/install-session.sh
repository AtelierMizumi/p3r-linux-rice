#!/usr/bin/env bash
# Owner-run SDDM Wayland session + P3R desktop shell + SDDM theme installer.
# Never modifies KDE Plasma, default niri, p3r-niri-legacy, /etc/sddm.conf.d/10-theme.conf, or ~/.config/niri.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"

dry_run=0
bin_dir="/usr/local/bin"
ws_dir="/usr/share/wayland-sessions"
share_dir="/usr/local/share/p3r-desktop"
daemon_bin="$ROOT/target/release/p3r-daemon"
sddm_conf_dir="/etc/sddm.conf.d"
sddm_themes_dir="/usr/share/sddm/themes"
install_sddm_theme=1
install_safe_session=0
numlock="on"
background_path=""
desktop_wallpaper=""
font_dir=""
login_art=""
login_files=(background.png atlas0.png atlas2.png word.png Amrys-Medium.otf)

usage() {
  cat >&2 <<'EOF'
usage: install-session.sh [--dry-run] [--bin-dir DIR] [--wayland-sessions-dir DIR]
                          [--share-dir DIR] [--daemon-bin PATH]
                          [--sddm-conf-dir DIR] [--sddm-themes-dir DIR]
                          [--no-sddm-theme] [--with-safe-mode] [--numlock on|off]
                          [--background PATH] [--desktop-wallpaper PATH]
                          [--font-dir DIR] [--login-art DIR]
EOF
  exit 2
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --dry-run) dry_run=1; shift ;;
    --bin-dir) bin_dir="${2:-}"; shift 2 ;;
    --wayland-sessions-dir) ws_dir="${2:-}"; shift 2 ;;
    --share-dir) share_dir="${2:-}"; shift 2 ;;
    --daemon-bin) daemon_bin="${2:-}"; shift 2 ;;
    --sddm-conf-dir) sddm_conf_dir="${2:-}"; shift 2 ;;
    --sddm-themes-dir) sddm_themes_dir="${2:-}"; shift 2 ;;
    --no-sddm-theme) install_sddm_theme=0; shift ;;
    --with-safe-mode) install_safe_session=1; shift ;;
    --numlock) numlock="${2:-}"; shift 2 ;;
    --background) background_path="${2:-}"; shift 2 ;;
    --desktop-wallpaper) desktop_wallpaper="${2:-}"; shift 2 ;;
    --font-dir) font_dir="${2:-}"; shift 2 ;;
    --login-art) login_art="${2:-}"; shift 2 ;;
    -h|--help) usage ;;
    *) usage ;;
  esac
done

case "$numlock" in
  on|off) ;;
  *) echo "error: --numlock must be 'on' or 'off' (got $numlock)" >&2; exit 2 ;;
esac

command -v niri >/dev/null 2>&1 || { echo "error: niri not found on PATH" >&2; exit 1; }
[[ -x "$daemon_bin" ]] || { echo "error: p3r-daemon binary not executable at $daemon_bin (build with: cargo build --release -p p3r-daemon)" >&2; exit 1; }
[[ -f "$ROOT/session/p3r-niri.desktop" && -f "$ROOT/session/p3r-niri.kdl" && -f "$ROOT/session/p3r-mako.conf" && -f "$ROOT/session/p3r-kitty.conf" && -x "$ROOT/scripts/p3r-niri-session.sh" ]] || {
  echo "error: session bundle files missing under $ROOT" >&2; exit 1
}
if [[ "$install_safe_session" -eq 1 && ! -f "$ROOT/session/p3r-niri-safe.desktop" ]]; then
  echo "error: session/p3r-niri-safe.desktop missing under $ROOT" >&2; exit 1
fi
[[ -f "$ROOT/shell/p3r-shell/shell.qml" ]] || {
  echo "error: shell/p3r-shell/shell.qml missing under $ROOT" >&2; exit 1
}

if [[ "$install_sddm_theme" -eq 1 ]]; then
  [[ -f "$ROOT/sddm/p3r-reload/metadata.desktop" && -f "$ROOT/sddm/p3r-reload/theme.conf" && -f "$ROOT/sddm/p3r-reload/Main.qml" && -f "$ROOT/session/20-p3r-sddm.conf" ]] || {
    echo "error: SDDM theme/config files missing under $ROOT" >&2; exit 1
  }
fi

if [[ -n "$background_path" && ! -f "$background_path" ]]; then
  echo "error: --background file not found: $background_path" >&2; exit 1
fi
if [[ -n "$desktop_wallpaper" && ! -f "$desktop_wallpaper" ]]; then
  echo "error: --desktop-wallpaper file not found: $desktop_wallpaper" >&2; exit 1
fi
if [[ -n "$font_dir" && ! -d "$font_dir" ]]; then
  echo "error: --font-dir directory not found: $font_dir" >&2; exit 1
fi

if [[ -n "$login_art" && ! -d "$login_art" ]]; then
  echo "error: --login-art directory not found: $login_art" >&2; exit 1
fi
if [[ -z "$login_art" ]]; then
  # Under sudo HOME may be root's; scripts/build-login.py wrote to the home of the user who called it.
  owner_home="${HOME:-}"
  [[ -z "${SUDO_USER:-}" ]] || owner_home="$(getent passwd "$SUDO_USER" | cut -d: -f6)"
  login_art="$owner_home/.local/share/p3r-desktop/login"
fi
# All five or none. Links are refused: root would copy whatever they point at to a place everybody can read.
if [[ "$install_sddm_theme" -eq 1 && -d "$login_art" ]]; then
  for f in "${login_files[@]}"; do
    if [[ ! -f "$login_art/$f" || -L "$login_art/$f" ]]; then
      echo "warning: no login art installed, $login_art/$f is missing or a link (run scripts/build-login.py)" >&2
      login_art=""
      break
    fi
  done
else
  login_art=""
fi

niri validate -c "$ROOT/session/p3r-niri.kdl" >/dev/null

guard_managed_file() {
  local target="$1"
  if [[ -e "$target" ]] && ! grep -q '^# p3r-desktop-fresh managed$' "$target"; then
    echo "error: refusing to overwrite foreign unmanaged file: $target" >&2
    exit 1
  fi
}

target_desktop="$ws_dir/p3r-niri.desktop"
target_safe_desktop="$ws_dir/p3r-niri-safe.desktop"
target_sddm_conf="$sddm_conf_dir/20-p3r-sddm.conf"
target_theme_dir="$sddm_themes_dir/p3r-reload"

guard_managed_file "$target_desktop"
if [[ "$install_safe_session" -eq 1 ]]; then
  guard_managed_file "$target_safe_desktop"
fi
if [[ "$install_sddm_theme" -eq 1 ]]; then
  guard_managed_file "$target_sddm_conf"
  if [[ -e "$target_theme_dir" && ! -f "$target_theme_dir/.p3r-desktop-fresh-managed" ]]; then
    echo "error: refusing to overwrite foreign SDDM theme directory: $target_theme_dir" >&2
    exit 1
  fi
fi

run_or_print() {
  if [[ "$dry_run" -eq 1 ]]; then
    printf '[dry-run] %s\n' "$*"
  else
    "$@"
  fi
}

run_or_print install -d -m 0755 "$bin_dir" "$share_dir" "$share_dir/p3r-shell/shaders" "$share_dir/kitty" "$ws_dir"
run_or_print install -m 0755 "$daemon_bin" "$bin_dir/p3r-daemon"
run_or_print install -m 0755 "$ROOT/scripts/p3r-niri-session.sh" "$bin_dir/p3r-niri-session"
run_or_print install -m 0644 "$ROOT/session/p3r-niri.kdl" "$share_dir/p3r-niri.kdl"
run_or_print install -m 0644 "$ROOT/session/p3r-mako.conf" "$share_dir/p3r-mako.conf"
run_or_print install -m 0644 "$ROOT/session/p3r-kitty.conf" "$share_dir/p3r-kitty.conf"
run_or_print install -m 0644 "$ROOT/session/kitty/kitty.conf" "$ROOT/session/kitty/panel.png" "$share_dir/kitty/"
# Everything the shell loads at run time. Qt compiles clock.vert and clock.frag itself; other shader sources stay here.
run_or_print install -m 0755 "$ROOT/scripts/calendar-sync.py" "$share_dir/calendar-sync.py"
for f in "$ROOT/shell/p3r-shell/"*.{qml,js,wav} "$ROOT/shell/p3r-shell/shaders/"{*.qsb,clock.vert,clock.frag}; do
  [[ -f "$f" ]] || continue
  run_or_print install -m 0644 "$f" "$share_dir/p3r-shell/${f#"$ROOT/shell/p3r-shell/"}"
done
if [[ -n "$desktop_wallpaper" ]]; then
  run_or_print install -m 0644 "$desktop_wallpaper" "$share_dir/wallpaper.png"
elif [[ -f "$share_dir/wallpaper.png" ]]; then
  run_or_print rm -f "$share_dir/wallpaper.png" # earlier versions put a drawn picture here
fi
if [[ "$dry_run" -eq 1 ]]; then
  printf '[dry-run] touch %s\n' "$share_dir/.p3r-desktop-fresh-managed"
else
  printf 'managed\n' > "$share_dir/.p3r-desktop-fresh-managed"
  chmod 0644 "$share_dir/.p3r-desktop-fresh-managed"
fi

run_or_print install -m 0644 "$ROOT/session/p3r-niri.desktop" "$target_desktop"
if [[ "$install_safe_session" -eq 1 ]]; then
  run_or_print install -m 0644 "$ROOT/session/p3r-niri-safe.desktop" "$target_safe_desktop"
elif [[ -e "$target_safe_desktop" ]] && { grep -q '^# p3r-desktop-fresh managed$' "$target_safe_desktop" || grep -q '^Exec=/usr/local/bin/p3r-niri-session --safe$' "$target_safe_desktop"; }; then
  run_or_print rm -f "$target_safe_desktop"
fi

if [[ "$install_sddm_theme" -eq 1 ]]; then
  run_or_print install -d -m 0755 "$sddm_conf_dir" "$target_theme_dir" "$target_theme_dir/components"
  run_or_print install -m 0644 "$ROOT/sddm/p3r-reload/metadata.desktop" "$target_theme_dir/metadata.desktop"
  run_or_print install -m 0644 "$ROOT/sddm/p3r-reload/Main.qml" "$target_theme_dir/Main.qml"
  for comp in "$ROOT/sddm/p3r-reload/components/"*.{qml,js}; do
    run_or_print install -m 0644 "$comp" "$target_theme_dir/components/$(basename "$comp")"
  done

  if [[ -n "$background_path" ]]; then
    ext="${background_path##*.}"
    [[ -n "$ext" && "$ext" != "$background_path" ]] || ext="png"
    bg_name="background.$ext"
    run_or_print install -m 0644 "$background_path" "$target_theme_dir/$bg_name"
    if [[ "$dry_run" -eq 1 ]]; then
      printf '[dry-run] write %s with Background=%s\n' "$target_theme_dir/theme.conf" "$bg_name"
    else
      sed "s|^Background=.*|Background=$bg_name|" "$ROOT/sddm/p3r-reload/theme.conf" > "$target_theme_dir/theme.conf"
      chmod 0644 "$target_theme_dir/theme.conf"
    fi
  else
    run_or_print install -m 0644 "$ROOT/sddm/p3r-reload/theme.conf" "$target_theme_dir/theme.conf"
  fi

  if [[ -n "$font_dir" ]]; then
    run_or_print install -d -m 0755 "$target_theme_dir/fonts"
    for f in "$font_dir"/*.ttf "$font_dir"/*.otf; do
      [[ -f "$f" ]] || continue
      run_or_print install -m 0644 "$f" "$target_theme_dir/fonts/$(basename "$f")"
    done
  fi

  if [[ -n "$login_art" ]]; then
    run_or_print install -d -m 0755 "$target_theme_dir/art"
    for f in "${login_files[@]}"; do
      run_or_print install -m 0644 "$login_art/$f" "$target_theme_dir/art/$f"
    done
  elif [[ -d "$target_theme_dir/art" ]]; then
    for f in "${login_files[@]}"; do
      run_or_print rm -f "$target_theme_dir/art/$f"
    done
    run_or_print rmdir --ignore-fail-on-non-empty "$target_theme_dir/art"
  fi

  if [[ "$dry_run" -eq 1 ]]; then
    printf '[dry-run] touch %s\n' "$target_theme_dir/.p3r-desktop-fresh-managed"
    printf '[dry-run] write %s with Numlock=%s\n' "$target_sddm_conf" "$numlock"
  else
    printf 'managed\n' > "$target_theme_dir/.p3r-desktop-fresh-managed"
    chmod 0644 "$target_theme_dir/.p3r-desktop-fresh-managed"
    sed "s|^Numlock=.*|Numlock=$numlock|" "$ROOT/session/20-p3r-sddm.conf" > "$target_sddm_conf"
    chmod 0644 "$target_sddm_conf"
  fi
fi

echo "p3r-niri session bundle ready (KDE Plasma / Niri / 10-theme.conf untouched)."
