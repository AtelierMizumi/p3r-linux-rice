#!/usr/bin/env bash
# Writes a dozen throw-away .desktop files (EN, VI and JP names, two very long) into DIR for previews and measurements.
# They run /bin/true. Usage: scripts/stub-apps.sh DIR
set -euo pipefail
dir="${1:?usage: stub-apps.sh DIR}"
mkdir -p "$dir"
i=0
while IFS= read -r name; do
  i=$((i + 1))
  printf '[Desktop Entry]\nType=Application\nName=%s\nExec=/bin/true\nCategories=Utility;\n' "$name" > "$dir/stub$(printf %02d $i).desktop"
done <<'EOF'
Terminal
Files
Firefox
Text Editor
Music Player
Calculator
Settings
Image Viewer
Video Player
Archive Manager
Tiếng Việt Ứng Dụng Đa Phương Tiện Với Một Cái Tên Rất Dài Dòng Không Vừa Khung
日本語のアプリケーションの名前がとても長い場合にどうなるかを確認するためのテスト
EOF
echo "wrote $i entries to $dir"
