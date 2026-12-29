#!/usr/bin/env bash
# P3R boot menu for GRUB. Adds a managed block to /etc/default/grub (background picture and mode),
# copies the picture next to grub.cfg, and regenerates grub.cfg. --restore removes both and regenerates again.
# usage: install-grub-theme.sh [--grub-default PATH] [--grub-dir DIR] [--wallpaper PATH] [--resolution WxH]
#                              [--regen-cmd CMD] [--dry-run] [--restore]
set -euo pipefail

grub_default="/etc/default/grub"
grub_dir="/boot/grub"
wallpaper=""
resolution=""
regen_cmd=""
dry_run=0
restore=0

usage() {
  cat >&2 <<'EOF'
usage: install-grub-theme.sh [--grub-default PATH] [--grub-dir DIR] [--wallpaper PATH] [--resolution WxH]
                             [--regen-cmd CMD] [--dry-run] [--restore]
EOF
  exit 2
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --grub-default) grub_default="${2:-}"; shift 2 ;;
    --grub-dir) grub_dir="${2:-}"; shift 2 ;;
    --wallpaper) wallpaper="${2:-}"; shift 2 ;;
    --resolution) resolution="${2:-}"; shift 2 ;;
    --regen-cmd) regen_cmd="${2:-}"; shift 2 ;;
    --dry-run) dry_run=1; shift ;;
    --restore) restore=1; shift ;;
    -h|--help) usage ;;
    *) usage ;;
  esac
done

[[ -n "$regen_cmd" ]] || regen_cmd="grub-mkconfig -o $grub_dir/grub.cfg"
pic_dest="$grub_dir/p3r-boot.png"
[[ -f "$grub_default" ]] || { echo "error: $grub_default not found" >&2; exit 1; }

if [[ "$restore" -eq 1 ]]; then
  if [[ "$dry_run" -eq 1 ]]; then
    echo "[dry-run] remove the P3R block from $grub_default, delete $pic_dest, run: $regen_cmd"
    exit 0
  fi
  [[ -e "$grub_default.p3r-orig" ]] || echo "note: no $grub_default.p3r-orig; only the P3R block is removed" >&2
  python3 - "$grub_default" <<'PY'
import sys
path = sys.argv[1]
BEGIN = "# BEGIN p3r-desktop-fresh boot menu"
END = "# END p3r-desktop-fresh boot menu"
out, inside = [], False
for ln in open(path, encoding="utf-8").read().splitlines(keepends=True):
    s = ln.rstrip("\r\n")
    if s == BEGIN:
        inside = True; continue
    if s == END:
        inside = False; continue
    if not inside:
        out.append(ln)
open(path, "w", encoding="utf-8").write("".join(out))
PY
  rm -f "$pic_dest"
  $regen_cmd
  echo "P3R GRUB theme removed from $grub_default and grub.cfg regenerated."
  exit 0
fi

[[ -n "$wallpaper" ]] || { echo "error: --wallpaper is required" >&2; exit 2; }
[[ -f "$wallpaper" && ! -L "$wallpaper" ]] || { echo "error: picture not found or a link: $wallpaper" >&2; exit 1; }
case "${wallpaper,,}" in
  *.png|*.jpg|*.jpeg|*.tga) ;;
  *) echo "error: GRUB reads only PNG, JPG or TGA pictures: $wallpaper" >&2; exit 2 ;;
esac
if [[ -n "$resolution" && ! "$resolution" =~ ^[0-9]+x[0-9]+$ ]]; then
  echo "error: --resolution must be WxH (got $resolution)" >&2; exit 2
fi

gfx_line=""
[[ -z "$resolution" ]] || gfx_line="GRUB_GFXMODE=$resolution,auto"

if [[ "$dry_run" -eq 1 ]]; then
  echo "[dry-run] copy $wallpaper -> $pic_dest"
  echo "[dry-run] write managed block (GRUB_BACKGROUND=$pic_dest${gfx_line:+, $gfx_line}) into $grub_default"
  echo "[dry-run] run: $regen_cmd"
  exit 0
fi

install -m 0644 "$wallpaper" "$pic_dest"
[[ -e "$grub_default.p3r-orig" ]] || cp -a "$grub_default" "$grub_default.p3r-orig"

python3 - "$grub_default" "$pic_dest" "$gfx_line" <<'PY'
import os, stat, sys, tempfile
path, pic, gfx = sys.argv[1:4]
BEGIN = "# BEGIN p3r-desktop-fresh boot menu"
END = "# END p3r-desktop-fresh boot menu"
out, inside = [], False
for ln in open(path, encoding="utf-8").read().splitlines(keepends=True):
    s = ln.rstrip("\r\n")
    if s == BEGIN:
        inside = True; continue
    if s == END:
        inside = False; continue
    if not inside:
        out.append(ln)
body = "".join(out)
if body and not body.endswith("\n"):
    body += "\n"
block = [BEGIN, f'GRUB_BACKGROUND="{pic}"']
if gfx:
    block.append(gfx)
block.append(END)
new_text = body + "\n".join(block) + "\n"

mode = stat.S_IMODE(os.stat(path).st_mode)
fd, tmp = tempfile.mkstemp(prefix=".grub.", dir=os.path.dirname(os.path.abspath(path)))
try:
    with os.fdopen(fd, "w", encoding="utf-8") as f:
        f.write(new_text)
    os.chmod(tmp, mode)
    os.replace(tmp, path)
except Exception:
    if os.path.exists(tmp):
        os.unlink(tmp)
    raise
PY

$regen_cmd
echo "P3R GRUB theme installed ($grub_default); grub.cfg regenerated. Undo: $0 --restore --grub-default $grub_default --grub-dir $grub_dir"
