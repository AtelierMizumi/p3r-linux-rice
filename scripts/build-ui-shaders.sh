#!/usr/bin/env bash
# Recompiles all native Vulkan GLSL shaders to the SPIR-V committed beside them. Needs glslc & spirv-val.
set -euo pipefail
dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/../crates/p3r-render/shaders" && pwd)"
shopt -s nullglob
for src in "$dir"/*.vert "$dir"/*.frag; do
  glslc -O "$src" -o "${src}.spv"
  spirv-val "${src}.spv"
done
echo "ok: $dir"
