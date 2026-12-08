#!/usr/bin/env bash
# Renders sddm/p3r-reload via sddm-greeter-qt6 --test-mode inside a nested niri,
# verifies zero QML errors, and captures a screenshot to out/sddm-preview-1080p.png.
set -euo pipefail

here="$(cd "$(dirname "$0")/.." && pwd)"
outdir="${1:-$here/out}"
bin="$here/target/release/p3r-daemon"

command -v sddm-greeter-qt6 >/dev/null 2>&1 || {
  echo "error: sddm-greeter-qt6 not found on PATH" >&2
  exit 1
}
[[ -x "$bin" ]] || {
  echo "build first: cargo build --release -p p3r-daemon" >&2
  exit 1
}

mkdir -p "$outdir"

inner="$(mktemp)"
cat > "$inner" <<EOS
#!/usr/bin/env bash
set -euo pipefail
log="\$(mktemp)"
trap '[[ -n "\${gpid:-}" ]] && kill \$gpid 2>/dev/null || true; rm -f "\$log"' EXIT
QT_QPA_PLATFORM=wayland sddm-greeter-qt6 --test-mode --theme "$here/sddm/p3r-reload" >"\$log" 2>&1 &
gpid=\$!

# Wait up to 5s for greeter window creation in nested niri, then maximize & fullscreen it
for _ in \$(seq 1 50); do
  if niri msg --json windows 2>/dev/null | grep -q 'sddm-greeter'; then
    break
  fi
  kill -0 "\$gpid" 2>/dev/null || { echo "sddm-greeter-qt6 exited early:" >&2; cat "\$log" >&2; exit 1; }
  sleep 0.1
done

niri msg action maximize-column >/dev/null 2>&1 || true
niri msg action fullscreen-window >/dev/null 2>&1 || true
sleep 0.8

"$bin" capture "$outdir/sddm-preview-1080p.png"

if grep -E "(ReferenceError|TypeError|Unable to assign|is not a type|QQmlApplicationEngine failed|Error loading)" "\$log"; then
  echo "error: QML runtime error detected in sddm-greeter-qt6 output:" >&2
  cat "\$log" >&2
  exit 1
fi

kill "\$gpid" 2>/dev/null || true
wait "\$gpid" 2>/dev/null || true
echo "wrote $outdir/sddm-preview-1080p.png (0 QML errors)"
EOS
chmod +x "$inner"
trap 'rm -f "$inner"' EXIT

"$here/scripts/in-nested-niri.sh" -- "$inner"
