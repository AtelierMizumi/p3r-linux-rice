#!/usr/bin/env bash
# Automated shell tests for the P3R Limine 12 theme, installer, and uninstaller.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
W="$(mktemp -d)"
trap 'rm -rf "$W"' EXIT
fail=0

pass() { echo "PASS $1"; }
bad() { echo "FAIL $1"; fail=1; }

THEME_CONF="$ROOT/limine/p3r-limine-theme.conf"
INSTALL="$ROOT/scripts/install-limine-theme.sh"
UNINSTALL="$ROOT/scripts/uninstall-limine-theme.sh"

# 1. Theme template: every key is one Limine 12 knows, and the picture is not covered by a box
KNOWN=' wallpaper wallpaper_style backdrop interface_branding interface_help_hidden interface_help_colour interface_help_colour_bright term_background term_foreground term_palette term_palette_bright term_font_scale term_margin term_margin_gradient '
unknown=""
while IFS= read -r key; do [[ "$KNOWN" == *" $key "* ]] || unknown+="$key "; done < <(sed -n 's/^\([a-z_]*\):.*/\1/p' "$THEME_CONF")
if [[ -z "$unknown" ]] \
  && grep -q '^wallpaper: boot():/limine/p3r-wallpaper.png$' "$THEME_CONF" \
  && grep -q '^term_background: ff000000$' "$THEME_CONF" \
  && grep -q '^term_font_scale: 2x2$' "$THEME_CONF"; then
  pass "theme template is valid"
else
  bad "theme template is valid (unknown keys: $unknown)"
fi

# The picture build-boot.py made for this user
export HOME="$W/home"; unset SUDO_USER
mkdir -p "$HOME/.local/share/p3r-desktop/boot"
printf 'boot-picture' > "$HOME/.local/share/p3r-desktop/boot/wallpaper.png"

# Build realistic fixture Limine ESP + config + enrollment files
mkdir -p "$W/esp/limine" "$W/etc/default"
cat > "$W/limine.conf" <<'EOF'
timeout: 5
wallpaper: boot():/old-cachyos.png
term_background: 000000
term_background_bright: ffffff
interface_help_color: 00ff00
term_font: boot():/old.f16
interface_rotation: 0
remember_last_entry: no

/CachyOS Linux
    protocol: linux
    path: boot():/vmlinuz-linux-cachyos
    cmdline: rd.luks.uuid=c18f5746-7e1c-49d8-9efe-6432a0babc70 root=/dev/mapper/luks-c18f5746-7e1c-49d8-9efe-6432a0babc70 rw
    module_path: boot():/initramfs-linux-cachyos.img

/+Snapshots
    //2026-12-01_10:00:00
        protocol: linux
        path: boot():/vmlinuz-linux-cachyos
        cmdline: rootflags=subvol=/@snapshots/1/snapshot rw
EOF
cp "$W/limine.conf" "$W/limine.conf.baseline"
sed -n '/^\//,$p' "$W/limine.conf.baseline" > "$W/entries.baseline"

cat > "$W/etc/default/limine" <<'EOF'
ESP_PATH="/boot"
ENABLE_ENROLL_LIMINE_CONFIG=no
EOF
cat > "$W/etc/limine-entry-tool.conf" <<'EOF'
#ENABLE_ENROLL_LIMINE_CONFIG=no
EOF

cat > "$W/stub-enroll" <<'X'
#!/usr/bin/env bash
echo "enrolled" >> "${ENROLL_LOG:?}"
exit 0
X
chmod +x "$W/stub-enroll"

