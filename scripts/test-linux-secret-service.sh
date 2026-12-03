#!/bin/sh
set -eu

cd "$(dirname "$0")/.."
for tool in dbus-run-session gdbus gnome-keyring-daemon python3; do
    command -v "$tool" >/dev/null || {
        echo "$tool is required for the isolated keyring test" >&2
        exit 1
    }
done

fixture_supervised=0
fixture_manager_runtime=
case ${1:-} in
    --supervised)
        fixture_supervised=1
        fixture_manager_runtime=${XDG_RUNTIME_DIR:?A systemd user runtime directory is required}
        env -u DBUS_SESSION_BUS_ADDRESS systemctl --user show --property=Version >/dev/null
        ;;
    "") ;;
    *) echo "usage: $0 [--supervised]" >&2; exit 2 ;;
esac

fixture_root=$(mktemp -d /tmp/hermetic-keyring.XXXXXXXX)
trap 'rm -rf -- "$fixture_root"' EXIT
cargo test --locked -p hermetic-engine --test operator_socket --no-run --message-format=json >"$fixture_root/build.json"
test_binary=$(python3 -c '
import json
import sys

for line in sys.stdin:
    message = json.loads(line)
    if message.get("reason") == "compiler-artifact" and message["target"]["name"] == "operator_socket":
        print(message["executable"])
        break
else:
    sys.exit("operator socket test binary was not found")
' <"$fixture_root/build.json")

mkdir -m 700 "$fixture_root/data" "$fixture_root/runtime" "$fixture_root/control"
export XDG_DATA_HOME="$fixture_root/data"
export XDG_RUNTIME_DIR="$fixture_root/runtime"

dbus-run-session -- sh -eu -c '
    printf %s hermetic-disposable-fixture |
        gnome-keyring-daemon --foreground --unlock --components=secrets \
            --control-directory="$1/control" >"$1/keyring.log" 2>&1 &
    keyring_pid=$!
    trap "kill $keyring_pid 2>/dev/null || true; wait $keyring_pid 2>/dev/null || true" EXIT
    attempts=0
    until gdbus call --session --dest org.freedesktop.DBus \
        --object-path /org/freedesktop/DBus \
        --method org.freedesktop.DBus.NameHasOwner org.freedesktop.secrets |
        grep -q true
    do
        attempts=$((attempts + 1))
        if [ "$attempts" -ge 50 ] || ! kill -0 "$keyring_pid" 2>/dev/null; then
            echo "isolated Secret Service did not start" >&2
            exit 1
        fi
        sleep 0.1
    done
    if [ "$3" = 1 ]; then
        export XDG_RUNTIME_DIR="$4"
    fi
    HERMETIC_TEST_ISOLATED_KEYRING=1 HERMETIC_TEST_SYSTEMD="$3" "$2" \
        linux_secret_service_retains_capture_across_bridge_restart --exact --ignored
' sh "$fixture_root" "$test_binary" "$fixture_supervised" "$fixture_manager_runtime"
