#!/usr/bin/env bash
# Installs the desktop on an empty system, in a container for each distribution, and tries what a login would need.
# usage: scripts/test-install.sh [arch] [fedora] [suse]     (needs docker; about ten minutes and 6 GB for each)
# ASSETS=FILE brings a file of setup.sh --export-assets along, as on the second machine of an owner.
# Takes the last commit, not the files as they are. The logs stay in $LOGS.
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
LOGS="${LOGS:-${XDG_STATE_HOME:-$HOME/.local/state}/p3r-desktop/test-install}"

inside() {
  case "$1" in
    arch) pacman -Syu --noconfirm --needed sudo >/dev/null ;;
    fedora) dnf -q -y install sudo tar gzip >/dev/null ;;
    suse) zypper -q --non-interactive install sudo tar gzip findutils gawk >/dev/null ;;
  esac
  useradd -m makoto; echo 'makoto ALL=(ALL) NOPASSWD: ALL' > /etc/sudoers.d/makoto
  mkdir /home/makoto/p3r; tar -xf /src.tar -C /home/makoto/p3r; chown -R makoto /home/makoto/p3r
  local assets=--without-assets
  [[ ! -f /assets.tar.gz ]] || assets="--assets /assets.tar.gz"
  sudo -iu makoto p3r/scripts/setup.sh --yes $assets || { echo "FAIL setup.sh"; return 1; }
  local p bad=0
  ok() { if "${@:2}" >/tmp/out 2>&1; then echo "PASS $1"; else echo "FAIL $1"; tail -n 5 /tmp/out | sed 's/^/     /'; bad=1; fi; }
  sums() { (cd "$1" && find */ -type f -exec sha256sum {} + | sort -k 2); }
  same_assets() {
    mkdir -p /tmp/assets; tar -xzf /assets.tar.gz -C /tmp/assets
    sums /tmp/assets > /tmp/want; sums /home/makoto/.local/share/p3r-desktop > /tmp/got
    wc -l /tmp/want; [[ -s /tmp/want && "$(< /tmp/want)" == "$(< /tmp/got)" ]]
  }
  for p in p3r-daemon p3r-niri-session niri quickshell Xwayland xwayland-satellite kitty mako wl-copy wl-paste cliphist \
    brightnessctl nmcli nmtui bluetoothctl wpctl pw-play pw-record notify-send dbus-monitor jq python3 xdg-open sddm; do
    ok "$p is there" command -v "$p"
  done
  if [[ -f /assets.tar.gz ]]; then
    ok "every asset of the file is in place" same_assets
    ok "setup.sh --check finds the assets" sudo -iu makoto sh -c 'p3r/scripts/setup.sh --check | grep "^assets: /home"'
  fi
  ok "niri takes the session's file" niri validate -c /usr/local/share/p3r-desktop/p3r-niri.kdl
  # Sway without a screen or a graphics card stands in for niri, which needs one.
  shell_loads() {
    case "$1" in arch) pacman -S --noconfirm --needed sway ;; fedora) dnf -q -y install sway dbus-daemon ;; suse) zypper -q --non-interactive install sway dbus-1-daemon ;; esac >/dev/null 2>&1
    install -d -m 700 -o makoto /tmp/rt
    cp "$(command -v sway)" /tmp/sway # without the capability a container refuses
    echo 'exec sh -c "timeout 12 quickshell -p /usr/local/share/p3r-desktop/p3r-shell > /tmp/rt/shell.log 2>&1; swaymsg exit"' > /tmp/rt/sway
    sudo -u makoto env HOME=/home/makoto XDG_RUNTIME_DIR=/tmp/rt WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
      QT_QUICK_BACKEND=software timeout 25 dbus-run-session /tmp/sway -c /tmp/rt/sway > /tmp/rt/sway.log 2>&1
    cat /tmp/rt/shell.log || cat /tmp/rt/sway.log
    grep -q 'Configuration Loaded' /tmp/rt/shell.log && ! grep -qE 'is not installed|not a type|unavailable|Cannot load library' /tmp/rt/shell.log
  }
  ok "the bar starts" shell_loads "$1"
  # The session starts the first of these that is there, see startup_init.
  asks_password() { local a; for a in $(grep -oE '/usr/[^ ;\\]*authentication-agent-1' /usr/local/bin/p3r-niri-session); do [[ ! -x $a ]] || { echo "$a"; return 0; }; done; return 1; }
  ok "a window asks for the administrator's password" asks_password
  greeter_loads() {
    local g; g="$(command -v sddm-greeter-qt6 || command -v sddm-greeter)" || return 1
    QT_QPA_PLATFORM=offscreen timeout 8 "$g" --test-mode --theme /usr/share/sddm/themes/p3r-reload 2>&1 | tee /tmp/greeter.log
    ! grep -qE 'is not installed|not a type|Cannot load library|Main.qml.*(error|unavailable)' /tmp/greeter.log
  }
  ok "every Qt module of the login screen is there" greeter_loads
  # Nothing of Plasma may come along.
  no_plasma() { local d; for d in /usr/bin/plasmashell /usr/bin/systemsettings /usr/bin/kcmshell6; do [[ ! -e $d ]] || { echo "$d"; return 1; }; done; }
  ok "nothing of Plasma came along" no_plasma
  case "$1" in
    arch) echo "INFO $(pacman -Qq | wc -l) packages, $(expr $(pacman -Qi | awk -F': ' '/Installed Size/{split($2,a," ");s+=a[1]*(a[2]=="MiB"?1:a[2]=="GiB"?1024:1/1024)}END{printf "%d",s}')) MiB" ;;
    *) echo "INFO $(rpm -qa | wc -l) packages, $(rpm -qa --qf '%{size}\n' | awk '{s+=$1}END{printf "%d",s/1048576}') MiB" ;;
  esac
  return $bad
}
if [[ "${1:-}" == --inside ]]; then inside "$2"; exit $?; fi

declare -A image=([arch]=archlinux:latest [fedora]=fedora:45 [suse]=opensuse/tumbleweed:latest)
[[ $# -gt 0 ]] || set -- arch fedora suse
mkdir -p "$LOGS"; src="$(mktemp --suffix=.tar)"; trap 'rm -f -- "$src"' EXIT
git -C "$ROOT" archive -o "$src" HEAD; chmod 644 "$src"
pid=() names=()
for d in "$@"; do
  [[ -n "${image[$d]:-}" ]] || { echo "unknown: $d" >&2; exit 2; }
  docker run --rm ${ASSETS:+-v "$(realpath "$ASSETS"):/assets.tar.gz:ro"} -v "$src:/src.tar:ro" -v "$ROOT/scripts/test-install.sh:/t.sh:ro" "${image[$d]}" bash /t.sh --inside "$d" > "$LOGS/$d.log" 2>&1 &
  pid[${#pid[@]}]=$!; names+=("$d")
done
bad=0
for i in "${!names[@]}"; do
  if wait "${pid[$i]}"; then echo "== ${names[$i]}: installed"; else echo "== ${names[$i]}: NOT installed, see $LOGS/${names[$i]}.log"; bad=1; fi
  grep -E '^(FAIL|INFO|     )|warning: not offered|^error' "$LOGS/${names[$i]}.log"
done
exit $bad
