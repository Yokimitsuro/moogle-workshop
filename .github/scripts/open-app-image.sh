#!/usr/bin/env bash
# Opens the AppImage in a virtual screen, and fails if it closes by itself.
# The picture of the first screen is saved in target/first-screen.png.
set -euo pipefail

image=$(realpath "$1")
mkdir -p target
chmod +x "$image"

echo "Libraries of the screen inside the AppImage:"
(cd "$(mktemp -d)" && "$image" --appimage-extract >/dev/null &&
  find squashfs-root -name 'libwayland*' -o -name 'libEGL*' -o -name 'libGL*' -o -name 'libgbm*' -o -name 'libdrm*')

export image
xvfb-run --auto-servernum --server-args="-screen 0 1280x800x24" bash -euo pipefail -c '
  "$image" --appimage-extract-and-run &
  application=$!
  sleep 25
  import -window root target/first-screen.png
  kill -0 "$application"
  kill "$application"
'
colors=$(identify -format '%k' target/first-screen.png)
echo "Colors in the first screen: $colors"
test "$colors" -gt 500
