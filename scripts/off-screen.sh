#!/usr/bin/env bash
# Runs a command on an off-screen display of an exact size, on the Intel GPU only. A nested niri started by the command
# covers that display, so previews have the real size and nothing opens on the owner's screens.
# Usage: scripts/off-screen.sh [WIDTHxHEIGHT=1920x1080] -- CMD ARGS...
# Example: scripts/off-screen.sh -- scripts/preview-desktop.sh --capture-dir out
set -euo pipefail

size=1920x1080
if [[ "${1:-}" =~ ^[1-9][0-9]*x[1-9][0-9]*$ ]]; then size="$1"; shift; fi
[[ "${1:-}" == "--" && $# -gt 1 ]] || { echo "usage: $0 [WIDTHxHEIGHT] -- CMD ARGS..." >&2; exit 64; }
shift
command -v kwin_wayland >/dev/null || { echo "error: kwin_wayland is needed for the off-screen display" >&2; exit 2; }
mesa=/usr/share/glvnd/egl_vendor.d/50_mesa.json
[[ -f "$mesa" ]] || { echo "error: $mesa is missing; refusing to run where the NVIDIA card could be picked" >&2; exit 2; }

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
# KWin writes its settings at startup: give it a home of its own so Plasma's files never change.
mkdir -p "$tmp/home/.config"
cat > "$tmp/home/.config/kwinrulesrc" <<'RULES'
[General]
count=1
rules=1

[1]
Description=nested niri covers the output
wmclass=niri
wmclassmatch=2
fullscreen=true
fullscreenrule=2
RULES

# The command runs with the caller's own home; only KWin lives in the private one.
printf '#!/usr/bin/env bash\nexport HOME=%q\nunset XDG_CONFIG_HOME XDG_CACHE_HOME XDG_DATA_HOME XDG_STATE_HOME\n' "$HOME" > "$tmp/inner.sh"
for v in XDG_CONFIG_HOME XDG_CACHE_HOME XDG_DATA_HOME XDG_STATE_HOME; do
  [[ -z "${!v:-}" ]] || printf 'export %s=%q\n' "$v" "${!v}" >> "$tmp/inner.sh"
done
{
  printf 'cd %q\nrc=0\n' "$PWD"
  printf '%q ' "$@"
  # KWin's own messages are kept apart from the command's, which are shown at the end.
  printf '2>%q || rc=$?\necho "$rc" > %q\n' "$tmp/err" "$tmp/rc"
} >> "$tmp/inner.sh"
chmod +x "$tmp/inner.sh"

env -u WAYLAND_DISPLAY -u DISPLAY -u NIRI_SOCKET HOME="$tmp/home" XDG_CONFIG_HOME="$tmp/home/.config" \
  XDG_CACHE_HOME="$tmp/home/.cache" XDG_DATA_HOME="$tmp/home/.local/share" XDG_STATE_HOME="$tmp/home/.local/state" \
  __EGL_VENDOR_LIBRARY_FILENAMES="$mesa" __GLX_VENDOR_LIBRARY_NAME=mesa DRI_PRIME=0 \
  dbus-run-session -- kwin_wayland --virtual --width "${size%x*}" --height "${size#*x}" --socket "p3r-off-$$" \
  --no-lockscreen --no-global-shortcuts --exit-with-session "$tmp/inner.sh" 2>"$tmp/kwin.log" || true
[[ ! -s "$tmp/err" ]] || cat "$tmp/err" >&2
[[ -s "$tmp/rc" ]] || { echo "error: the command never finished; KWin said:" >&2; tail -5 "$tmp/kwin.log" >&2; exit 1; }
exit "$(cat "$tmp/rc")"
