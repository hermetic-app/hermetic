#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
export MACOSX_DEPLOYMENT_TARGET=13.0

cd "$repository_root/apps/tauri"
npm run tauri build -- --bundles app

app="$repository_root/apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app"
info="$app/Contents/Info.plist"
version=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$info")
architecture=$(uname -m)
stamp=$(date -u +%Y%m%dT%H%M%SZ)
output="$repository_root/.build/tauri-release"
mkdir -p "$output"
archive="$output/Hermetic-Tauri-$version-macos-$architecture-unsigned-$stamp.zip"
test ! -e "$archive"

ditto -c -k --sequesterRsrc --keepParent "$app" "$archive"
(
  cd "$output"
  shasum -a 256 "$(basename "$archive")" > "$(basename "$archive").sha256"
)

if [ -z "$(git -C "$repository_root" status --porcelain)" ]; then
  source_state=clean
else
  source_state=modified
fi
cat > "$archive.manifest.txt" <<EOF
artifact=$(basename "$archive")
architecture=$architecture
bundle_id=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$info")
minimum_macos=$(/usr/libexec/PlistBuddy -c 'Print :LSMinimumSystemVersion' "$info")
version=$version
git_head=$(git -C "$repository_root" rev-parse HEAD)
source_state=$source_state
signing=unsigned-for-distribution
notarization=not-submitted
EOF

"$repository_root/scripts/verify-tauri-macos-zip.sh" "$archive"
echo "unsigned Tauri test ZIP: $archive"
echo "checksum: $archive.sha256"
echo "manifest: $archive.manifest.txt"
