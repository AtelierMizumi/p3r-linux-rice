#!/usr/bin/env bash
# Compiles the wallpaper shader for Qt; run it after editing sea.frag and keep the result next to it.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
"${QSB:-/usr/lib/qt6/bin/qsb}" --glsl "100 es,120,150,300 es" -o sea.frag.qsb sea.frag
