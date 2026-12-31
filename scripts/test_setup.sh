#!/usr/bin/env bash
# setup.sh without touching the system: every command that would change it is a stub that writes down how it was called.
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SETUP="$ROOT/scripts/setup.sh"
W="$(mktemp -d)"; trap 'rm -rf -- "$W"' EXIT
fail=0
check() { if "${@:2}"; then echo "PASS $1"; else echo "FAIL $1"; fail=1; fi; }

mkdir -p "$W/bin" "$W/home" "$W/drm/card0/device" "$W/conf"
echo 0x1002 > "$W/drm/card0/device/vendor"
for p in sudo pacman dnf rpm zypper apt-get cargo niri quickshell p3r-daemon systemctl sddm; do
  printf '#!/usr/bin/env bash\necho "%s $*" >> "%s/calls"\n' "$p" "$W" > "$W/bin/$p"
done
# Offers everything but yazi, as Fedora does.
printf '#!/usr/bin/env bash\n[[ "$*" == *yazi* ]] || echo "${@: -1}"\n' > "$W/bin/dnf"
printf '#!/usr/bin/env bash\n[[ "$2" == niri ]] && echo "  Candidate: (none)" || echo "  Candidate: 1.0"\n' > "$W/bin/apt-cache"
chmod +x "$W/bin/"*
os() { printf 'ID=%s\nID_LIKE="%s"\n' "$1" "${2:-}" > "$W/os-release"; }
setup() {
  : > "$W/calls"
  out="$(env PATH="$W/bin:$PATH" HOME="$W/home" XDG_DATA_HOME="$W/home/data" P3R_OS_RELEASE="$W/os-release" P3R_DRM_DIR="$W/drm" \
    P3R_SDDM_CONF_DIR="$W/conf" P3R_OSTREE_MARK="$W/ostree" "$SETUP" "$@" </dev/null 2>&1)"
}
D="$W/home/data/p3r-desktop"

t_no_assets() { os arch; ! setup --yes && [[ "$out" == *"no game assets"* && ! -s "$W/calls" ]]; }
check "without assets it stops before anything is installed" t_no_assets

mkdir -p "$D/pack-dev" "$D/title" "$D/space" "$D/soul" "$D/boot"; echo room > "$D/boot/b"; echo menu > "$D/pack-dev/x"; echo moon > "$D/title/y"; echo floor > "$D/space/z"; echo card > "$D/soul/c"
t_export() { os arch; setup --export-assets "$W/a.tar.gz" && [[ "$(stat -c %a "$W/a.tar.gz")" == 600 ]] && ! setup --export-assets "$W/a.tar.gz"; }
check "assets are saved, readable by the owner only, and never over a file" t_export
t_import() {
  rm -r "$D"; os arch; setup --yes --no-packages --assets "$W/a.tar.gz" \
    && [[ "$(cat "$D/pack-dev/x" "$D/title/y" "$D/space/z" "$D/soul/c" "$D/boot/b")" == $'menu\nmoon\nfloor\ncard\nroom' && -z "$(ls -A "$D" | grep import)" ]]
}
check "they are put back on a machine without any" t_import
t_import_keeps() { echo own > "$D/title/y"; setup --yes --no-packages --assets "$W/a.tar.gz" && [[ "$(cat "$D"/title.before-import-*/y)" == own ]]; }
check "older assets are kept beside the new ones" t_import_keeps
t_foreign() {
  local before; before="$(find "$D" "$W/home" | sort)"
  mkdir -p "$W/bad/pack-dev" "$W/bad/.ssh" "$W/big/pack-dev"; echo x > "$W/bad/.ssh/authorized_keys"; ln -s /etc/passwd "$W/bad/pack-dev/link"
  tar -czf "$W/b1.tar.gz" -C "$W/bad" .ssh; tar -czf "$W/b2.tar.gz" -C "$W/bad" pack-dev
  tar -czPf "$W/b3.tar.gz" -C "$W/bad" pack-dev/../../a.tar.gz; echo no > "$W/b4.tar.gz"
  # The link first and thousands of files after it: the list is longer than a pipe holds.
  ln -s /etc/passwd "$W/big/pack-dev/0"; (cd "$W/big/pack-dev" && touch $(seq -f 'a-file-with-a-rather-long-name-%g' 5000))
  (cd "$W/big" && tar -czf "$W/b5.tar.gz" pack-dev/0 pack-dev)
  local f; for f in b1 b2 b3 b4 b5; do ! setup --yes --no-packages --assets "$W/$f.tar.gz" || return 1; done
  [[ "$(find "$D" "$W/home" | sort)" == "$before" ]]
}
check "an archive with other folders, links, .. or damage is refused" t_foreign

