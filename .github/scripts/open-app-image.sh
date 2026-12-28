#!/usr/bin/env bash
# Opens the AppImage in a virtual screen, and fails if it closes by itself or shows nothing.
# The picture of the first screen is saved in target/first-screen.png.
set -euo pipefail

image=$(realpath "$1")
mkdir -p target
chmod +x "$image"

# These have to come from the system. Old copies fail with new graphics drivers.
content=$(mktemp -d)
(cd "$content" && "$image" --appimage-extract >/dev/null)
if find "$content" -name 'libwayland-*' | grep .; then
  echo "The AppImage contains libraries that belong to the system."
  exit 1
fi

export image
# Without its own session, GTK waits 25 seconds for a desktop that is not there.
dbus-run-session -- xvfb-run --auto-servernum --server-args="-screen 0 1280x800x24" bash -euo pipefail -c '
  "$image" --appimage-extract-and-run &
  application=$!
  for _ in $(seq 12); do
    sleep 5
    kill -0 "$application"
    import -window root target/first-screen.png
    colors=$(identify -format "%k" target/first-screen.png)
    echo "Colors in the screen: $colors"
    if [ "$colors" -gt 1000 ]; then
      kill "$application"
      exit 0
    fi
  done
  echo "The application did not show its first screen."
  exit 1
'
