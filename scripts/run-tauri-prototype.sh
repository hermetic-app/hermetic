#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
mode=${1:-dev}
if [ "$mode" != dev ] && [ "$mode" != --bundle ] && [ "$mode" != --supervised ]; then
  echo "usage: $0 [--bundle|--supervised]" >&2
  exit 2
fi
temporary=$(mktemp -d /private/tmp/hermetic-tauri-prototype.XXXXXX)
service_pid=

cleanup() {
  if [ "$mode" = --supervised ] && [ -f "$temporary/launch-agent.plist" ]; then
    label=$(plutil -extract Label raw -o - "$temporary/launch-agent.plist")
    launchctl bootout "gui/$(id -u)/$label" >/dev/null 2>&1 || true
  fi
  if [ -n "$service_pid" ]; then
    kill "$service_pid" 2>/dev/null || true
    wait "$service_pid" 2>/dev/null || true
  fi
  rm -rf "$temporary"
}
trap cleanup EXIT HUP INT TERM

cd "$repository_root"
cargo build --locked --package hermetic-engine --bin operator-bridge
printf '%s\n' '{"request_id":"prototype-seed","type":"bootstrap_demo"}' \
  | "$repository_root/target/debug/operator-bridge" \
      "$temporary/hermetic.sqlite3" "$temporary/captures" --fake-secrets >/dev/null

if [ "$mode" = --supervised ]; then
  export HERMETIC_OPERATOR_RUNTIME_ROOT="$temporary"
  export HERMETIC_OPERATOR_FAKE_SECRETS=1
else
  export HERMETIC_OPERATOR_SOCKET="$temporary/private/operator.sock"
  export HERMETIC_OPERATOR_CREDENTIAL_FILE="$temporary/private/operator.credential"
  "$repository_root/target/debug/operator-bridge" \
    "$temporary/hermetic.sqlite3" "$temporary/captures" --fake-secrets \
    --operator-socket "$HERMETIC_OPERATOR_SOCKET" \
    --operator-credential-file "$HERMETIC_OPERATOR_CREDENTIAL_FILE" &
  service_pid=$!

  attempt=0
  while [ ! -S "$HERMETIC_OPERATOR_SOCKET" ]; do
    attempt=$((attempt + 1))
    if [ "$attempt" -ge 100 ]; then
      echo "operator prototype service did not start" >&2
      exit 1
    fi
    sleep 0.05
  done
fi

cd "$repository_root/apps/tauri"
if [ "$mode" = --bundle ] || [ "$mode" = --supervised ]; then
  npm run tauri build -- --bundles app
  "$repository_root/apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app/Contents/MacOS/hermetic-tauri-prototype"
else
  npm run tauri dev
fi
