#!/usr/bin/env bash
# Opens Root, SYSTEM, LOCK confirm dialog, CONFIG main, and CONFIG Audio (with failure banner) in a nested niri
# window and saves 5 clipped nested-niri PNGs + 5 full 1920x1080 offscreen PNGs under OUTDIR.
# Usage: scripts/preview-system.sh [OUTDIR=out]
# Needs: cargo build --release -p p3r-daemon && cargo build --release --example keys --example preview_offscreen -p p3r-daemon
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
outdir="${1:-$here/out}"
bin="$here/target/release/p3r-daemon"
keys="$here/target/release/examples/keys"
preview="$here/target/release/examples/preview_offscreen"
[[ -x "$bin" && -x "$keys" && -x "$preview" ]] || { echo "build first (see the header of this script)" >&2; exit 1; }
mkdir -p "$outdir"
"$preview" "$outdir"

apps="$(mktemp -d)"; "$here/scripts/stub-apps.sh" "$apps" >/dev/null
stub_bin="$(mktemp -d)"
stub_state="$(mktemp -d)"
fail_wpctl="$stub_state/fail_wpctl"
wpctl_vol="$stub_state/wpctl_vol"
printf '0.50\n' > "$wpctl_vol"

write_stub() {
  local name="$1"
  cat > "$stub_bin/$name"
  chmod +x "$stub_bin/$name"
}

write_stub loginctl <<EOF
#!/bin/sh
printf '%s\n' "\$*" >> "$stub_state/loginctl.log"
EOF

write_stub systemctl <<EOF
#!/bin/sh
printf '%s\n' "\$*" >> "$stub_state/systemctl.log"
EOF

write_stub wpctl <<EOF
#!/bin/sh
printf '%s\n' "\$*" >> "$stub_state/wpctl.log"
if [ -f "$fail_wpctl" ] && { [ "\$1" = "set-volume" ] || [ "\$1" = "set-mute" ]; }; then
  echo 'stub wpctl permission denied' >&2
  exit 1
fi
case "\$1" in
  get-volume)
    printf 'Volume: %s\n' "\$(cat "$wpctl_vol")"
    ;;
  inspect)
    echo '  node.description = "Stub Audio Sink"'
    ;;
  set-volume)
    pct="\${3%\%}"
    awk -v p="\$pct" 'BEGIN { printf "%.2f\n", p / 100.0 }' > "$wpctl_vol"
    ;;
esac
EOF

write_stub brightnessctl <<'EOF'
#!/bin/sh
case "$1" in
  get) echo 500 ;;
  max) echo 1000 ;;
  set) exit 0 ;;
esac
EOF

write_stub nmcli <<'EOF'
#!/bin/sh
if [ "$1" = "radio" ] && [ "$2" = "wifi" ] && [ "$#" -eq 2 ]; then
  echo enabled
elif [ "$1" = "-t" ]; then
  echo 'StubWiFi:802-11-wireless:wlan0'
fi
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
export PATH="$stub_bin:\$PATH" NIRI_SOCKET=""
export P3R_APPS_DIR="$apps" P3R_RECENTS="\$XDG_RUNTIME_DIR/recents"
"$bin" run --stats-file "\$XDG_RUNTIME_DIR/stats.json" &
dpid=\$!
for _ in \$(seq 1 100); do [[ -S "\$XDG_RUNTIME_DIR/p3r-daemon.sock" ]] && break; sleep 0.1; done
"$bin" show
for _ in \$(seq 1 50); do grep -q '"focus":true' "\$XDG_RUNTIME_DIR/stats.json" 2>/dev/null && break; sleep 0.1; done
sleep 0.2
"$bin" capture "$outdir/m5-root-all-labels.png"
"$keys" up enter; sleep 0.6
"$bin" capture "$outdir/m5-system-steady.png"
"$keys" down down down enter; sleep 0.5
"$bin" capture "$outdir/m5-system-confirm.png"
"$keys" esc up up enter; sleep 0.6
"$bin" capture "$outdir/m5-config-main.png"
"$keys" enter; sleep 0.4
touch "$fail_wpctl"
"$keys" right; sleep 0.35
"$bin" capture "$outdir/m5-config-audio.png"
cat "\$XDG_RUNTIME_DIR/stats.json"; echo
"$bin" quit
wait \$dpid
EOS
chmod +x "$inner"
trap 'rm -f "$inner"; rm -rf "$apps" "$stub_bin" "$stub_state"' EXIT
"$here/scripts/in-nested-niri.sh" --client "kitty -e sh -c 'echo p3r backdrop; sleep 120'" -- "$inner"
