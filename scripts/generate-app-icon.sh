#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
source_png="$repository_root/apps/tauri/assets/HermeticIcon-paper-master.png"
output=${1:-"$repository_root/apps/tauri/src-tauri/icons/HermeticOperator.icns"}

test -f "$source_png"
test "$(sips -g pixelWidth "$source_png" | awk '/pixelWidth/ { print $2 }')" -ge 1024
test "$(sips -g pixelHeight "$source_png" | awk '/pixelHeight/ { print $2 }')" -ge 1024

temporary=$(mktemp -d /private/tmp/hermetic-icon.XXXXXX)
trap 'rm -rf "$temporary"' EXIT HUP INT TERM
iconset="$temporary/HermeticOperator.iconset"
mkdir -p "$iconset" "$(dirname -- "$output")"

render() {
  pixels=$1
  filename=$2
  sips -s format png -z "$pixels" "$pixels" "$source_png" \
    --out "$iconset/$filename" >/dev/null
}

render 16 icon_16x16.png
render 32 icon_16x16@2x.png
render 32 icon_32x32.png
render 64 icon_32x32@2x.png
render 128 icon_128x128.png
render 256 icon_128x128@2x.png
render 256 icon_256x256.png
render 512 icon_256x256@2x.png
render 512 icon_512x512.png
render 1024 icon_512x512@2x.png

body="$temporary/icon-body"
: > "$body"
append_icon() {
  type=$1
  image=$2
  length=$(wc -c < "$iconset/$image" | tr -d ' ')
  printf '%s' "$type" >> "$body"
  printf '%08x' "$((length + 8))" | xxd -r -p >> "$body"
  cat "$iconset/$image" >> "$body"
}

append_icon icp4 icon_16x16.png
append_icon icp5 icon_32x32.png
append_icon icp6 icon_32x32@2x.png
append_icon ic07 icon_128x128.png
append_icon ic08 icon_256x256.png
append_icon ic09 icon_512x512.png
append_icon ic10 icon_512x512@2x.png

generated="$temporary/HermeticOperator.icns"
body_length=$(wc -c < "$body" | tr -d ' ')
printf 'icns' > "$generated"
printf '%08x' "$((body_length + 8))" | xxd -r -p >> "$generated"
cat "$body" >> "$generated"
mv "$generated" "$output"
