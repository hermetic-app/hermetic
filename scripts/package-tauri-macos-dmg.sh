#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
app="$repository_root/apps/tauri/src-tauri/target/release/bundle/macos/Hermetic.app"
output="$repository_root/.build/tauri-release"
build=1

while [ "$#" -gt 0 ]; do
  case "$1" in
    --app)
      [ "$#" -ge 2 ] || { echo '--app requires a path' >&2; exit 2; }
      app=$2
      build=0
      shift 2
      ;;
    --output-dir)
      [ "$#" -ge 2 ] || { echo '--output-dir requires a path' >&2; exit 2; }
      output=$2
      shift 2
      ;;
    *)
      echo 'usage: package-tauri-macos-dmg.sh [--app BUILT_HERMETIC_APP] [--output-dir DIRECTORY]' >&2
      exit 2
      ;;
  esac
done

[ "$(uname -s)" = Darwin ] || { echo 'macOS is required to build a DMG' >&2; exit 1; }
for tool in hdiutil ditto shasum; do command -v "$tool" >/dev/null || { echo "$tool is required" >&2; exit 1; }; done

if [ "$build" -eq 1 ]; then
  export MACOSX_DEPLOYMENT_TARGET=13.0
  (
    cd "$repository_root/apps/tauri"
    npm ci
    npm run tauri build -- --bundles app
  )
fi

info="$app/Contents/Info.plist"
test -f "$info" || { echo "missing app Info.plist: $info" >&2; exit 1; }
test -x "$app/Contents/MacOS/hermetic-desktop" || { echo "missing app executable: $app" >&2; exit 1; }
test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$info")" = com.hermetic.operator || { echo 'unexpected app bundle identifier' >&2; exit 1; }
test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleDisplayName' "$info")" = Hermetic || { echo 'unexpected app display name' >&2; exit 1; }
version=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$info")
architecture=$(uname -m)
stamp=$(date -u +%Y%m%dT%H%M%SZ)
mkdir -p "$output"
output=$(CDPATH= cd -- "$output" && pwd)
image="$output/Hermetic-$version-macos-$architecture-$stamp.dmg"
test ! -e "$image" || { echo "DMG already exists: $image" >&2; exit 1; }

temporary=$(mktemp -d "${TMPDIR:-/private/tmp}/hermetic-dmg-build.XXXXXX")
trap 'rm -rf "$temporary"' EXIT HUP INT TERM
stage="$temporary/stage"
mkdir -p "$stage/.background"
ditto "$app" "$stage/Hermetic.app"
if ! codesign --verify --deep --strict "$stage/Hermetic.app" >/dev/null 2>&1; then
  signature=$(codesign -dv --verbose=2 "$stage/Hermetic.app" 2>&1) || :
  case "$signature" in
    *Signature=adhoc*|*'code object is not signed at all'*)
      echo 'sealing unsigned or incomplete ad hoc app signature'
      for helper in operator-bridge hermetic-mcp; do
        codesign --force --sign - "$stage/Hermetic.app/Contents/MacOS/$helper"
      done
      codesign --force --sign - "$stage/Hermetic.app"
      ;;
    *)
      echo 'refusing to package an app with an invalid non-ad-hoc signature' >&2
      printf '%s\n' "$signature" >&2
      exit 1
      ;;
  esac
fi
codesign --verify --deep --strict "$stage/Hermetic.app"
ln -s /Applications "$stage/Applications"
cp "$repository_root/apps/tauri/dmg/background.png" "$stage/.background/background.png"
cp "$repository_root/apps/tauri/dmg/layout.dsstore" "$stage/.DS_Store"

hdiutil create -srcfolder "$stage" -volname Hermetic -fs HFS+ -format UDZO "$image"
(
  cd "$output"
  shasum -a 256 "$(basename "$image")" > "$(basename "$image").sha256"
)

if [ -z "$(git -C "$repository_root" status --porcelain)" ]; then source_state=clean; else source_state=modified; fi
cat > "$image.manifest.txt" <<EOF
artifact=$(basename "$image")
architecture=$architecture
bundle_id=com.hermetic.operator
minimum_macos=$(/usr/libexec/PlistBuddy -c 'Print :LSMinimumSystemVersion' "$info")
version=$version
git_head=$(git -C "$repository_root" rev-parse HEAD)
source_state=$source_state
signing=not-asserted
signature_verification=passed
notarization=not-asserted
EOF

"$repository_root/scripts/verify-tauri-macos-dmg.sh" "$image"
echo "Hermetic macOS DMG: $image"
echo "checksum: $image.sha256"
echo "manifest: $image.manifest.txt"
