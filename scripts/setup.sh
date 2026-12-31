#!/usr/bin/env bash
# Takes a fresh Linux to the P3R login screen and desktop, and keeps it up to date. Run as yourself: it asks for sudo
# only to install packages and the session. Your current desktop stays; P3R is one more choice at the login.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DATA="${XDG_DATA_HOME:-$HOME/.local/share}/p3r-desktop"
# Everything under $DATA that is built from the game. pack-dev is the one the menu cannot start without.
PARTS=(pack-dev title hud midnight day-change login space soul boot sounds)

# The desktop starts without these, but something in it does nothing then.
OPTIONAL=(sddm kitty wl-copy cliphist brightnessctl jq nmcli nmtui bluetoothctl wpctl pw-play xdg-open dbus-monitor notify-send xwayland-satellite)

usage() {
  cat <<'EOF'
usage: scripts/setup.sh [--assets FILE] [options]     install on this machine
       scripts/setup.sh --update                      pull, rebuild and install the new version
       scripts/setup.sh --check                       say what is missing, change nothing
       scripts/setup.sh --export-assets FILE.tar.gz   save the assets built from your game, for another machine

  --assets FILE     a file made by --export-assets on a machine where the desktop already runs
  --without-assets  install although there are no assets: the menu then only offers a terminal
  --no-login-theme  leave the login screen alone; without it the P3R login screen is installed and chosen
  --login-theme     with --update: choose the P3R login screen again if another theme was chosen since
  --boot-menu       also put the P3R picture and colours on the Limine boot menu; the boot entries stay as they are
  --no-packages     install no packages; the programs must be there already
  --typing          also install Vietnamese and Japanese typing: fcitx5 and a font for it, about 330 MB
  --yes             do not ask before starting
  --dry-run         print the commands instead of running them
EOF
}

say() { printf '\n\033[1m%s\033[0m\n' "$*"; }
warn() { printf 'warning: %s\n' "$*" >&2; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

action=install assets="" without_assets=0 login_theme=auto boot_menu=0 packages=1 typing=0 yes=0 dry=0 export_to=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --update) action=update; yes=1; shift ;;
    --check) action=check; shift ;;
    --export-assets) action="export"; export_to="${2:?--export-assets needs a file name}"; shift 2 ;;
    --assets) assets="${2:?--assets needs a file}"; shift 2 ;;
    --without-assets) without_assets=1; shift ;;
    --login-theme) login_theme=yes; shift ;;
    --no-login-theme) login_theme=no; shift ;;
    --boot-menu) boot_menu=1; shift ;;
    --no-packages) packages=0; shift ;;
    --typing) typing=1; shift ;;
    --yes|-y) yes=1; shift ;;
    --dry-run) dry=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown option: $1" >&2; usage >&2; exit 2 ;;
  esac
done

run() {
  if [[ "$dry" -eq 1 ]]; then printf '[dry-run]'; printf ' %q' "$@"; echo; else "$@"; fi
}
have() { command -v "$1" >/dev/null 2>&1; }

# arch, fedora, suse, debian or nothing, from ID and ID_LIKE of os-release.
distro_family() {
  local file="${P3R_OS_RELEASE:-/etc/os-release}" id
  [[ -r "$file" ]] || return 0
  # shellcheck disable=SC1090
  for id in $(. "$file"; echo "${ID:-} ${ID_LIKE:-}"); do
    case "$id" in
      arch|cachyos|endeavouros|manjaro) echo arch; return ;;
      fedora) echo fedora; return ;;
      opensuse*|suse) echo suse; return ;;
      debian|ubuntu) echo debian; return ;;
    esac
  done
}

# Needed to build, to start, and for what the menu and the bar do.
needed_packages() {
  case "$1" in
    arch) echo "gcc pkgconf git rust python jq niri quickshell xwayland-satellite qt6-declarative qt6-quick3d libxkbcommon wayland vulkan-icd-loader kitty mako wl-clipboard cliphist brightnessctl networkmanager bluez-utils wireplumber pipewire pipewire-audio libnotify xdg-utils xdg-desktop-portal-gnome xdg-desktop-portal-gtk sddm" ;;
    fedora) echo "gcc pkgconf-pkg-config git cargo python3 jq niri quickshell xwayland-satellite qt6-qtdeclarative qt6-qtquick3d libxkbcommon-devel wayland-devel vulkan-loader mesa-vulkan-drivers kitty mako wl-clipboard cliphist brightnessctl NetworkManager NetworkManager-tui bluez wireplumber pipewire-utils libnotify dbus-tools xdg-utils xdg-desktop-portal-gnome xdg-desktop-portal-gtk sddm" ;;
    suse) echo "gcc pkgconf-pkg-config git cargo python3 jq niri quickshell xwayland-satellite qt6-declarative-imports qt6-quick3d-imports libxkbcommon-devel wayland-devel libvulkan1 kitty mako wl-clipboard cliphist brightnessctl NetworkManager NetworkManager-tui bluez wireplumber pipewire-tools libnotify-tools dbus-1-tools xdg-utils xdg-desktop-portal-gnome xdg-desktop-portal-gtk sddm-qt6" ;;
    debian) echo "gcc pkgconf git cargo python3 jq niri quickshell xwayland-satellite qml6-module-qtquick3d qml6-module-qtquick-controls libxkbcommon-dev libwayland-dev libvulkan1 mesa-vulkan-drivers kitty mako-notifier wl-clipboard cliphist brightnessctl network-manager network-manager-tui bluez wireplumber pipewire-bin libnotify-bin dbus-bin xdg-utils xdg-desktop-portal-gnome xdg-desktop-portal-gtk sddm" ;;
  esac
}

