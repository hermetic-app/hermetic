#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
temporary=$(mktemp -d /private/tmp/hermetic-tauri-keychain.XXXXXX)
export HERMETIC_OPERATOR_RUNTIME_ROOT="$temporary"
export HERMETIC_OPERATOR_REAL_KEYCHAIN_FIXTURE=1
unset HERMETIC_OPERATOR_FAKE_SECRETS
source_bundle="$repository_root/apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app"
bundle="$temporary/Hermetic Keychain Fixture.app"
executable="$bundle/Contents/MacOS/hermetic-tauri-prototype"
keychain_service=$(python3 - "$temporary" <<'PY'
import hashlib
import sys
print("com.hermetic.operator.fixture." + hashlib.sha256(sys.argv[1].encode()).hexdigest()[:16])
PY
)
label=
app_pid=

cleanup() {
  result=$?
  if [ -n "$app_pid" ]; then kill "$app_pid" 2>/dev/null || true; fi
  if [ -n "$label" ]; then
    launchctl bootout "gui/$(id -u)/$label" >/dev/null 2>&1 || true
  fi
  if security find-generic-password -s "$keychain_service" -a hermetic.master.v1 >/dev/null 2>&1; then
    if ! security delete-generic-password -s "$keychain_service" -a hermetic.master.v1 >/dev/null 2>&1; then
      echo "fixture Keychain master item could not be removed: $keychain_service" >&2
      result=1
    fi
  fi
  rm -rf "$temporary"
  exit "$result"
}
trap cleanup EXIT HUP INT TERM

cd "$repository_root/apps/tauri"
if [ "${HERMETIC_TAURI_SKIP_BUILD:-0}" != 1 ]; then
  npm run tauri build -- --bundles app
fi

ditto "$source_bundle" "$bundle"
python3 - "$bundle/Contents/Info.plist" "$temporary" "$keychain_service" <<'PY'
import pathlib
import plistlib
import sys

info_path = pathlib.Path(sys.argv[1])
root = pathlib.Path(sys.argv[2])
suffix = sys.argv[3].rsplit(".", 1)[1]
with info_path.open("rb") as file:
    info = plistlib.load(file)
info["CFBundleIdentifier"] = f"com.hermetic.operator.keychainfixture.{suffix}"
info["CFBundleName"] = "Hermetic Keychain Fixture"
info["CFBundleDisplayName"] = "Hermetic Keychain Fixture"
info["LSEnvironment"] = {
    "HERMETIC_OPERATOR_RUNTIME_ROOT": str(root),
    "HERMETIC_OPERATOR_REAL_KEYCHAIN_FIXTURE": "1",
    "HERMETIC_OPERATOR_SOCKET": str(root / "ipc/operator.sock"),
    "HERMETIC_OPERATOR_CREDENTIAL_FILE": str(root / "ipc/operator.credential"),
}
with info_path.open("wb") as file:
    plistlib.dump(info, file)
PY

"$executable" --ensure-service >/dev/null
export HERMETIC_OPERATOR_SOCKET="$temporary/ipc/operator.sock"
export HERMETIC_OPERATOR_CREDENTIAL_FILE="$temporary/ipc/operator.credential"
"$executable" &
app_pid=$!
attempt=0
while [ ! -S "$temporary/ipc/operator.sock" ]; do
  attempt=$((attempt + 1))
  if [ "$attempt" -ge 160 ]; then
    echo "real-Keychain fixture helper did not start" >&2
    exit 1
  fi
  sleep 0.1
done
label=$(plutil -extract Label raw -o - "$temporary/launch-agent.plist")
python3 "$repository_root/scripts/tauri-keychain-fixture.py" "$temporary" seed
if ! security find-generic-password -s "$keychain_service" -a hermetic.master.v1 >/dev/null 2>&1; then
  echo "fixture Keychain master item was not provisioned: $keychain_service" >&2
  exit 1
fi
launchctl kill SIGKILL "gui/$(id -u)/$label"
attempt=0
while ! "$executable" --ensure-service >/dev/null 2>&1; do
  attempt=$((attempt + 1))
  if [ "$attempt" -ge 30 ]; then
    echo "real-Keychain fixture helper did not recover" >&2
    exit 1
  fi
  sleep 1
done
python3 "$repository_root/scripts/tauri-keychain-fixture.py" "$temporary" verify
echo "real-Keychain fixture root: $temporary"
echo "fixture app bundle: $bundle"
echo "Keychain namespace: $keychain_service"
echo "packaged app is open for UI inspection; quit it to remove the fixture"
wait "$app_pid"