if [[ -x "$INSTALL" && -x "$UNINSTALL" ]]; then
  orig_hash="$(sha256sum "$W/limine.conf" | awk '{print $1}')"

  # 2. --dry-run writes nothing
  if "$INSTALL" --dry-run --esp-dir "$W/esp" --limine-conf "$W/limine.conf" \
    --default-limine "$W/etc/default/limine" --entry-tool-conf "$W/etc/limine-entry-tool.conf" \
    --enroll-bin "$W/stub-enroll" >/dev/null 2>&1 \
    && [[ "$(sha256sum "$W/limine.conf" | awk '{print $1}')" == "$orig_hash" ]] \
    && [[ ! -e "$W/esp/limine/p3r-wallpaper.png" && ! -e "$W/limine.conf.p3r-orig" ]]; then
    pass "install-limine-theme --dry-run writes nothing"
  else
    bad "install-limine-theme --dry-run writes nothing"
  fi

  # 3. Install into fixture ESP/config, preserving boot entries verbatim and timeout: 5
  ENROLL_LOG="$W/enroll1.log" "$INSTALL" --esp-dir "$W/esp" --limine-conf "$W/limine.conf" \
    --default-limine "$W/etc/default/limine" --entry-tool-conf "$W/etc/limine-entry-tool.conf" \
    --enroll-bin "$W/stub-enroll" >/dev/null 2>&1; rc=$?
  sed -n '/^\//,$p' "$W/limine.conf" > "$W/entries.after1"
  if [[ $rc -eq 0 && "$(cat "$W/esp/limine/p3r-wallpaper.png")" == boot-picture && -f "$W/limine.conf.p3r-orig" ]] \
    && grep -q '^# BEGIN p3r-desktop-fresh limine theme$' "$W/limine.conf" \
    && grep -q '^timeout: 5$' "$W/limine.conf" \
    && grep -q '^# \[p3r-backup\] wallpaper: boot():/old-cachyos.png$' "$W/limine.conf" \
    && cmp -s "$W/entries.baseline" "$W/entries.after1" \
    && [[ ! -e "$W/enroll1.log" ]]; then
    pass "install-limine-theme patches header only and preserves boot entries verbatim"
  else
    bad "install-limine-theme patches header only and preserves boot entries verbatim (rc=$rc)"
  fi

  # A key of another theme that ours does not name would still colour the menu. What is no theme stays.
  if ! sed -n '/^# END p3r/,/^\//p' "$W/limine.conf" | grep -qE '^(term_|interface_(help|branding)|wallpaper|backdrop)' \
    && grep -q '^# \[p3r-backup\] term_background_bright: ffffff$' "$W/limine.conf" \
    && grep -q '^interface_rotation: 0$' "$W/limine.conf" && grep -q '^remember_last_entry: no$' "$W/limine.conf"; then
    pass "install-limine-theme puts every key of an older theme aside, and only those"
  else
    bad "install-limine-theme puts every key of an older theme aside, and only those"
  fi

  # 4. Idempotent second install with --timeout 3 --resolution 1920x1080 + --wallpaper custom.jpg
  printf 'fake-jpg' > "$W/custom.jpg"
  sed -i 's/ENABLE_ENROLL_LIMINE_CONFIG=no/ENABLE_ENROLL_LIMINE_CONFIG=yes/' "$W/etc/default/limine"
  ENROLL_LOG="$W/enroll2.log" "$INSTALL" --esp-dir "$W/esp" --limine-conf "$W/limine.conf" \
    --default-limine "$W/etc/default/limine" --entry-tool-conf "$W/etc/limine-entry-tool.conf" \
    --enroll-bin "$W/stub-enroll" --timeout 3 --resolution 1920x1080 --wallpaper "$W/custom.jpg" >/dev/null 2>&1; rc=$?
  sed -n '/^\//,$p' "$W/limine.conf" > "$W/entries.after2"
  begin_cnt="$(grep -c '^# BEGIN p3r-desktop-fresh limine theme$' "$W/limine.conf")"
  if [[ $rc -eq 0 && "$begin_cnt" -eq 1 && -f "$W/esp/limine/p3r-wallpaper.jpg" ]] \
    && grep -q '^wallpaper: boot():/limine/p3r-wallpaper.jpg$' "$W/limine.conf" \
    && grep -q '^interface_resolution: 1920x1080$' "$W/limine.conf" \
    && grep -q '^timeout: 3$' "$W/limine.conf" \
    && ! grep -q '\[p3r-backup\].*\[p3r-backup\]' "$W/limine.conf" \
    && cmp -s "$W/entries.baseline" "$W/entries.after2" \
    && [[ -s "$W/enroll2.log" ]]; then
    pass "install-limine-theme is idempotent applies overrides and calls enroll when enabled"
  else
    bad "install-limine-theme is idempotent applies overrides and calls enroll when enabled (rc=$rc)"
  fi

  # The packages read drop-ins too. A changed config whose hash is not enrolled again may not boot.
  mkdir -p "$W/etc/limine-entry-tool.d"; echo 'ENABLE_ENROLL_LIMINE_CONFIG=yes' > "$W/etc/limine-entry-tool.d/10-enroll.conf"
  ENROLL_LOG="$W/enroll-dropin.log" "$INSTALL" --esp-dir "$W/esp" --limine-conf "$W/limine.conf" --default-limine "$W/none" \
    --entry-tool-conf "$W/etc/limine-entry-tool.conf" --enroll-bin "$W/stub-enroll" >/dev/null 2>&1
  ENROLL_LOG="$W/enroll-dropin2.log" "$UNINSTALL" --dry-run --esp-dir "$W/esp" --limine-conf "$W/limine.conf" --default-limine "$W/none" \
    --entry-tool-conf "$W/etc/limine-entry-tool.conf" --enroll-bin "$W/stub-enroll" > "$W/un.log" 2>&1
  if [[ -s "$W/enroll-dropin.log" ]] && grep -q 'stub-enroll' "$W/un.log"; then
    pass "enrolling asked for in a drop-in is done"
  else
    bad "enrolling asked for in a drop-in is done"
  fi
  rm "$W/etc/limine-entry-tool.d/10-enroll.conf"

  # Nothing may be changed when there is no picture, or when it is a link: root would copy what it points at to /boot.
  before="$(find "$W/esp" "$W/limine.conf" -type f -exec sha256sum {} +)"
  refused=1
  for kind in missing link; do
    rm "$HOME/.local/share/p3r-desktop/boot/wallpaper.png"
    [[ "$kind" == missing ]] || ln -s /etc/passwd "$HOME/.local/share/p3r-desktop/boot/wallpaper.png"
    ! "$INSTALL" --esp-dir "$W/esp" --limine-conf "$W/limine.conf" --default-limine "$W/none" --entry-tool-conf "$W/none" >/dev/null 2>&1 || refused=0
    printf 'boot-picture' > "$W/pic"; rm -f "$HOME/.local/share/p3r-desktop/boot/wallpaper.png"; mv "$W/pic" "$HOME/.local/share/p3r-desktop/boot/wallpaper.png"
  done
  if [[ "$refused" -eq 1 && "$(find "$W/esp" "$W/limine.conf" -type f -exec sha256sum {} +)" == "$before" ]]; then
    pass "install-limine-theme changes nothing without a picture or with a link"
  else
    bad "install-limine-theme changes nothing without a picture or with a link"
  fi

  # 5. Uninstall restores original limine.conf byte-for-byte
  ENROLL_LOG="$W/enroll3.log" "$UNINSTALL" --esp-dir "$W/esp" --limine-conf "$W/limine.conf" \
    --default-limine "$W/etc/default/limine" --entry-tool-conf "$W/etc/limine-entry-tool.conf" \
    --enroll-bin "$W/stub-enroll" >/dev/null 2>&1; rc=$?
  if [[ $rc -eq 0 ]] \
    && cmp -s "$W/limine.conf.baseline" "$W/limine.conf" \
    && [[ ! -e "$W/esp/limine/p3r-wallpaper.png" && ! -e "$W/esp/limine/p3r-wallpaper.jpg" ]] \
    && [[ -s "$W/enroll3.log" ]]; then
    pass "uninstall-limine-theme restores original limine.conf byte-for-byte"
  else
    bad "uninstall-limine-theme restores original limine.conf byte-for-byte (rc=$rc)"
  fi
else
  bad "install-limine-theme.sh or uninstall-limine-theme.sh missing or not executable"
fi

exit $fail
