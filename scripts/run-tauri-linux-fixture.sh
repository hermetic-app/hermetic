#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
desktop=$(realpath -e -- "${1:-$repository_root/apps/tauri/src-tauri/target/debug/hermetic-desktop}")
bridge=$(dirname "$desktop")/hermetic-operator-bridge
if [ ! -x "$desktop" ] || [ ! -x "$bridge" ]; then
    echo "the built Tauri executable and its Hermetic operator bridge sibling are required" >&2
    exit 1
fi
: "${XDG_RUNTIME_DIR:?A systemd user runtime directory is required}"
env -u DBUS_SESSION_BUS_ADDRESS systemctl --user show --property=Version >/dev/null

"$repository_root/scripts/with-linux-fixture-keyring.sh" sh -eu -c '
    unset HERMETIC_OPERATOR_SOCKET HERMETIC_OPERATOR_CREDENTIAL_FILE HERMETIC_OPERATOR_FAKE_SECRETS
    root="$HERMETIC_LINUX_FIXTURE_ROOT/operator"
    mkdir -m 700 "$root"
    unit_hash=$(printf %s "$root" | sha256sum | cut -c 1-24)
    unit="hermetic-operator-$unit_hash.service"
    cleanup() {
        env -u DBUS_SESSION_BUS_ADDRESS systemctl --user stop "$unit" >/dev/null 2>&1 || true
    }
    trap cleanup EXIT
    trap "exit 1" HUP INT TERM

    printf "%s\n" "{\"request_id\":\"linux-desktop-seed\",\"type\":\"bootstrap_demo\"}" |
        "$2" "$root/hermetic.sqlite3" "$root/captures" |
        python3 -c "import json, sys; sys.exit(not json.load(sys.stdin)[\"ok\"])"
    export HERMETIC_OPERATOR_RUNTIME_ROOT="$root"
    printf "Hermetic Linux fixture runtime: %s\n" "$root"
    "$1"
' sh "$desktop" "$bridge"
