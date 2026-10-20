#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
prototype="$repository_root/prototypes/macos-terminal"
swiftterm="$prototype/.build/vendor/SwiftTerm"
state="$prototype/.build/state"

test "$(git -C "$swiftterm" rev-parse HEAD)" = 2dad6a1e516f755bed77cf9bbd09455062f54758
git -C "$swiftterm" diff --check
mkdir -p "$state/cache" "$state/config" "$state/security" "$state/module-cache" "$state/scratch"
export CLANG_MODULE_CACHE_PATH="$state/module-cache"
export SWIFTPM_MODULECACHE_OVERRIDE="$state/module-cache"
export HERMETIC_SWIFTTERM_PATH="$swiftterm"

cd "$repository_root"
RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin cargo build --offline --locked --package hermetic-shell --bin shell-bridge
cd "$prototype"
swift build --disable-sandbox --cache-path "$state/cache" --config-path "$state/config" \
  --security-path "$state/security" --scratch-path "$state/scratch"

app="$prototype/.build/Hermetic Terminal Prototype.app"
mkdir -p "$app/Contents/MacOS"
cp "$prototype/Info.plist" "$app/Contents/Info.plist"
cp "$state/scratch/debug/HermeticTerminalPrototype" "$app/Contents/MacOS/HermeticTerminalPrototype"
printf 'Unsigned prototype app: %s\n' "$app"
