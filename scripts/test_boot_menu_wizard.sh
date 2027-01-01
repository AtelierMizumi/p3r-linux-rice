#!/usr/bin/env bash
# Tests for scripts/boot-menu-wizard.sh: detection, refusals, and the confirm step. No sudo, no real /boot.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WIZARD="$ROOT/scripts/boot-menu-wizard.sh"
fail=0
pass() { echo "PASS $1"; }
bad() { echo "FAIL $1"; fail=1; }

W="$(mktemp -d)"
trap 'rm -rf "$W"' EXIT

# Fakes: efibootmgr prints $W/efi.txt, the installer only logs its arguments.
mkdir -p "$W/fw" "$W/esp/limine" "$W/empty" "$W/home/.local/share/p3r-desktop/boot"
printf 'picture' > "$W/home/.local/share/p3r-desktop/boot/wallpaper.png"
printf 'timeout: 5\n' > "$W/esp/limine/limine.conf"
cat > "$W/efibootmgr" <<EOF
#!/usr/bin/env bash
cat "$W/efi.txt"
EOF
chmod +x "$W/efibootmgr"
mkdir -p "$W/bin"
for name in install-limine-theme.sh install-refind-theme.sh install-grub-theme.sh; do
  cat > "$W/bin/$name" <<EOF
#!/usr/bin/env bash
echo "$name \$*" >> "$W/installer.log"
EOF
  chmod +x "$W/bin/$name"
done

LIMINE_EFI='BootCurrent: 0004
BootOrder: 0004,0001
Boot0001* Windows Boot Manager	HD(1,GPT)/\EFI\Microsoft\Boot\bootmgfw.efi
Boot0004* Limine	HD(1,GPT)/\EFI\limine\limine_x64.efi'
SDBOOT_EFI='BootOrder: 0002
Boot0002* Linux Boot Manager	HD(1,GPT)/\EFI\systemd\systemd-bootx64.efi'
TWO_EFI="$LIMINE_EFI
Boot0002* Linux Boot Manager	HD(1,GPT)/\\EFI\\systemd\\systemd-bootx64.efi"
NONE_EFI='BootOrder: 0001
Boot0001* Windows Boot Manager	HD(1,GPT)/\EFI\Microsoft\Boot\bootmgfw.efi'

# run NAME EXPECT_EXIT ARGS... ; env: EFI (text), FW (firmware dir), ANSWER (stdin), WALL (1 to drop the picture)
run() {
  local name="$1" want="$2"; shift 2
  printf '%s\n' "${EFI:-$LIMINE_EFI}" > "$W/efi.txt"
  rm -f "$W/installer.log"
  local fw="${FW-$W/fw}"
  [[ "${WALL:-1}" == 1 ]] || rm -f "$W/home/.local/share/p3r-desktop/boot/wallpaper.png"
  out="$(printf '%s' "${ANSWER:-}" | HOME="$W/home" P3R_SUDO="" \
    bash "$WIZARD" --firmware-dir "$fw" --efibootmgr-cmd "$W/efibootmgr" --installer-dir "$W/bin" \
    --esp-dir "${ESP:-$W/esp}" "$@" 2>&1)"
  code=$?
  [[ "${WALL:-1}" == 1 ]] || printf 'picture' > "$W/home/.local/share/p3r-desktop/boot/wallpaper.png"
  if [[ "$code" -eq "$want" ]]; then pass "$name"; else bad "$name (exit $code, want $want): $out"; fi
}

# 1. Limine is detected alone: the wizard dry-runs the installer, then installs once confirmed
run "limine detected and installed with --yes" 0 --yes
grep -q '^install-limine-theme.sh --dry-run' "$W/installer.log" && grep -q -- "--esp-dir $W/esp" "$W/installer.log" \
  && [[ $(wc -l < "$W/installer.log") -eq 2 ]] \
  && pass "wizard dry-runs, then installs" || bad "wizard dry-runs, then installs ($(cat "$W/installer.log" 2>/dev/null))"

# 2. Only systemd-boot: nothing is changed and the user is told why
ESP="$W/empty" EFI="$SDBOOT_EFI" run "systemd-boot only is reported, nothing installed" 0 --yes
[[ ! -e "$W/installer.log" ]] && grep -q 'systemd-boot' <<<"$out" \
  && pass "systemd-boot: no installer call, message names it" || bad "systemd-boot: no installer call, message names it"

# 3. Two loaders and no choice: stop and ask for --bootloader
EFI="$TWO_EFI" run "two loaders without a choice stops" 1 --yes
grep -q -- '--bootloader' <<<"$out" && pass "two loaders: message asks for --bootloader" || bad "two loaders: message asks for --bootloader"

# 4. Two loaders with an explicit choice: go ahead with Limine
EFI="$TWO_EFI" run "explicit --bootloader limine breaks the tie" 0 --yes --bootloader limine

# 5. No loader at all
ESP="$W/empty" EFI="$NONE_EFI" run "no supported loader stops" 1 --yes

# 6. BIOS machine (no efi firmware dir): stop before touching anything
FW="$W/no-such-dir" run "BIOS machine stops" 1 --yes

# 7. Picture missing: stop and point at build-boot.py
WALL=0 run "missing picture points at build-boot.py" 1 --yes
grep -q 'build-boot.py' <<<"$out" && pass "missing picture: hint names build-boot.py" || bad "missing picture: hint names build-boot.py"

# 8. Refusing at the prompt changes nothing (only the dry-run is shown)
ANSWER="n
" run "answer n at the prompt leaves the system alone" 0
[[ $(wc -l < "$W/installer.log") -eq 1 ]] && grep -q -- '--dry-run' "$W/installer.log" \
  && pass "answer n: only the dry-run happened" || bad "answer n: only the dry-run happened"

# 9. rEFInd found in the firmware list: its installer gets the picture
REFIND_EFI='BootOrder: 0005
Boot0005* rEFInd Boot Manager	HD(1,GPT)/\EFI\refind\refind_x64.efi'
ESP="$W/empty" EFI="$REFIND_EFI" run "refind detected and installed with --yes" 0 --yes
grep -q "^install-refind-theme.sh --dry-run --esp-dir $W/empty --wallpaper $W/home" "$W/installer.log" \
  && grep -q '^install-refind-theme.sh --esp-dir' "$W/installer.log" \
  && pass "refind: dry-run then install with the picture" || bad "refind: dry-run then install with the picture"

# 10. GRUB installed into its folder under the ESP
mkdir -p "$W/esp2/grub" && : > "$W/esp2/grub/grub.cfg"
ESP="$W/esp2" EFI="$NONE_EFI" run "grub installed with --yes" 0 --yes --bootloader grub
grep -q "^install-grub-theme.sh --dry-run --grub-dir $W/esp2/grub" "$W/installer.log" \
  && pass "grub: dry-run then install into the grub folder" || bad "grub: dry-run then install into the grub folder"

exit "$fail"
