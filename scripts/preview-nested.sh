#!/usr/bin/env bash
# Shows the daemon's overlay inside a nested niri window and saves the nested output as a PNG.
# Usage: scripts/preview-nested.sh [OUT.png]     (default out/m3-root.png)
# Needs a release build: cargo build --release -p p3r-daemon. Touches nothing outside this run's temp dir and out/.
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
out="${1:-$here/out/m3-root.png}"
bin="$here/target/release/p3r-daemon"
[[ -x "$bin" ]] || { echo "build first: cargo build --release -p p3r-daemon" >&2; exit 1; }
mkdir -p "$(dirname "$out")"

inner="$(mktemp)"
cat > "$inner" <<EOS
#!/usr/bin/env bash
set -euo pipefail
export XDG_RUNTIME_DIR="\$(mktemp -d)"
trap 'rm -rf "\$XDG_RUNTIME_DIR"; [[ -n "\${dpid:-}" ]] && kill \$dpid 2>/dev/null || true' EXIT
# Nested compositor's socket lives in the real runtime dir; point the daemon's own socket at a private one.
real="/run/user/\$(id -u)"
ln -s "\$real/\$WAYLAND_DISPLAY" "\$XDG_RUNTIME_DIR/\$WAYLAND_DISPLAY"
"$bin" run --stats-file "\$XDG_RUNTIME_DIR/stats.json" &
dpid=\$!
for _ in \$(seq 1 100); do [[ -S "\$XDG_RUNTIME_DIR/p3r-daemon.sock" ]] && break; sleep 0.1; done
"$bin" show
sleep 1.5
"$bin" capture "$out"
"$bin" quit
wait \$dpid
cat "\$XDG_RUNTIME_DIR/stats.json" 2>/dev/null || true
EOS
chmod +x "$inner"
trap 'rm -f "$inner"' EXIT
"$here/scripts/in-nested-niri.sh" --client "kitty -e sh -c 'echo p3r backdrop; sleep 60'" -- "$inner"
echo "saved $out"
