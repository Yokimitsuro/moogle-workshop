#!/usr/bin/env bash
# Tauri copies libwayland from this system into the AppImage. On newer systems, such as
# SteamOS, old copies do not work with the graphics driver and the window stays empty.
# This puts a step before the tool that packs the AppImage, to leave them out.
set -euo pipefail

tools="${XDG_CACHE_HOME:-$HOME/.cache}/tauri"
mkdir -p "$tools"
curl --fail --silent --show-error --location --retry 3 --output "$tools/app-image-packer" \
  https://github.com/linuxdeploy/linuxdeploy-plugin-appimage/releases/download/continuous/linuxdeploy-plugin-appimage-x86_64.AppImage

cat > "$tools/linuxdeploy-plugin-appimage.AppImage" <<'END'
#!/usr/bin/env bash
set -euo pipefail
folder= previous=
for argument in "$@"; do
  case "$argument" in --appdir=*) folder=${argument#--appdir=} ;; esac
  if [ "$previous" = --appdir ]; then folder=$argument; fi
  previous=$argument
done
if [ -n "$folder" ]; then rm -f "$folder"/usr/lib/libwayland-*; fi
export APPIMAGE_EXTRACT_AND_RUN=1
exec "$(dirname "$(realpath "$0")")/app-image-packer" "$@"
END
chmod +x "$tools/app-image-packer" "$tools/linuxdeploy-plugin-appimage.AppImage"
