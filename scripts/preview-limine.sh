#!/usr/bin/env bash
# Shows the boot menu as the real Limine draws it: installs the theme into a throw-away EFI folder and boots that in QEMU.
# Touches neither /boot nor sudo. usage: preview-limine.sh [OUT.png] [WALLPAPER]
# KEYS="down down" presses keys first (without one the countdown shows), SNAPSHOTS=12 lists that many.
# Needs qemu, OVMF (edk2-ovmf) and limine. SECONDS_TO_BOOT (default 14) is how long it waits before the picture is taken.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="$(realpath -m "${1:-$ROOT/out/limine-preview-1080p.png}")"
ovmf="${OVMF_DIR:-/usr/share/edk2/x64}"
loader="${LIMINE_EFI:-/usr/share/limine/BOOTX64.EFI}"
for f in "$ovmf/OVMF_CODE.4m.fd" "$ovmf/OVMF_VARS.4m.fd" "$loader"; do [[ -f "$f" ]] || { echo "error: $f is missing" >&2; exit 1; }; done
command -v qemu-system-x86_64 >/dev/null || { echo "error: qemu-system-x86_64 is missing" >&2; exit 1; }

tmp="$(mktemp -d)"; pid=""
trap '[[ -z "$pid" ]] || kill "$pid" 2>/dev/null || true; rm -rf -- "$tmp"' EXIT
mkdir -p "$tmp/esp/EFI/BOOT" "$(dirname "$out")"
cp "$loader" "$tmp/esp/EFI/BOOT/BOOTX64.EFI"
cp "$ovmf/OVMF_VARS.4m.fd" "$tmp/vars.fd"
cat > "$tmp/esp/limine.conf" <<'E'
timeout: 60
default_entry: 2
term_background_bright: ffffff
term_font_spacing: 4

/+CachyOS
    //linux-cachyos
        comment: 7.4.0-3-cachyos
        protocol: linux
        path: boot():/vmlinuz
    //linux-cachyos-lts
        protocol: linux
        path: boot():/vmlinuz
    //+Snapshots
E
for ((n = 1; n <= ${SNAPSHOTS:-1}; n++)); do
  printf '        ///%d | 2026-12-29 13:%02d:00 | timeline\n            protocol: linux\n            path: boot():/vmlinuz\n' "$n" "$n"
done >> "$tmp/esp/limine.conf"
cat >> "$tmp/esp/limine.conf" <<'E'

/Windows Boot Manager
    protocol: efi
    path: boot():/windows.efi
E
"$ROOT/scripts/install-limine-theme.sh" --esp-dir "$tmp/esp" --resolution 1920x1080 --default-limine "$tmp/none" --entry-tool-conf "$tmp/none" \
  ${2:+--wallpaper "$2"} >/dev/null

qemu-system-x86_64 -machine q35 -m 512 -display none -nic none -vga none -device VGA,xres=1920,yres=1080,vgamem_mb=32 \
  -drive if=pflash,format=raw,readonly=on,file="$ovmf/OVMF_CODE.4m.fd" -drive if=pflash,format=raw,file="$tmp/vars.fd" \
  -drive file=fat:rw:"$tmp/esp",format=raw -qmp unix:"$tmp/qmp",server,nowait >"$tmp/log" 2>&1 & pid=$!
python3 - "$tmp/qmp" "$out" "${SECONDS_TO_BOOT:-14}" ${KEYS:-} <<'P' || { cat "$tmp/log" >&2; exit 1; }
import json, socket, sys, time
for _ in range(50):
    s = socket.socket(socket.AF_UNIX)
    try: s.connect(sys.argv[1]); break
    except OSError: time.sleep(.1)
else: sys.exit("error: QEMU did not start")
f = s.makefile("rw"); f.readline()
def call(name, **args):
    f.write(json.dumps({"execute": name, "arguments": args}) + "\n"); f.flush()
    while True:
        r = json.loads(f.readline())
        if "error" in r: sys.exit(f"error: {r['error']['desc']}")
        if "return" in r: return
call("qmp_capabilities")
time.sleep(float(sys.argv[3]))
for key in sys.argv[4:]:
    call("send-key", keys=[{"type": "qcode", "data": key}])
    time.sleep(.6)
call("screendump", filename=sys.argv[2], format="png")
call("quit")
P
wait "$pid" || true; pid=""
echo "wrote $out"
