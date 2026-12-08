#!/usr/bin/env bash
# Generates M6 visual proof captures: HiDPI 2x (3840x2160) Root/Skill, Skill IME preedit,
# nested-niri System & Skill captures, and fallback menu text output.
set -euo pipefail

here="$(cd "$(dirname "$0")/.." && pwd)"
outdir="${1:-$here/out}"
bin="$here/target/release/p3r-daemon"
keys="$here/target/release/examples/keys"
preview="$here/target/release/examples/preview_offscreen"

[[ -x "$bin" && -x "$keys" && -x "$preview" ]] || {
  echo "build first: cargo build --release -p p3r-daemon --example keys --example preview_offscreen" >&2
  exit 1
}

mkdir -p "$outdir"
"$preview" "$outdir"
"$bin" fallback --reason "asset pack: missing pack-dev" --no-tty > "$outdir/m6-fallback.txt"

apps="$(mktemp -d)"; "$here/scripts/stub-apps.sh" "$apps" >/dev/null
stub_bin="$(mktemp -d)"
write_stub() {
  cat > "$stub_bin/$1"
  chmod +x "$stub_bin/$1"
}
write_stub wpctl <<'EOF'
#!/bin/sh
case "$1" in
  get-volume) echo 'Volume: 0.50' ;;
  inspect) echo '  node.description = "Stub Audio Sink"' ;;
esac
EOF
write_stub brightnessctl <<'EOF'
#!/bin/sh
case "$1" in
  get) echo 500 ;;
  max) echo 1000 ;;
esac
EOF
write_stub nmcli <<'EOF'
#!/bin/sh
if [ "$1" = "radio" ] && [ "$2" = "wifi" ]; then echo enabled; fi
EOF
write_stub fcitx5-remote <<'EOF'
#!/bin/sh
echo 1
EOF
write_stub niri <<'EOF'
#!/bin/sh
case "$*" in
  *outputs*) echo '{"eDP-1":{"logical":{"width":1920,"height":1080}}}' ;;
  *keyboard-layouts*) echo '{"names":["English (US)"],"current_idx":0}' ;;
esac
EOF

inner="$(mktemp)"
cat > "$inner" <<EOS
#!/usr/bin/env bash
set -euo pipefail
export XDG_RUNTIME_DIR="\$(mktemp -d)"
trap 'rm -rf "\$XDG_RUNTIME_DIR"; [[ -n "\${dpid:-}" ]] && kill \$dpid 2>/dev/null || true' EXIT
ln -s "/run/user/\$(id -u)/\$WAYLAND_DISPLAY" "\$XDG_RUNTIME_DIR/\$WAYLAND_DISPLAY"
export PATH="$stub_bin:\$PATH" NIRI_SOCKET="" P3R_NO_AUDIO=1
export P3R_APPS_DIR="$apps" P3R_RECENTS="\$XDG_RUNTIME_DIR/recents"
"$bin" run --stats-file "\$XDG_RUNTIME_DIR/stats.json" &
dpid=\$!
for _ in \$(seq 1 100); do [[ -S "\$XDG_RUNTIME_DIR/p3r-daemon.sock" ]] && break; sleep 0.1; done
"$bin" show
for _ in \$(seq 1 50); do grep -q '"focus":true' "\$XDG_RUNTIME_DIR/stats.json" 2>/dev/null && break; sleep 0.1; done
sleep 0.2
"$keys" enter right; sleep 0.5
"$bin" capture "$outdir/m6-nested-skill.png"
"$keys" esc up enter; sleep 0.5
"$bin" capture "$outdir/m6-nested-system.png"
"$bin" quit
wait \$dpid
EOS
chmod +x "$inner"
trap 'rm -f "$inner"; rm -rf "$apps" "$stub_bin"' EXIT
"$here/scripts/in-nested-niri.sh" --client "kitty -e sh -c 'echo p3r m6 preview; sleep 120'" -- "$inner"
