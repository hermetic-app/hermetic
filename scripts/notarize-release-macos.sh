#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
app=${1:-"$repository_root/.build/release/Hermetic Operator.app"}
profile=${HERMETIC_NOTARY_PROFILE:-}

if [ -z "$profile" ]; then
  echo "HERMETIC_NOTARY_PROFILE must name an authorized notarytool Keychain profile" >&2
  exit 2
fi
codesign --verify --deep --strict --verbose=2 "$app"

temporary=$(mktemp -d /private/tmp/hermetic-notary.XXXXXX)
trap 'rm -rf "$temporary"' EXIT HUP INT TERM
submission="$temporary/Hermetic-Operator.zip"
ditto -c -k --sequesterRsrc --keepParent "$app" "$submission"
xcrun notarytool submit "$submission" --keychain-profile "$profile" --wait
xcrun stapler staple "$app"
xcrun stapler validate "$app"
echo "notarization accepted and stapled; re-run package-release-macos.sh"
