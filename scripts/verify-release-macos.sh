#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
app=${1:-"$repository_root/.build/release/Hermetic.app"}
expected_arch=${HERMETIC_RELEASE_ARCH:-$(uname -m)}

test -d "$app"
test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundlePackageType' "$app/Contents/Info.plist")" = APPL
test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleDisplayName' "$app/Contents/Info.plist")" = Hermetic
test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$app/Contents/Info.plist")" = hermetic
test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleName' "$app/Contents/Info.plist")" = Hermetic
test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIconFile' "$app/Contents/Info.plist")" = HermeticOperator.icns
test "$(/usr/libexec/PlistBuddy -c 'Print :LSMinimumSystemVersion' "$app/Contents/Info.plist")" = 13.0

for executable in \
  "$app/Contents/MacOS/hermetic" \
  "$app/Contents/Helpers/operator-bridge" \
  "$app/Contents/Helpers/hermetic-mcp"
do
  test -x "$executable"
  file "$executable" | grep -q "Mach-O 64-bit executable $expected_arch"
  vtool -show-build "$executable" | grep -q 'minos 13.0'
  if otool -L "$executable" | tail -n +2 | awk '{print $1}' \
    | grep -Ev '^(/usr/lib/|/System/Library/)' >/dev/null
  then
    echo "non-system dynamic dependency in $executable" >&2
    otool -L "$executable" >&2
    exit 1
  fi
done

test -f "$app/Contents/Resources/LICENSE"
test -s "$app/Contents/Resources/HermeticOperator.icns"
test -f "$app/Contents/Resources/THIRD-PARTY-NOTICES.md"
test -f "$app/Contents/Resources/ThirdPartyComponents.txt"
test -f "$app/Contents/Resources/BuildMetadata.json"
jq -e '.swiftterm_commit == "2dad6a1e516f755bed77cf9bbd09455062f54758"' \
  "$app/Contents/Resources/BuildMetadata.json" >/dev/null

temporary=$(mktemp -d /private/tmp/hermetic-release-smoke.XXXXXX)
trap 'rm -rf "$temporary"' EXIT HUP INT TERM
responses="$temporary/responses.jsonl"
printf '%s\n' \
  '{"request_id":"bootstrap","type":"bootstrap_demo"}' \
  '{"request_id":"projects","type":"projects"}' \
  | "$app/Contents/Helpers/operator-bridge" \
      "$temporary/hermetic.sqlite3" "$temporary/captures" --fake-secrets > "$responses"
jq -e 'select(.request_id == "bootstrap") | .ok and .data.created' "$responses" >/dev/null
jq -e 'select(.request_id == "projects") | .ok and (.data | length == 1)' "$responses" >/dev/null

if codesign --verify --deep --strict "$app" >/dev/null 2>&1; then
  echo "release verification passed: signed bundle ($expected_arch, macOS 13.0+)"
else
  echo "release verification passed: UNSIGNED bundle ($expected_arch, macOS 13.0+)"
fi
