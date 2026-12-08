#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
image=${1:?usage: verify-tauri-macos-dmg.sh IMAGE.dmg}
test -f "$image"
test -f "$image.sha256"
test -f "$image.manifest.txt"
directory=$(CDPATH= cd -- "$(dirname -- "$image")" && pwd)
name=$(basename "$image")
image="$directory/$name"
(
  cd "$directory"
  shasum -a 256 -c "$name.sha256"
)
hdiutil verify "$image" >/dev/null

manifest="$image.manifest.txt"
field() { sed -n "s/^$1=//p" "$manifest"; }
test "$(field artifact)" = "$name"
test "$(field bundle_id)" = com.hermetic.operator
test "$(field minimum_macos)" = 13.0
test "$(field signature_verification)" = passed

temporary=$(mktemp -d "${TMPDIR:-/private/tmp}/hermetic-dmg-verify.XXXXXX")
mounted=0
cleanup() {
  result=$?
  trap - EXIT HUP INT TERM
  if [ "$mounted" -eq 1 ]; then hdiutil detach "$temporary/mount" >/dev/null || result=1; fi
  rm -rf "$temporary"
  exit "$result"
}
trap cleanup EXIT HUP INT TERM
mkdir "$temporary/mount"
hdiutil attach -readonly -nobrowse -mountpoint "$temporary/mount" "$image" >/dev/null
mounted=1

root="$temporary/mount"
info="$root/Hermetic.app/Contents/Info.plist"
test -f "$info"
test -x "$root/Hermetic.app/Contents/MacOS/hermetic-desktop"
test -x "$root/Hermetic.app/Contents/MacOS/operator-bridge"
test -x "$root/Hermetic.app/Contents/MacOS/hermetic-mcp"
codesign --verify --deep --strict "$root/Hermetic.app"
test "$(readlink "$root/Applications")" = /Applications
test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$info")" = "$(field bundle_id)"
test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleDisplayName' "$info")" = Hermetic
test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$info")" = "$(field version)"
cmp "$root/.background/background.png" "$repository_root/apps/tauri/dmg/background.png"
cmp "$root/.DS_Store" "$repository_root/apps/tauri/dmg/layout.dsstore"
echo "verified Hermetic DMG: $image"
