#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
app=${1:-/Applications/Hermetic Operator Prototype.app}
temporary=$(mktemp -d /private/tmp/hermetic-tauri-upgrade.XXXXXX)
backup=
label=
cleanup() {
  result=$?
  if [ -n "$label" ]; then
    launchctl bootout "gui/$(id -u)/$label" >/dev/null 2>&1 || true
  fi
  rm -rf "$temporary"
  if [ -n "$backup" ]; then rm -rf "$backup"; fi
  exit "$result"
}
trap cleanup EXIT HUP INT TERM

export HERMETIC_OPERATOR_RUNTIME_ROOT="$temporary"
export HERMETIC_OPERATOR_FAKE_SECRETS=1
"$app/Contents/MacOS/hermetic-tauri-prototype" --ensure-service >/dev/null
label=$(plutil -extract Label raw -o - "$temporary/launch-agent.plist")
launchctl bootout "gui/$(id -u)/$label"

old_helper="$temporary/helpers/operator-bridge-000000000000000000000000"
cp "$app/Contents/MacOS/operator-bridge" "$old_helper"
chmod 700 "$old_helper"
python3 - "$temporary/launch-agent.plist" "$old_helper" <<'PY'
import pathlib
import plistlib
import sys

path = pathlib.Path(sys.argv[1])
with path.open("rb") as file:
    agent = plistlib.load(file)
agent["ProgramArguments"][0] = sys.argv[2]
with path.open("wb") as file:
    plistlib.dump(agent, file)
PY
launchctl bootstrap "gui/$(id -u)" "$temporary/launch-agent.plist"
"$repository_root/scripts/upgrade-tauri-macos-service.sh" --check "$app" "$temporary"
output=$("$repository_root/scripts/upgrade-tauri-macos-service.sh" "$app" "$temporary")
printf '%s\n' "$output"
backup=$(printf '%s\n' "$output" | sed -n 's/^service switch complete; private backup: //p')
test -n "$backup"
test -f "$backup/hermetic.sqlite3"
test -f "$backup/launch-agent.plist"
test -f "$backup/operator.credential"
new_helper=$(plutil -extract ProgramArguments.0 raw -o - "$temporary/launch-agent.plist")
case "$new_helper" in
  "$temporary"/helpers/operator-bridge-000000000000000000000000)
    echo 'fixture did not switch helpers' >&2
    exit 1
    ;;
esac
echo 'disposable service switch passed'
