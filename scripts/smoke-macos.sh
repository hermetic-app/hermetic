#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
swift_state="$repository_root/.build/swift-state"
swiftterm_cache="$repository_root/prototypes/macos-terminal/.build/state/cache"

mkdir -p "$swift_state/cache" "$swift_state/config" "$swift_state/security" \
  "$swift_state/module-cache" "$swift_state/scratch"
export CLANG_MODULE_CACHE_PATH="$swift_state/module-cache"
export SWIFTPM_MODULECACHE_OVERRIDE="$swift_state/module-cache"

cd "$repository_root"
swift run \
  --disable-sandbox \
  --cache-path "$swiftterm_cache" \
  --config-path "$swift_state/config" \
  --security-path "$swift_state/security" \
  --scratch-path "$swift_state/scratch" \
  -Xlinker "$repository_root/target/debug/libhermetic_ffi.a" \
  hermetic-foundation-harness \
  "$repository_root/fixtures/protocol/probe-command.json" \
  "$repository_root/fixtures/protocol/probe-event.json"

swift test \
  --disable-sandbox \
  --cache-path "$swiftterm_cache" \
  --config-path "$swift_state/config" \
  --security-path "$swift_state/security" \
  --scratch-path "$swift_state/scratch" \
  -Xlinker "$repository_root/target/debug/libhermetic_ffi.a"

temporary=$(mktemp -d /private/tmp/hermetic-operator-smoke.XXXXXX)
trap 'rm -rf "$temporary"' EXIT HUP INT TERM
responses="$temporary/responses.jsonl"
printf '%s\n' \
  '{"request_id":"bootstrap","type":"bootstrap_demo"}' \
  '{"request_id":"projects","type":"projects"}' \
  | "$repository_root/target/debug/operator-bridge" \
      "$temporary/hermetic.sqlite3" "$temporary/captures" --fake-secrets > "$responses"
jq -e 'select(.request_id == "bootstrap") | .ok and .data.created' "$responses" >/dev/null
jq -e 'select(.request_id == "projects") | .ok and (.data | length == 1)' "$responses" >/dev/null
echo "operator bridge and native state smoke passed"

