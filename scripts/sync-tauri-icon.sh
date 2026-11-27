#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
icon_dir="$repository_root/apps/tauri/src-tauri/icons"
source_png="$repository_root/apps/macos/Assets/HermeticIcon-paper-master.png"
command -v magick >/dev/null || {
  echo 'ImageMagick is required to regenerate the Tauri RGBA PNG icon' >&2
  exit 1
}
temporary=$(mktemp -d /private/tmp/hermetic-tauri-icon.XXXXXX)
trap 'rm -rf "$temporary"' EXIT HUP INT TERM

"$repository_root/scripts/generate-app-icon.sh" "$icon_dir/HermeticOperator.icns"
sips -s format png -z 512 512 "$source_png" --out "$temporary/icon.png" >/dev/null
magick "$temporary/icon.png" -alpha opaque -define png:color-type=6 "$icon_dir/icon.png"
