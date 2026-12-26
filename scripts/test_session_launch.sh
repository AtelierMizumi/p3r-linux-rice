#!/usr/bin/env bash
# Regression: a login from the display manager must start niri through niri-session, so niri.service brings up
# graphical-session.target. Portals such as xdg-desktop-portal-gnome (ScreenCast for Discord) need that target.
# Starting `niri --session` directly skips it and leaves the screen picker empty.
set -uo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
SCRIPT="$ROOT/scripts/p3r-niri-session.sh"

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
LOG="$TMP/calls.log"
mkdir -p "$TMP/bin"

# Stubs record how they were called; they never start a compositor.
cat >"$TMP/bin/niri-session" <<EOF
#!/usr/bin/env bash
echo "niri-session NIRI_CONFIG=\${NIRI_CONFIG:-unset}" >>"$LOG"
EOF
cat >"$TMP/bin/niri" <<EOF
#!/usr/bin/env bash
echo "niri \$*" >>"$LOG"
EOF
chmod +x "$TMP/bin/niri-session" "$TMP/bin/niri"

# Pull launch_niri out of the launcher and run it in a subshell (it ends with exec).
eval "$(sed -n '/^launch_niri()/,/^}/p' "$SCRIPT")"

fail() {
  echo "FAIL $*" >&2
  exit 1
}

[[ -n "$(declare -f launch_niri)" ]] || fail "launch_niri not found in $SCRIPT"

(
  export PATH="$TMP/bin:$PATH"
  unset WAYLAND_DISPLAY P3R_NO_SESSION_FLAG P3R_NIRI_BIN NIRI_CONFIG
  launch_niri "/cfg/p3r-niri.kdl"
) || true

grep -qxF 'niri-session NIRI_CONFIG=/cfg/p3r-niri.kdl' "$LOG" 2>/dev/null ||
  fail "display-manager login did not start niri-session with the P3R config (log: $(cat "$LOG" 2>/dev/null))"
! grep -q '^niri --session' "$LOG" || fail "niri was started with --session directly, skipping niri.service"

echo "PASS display-manager login starts niri through niri-session"
