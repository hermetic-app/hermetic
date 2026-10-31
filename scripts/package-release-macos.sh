#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
app=${1:-"$repository_root/.build/release/Hermetic Operator.app"}
version=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist")
architecture=${HERMETIC_RELEASE_ARCH:-$(uname -m)}
archive="$repository_root/.build/release/Hermetic-Operator-$version-$architecture.zip"
manifest="$archive.manifest.txt"

"$repository_root/scripts/verify-release-macos.sh" "$app"
rm -f "$archive" "$archive.sha256" "$manifest"
ditto -c -k --sequesterRsrc --keepParent "$app" "$archive"
shasum -a 256 "$archive" > "$archive.sha256"

signing=unsigned
if codesign --verify --deep --strict "$app" >/dev/null 2>&1; then
  signing=signed
fi
notarization=not-submitted
if xcrun stapler validate "$app" >/dev/null 2>&1; then
  notarization=accepted-and-stapled
fi
cat > "$manifest" <<EOF
artifact=$(basename "$archive")
architecture=$architecture
bundle_id=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$app/Contents/Info.plist")
deployment_target=$(/usr/libexec/PlistBuddy -c 'Print :LSMinimumSystemVersion' "$app/Contents/Info.plist")
git_head=$(jq -r .git_head "$app/Contents/Resources/BuildMetadata.json")
source_state=$(jq -r .source_state "$app/Contents/Resources/BuildMetadata.json")
signing=$signing
notarization=$notarization
version=$version
EOF

echo "packaged $signing local candidate: $archive"
echo "checksum: $archive.sha256"
echo "manifest: $manifest"
