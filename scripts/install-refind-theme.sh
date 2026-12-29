#!/usr/bin/env bash
# P3R boot menu for rEFInd. Adds a managed block to refind.conf that shows the picture full screen.
# Touches only that block and the picture file. --restore takes both back out, and the rest of refind.conf stays as it was.
# usage: install-refind-theme.sh [--esp-dir DIR] [--refind-dir DIR] [--wallpaper PATH] [--dry-run] [--restore]
set -euo pipefail

esp_dir="/boot"
refind_dir=""
wallpaper=""
dry_run=0
restore=0

usage() {
  cat >&2 <<'EOF'
usage: install-refind-theme.sh [--esp-dir DIR] [--refind-dir DIR] [--wallpaper PATH] [--dry-run] [--restore]
EOF
  exit 2
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --esp-dir) esp_dir="${2:-}"; shift 2 ;;
    --refind-dir) refind_dir="${2:-}"; shift 2 ;;
    --wallpaper) wallpaper="${2:-}"; shift 2 ;;
    --dry-run) dry_run=1; shift ;;
    --restore) restore=1; shift ;;
    -h|--help) usage ;;
    *) usage ;;
  esac
done

[[ -n "$refind_dir" ]] || refind_dir="$esp_dir/EFI/refind"
conf="$refind_dir/refind.conf"
pic_dest="$refind_dir/p3r-boot.png"
[[ -f "$conf" ]] || { echo "error: refind.conf not found at $conf" >&2; exit 1; }

if [[ "$restore" -eq 1 ]]; then
  if [[ "$dry_run" -eq 1 ]]; then
    echo "[dry-run] remove the P3R block from $conf and $pic_dest"
    exit 0
  fi
  python3 - "$conf" restore <<'PY'
import os, sys
conf_path, mode = sys.argv[1:3]
BEGIN = "# BEGIN p3r-desktop-fresh boot menu"
END = "# END p3r-desktop-fresh boot menu"
BACKUP = "# [p3r-backup] "
out, inside = [], False
text = open(conf_path, encoding="utf-8").read().splitlines(keepends=True)
for ln in text:
    s = ln.rstrip("\r\n")
    if s == BEGIN:
        inside = True; continue
    if s == END:
        inside = False; continue
    if inside:
        continue
    out.append(ln[len(BACKUP):] if ln.startswith(BACKUP) else ln)
open(conf_path, "w", encoding="utf-8").write("".join(out))
PY
  rm -f "$pic_dest"
  echo "P3R rEFInd theme removed from $conf."
  exit 0
fi

[[ -n "$wallpaper" ]] || { echo "error: --wallpaper is required" >&2; exit 2; }
[[ -f "$wallpaper" && ! -L "$wallpaper" ]] || { echo "error: picture not found or a link: $wallpaper" >&2; exit 1; }

if [[ "$dry_run" -eq 1 ]]; then
  echo "[dry-run] copy $wallpaper -> $pic_dest"
  echo "[dry-run] write managed block (banner p3r-boot.png, banner_scale fullscreen) into $conf"
  exit 0
fi

install -m 0644 "$wallpaper" "$pic_dest"
[[ -e "$conf.p3r-orig" ]] || cp -a "$conf" "$conf.p3r-orig"

python3 - "$conf" <<'PY'
import os, re, stat, sys, tempfile
conf_path = sys.argv[1]
BEGIN = "# BEGIN p3r-desktop-fresh boot menu"
END = "# END p3r-desktop-fresh boot menu"
BACKUP = "# [p3r-backup] "
BLOCK = [BEGIN, "banner p3r-boot.png", "banner_scale fullscreen", END]
MANAGED = re.compile(r"^\s*(banner|banner_scale)\s")

text = open(conf_path, encoding="utf-8").read()
out, inside = [], False
for ln in text.splitlines(keepends=True):
    s = ln.rstrip("\r\n")
    if s == BEGIN:
        inside = True; continue
    if s == END:
        inside = False; continue
    if inside:
        continue
    out.append(ln[len(BACKUP):] if ln.startswith(BACKUP) else ln)
# Active banner lines would fight the block: keep them as a backup comment.
final = [(BACKUP + ln) if MANAGED.match(ln) and not ln.lstrip().startswith("#") else ln for ln in out]
body = "".join(final)
if body and not body.endswith("\n"):
    body += "\n"
new_text = body + "\n".join(BLOCK) + "\n"

mode = stat.S_IMODE(os.stat(conf_path).st_mode)
fd, tmp = tempfile.mkstemp(prefix=".refind.conf.", dir=os.path.dirname(os.path.abspath(conf_path)))
try:
    with os.fdopen(fd, "w", encoding="utf-8") as f:
        f.write(new_text)
    os.chmod(tmp, mode)
    os.replace(tmp, conf_path)
except Exception:
    if os.path.exists(tmp):
        os.unlink(tmp)
    raise
PY

echo "P3R rEFInd theme installed ($conf). Undo: $0 --esp-dir $esp_dir --restore"
