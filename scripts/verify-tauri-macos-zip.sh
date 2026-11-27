#!/bin/sh
set -eu

archive=${1:?usage: verify-tauri-macos-zip.sh ARCHIVE.zip}
test -f "$archive"
test -f "$archive.sha256"
test -f "$archive.manifest.txt"
directory=$(CDPATH= cd -- "$(dirname -- "$archive")" && pwd)
name=$(basename "$archive")
archive="$directory/$name"
(
  cd "$directory"
  shasum -a 256 -c "$name.sha256"
)
unzip -tqq "$archive"

manifest="$archive.manifest.txt"
field() { sed -n "s/^$1=//p" "$manifest"; }
test "$(field artifact)" = "$name"
test "$(field bundle_id)" = com.hermetic.operator.prototype
test "$(field minimum_macos)" = 13.0
test "$(field signing)" = unsigned-for-distribution
test "$(field notarization)" = not-submitted
architecture=$(field architecture)
case "$architecture" in
  arm64|x86_64) ;;
  *) echo "unsupported archive architecture: $architecture" >&2; exit 1 ;;
esac

temporary=$(mktemp -d /private/tmp/hermetic-tauri-zip-verify.XXXXXX)
trap 'rm -rf "$temporary"' EXIT HUP INT TERM
ditto -x -k "$archive" "$temporary"
app="$temporary/Hermetic Operator Prototype.app"
info="$app/Contents/Info.plist"
test -d "$app"
test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundlePackageType' "$info")" = APPL
test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleDisplayName' "$info")" = 'Hermetic Operator Prototype'
test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$info")" = "$(field bundle_id)"
test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$info")" = "$(field version)"
test "$(/usr/libexec/PlistBuddy -c 'Print :LSMinimumSystemVersion' "$info")" = 13.0

for executable in hermetic-tauri-prototype operator-bridge hermetic-mcp; do
  path="$app/Contents/MacOS/$executable"
  test -x "$path"
  file "$path" | grep -q "Mach-O 64-bit executable $architecture"
  vtool -show-build "$path" | grep -q 'minos 13.0'
  if otool -L "$path" | tail -n +2 | awk '{print $1}' \
    | grep -Ev '^(/usr/lib/|/System/Library/)' >/dev/null
  then
    echo "non-system dynamic dependency in $executable" >&2
    exit 1
  fi
done

signature=$(codesign -dv --verbose=4 "$app" 2>&1 || true)
if ! printf '%s\n' "$signature" | grep -q 'TeamIdentifier=not set'; then
  echo 'unexpected distribution signature on unsigned test app' >&2
  exit 1
fi

printf '%s\n' \
  '{"request_id":"bootstrap","type":"bootstrap_demo"}' \
  '{"request_id":"projects","type":"projects"}' \
  | "$app/Contents/MacOS/operator-bridge" \
      "$temporary/hermetic.sqlite3" "$temporary/captures" --fake-secrets \
      > "$temporary/responses.jsonl"
jq -e 'select(.request_id == "bootstrap") | .ok and .data.created' "$temporary/responses.jsonl" >/dev/null
jq -e 'select(.request_id == "projects") | .ok and (.data | length == 1)' "$temporary/responses.jsonl" >/dev/null

echo "verified unsigned Tauri ZIP ($architecture, macOS 13.0+): $archive"
