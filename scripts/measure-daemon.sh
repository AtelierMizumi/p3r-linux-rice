#!/usr/bin/env bash
# Idle measurement of the daemon inside a nested niri: frames presented, CPU time, GPU engine time, and the
# NVIDIA device files the process holds. Usage: scripts/measure-daemon.sh [SECONDS=30]
# MEASURE_SCREEN=root (default, out/m3-idle.json) | skill (out/m4-idle-skill.json) | skill-long (the selected label
# scrolls: out/m4-idle-skill-long.json) | system (out/m5-idle-system.json) | config (out/m5-idle-config.json).
# Non-root screens need: cargo build --release --example keys -p p3r-daemon
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
secs="${1:-30}"
bin="$here/target/release/p3r-daemon"
[[ -x "$bin" ]] || { echo "build first: cargo build --release -p p3r-daemon" >&2; exit 1; }
mkdir -p "$here/out"
screen="${MEASURE_SCREEN:-root}"
keys="$here/target/release/examples/keys"
apps="$(mktemp -d)"; "$here/scripts/stub-apps.sh" "$apps" >/dev/null
stub_bin="$(mktemp -d)"

write_stub() {
  local name="$1"
  cat > "$stub_bin/$name"
  chmod +x "$stub_bin/$name"
}

write_stub loginctl <<'EOF'
#!/bin/sh
exit 0
EOF

write_stub systemctl <<'EOF'
#!/bin/sh
exit 0
EOF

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

case "$screen" in
  root) navigate=""; out="$here/out/m3-idle.json";;
  skill) navigate="enter right"; out="$here/out/m4-idle-skill.json";;
  skill-long) navigate="enter right up"; out="$here/out/m4-idle-skill-long.json";;
  system) navigate="up enter"; out="$here/out/m5-idle-system.json";;
  config) navigate="up enter down enter"; out="$here/out/m5-idle-config.json";;
  m6) navigate=""; out="$here/out/m6-idle.json";;
  *) echo "unknown MEASURE_SCREEN $screen" >&2; exit 2;;
esac
[[ -z "$navigate" || -x "$keys" ]] || { echo "build the keys example first" >&2; exit 1; }

inner="$(mktemp)"
cat > "$inner" <<EOS
#!/usr/bin/env bash
set -euo pipefail
export XDG_RUNTIME_DIR="\$(mktemp -d)"
trap 'rm -rf "\$XDG_RUNTIME_DIR"; [[ -n "\${dpid:-}" ]] && kill \$dpid 2>/dev/null || true' EXIT
ln -s "/run/user/\$(id -u)/\$WAYLAND_DISPLAY" "\$XDG_RUNTIME_DIR/\$WAYLAND_DISPLAY"
stats="\$XDG_RUNTIME_DIR/stats.json"
PATH="$stub_bin:\$PATH" NIRI_SOCKET="" P3R_NO_AUDIO=1 P3R_APPS_DIR="$apps" P3R_RECENTS="\$XDG_RUNTIME_DIR/recents" "$bin" run --stats-file "\$stats" 2>"\$XDG_RUNTIME_DIR/daemon.log" &
dpid=\$!
for _ in \$(seq 1 100); do [[ -S "\$XDG_RUNTIME_DIR/p3r-daemon.sock" ]] && break; sleep 0.1; done
"$bin" show
sleep 1.5
[[ -z "$navigate" ]] || "$keys" $navigate
sleep 5
ticks() { awk '{print \$14+\$15}' /proc/\$dpid/stat; }
frames() { sed -n 's/.*"frames_presented":[ ]*\\([0-9]*\\).*/\\1/p' "\$stats"; }
engine() { cat /proc/\$dpid/fdinfo/* 2>/dev/null | awk '/^drm-engine-render:/ {s+=\$2} END {print s+0}'; }
nv_fds() { ls -l /proc/\$dpid/fd 2>/dev/null | grep -c /dev/nvidia || true; }
f0=\$(frames)
[[ "\${f0:-0}" -ge 1 ]] || { echo "overlay never drew a frame; daemon log:" >&2; cat "\$XDG_RUNTIME_DIR/daemon.log" >&2; exit 1; }
t0=\$(ticks); e0=\$(engine); s0=\$(date +%s.%N)
sleep $secs
t1=\$(ticks); f1=\$(frames); e1=\$(engine); s1=\$(date +%s.%N)
hz=\$(getconf CLK_TCK)
cat <<EOJ
{"seconds": \$(awk "BEGIN{print \$s1 - \$s0}"), "frames_before_window": \$f0, "frames_presented_delta": \$((f1 - f0)), "cpu_ticks_delta": \$((t1 - t0)), "clk_tck": \$hz, "drm_engine_render_ns_delta": \$((e1 - e0)), "nvidia_device_fds": \$(nv_fds)}
EOJ
"$bin" quit
EOS
chmod +x "$inner"
trap 'rm -f "$inner"; rm -rf "$apps" "$stub_bin"' EXIT
nv="$(for d in /sys/bus/pci/devices/*; do [[ "$(cat "$d/vendor")" == 0x10de && "$(cat "$d/class")" == 0x03* ]] && echo "$d" && break; done || true)"
before="$( [[ -n "$nv" ]] && cat "$nv/power/runtime_status" || echo none)"
res="$("$here/scripts/in-nested-niri.sh" --client "kitty -e sh -c 'sleep 600'" -- "$inner" | tail -1)"
after="$( [[ -n "$nv" ]] && cat "$nv/power/runtime_status" || echo none)"
echo "$res" | jq --arg b "$before" --arg a "$after" '. + {nvidia_runtime_status_before: $b, nvidia_runtime_status_after: $a}' | tee "$out"