# The desktop works without these: the file manager in the terminal, the interface font, battery and power mode,
# the window that asks for the administrator's password, the brightness of monitors, the night light, recording.
extra_packages() {
  case "$1" in
    arch) echo "yazi adwaita-fonts upower power-profiles-daemon mate-polkit ddcutil wlsunset wf-recorder" ;;
    fedora) echo "adwaita-sans-fonts upower mate-polkit ddcutil wlsunset wf-recorder" ;;
    suse) echo "yazi adwaita-fonts upower power-profiles-daemon mate-polkit ddcutil wlsunset wf-recorder" ;;
    debian) echo "fonts-adwaita upower power-profiles-daemon mate-polkit ddcutil wlsunset wf-recorder" ;;
  esac
}

# Only with --typing: most of the download is the Japanese font.
typing_packages() {
  case "$1" in
    arch) echo "fcitx5 fcitx5-unikey fcitx5-mozc fcitx5-gtk fcitx5-qt noto-fonts-cjk" ;;
    fedora|suse) echo "fcitx5 fcitx5-unikey fcitx5-mozc google-noto-sans-cjk-fonts" ;;
    debian) echo "fcitx5 fcitx5-unikey fcitx5-mozc fonts-noto-cjk" ;;
  esac
}

# Arch starts without a sound server for the programs that speak PulseAudio, such as Firefox.
sound_packages() {
  [[ "$1" != arch ]] || pacman -Q pulseaudio >/dev/null 2>&1 || echo pipewire-pulse
}

# The Vulkan driver of the cards in this machine; the other families ship them all in one package.
driver_packages() {
  local vendors
  vendors="$(cat "${P3R_DRM_DIR:-/sys/class/drm}"/card*/device/vendor 2>/dev/null | sort -u || true)"
  case "$1" in
    arch)
      [[ "$vendors" != *0x8086* ]] || echo vulkan-intel
      [[ "$vendors" != *0x1002* ]] || echo vulkan-radeon ;;
    suse)
      [[ "$vendors" != *0x8086* ]] || echo libvulkan_intel
      [[ "$vendors" != *0x1002* ]] || echo libvulkan_radeon ;;
  esac
}

is_available() { # FAMILY PACKAGE
  case "$1" in
    arch) pacman -Si "$2" >/dev/null 2>&1 || pacman -Q "$2" >/dev/null 2>&1 ;;
    fedora) [[ -n "$(dnf -q repoquery "$2" 2>/dev/null)" ]] || rpm -q "$2" >/dev/null 2>&1 ;;
    suse) zypper -q --no-refresh se --provides -x "$2" >/dev/null 2>&1 ;;
    debian) [[ "$(apt-cache policy "$2" 2>/dev/null)" == *"Candidate: "[^\(]* ]] ;;
  esac
}

