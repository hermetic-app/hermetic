#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
app=${1:-"$repository_root/.build/release/Hermetic Operator.app"}
identity=${HERMETIC_SIGN_IDENTITY:-}

if [ -z "$identity" ]; then
  echo "HERMETIC_SIGN_IDENTITY must name an authorized Developer ID Application identity" >&2
  exit 2
fi
test -d "$app"

for executable in \
  "$app/Contents/Helpers/operator-bridge" \
  "$app/Contents/Helpers/hermetic-mcp" \
  "$app/Contents/MacOS/hermetic-operator"
do
  codesign --force --options runtime --timestamp --sign "$identity" "$executable"
done
codesign --force --options runtime --timestamp --sign "$identity" "$app"
codesign --verify --deep --strict --verbose=2 "$app"
echo "signed release app with authorized identity: $identity"
