#!/usr/bin/env bash
# Owner-run boot-safe P3R Limine 12 theme installer.
# Touches ONLY global theme keys in limine.conf header and $esp_dir/limine/p3r-wallpaper.*.
# Never modifies boot entries (/^\/) or kernel cmdlines.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"

dry_run=0
esp_dir="/boot"
limine_conf=""
wallpaper_path=""
resolution=""
timeout_val=""
entry_tool_conf="/etc/limine-entry-tool.conf"
default_limine="/etc/default/limine"
enroll_bin="limine-enroll-config"

usage() {
  cat >&2 <<'EOF'
usage: install-limine-theme.sh [--dry-run] [--esp-dir DIR] [--limine-conf PATH]
                               [--wallpaper PATH] [--resolution WxH] [--timeout SECS]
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
    --wallpaper) wallpaper_path="${2:-}"; shift 2 ;;
    --resolution) resolution="${2:-}"; shift 2 ;;
    --timeout) timeout_val="${2:-}"; shift 2 ;;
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
[[ -f "$ROOT/limine/p3r-limine-theme.conf" ]] || { echo "error: template missing at $ROOT/limine/p3r-limine-theme.conf" >&2; exit 1; }

if [[ -z "$wallpaper_path" ]]; then
  # Under sudo HOME may be root's; scripts/build-boot.py wrote to the home of the user who called it.
  owner_home="${HOME:-}"
  [[ -z "${SUDO_USER:-}" ]] || owner_home="$(getent passwd "$SUDO_USER" | cut -d: -f6)"
  wallpaper_path="$owner_home/.local/share/p3r-desktop/boot/wallpaper.png"
  [[ -f "$wallpaper_path" ]] || { echo "error: no picture at $wallpaper_path. Run scripts/build-boot.py first, or give one with --wallpaper" >&2; exit 1; }
fi
[[ -f "$wallpaper_path" ]] || { echo "error: --wallpaper file not found: $wallpaper_path" >&2; exit 1; }
# Root would copy whatever a link points at to a place other systems can read.
[[ ! -L "$wallpaper_path" ]] || { echo "error: $wallpaper_path is a link" >&2; exit 1; }
if [[ -n "$resolution" && ! "$resolution" =~ ^[0-9]+x[0-9]+$ ]]; then
  echo "error: --resolution must be WxH (got $resolution)" >&2; exit 2
fi
if [[ -n "$timeout_val" && ! "$timeout_val" =~ ^[0-9]+$ ]]; then
  echo "error: --timeout must be a non-negative integer (got $timeout_val)" >&2; exit 2
fi

wp_ext="png"
name="$(basename "$wallpaper_path")"
[[ "$name" != *.* || -z "${name##*.}" ]] || wp_ext="${name##*.}"
wp_rel="/limine/p3r-wallpaper.$wp_ext"
wp_dest="$esp_dir$wp_rel"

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
  echo "[dry-run] install -d -m 0755 $esp_dir/limine"
  echo "[dry-run] write wallpaper -> $wp_dest (boot():$wp_rel)"
  [[ -e "${limine_conf}.p3r-orig" ]] || echo "[dry-run] backup original config -> ${limine_conf}.p3r-orig"
  echo "[dry-run] patch managed P3R header block in $limine_conf (entries untouched)"
  if check_enroll_enabled; then
    echo "[dry-run] run $enroll_bin"
  fi
  exit 0
fi

install -d -m 0755 "$esp_dir/limine"

# Remove stale p3r-wallpaper.* with different extension if switching png <-> jpg
for old_wp in "$esp_dir"/limine/p3r-wallpaper.*; do
  [[ -e "$old_wp" && "$old_wp" != "$wp_dest" ]] && rm -f "$old_wp"
done

install -m 0644 "$wallpaper_path" "$wp_dest"

if [[ ! -e "${limine_conf}.p3r-orig" ]]; then
  cp -a "$limine_conf" "${limine_conf}.p3r-orig"
fi

python3 - "$limine_conf" "$ROOT/limine/p3r-limine-theme.conf" "boot():$wp_rel" "$resolution" "$timeout_val" <<'PY'
import os
import re
import stat
import sys
import tempfile

conf_path, tmpl_path, wp_boot_uri, resolution, timeout_val = sys.argv[1:6]

BEGIN = "# BEGIN p3r-desktop-fresh limine theme"
END = "# END p3r-desktop-fresh limine theme"
BACKUP_PREFIX = "# [p3r-backup] "

with open(conf_path, "r", encoding="utf-8") as f:
    orig_text = f.read()

lines = orig_text.splitlines(keepends=True)
split_idx = next((i for i, ln in enumerate(lines) if re.match(r"^\s*/", ln)), len(lines))
header_lines = lines[:split_idx]
entry_lines = lines[split_idx:]

# 1. Strip any prior managed block and restore any previously backed-up header lines
clean_header = []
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
        clean_header.append(ln[len(BACKUP_PREFIX):])
    else:
        clean_header.append(ln)

# 2. Build updated managed block
with open(tmpl_path, "r", encoding="utf-8") as f:
    block_lines = f.read().splitlines()

managed_keys = set()
new_block = []
for b in block_lines:
    if b.startswith("wallpaper:"):
        b = f"wallpaper: {wp_boot_uri}"
    if b == END:
        if resolution:
            new_block.append(f"interface_resolution: {resolution}")
            managed_keys.add("interface_resolution")
        if timeout_val:
            new_block.append(f"timeout: {timeout_val}")
            managed_keys.add("timeout")
    m = re.match(r"^\s*([A-Za-z0-9_]+)\s*:", b)
    if m:
        managed_keys.add(m.group(1).lower())
    new_block.append(b)

# Comment out what the block sets, and every look of another theme that it does not name: that would still colour the menu.
# Everything else (timeout, resolution, rotation) stays as it is.
LOOK = re.compile(r"(term_|interface_(branding|help)|wallpaper|backdrop)")

final_header = []
for ln in clean_header:
    m = re.match(r"^\s*([A-Za-z0-9_]+)\s*:", ln)
    if m and not ln.lstrip().startswith("#") and (m.group(1).lower() in managed_keys or LOOK.match(m.group(1).lower())):
        final_header.append(BACKUP_PREFIX + ln)
    else:
        final_header.append(ln)

block_text = "\n".join(new_block) + "\n"
new_text = block_text + "".join(final_header) + "".join(entry_lines)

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

if check_enroll_enabled; then
  if command -v "$enroll_bin" >/dev/null 2>&1 || [[ -x "$enroll_bin" ]]; then
    "$enroll_bin"
  else
    echo "warning: ENABLE_ENROLL_LIMINE_CONFIG enabled but $enroll_bin not found; run limine-enroll-config manually" >&2
  fi
fi

echo "P3R Limine 12 theme installed ($limine_conf; boot entries untouched)."