install_packages() {
  local family="$1" p
  local -a wanted=() found=() absent=()
  read -r -a wanted <<< "$(needed_packages "$family") $(driver_packages "$family" | tr '\n' ' ') $(sound_packages "$family") $(extra_packages "$family")"
  if [[ "$typing" -eq 1 ]]; then
    local -a more; read -r -a more <<< "$(typing_packages "$family")"; wanted+=("${more[@]}")
  fi
  case "$family" in
    # A fresh Arch has old package lists; refreshing them alone would leave a half-upgraded system.
    arch) run sudo pacman -Syu --needed "${ask[@]}" ;;
    suse) run sudo zypper refresh ;;
    debian) run sudo apt-get update ;;
  esac
  for p in "${wanted[@]}"; do
    if is_available "$family" "$p"; then found+=("$p"); else absent+=("$p"); fi
  done
  [[ ${#absent[@]} -eq 0 ]] || warn "not offered by this distribution, left out: ${absent[*]}"
  [[ ${#found[@]} -gt 0 ]] || die "none of the packages were found; is the machine online?"
  # Without these two there is no desktop: say so before hundreds of packages are installed.
  for p in niri quickshell; do
    [[ " ${absent[*]} " != *" $p "* ]] || have "$p" || die "$p is not offered by this distribution. Install $p yourself (its README tells how), then run this again"
  done
  case "$family" in
    arch) run sudo pacman -S --needed "${ask[@]}" "${found[@]}" ;;
    fedora) run sudo dnf install "${ask[@]}" "${found[@]}" ;;
    suse) run sudo zypper install "${ask[@]}" "${found[@]}" ;;
    debian) run sudo apt-get install "${ask[@]}" "${found[@]}" ;;
  esac
}

missing_programs() {
  local p
  for p in "$@"; do have "$p" || printf '%s ' "$p"; done
}

export_assets() {
  local -a parts=()
  local p
  [[ -d "$DATA/pack-dev" ]] || die "no assets in $DATA"
  [[ ! -e "$export_to" ]] || die "$export_to is already there"
  for p in "${PARTS[@]}"; do [[ ! -d "$DATA/$p" ]] || parts+=("$p"); done
  run tar -czf "$export_to" -C "$DATA" "${parts[@]}"
  [[ "$dry" -eq 1 ]] || chmod 600 "$export_to"
  echo "saved: $export_to (${parts[*]})"
  echo "It holds files from your copy of the game. Keep it to yourself: no upload, no public repository."
}

# Unpacks into a folder of its own first. Only the known folders, only plain files and folders.
import_assets() {
  local file="$1" name tmp p known
  [[ -f "$file" ]] || die "no such file: $file"
  while IFS= read -r name; do
    known=0
    for p in "${PARTS[@]}"; do [[ "$name" != "$p" && "$name" != "$p"/* ]] || known=1; done
    [[ "$known" -eq 1 && "/$name/" != *"/../"* ]] || die "$file is no asset file of this desktop: it holds $name"
  done < <(tar -tzf "$file" || echo "(damaged)")
  # No pipe: grep leaves at the first find, and with pipefail the broken pipe would count as "nothing found".
  if grep -qv '^[-d]' < <(tar -tvzf "$file"); then die "$file holds links or devices"; fi
  if [[ "$dry" -eq 1 ]]; then echo "[dry-run] unpack $file into $DATA"; return; fi
  mkdir -p "$DATA"
  tmp="$(mktemp -d "$DATA/.import.XXXXXX")"
  tar -xzf "$file" -C "$tmp" --no-same-owner --no-same-permissions || { rm -rf -- "$tmp"; die "could not unpack $file"; }
  [[ -d "$tmp/pack-dev" ]] || { rm -rf -- "$tmp"; die "$file has no pack-dev in it"; }
  for p in "${PARTS[@]}"; do
    [[ -d "$tmp/$p" ]] || continue
    [[ ! -e "$DATA/$p" ]] || mv -- "$DATA/$p" "$DATA/$p.before-import-$(date +%s)"
    mv -- "$tmp/$p" "$DATA/$p"
  done
  rmdir "$tmp"
}

# The theme SDDM really uses: files are read in the order of their names and the last one counts.
chosen_login_theme() {
  local dir="${P3R_SDDM_CONF_DIR:-/etc/sddm.conf.d}"
  cat "$dir"/*.conf 2>/dev/null | sed -n 's/^Current=//p' | tail -1
}

check() {
  local family gap=0 absent
  family="$(distro_family)"
  echo "distribution: ${family:-not known, install the programs yourself and use --no-packages}"
  absent="$(missing_programs cargo git python3 niri quickshell)"
  if [[ -n "$absent" ]]; then echo "missing, needed: $absent"; gap=1; else echo "programs: all needed ones are there"; fi
  absent="$(missing_programs "${OPTIONAL[@]}" fcitx5 yazi ddcutil wlsunset wf-recorder)"
  [[ -z "$absent" ]] || echo "missing, optional: $absent"
  if [[ -d "$DATA/pack-dev" ]]; then echo "assets: $DATA"; else echo "assets: none, see docs/install-assets.md"; gap=1; fi
  if have p3r-daemon; then p3r-daemon gpu || gap=1; else echo "desktop: not installed yet"; gap=1; fi
  echo "login theme: $(chosen_login_theme)"
  return "$gap"
}

case "$action" in
  check) check; exit $? ;;
  export) export_assets; exit 0 ;;
esac

[[ "$(id -u)" -ne 0 ]] || die "run it as yourself, not as root; it calls sudo where it must"
[[ "$(uname -m)" == x86_64 ]] || warn "only tried on x86_64"
[[ ! -e "${P3R_OSTREE_MARK:-/run/ostree-booted}" ]] || die "this system has a read-only /usr (ostree); the session cannot be installed there"
family="$(distro_family)"
if [[ "$packages" -eq 1 && "$action" == install && -z "$family" ]]; then
  die "unknown distribution. Install niri, quickshell, cargo, git, python3 and sddm yourself, then use --no-packages"
fi
if [[ -z "$assets" && ! -d "$DATA/pack-dev" && "$without_assets" -eq 0 ]]; then
  die "no game assets on this machine. Give --assets FILE (made with --export-assets where the desktop already runs), build them from your copy of the game (docs/install-assets.md), or use --without-assets"
fi
[[ -z "$assets" || -f "$assets" ]] || die "no such file: $assets"

ask=()
if [[ "$yes" -eq 1 ]]; then
  case "$family" in arch) ask=(--noconfirm) ;; *) ask=(-y) ;; esac
elif [[ "$dry" -eq 0 ]]; then
  echo "This installs packages with sudo, builds the desktop in $ROOT and adds P3R Desktop to the login screen."
  [[ "$login_theme" == no ]] || echo "The login screen gets the P3R theme; --no-login-theme leaves it as it is."
  read -rp "Go on? [y/N] " answer
  [[ "$answer" == [yY]* ]] || exit 1
fi

if [[ "$action" == update ]]; then
  say "Getting the new version"
  [[ -z "$(git -C "$ROOT" status --porcelain --untracked-files=no)" ]] || die "$ROOT has changes of your own; commit or stash them first"
  run git -C "$ROOT" pull --ff-only
elif [[ "$packages" -eq 1 ]]; then
  say "Packages ($family)"
  install_packages "$family"
fi
if [[ "$dry" -eq 0 ]]; then
  absent="$(missing_programs cargo git python3 niri quickshell)"
  [[ -z "$absent" ]] || die "still missing: ${absent% }. Your distribution does not offer them; install them yourself, then run this again with --no-packages"
fi

if [[ -n "$assets" ]]; then
  say "Assets"
  import_assets "$assets"
fi

say "Building (a few minutes the first time)"
run cargo build --release --locked --manifest-path "$ROOT/Cargo.toml" -p p3r-daemon

say "Session"
session_args=()
if [[ "$login_theme" == no ]] || ! have sddm; then session_args+=(--no-sddm-theme); fi
run sudo "$ROOT/scripts/install-session.sh" "${session_args[@]}"

# The last file in /etc/sddm.conf.d wins, so another theme's file can hide ours. An update leaves a later choice alone.
if have sddm && [[ "$login_theme" != no && "$(chosen_login_theme)" != p3r-reload ]]; then
  if [[ "$login_theme" == yes || "$action" == install ]]; then
    if [[ "$dry" -eq 1 ]]; then echo "[dry-run] write /etc/sddm.conf.d/40-p3r-login.conf"
    else printf '# p3r-desktop-fresh managed\n[Theme]\nCurrent=p3r-reload\n' | sudo tee /etc/sddm.conf.d/40-p3r-login.conf >/dev/null; fi
  else
    warn "the login screen keeps the theme '$(chosen_login_theme)'. Run this again with --login-theme to change it"
  fi
fi
# A fresh minimal system has no login screen at all. One that is there is left alone.
if have sddm && have systemctl && [[ ! -e /etc/systemd/system/display-manager.service ]]; then
  run sudo systemctl enable sddm.service
  run sudo systemctl set-default graphical.target
fi

if [[ "$boot_menu" -eq 1 ]]; then
  say "Boot menu"
  if [[ ! -f "$DATA/boot/wallpaper.png" ]]; then warn "no picture for the boot menu in $DATA/boot; run scripts/build-boot.py, then this again"
  else run sudo "$ROOT/scripts/install-limine-theme.sh" --wallpaper "$DATA/boot/wallpaper.png" || warn "the boot menu was left as it was; see docs/install-limine.md"; fi
fi

say "Done"
if [[ "$dry" -eq 0 ]]; then p3r-daemon gpu || warn "no usable graphics card found; see 'p3r-daemon gpu'"; fi
absent=""; [[ "$action" != update || "$dry" -eq 1 ]] || absent="$(missing_programs "${OPTIONAL[@]}")"
[[ -z "$absent" ]] || warn "used by this version, new since you installed or never there: ${absent% }. scripts/setup.sh without --update installs them"
echo "Log out and choose 'P3R Desktop (Niri)'. If it is already running, log out and in again to get the new version."
