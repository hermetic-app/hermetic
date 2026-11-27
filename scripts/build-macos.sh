#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
swift_state="$repository_root/.build/swift-state"
swiftterm_cache="$repository_root/prototypes/macos-terminal/.build/state/cache"

if [ ! -d "$repository_root/prototypes/macos-terminal/.build/vendor/SwiftTerm" ]; then
  echo "SwiftTerm is not prepared; run: make setup-terminal-prototype" >&2
  exit 1
fi

mkdir -p "$swift_state/cache" "$swift_state/config" "$swift_state/security" \
  "$swift_state/module-cache" "$swift_state/scratch"
export CLANG_MODULE_CACHE_PATH="$swift_state/module-cache"
export SWIFTPM_MODULECACHE_OVERRIDE="$swift_state/module-cache"

cd "$repository_root"
cargo build --package hermetic-ffi --locked
cargo build --package hermetic-engine --bin operator-bridge --locked
cargo build --package hermetic-mcp --locked
swift build \
  --disable-sandbox \
  --cache-path "$swiftterm_cache" \
  --config-path "$swift_state/config" \
  --security-path "$swift_state/security" \
  --scratch-path "$swift_state/scratch" \
  -Xlinker "$repository_root/target/debug/libhermetic_ffi.a"

app="$repository_root/.build/Hermetic.app"
mkdir -p "$app/Contents/MacOS"
mkdir -p "$app/Contents/Helpers"
mkdir -p "$app/Contents/Resources"
cp "$repository_root/apps/macos/Packaging/HermeticOperator-Info.plist" "$app/Contents/Info.plist"
"$repository_root/scripts/generate-app-icon.sh" "$app/Contents/Resources/HermeticOperator.icns"
cp "$swift_state/scratch/debug/hermetic" "$app/Contents/MacOS/hermetic"
cp "$repository_root/target/debug/operator-bridge" "$app/Contents/Helpers/operator-bridge"
cp "$repository_root/target/debug/hermetic-mcp" "$app/Contents/Helpers/hermetic-mcp"
codesign --force --deep --sign - "$app"
codesign --verify --deep --strict "$app"
echo "built $app"

