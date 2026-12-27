#!/usr/bin/env bash
# Compiles the 2D shaders for Qt; run it after editing one and keep the results next to them.
# clock.vert and clock.frag are Qt Quick 3D material code: Qt compiles those itself.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
for f in night veil tide prompt whip tint wipe duotone glow tower; do
  "${QSB:-/usr/lib/qt6/bin/qsb}" --glsl "100 es,120,150,300 es" -o "$f.frag.qsb" "$f.frag"
done
