#!/usr/bin/env bash
# Recompiles the flat 2D pass shaders (our own GLSL) to the SPIR-V committed beside them. Needs glslc.
set -euo pipefail
dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/../crates/p3r-render/shaders" && pwd)"
glslc -O "$dir/ui.vert" -o "$dir/ui.vert.spv"
glslc -O "$dir/ui.frag" -o "$dir/ui.frag.spv"
spirv-val "$dir/ui.vert.spv"
spirv-val "$dir/ui.frag.spv"
echo "ok: $dir"
