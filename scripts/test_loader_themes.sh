#!/usr/bin/env bash
# Tests for the rEFInd and GRUB boot menu installers. Works on temp copies only; never touches /boot or /etc.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REFIND="$ROOT/scripts/install-refind-theme.sh"
GRUB="$ROOT/scripts/install-grub-theme.sh"
fail=0
pass() { echo "PASS $1"; }
bad() { echo "FAIL $1"; fail=1; }

W="$(mktemp -d)"
trap 'rm -rf "$W"' EXIT

PIC="$W/wallpaper.png"
printf 'picture-bytes' > "$PIC"

# ---- rEFInd fixture
mkdir -p "$W/esp/EFI/refind"
cat > "$W/esp/EFI/refind/refind.conf" <<'EOF'
timeout 20
banner_scale noscale
#banner hostname.bmp
resolution max
EOF
REF_ORIG="$W/refind.orig"; cp "$W/esp/EFI/refind/refind.conf" "$REF_ORIG"

# 1. Install: picture copied, managed block present, old active banner_scale kept as a backup line
"$REFIND" --esp-dir "$W/esp" --wallpaper "$PIC" >/dev/null 2>&1
conf="$W/esp/EFI/refind/refind.conf"
if [[ -f "$W/esp/EFI/refind/p3r-boot.png" ]] \
  && grep -q '^banner p3r-boot.png$' "$conf" \
  && grep -q '^banner_scale fullscreen$' "$conf" \
  && grep -q '^# \[p3r-backup\] banner_scale noscale$' "$conf"; then
  pass "rEFInd: picture copied and block written"
else
  bad "rEFInd: picture copied and block written"
fi
cp "$conf" "$W/refind.once"

# 2. Idempotent: a second install gives the same file
"$REFIND" --esp-dir "$W/esp" --wallpaper "$PIC" >/dev/null 2>&1
cmp -s "$conf" "$W/refind.once" && pass "rEFInd: install twice is the same" || bad "rEFInd: install twice is the same"

# 3. Restore: byte-for-byte original
"$REFIND" --esp-dir "$W/esp" --restore >/dev/null 2>&1
cmp -s "$conf" "$REF_ORIG" && [[ ! -e "$W/esp/EFI/refind/p3r-boot.png" ]] \
  && pass "rEFInd: restore gives back the original byte for byte" || bad "rEFInd: restore gives back the original byte for byte"

# 4. Dry-run changes nothing
"$REFIND" --esp-dir "$W/esp" --wallpaper "$PIC" --dry-run >/dev/null 2>&1
cmp -s "$conf" "$REF_ORIG" && [[ ! -e "$W/esp/EFI/refind/p3r-boot.png" ]] \
  && pass "rEFInd: dry-run changes nothing" || bad "rEFInd: dry-run changes nothing"

# ---- GRUB fixture
mkdir -p "$W/etc" "$W/boot/grub"
cat > "$W/etc/grub" <<'EOF'
GRUB_DEFAULT=0
GRUB_TIMEOUT=5
GRUB_CMDLINE_LINUX_DEFAULT="quiet splash"
EOF
GRUB_ORIG="$W/grub.orig"; cp "$W/etc/grub" "$GRUB_ORIG"
REGEN_LOG="$W/regen.log"
REGEN="$W/regen.sh"
printf '#!/usr/bin/env bash\necho "$*" >> %q\n' "$REGEN_LOG" > "$REGEN"; chmod +x "$REGEN"

# 5. Install: variables set, picture copied next to grub.cfg, regeneration run once
"$GRUB" --grub-default "$W/etc/grub" --grub-dir "$W/boot/grub" --wallpaper "$PIC" \
  --regen-cmd "$REGEN" --resolution 1920x1080 >/dev/null 2>&1
if grep -q '^GRUB_BACKGROUND="[^"]*p3r-boot.png"$' "$W/etc/grub" \
  && grep -q '^GRUB_GFXMODE=1920x1080,auto$' "$W/etc/grub" \
  && grep -q '^GRUB_CMDLINE_LINUX_DEFAULT="quiet splash"$' "$W/etc/grub" \
  && [[ -f "$W/boot/grub/p3r-boot.png" ]] && [[ -f "$REGEN_LOG" ]] && [[ $(wc -l < "$REGEN_LOG") -eq 1 ]]; then
  pass "GRUB: settings written, picture copied, grub.cfg regenerated once"
else
  bad "GRUB: settings written, picture copied, grub.cfg regenerated once"
fi
cp "$W/etc/grub" "$W/grub.once"

# 6. Idempotent: second install has no duplicate block
"$GRUB" --grub-default "$W/etc/grub" --grub-dir "$W/boot/grub" --wallpaper "$PIC" \
  --regen-cmd "$REGEN" --resolution 1920x1080 >/dev/null 2>&1
cmp -s "$W/etc/grub" "$W/grub.once" && pass "GRUB: install twice is the same" || bad "GRUB: install twice is the same"

# 7. Restore: original back byte for byte, picture removed, regeneration run again
"$GRUB" --grub-default "$W/etc/grub" --grub-dir "$W/boot/grub" --regen-cmd "$REGEN" --restore >/dev/null 2>&1
cmp -s "$W/etc/grub" "$GRUB_ORIG" && [[ ! -e "$W/boot/grub/p3r-boot.png" ]] \
  && pass "GRUB: restore gives back the original byte for byte" || bad "GRUB: restore gives back the original byte for byte"

# 8. Dry-run: no file change and no regeneration
before=$(wc -l < "$REGEN_LOG")
"$GRUB" --grub-default "$W/etc/grub" --grub-dir "$W/boot/grub" --wallpaper "$PIC" \
  --regen-cmd "$REGEN" --dry-run >/dev/null 2>&1
cmp -s "$W/etc/grub" "$GRUB_ORIG" && [[ $(wc -l < "$REGEN_LOG") -eq $before ]] \
  && pass "GRUB: dry-run changes nothing and regenerates nothing" || bad "GRUB: dry-run changes nothing and regenerates nothing"

exit "$fail"