t_arch() { os cachyos arch; setup --yes --dry-run && [[ "$out" == *"pacman -Syu"* && "$out" == *vulkan-radeon* && "$out" != *vulkan-intel* && "$out" == *install-session.sh* && ! "$(cat "$W/calls")" == *sudo* ]]; }
check "Arch relatives use pacman, with the driver of the card in the machine; --dry-run changes nothing" t_arch
t_fedora() { os fedora; setup --yes --dry-run && [[ "$out" == *"dnf install -y"*niri* && "$out" == *wayland-devel* ]]; }
check "Fedora uses dnf" t_fedora
t_debian() { os ubuntu debian; setup --yes --dry-run && [[ "$out" == *"left out: niri"* && "$out" == *"apt-get install -y"* ]]; }
check "Debian relatives use apt with the niri that is there already" t_debian
# Every program the desktop calls has to come with it, on each distribution under its own name.
declare -A brings=(
  [arch]="jq xdg-utils pipewire-audio networkmanager mate-polkit gcc pkgconf"
  [fedora]="jq xdg-utils pipewire-utils NetworkManager-tui dbus-tools mate-polkit gcc pkgconf-pkg-config"
  [suse]="jq xdg-utils pipewire-tools NetworkManager-tui dbus-1-tools mate-polkit gcc pkgconf-pkg-config"
  [debian]="jq xdg-utils pipewire-bin network-manager-tui dbus-bin mate-polkit gcc pkgconf"
)
t_brings() {
  local f p
  for f in arch fedora suse debian; do
    os "$f"; setup --yes --dry-run || return 1
    for p in ${brings[$f]}; do [[ " $out " == *" $p "* ]] || { echo "  $f lacks $p"; return 1; }; done
  done
}
check "the programs the desktop calls are installed on every distribution" t_brings
t_slim() {
  local f
  for f in arch fedora suse debian; do
    os "$f"; setup --yes --dry-run || return 1
    [[ "$out" != *kde* && "$out" != *plasma* && "$out" != *numpy* && "$out" != *pil* && "$out" != *5compat* && "$out" != *base-devel* && "$out" != *build-essential* ]] || { echo "  $f"; return 1; }
  done
}
check "nothing of Plasma, no tools for building the assets, nothing unused" t_slim
t_typing() {
  local f
  for f in arch fedora suse debian; do
    os "$f"; setup --yes --dry-run && [[ "$out" != *fcitx5* && "$out" != *mozc* && "$out" != *cjk* ]] || return 1
    setup --yes --dry-run --typing && [[ "$out" == *fcitx5-unikey* && "$out" == *fcitx5-mozc* && "$out" == *cjk* ]] || return 1
  done
}
check "Vietnamese and Japanese typing comes with --typing only" t_typing
t_pulse() {
  os arch; setup --yes --dry-run && [[ "$out" != *pipewire-pulse* ]] || return 1
  cp "$W/bin/pacman" "$W/pacman"; printf '#!/usr/bin/env bash\n[[ "$*" != "-Q pulseaudio" ]]\n' > "$W/bin/pacman"
  setup --yes --dry-run; local rc=$?; mv "$W/pacman" "$W/bin/pacman"; [[ $rc -eq 0 && "$out" == *pipewire-pulse* ]]
}
check "programs get their sound through PipeWire, unless PulseAudio is there already" t_pulse
# Every program of this machine but niri.
mkdir "$W/no-niri"; find /usr/bin -maxdepth 1 ! -name niri ! -type d -exec ln -s -t "$W/no-niri" {} +
t_no_niri() {
  local rc=0; os ubuntu debian; mv "$W/bin/niri" "$W/niri"
  : > "$W/calls"
  out="$(env PATH="$W/bin:$W/no-niri" HOME="$W/home" XDG_DATA_HOME="$W/home/data" P3R_OS_RELEASE="$W/os-release" P3R_DRM_DIR="$W/drm" \
    P3R_OSTREE_MARK="$W/ostree" "$SETUP" --yes </dev/null 2>&1)" || rc=$?
  mv "$W/niri" "$W/bin/niri"
  [[ $rc -ne 0 && "$out" == *"niri is not offered"* && "$(cat "$W/calls")" != *"apt-get install"* ]]
}
check "a distribution without niri is refused before anything is installed" t_no_niri
t_unknown() { os plan9; ! setup --yes && [[ "$out" == *"unknown distribution"* && ! -s "$W/calls" ]]; }
check "an unknown distribution is not guessed at" t_unknown
t_ostree() { os fedora; : > "$W/ostree"; ! setup --yes; local rc=$?; rm "$W/ostree"; [[ $rc -eq 0 && "$out" == *read-only* && ! -s "$W/calls" ]]; }
check "a read-only system is refused" t_ostree
t_ask() { os arch; ! setup && [[ ! -s "$W/calls" ]]; }
check "without --yes and without an answer nothing happens" t_ask
t_theme() {
  os arch; printf '[Theme]\nCurrent=other\n' > "$W/conf/30-other.conf"
  setup --yes --no-packages && [[ "$(cat "$W/calls")" == *"sudo tee /etc/sddm.conf.d/40-p3r-login.conf"* && "$(cat "$W/calls")" != *--no-sddm-theme* ]]
}
check "installing brings the P3R login screen, also where another theme was chosen" t_theme
t_theme_there() {
  printf '[Theme]\nCurrent=p3r-reload\n' > "$W/conf/50-mine.conf"
  setup --yes --no-packages; local rc=$?; rm "$W/conf/50-mine.conf"; [[ $rc -eq 0 && "$(cat "$W/calls")" != *tee* ]]
}
check "nothing is written when it is chosen already" t_theme_there
t_theme_no() { setup --yes --no-packages --no-login-theme && [[ "$(cat "$W/calls")" == *--no-sddm-theme* && "$(cat "$W/calls")" != *tee* ]]; }
check "--no-login-theme leaves the login screen alone" t_theme_no
t_theme_update() {
  printf '#!/usr/bin/env bash\n' > "$W/bin/git"; chmod +x "$W/bin/git"
  setup --update; local rc=$?; rm "$W/bin/git"
  [[ $rc -eq 0 && "$out" == *"keeps the theme 'other'"* && "$(cat "$W/calls")" != *tee* ]]
}
check "an update does not change the login theme chosen since" t_theme_update
# Every program of this machine but nmtui, which an install from before it was used does not have.
mkdir "$W/no-nmtui"; find /usr/bin -maxdepth 1 ! -name nmtui ! -type d -exec ln -s -t "$W/no-nmtui" {} +
t_update_names() {
  printf '#!/usr/bin/env bash\n' > "$W/bin/git"; chmod +x "$W/bin/git"
  : > "$W/calls"
  out="$(env PATH="$W/bin:$W/no-nmtui" HOME="$W/home" XDG_DATA_HOME="$W/home/data" P3R_OS_RELEASE="$W/os-release" P3R_DRM_DIR="$W/drm" \
    P3R_SDDM_CONF_DIR="$W/conf" P3R_OSTREE_MARK="$W/ostree" "$SETUP" --update </dev/null 2>&1)"; local rc=$?; rm "$W/bin/git"
  [[ $rc -eq 0 && "$out" == *"new since you installed"*nmtui* ]]
}
check "an update names the programs that are new and not there" t_update_names
t_boot() {
  setup --yes --no-packages && [[ "$(cat "$W/calls")" != *limine* ]] || return 1
  setup --yes --no-packages --boot-menu && [[ "$(cat "$W/calls")" != *limine* && "$out" == *"no picture for the boot menu"* ]] || return 1
  mkdir -p "$D/boot"; echo room > "$D/boot/wallpaper.png"
  setup --yes --no-packages --boot-menu && [[ "$(cat "$W/calls")" == *"sudo $ROOT/scripts/install-limine-theme.sh --wallpaper $D/boot/wallpaper.png"* ]]
}
check "the boot menu is changed only with --boot-menu and with its picture" t_boot
exit $fail
