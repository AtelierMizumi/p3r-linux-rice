#!/usr/bin/env bash
# Automated shell tests for the P3R Limine 12 theme generator, installer, and uninstaller.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
W="$(mktemp -d)"
trap 'rm -rf "$W"' EXIT
fail=0

pass() { echo "PASS $1"; }
bad() { echo "FAIL $1"; fail=1; }

RENDER="$ROOT/scripts/render-limine-wallpaper.py"
THEME_CONF="$ROOT/limine/p3r-limine-theme.conf"
INSTALL="$ROOT/scripts/install-limine-theme.sh"
UNINSTALL="$ROOT/scripts/uninstall-limine-theme.sh"

# 1. Wallpaper + mockup generator + theme template
if python3 "$RENDER" --out "$W/wp.png" --mockup "$W/mk.png" >/dev/null 2>&1 \
  && python3 -c "from PIL import Image; assert Image.open('$W/wp.png').size == (1920, 1080); assert Image.open('$W/mk.png').size == (1920, 1080)" \
  && grep -q '^wallpaper: boot():/limine/p3r-wallpaper.png$' "$THEME_CONF" \
  && grep -q '^remember_last_entry: yes$' "$THEME_CONF"; then
  pass "render-limine-wallpaper generates 1920x1080 PNGs and template is valid"
else
  bad "render-limine-wallpaper generates 1920x1080 PNGs and template is valid"
fi

# Build realistic fixture Limine ESP + config + enrollment files
mkdir -p "$W/esp/limine" "$W/etc/default"
cat > "$W/limine.conf" <<'EOF'
timeout: 5
wallpaper: boot():/old-cachyos.png
term_background: 000000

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
  if [[ $rc -eq 0 && -f "$W/esp/limine/p3r-wallpaper.png" && -f "$W/limine.conf.p3r-orig" ]] \
    && grep -q '^# BEGIN p3r-desktop-fresh limine theme$' "$W/limine.conf" \
    && grep -q '^timeout: 5$' "$W/limine.conf" \
    && grep -q '^# \[p3r-backup\] wallpaper: boot():/old-cachyos.png$' "$W/limine.conf" \
    && cmp -s "$W/entries.baseline" "$W/entries.after1" \
    && [[ ! -e "$W/enroll1.log" ]]; then
    pass "install-limine-theme patches header only and preserves boot entries verbatim"
  else
    bad "install-limine-theme patches header only and preserves boot entries verbatim (rc=$rc)"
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
