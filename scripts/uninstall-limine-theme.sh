#!/usr/bin/env bash
# Owner-run clean uninstaller for the P3R Limine 12 theme.
# Restores backed-up header settings byte-for-byte and removes p3r-wallpaper.* without touching boot entries.
set -euo pipefail

dry_run=0
esp_dir="/boot"
limine_conf=""
entry_tool_conf="/etc/limine-entry-tool.conf"
default_limine="/etc/default/limine"
enroll_bin="limine-enroll-config"

usage() {
  cat >&2 <<'EOF'
usage: uninstall-limine-theme.sh [--dry-run] [--esp-dir DIR] [--limine-conf PATH]
                                 [--default-limine PATH] [--entry-tool-conf PATH]
                                 [--enroll-bin PATH]
EOF
  exit 2
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --dry-run) dry_run=1; shift ;;
    --esp-dir) esp_dir="${2:-}"; shift 2 ;;
    --limine-conf) limine_conf="${2:-}"; shift 2 ;;
    --default-limine) default_limine="${2:-}"; shift 2 ;;
    --entry-tool-conf) entry_tool_conf="${2:-}"; shift 2 ;;
    --enroll-bin) enroll_bin="${2:-}"; shift 2 ;;
    -h|--help) usage ;;
    *) usage ;;
  esac
done

if [[ -z "$limine_conf" ]]; then
  if [[ -f "$esp_dir/limine/limine.conf" ]]; then
    limine_conf="$esp_dir/limine/limine.conf"
  else
    limine_conf="$esp_dir/limine.conf"
  fi
fi

[[ -f "$limine_conf" ]] || { echo "error: limine.conf not found at $limine_conf" >&2; exit 1; }

check_enroll_enabled() {
  local f
  for f in "$default_limine" "$entry_tool_conf" "${entry_tool_conf%.conf}.d"/*.conf; do
    [[ -f "$f" ]] || continue
    if grep -Eiq '^[[:space:]]*ENABLE_ENROLL_LIMINE_CONFIG[[:space:]]*=[[:space:]]*"?(yes|true|1)"?[[:space:]]*(#.*)?$' "$f"; then
      return 0
    fi
  done
  return 1
}

if [[ "$dry_run" -eq 1 ]]; then
  echo "[dry-run] strip P3R managed block and restore # [p3r-backup] keys in $limine_conf"
  echo "[dry-run] rm -f $esp_dir/limine/p3r-wallpaper.*"
  if check_enroll_enabled; then
    echo "[dry-run] run $enroll_bin"
  fi
  exit 0
fi

python3 - "$limine_conf" <<'PY'
import os
import re
import stat
import sys
import tempfile

conf_path = sys.argv[1]
BEGIN = "# BEGIN p3r-desktop-fresh limine theme"
END = "# END p3r-desktop-fresh limine theme"
BACKUP_PREFIX = "# [p3r-backup] "

with open(conf_path, "r", encoding="utf-8") as f:
    orig_text = f.read()

lines = orig_text.splitlines(keepends=True)
split_idx = next((i for i, ln in enumerate(lines) if re.match(r"^\s*/", ln)), len(lines))
header_lines = lines[:split_idx]
entry_lines = lines[split_idx:]

restored_header = []
inside_block = False
for ln in header_lines:
    s = ln.rstrip("\r\n")
    if s == BEGIN:
        inside_block = True
        continue
    if s == END:
        inside_block = False
        continue
    if inside_block:
        continue
    if ln.startswith(BACKUP_PREFIX):
        restored_header.append(ln[len(BACKUP_PREFIX):])
    else:
        restored_header.append(ln)

new_text = "".join(restored_header) + "".join(entry_lines)
mode = stat.S_IMODE(os.stat(conf_path).st_mode)
dir_name = os.path.dirname(os.path.abspath(conf_path))
fd, tmp_name = tempfile.mkstemp(prefix=".limine.conf.", dir=dir_name)
try:
    with os.fdopen(fd, "w", encoding="utf-8") as out:
        out.write(new_text)
    os.chmod(tmp_name, mode)
    os.replace(tmp_name, conf_path)
except Exception:
    if os.path.exists(tmp_name):
        os.unlink(tmp_name)
    raise
PY

for wp in "$esp_dir"/limine/p3r-wallpaper.*; do
  [[ -e "$wp" ]] && rm -f "$wp"
done

if check_enroll_enabled; then
  if command -v "$enroll_bin" >/dev/null 2>&1 || [[ -x "$enroll_bin" ]]; then
    "$enroll_bin"
  else
    echo "warning: ENABLE_ENROLL_LIMINE_CONFIG enabled but $enroll_bin not found; run limine-enroll-config manually" >&2
  fi
fi

echo "P3R Limine 12 theme removed and original header settings restored ($limine_conf)."
