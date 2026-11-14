#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
swift_state="$repository_root/.build/swift-release-state"
swiftterm="$repository_root/prototypes/macos-terminal/.build/vendor/SwiftTerm"
swiftterm_cache="$repository_root/prototypes/macos-terminal/.build/state/cache"
swiftterm_patch="$repository_root/prototypes/macos-terminal/patches/swiftterm-human-input.patch"
expected_swiftterm=2dad6a1e516f755bed77cf9bbd09455062f54758
release_root="$repository_root/.build/release"
app="$release_root/Hermetic Operator.app"
version=${HERMETIC_RELEASE_VERSION:-0.1.0}
build_number=${HERMETIC_RELEASE_BUILD:-1}
bundle_id=${HERMETIC_BUNDLE_ID:-app.hermetic.operator}
deployment_target=${MACOSX_DEPLOYMENT_TARGET:-13.0}
case "$(uname -m)" in
  arm64) cargo_target=aarch64-apple-darwin ;;
  x86_64) cargo_target=x86_64-apple-darwin ;;
  *) echo "unsupported macOS architecture: $(uname -m)" >&2; exit 1 ;;
esac

case "$version" in
  ''|*[!0-9A-Za-z.-]*) echo "invalid release version: $version" >&2; exit 1 ;;
esac
case "$build_number" in
  ''|*[!0-9]*) echo "invalid release build number: $build_number" >&2; exit 1 ;;
esac

if [ ! -d "$swiftterm/.git" ]; then
  echo "SwiftTerm is not prepared; run: make setup-terminal-prototype" >&2
  exit 1
fi
test "$(git -C "$swiftterm" rev-parse HEAD)" = "$expected_swiftterm"
git -C "$swiftterm" diff --check
git -C "$swiftterm" apply --reverse --check "$swiftterm_patch"

mkdir -p "$swift_state/cache" "$swift_state/config" "$swift_state/security" \
  "$swift_state/module-cache" "$swift_state/scratch" "$release_root"
export CLANG_MODULE_CACHE_PATH="$swift_state/module-cache"
export SWIFTPM_MODULECACHE_OVERRIDE="$swift_state/module-cache"
export MACOSX_DEPLOYMENT_TARGET="$deployment_target"

cd "$repository_root"
cargo build --release --locked --package hermetic-ffi
cargo build --release --locked --package hermetic-engine --bin operator-bridge
cargo build --release --locked --package hermetic-mcp
swift build \
  --configuration release \
  --disable-sandbox \
  --cache-path "$swiftterm_cache" \
  --config-path "$swift_state/config" \
  --security-path "$swift_state/security" \
  --scratch-path "$swift_state/scratch" \
  -Xlinker "$repository_root/target/release/libhermetic_ffi.a"

mkdir -p "$app/Contents/MacOS" "$app/Contents/Helpers" "$app/Contents/Resources"
rm -rf "$app/Contents/_CodeSignature"
rm -f "$app/Contents/CodeResources"
cp "$repository_root/apps/macos/Packaging/HermeticOperator-Info.plist" "$app/Contents/Info.plist"
"$repository_root/scripts/generate-app-icon.sh" "$app/Contents/Resources/HermeticOperator.icns"
cp "$swift_state/scratch/release/hermetic-operator" "$app/Contents/MacOS/hermetic-operator"
cp "$repository_root/target/release/operator-bridge" "$app/Contents/Helpers/operator-bridge"
cp "$repository_root/target/release/hermetic-mcp" "$app/Contents/Helpers/hermetic-mcp"
cp "$repository_root/LICENSE" "$app/Contents/Resources/LICENSE"
cp "$repository_root/THIRD-PARTY-NOTICES.md" "$app/Contents/Resources/THIRD-PARTY-NOTICES.md"
chmod 755 "$app/Contents/MacOS/hermetic-operator" "$app/Contents/Helpers/operator-bridge" \
  "$app/Contents/Helpers/hermetic-mcp"
chmod 644 "$app/Contents/Info.plist" "$app/Contents/Resources/LICENSE" \
  "$app/Contents/Resources/THIRD-PARTY-NOTICES.md" \
  "$app/Contents/Resources/HermeticOperator.icns"

/usr/libexec/PlistBuddy -c "Set :CFBundleIdentifier $bundle_id" "$app/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $version" "$app/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $build_number" "$app/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :LSMinimumSystemVersion $deployment_target" "$app/Contents/Info.plist"

git_head=$(git rev-parse HEAD)
if [ -z "$(git status --porcelain --untracked-files=normal)" ]; then
  source_state=clean
else
  source_state=dirty
fi
cat > "$app/Contents/Resources/BuildMetadata.json" <<EOF
{
  "bundle_id": "$bundle_id",
  "build": "$build_number",
  "deployment_target": "$deployment_target",
  "git_head": "$git_head",
  "source_state": "$source_state",
  "swiftterm_commit": "$expected_swiftterm",
  "target_architecture": "$(uname -m)",
  "version": "$version"
}
EOF
chmod 644 "$app/Contents/Resources/BuildMetadata.json"

components_unsorted="$release_root/cargo-components.unsorted.txt"
components="$release_root/cargo-components.txt"
cargo tree --locked --offline --target "$cargo_target" -e normal --prefix none \
  --format '{p}\t{l}' > "$components_unsorted"
LC_ALL=C sort -u "$components_unsorted" > "$components"
rm -f "$components_unsorted"
{
  echo "Cargo components (name version license):"
  cat "$components"
  echo
  echo "SwiftTerm commit: $expected_swiftterm"
  echo "SwiftTerm license: MIT"
} > "$app/Contents/Resources/ThirdPartyComponents.txt"
chmod 644 "$app/Contents/Resources/ThirdPartyComponents.txt"

echo "built unsigned release app: $app"
