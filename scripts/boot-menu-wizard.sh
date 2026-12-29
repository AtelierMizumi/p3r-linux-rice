#!/usr/bin/env bash
# Guided P3R boot menu installer. It finds the firmware, the EFI partition and the bootloader in use,
# shows every step, dry-runs the change, and only then installs after you say yes.
# Themes exist for Limine, rEFInd and GRUB. systemd-boot has no picture menu, so it is reported and left alone.
# usage: boot-menu-wizard.sh [--bootloader auto|limine|refind|grub|systemd-boot] [--esp-dir DIR]
#                            [--resolution WxH] [--yes]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
bootloader="auto"
esp_dir="/boot"
resolution=""
yes=0
firmware_dir="/sys/firmware/efi"
efibootmgr_cmd="efibootmgr"
installer_dir="$ROOT/scripts"
# Runs the installer as root. Tests set P3R_SUDO to empty so nothing needs a password.
sudo_cmd="${P3R_SUDO-sudo}"

usage() {
  cat >&2 <<'EOF'
usage: boot-menu-wizard.sh [--bootloader auto|limine|refind|grub|systemd-boot] [--esp-dir DIR]
                           [--resolution WxH] [--yes]
  --bootloader  auto (default) finds the loader; name one if the machine has several
  --esp-dir     the EFI system partition, /boot by default
  --resolution  the screen size of the Limine menu, for example 1920x1080
  --yes         do not ask before installing
EOF
  exit 2
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --bootloader) bootloader="${2:-}"; shift 2 ;;
    --esp-dir) esp_dir="${2:-}"; shift 2 ;;
    --resolution) resolution="${2:-}"; shift 2 ;;
    --yes|-y) yes=1; shift ;;
    --firmware-dir) firmware_dir="${2:-}"; shift 2 ;;
    --efibootmgr-cmd) efibootmgr_cmd="${2:-}"; shift 2 ;;
    --installer-dir) installer_dir="${2:-}"; shift 2 ;;
    -h|--help) usage ;;
    *) usage ;;
  esac
done

step() { printf '\n== Bước %s: %s\n' "$1" "$2"; }
die() { printf '\nDừng: %s\n' "$*" >&2; exit 1; }

# Loaders found in the firmware boot list and on the EFI partition, one per line.
detect_loaders() {
  local out found=()
  out="$("$efibootmgr_cmd" 2>/dev/null || true)"
  grep -qi 'limine' <<<"$out" && found+=(limine)
  grep -qiE 'systemd-boot|Linux Boot Manager' <<<"$out" && found+=(systemd-boot)
  grep -qi 'grub' <<<"$out" && found+=(grub)
  grep -qi 'refind' <<<"$out" && found+=(refind)
  if [[ -e "$esp_dir/limine/limine.conf" || -e "$esp_dir/limine.conf" ]]; then found+=(limine); fi
  if [[ -e "$esp_dir/EFI/refind/refind.conf" ]]; then found+=(refind); fi
  if [[ -e "$esp_dir/grub/grub.cfg" ]]; then found+=(grub); fi
  printf '%s\n' ${found[@]+"${found[@]}"} | sed '/^$/d' | sort -u
}

step 1 "Kiểm tra firmware"
[[ -d "$firmware_dir" ]] || die "máy không khởi động UEFI ($firmware_dir không có). Wizard chỉ cài cho UEFI."
echo "UEFI: có."

step 2 "Tìm phân vùng EFI"
[[ -d "$esp_dir" ]] || die "không thấy phân vùng EFI tại $esp_dir. Dùng --esp-dir để chỉ đúng chỗ."
echo "Phân vùng EFI: $esp_dir"

step 3 "Xác định bootloader"
if [[ "$bootloader" == auto ]]; then
  mapfile -t loaders < <(detect_loaders)
  case "${#loaders[@]}" in
    0) die "không tìm thấy bootloader nào được hỗ trợ. Chọn bằng --bootloader limine|refind|grub|systemd-boot." ;;
    1) bootloader="${loaders[0]}" ;;
    *) die "có nhiều bootloader: ${loaders[*]}. Chọn một bằng --bootloader." ;;
  esac
fi
echo "Bootloader: $bootloader"

step 4 "Kiểm tra hỗ trợ"
case "$bootloader" in
  limine) installer="$installer_dir/install-limine-theme.sh" ;;
  refind) installer="$installer_dir/install-refind-theme.sh" ;;
  grub) installer="$installer_dir/install-grub-theme.sh" ;;
  *)
    echo "$bootloader không có theme P3R (menu chỉ có chữ, không có ảnh). Không có gì bị thay đổi."
    exit 0 ;;
esac
echo "$bootloader có theme P3R: tiếp tục."

step 5 "Kiểm tra ảnh boot"
wallpaper="$HOME/.local/share/p3r-desktop/boot/wallpaper.png"
[[ -f "$wallpaper" ]] || die "chưa có ảnh boot tại $wallpaper. Chạy scripts/build-boot.py trước."
echo "Ảnh: $wallpaper"

# Arguments for this loader's installer. Each one installs the same picture from step 5.
loader_args() {
  case "$bootloader" in
    limine) args=(--esp-dir "$esp_dir") ;;
    refind) args=(--esp-dir "$esp_dir" --wallpaper "$wallpaper") ;;
    grub) args=(--grub-dir "$esp_dir/grub" --wallpaper "$wallpaper") ;;
  esac
  [[ -z "$resolution" ]] || args+=(--resolution "$resolution")
}

step 6 "Xem trước thay đổi (không ghi gì)"
loader_args
${sudo_cmd:+"$sudo_cmd"} "$installer" --dry-run "${args[@]}" || die "xem trước thất bại, không cài."

step 7 "Xác nhận"
if [[ "$yes" -eq 0 ]]; then
  read -rp "Cài boot menu P3R ($bootloader) lên $esp_dir? [y/N] " answer
  [[ "$answer" == [yY]* ]] || { echo "Đã hủy. Không có gì bị thay đổi."; exit 0; }
fi

step 8 "Cài đặt"
loader_args
${sudo_cmd:+"$sudo_cmd"} "$installer" "${args[@]}"

step 9 "Gỡ và trả lại như cũ (khi cần)"
case "$bootloader" in
  limine) echo "sudo $installer_dir/uninstall-limine-theme.sh" ;;
  refind) echo "sudo $installer_dir/install-refind-theme.sh --esp-dir $esp_dir --restore" ;;
  grub) echo "sudo $installer_dir/install-grub-theme.sh --grub-dir $esp_dir/grub --restore" ;;
esac
