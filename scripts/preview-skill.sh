#!/usr/bin/env bash
# Opens the Skill screen in a nested niri window and saves PNGs: steady, and right after a selection change
# (the crosshair is turning). Usage: scripts/preview-skill.sh [OUTDIR=out]
# Needs: cargo build --release -p p3r-daemon && cargo build --release --example keys -p p3r-daemon
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
outdir="${1:-$here/out}"
bin="$here/target/release/p3r-daemon"
keys="$here/target/release/examples/keys"
[[ -x "$bin" && -x "$keys" ]] || { echo "build first (see the header of this script)" >&2; exit 1; }
mkdir -p "$outdir"
apps="$(mktemp -d)"; "$here/scripts/stub-apps.sh" "$apps" >/dev/null
inner="$(mktemp)"
cat > "$inner" <<EOS
#!/usr/bin/env bash
set -euo pipefail
export XDG_RUNTIME_DIR="\$(mktemp -d)"
trap 'rm -rf "\$XDG_RUNTIME_DIR"; [[ -n "\${dpid:-}" ]] && kill \$dpid 2>/dev/null || true' EXIT
ln -s "/run/user/\$(id -u)/\$WAYLAND_DISPLAY" "\$XDG_RUNTIME_DIR/\$WAYLAND_DISPLAY"
export P3R_APPS_DIR="$apps" P3R_RECENTS="\$XDG_RUNTIME_DIR/recents"
"$bin" run --stats-file "\$XDG_RUNTIME_DIR/stats.json" &
dpid=\$!
for _ in \$(seq 1 100); do [[ -S "\$XDG_RUNTIME_DIR/p3r-daemon.sock" ]] && break; sleep 0.1; done
"$bin" show; sleep 1
"$keys" enter right; sleep 1
"$bin" capture "$outdir/m4-skill-steady.png"
KEYS_NO_WAIT=1 "$keys" down
"$bin" capture "$outdir/m4-skill-turning.png"
sleep 1
"$keys" up up                       # wraps to the last, very long, Japanese entry
sleep 1.5
"$bin" capture "$outdir/m4-skill-long.png"
cat "\$XDG_RUNTIME_DIR/stats.json"; echo
"$bin" quit
wait \$dpid
EOS
chmod +x "$inner"
trap 'rm -f "$inner"; rm -rf "$apps"' EXIT
"$here/scripts/in-nested-niri.sh" --client "kitty -e sh -c 'echo p3r backdrop; sleep 120'" -- "$inner"
