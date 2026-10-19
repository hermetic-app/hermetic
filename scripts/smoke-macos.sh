#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
swift_state="$repository_root/.build/swift-state"

mkdir -p "$swift_state/cache" "$swift_state/config" "$swift_state/security" \
  "$swift_state/module-cache" "$swift_state/scratch"
export CLANG_MODULE_CACHE_PATH="$swift_state/module-cache"
export SWIFTPM_MODULECACHE_OVERRIDE="$swift_state/module-cache"

cd "$repository_root"
swift run \
  --disable-sandbox \
  --cache-path "$swift_state/cache" \
  --config-path "$swift_state/config" \
  --security-path "$swift_state/security" \
  --scratch-path "$swift_state/scratch" \
  -Xlinker "$repository_root/target/debug/libhermetic_ffi.a" \
  hermetic-foundation-harness \
  "$repository_root/fixtures/protocol/probe-command.json" \
  "$repository_root/fixtures/protocol/probe-event.json"

